//! Autenticación, autorización, CSRF, rate limit e inventario (necesitan PostgreSQL).

mod common;

use axum::http::{Method, StatusCode};
use common::{ADMIN_EMAIL, ADMIN_PASSWORD, Api, anonymous, call, send};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Todo endpoint admin con el método que expone (nada admin puede quedar abierto).
const ADMIN_ENDPOINTS: [(Method, &str); 14] = [
    (Method::GET, "/api/admin/dashboard"),
    (Method::GET, "/api/admin/inventory"),
    (Method::GET, "/api/admin/inventory/movements"),
    (Method::POST, "/api/admin/inventory/movements"),
    (Method::GET, "/api/admin/products"),
    (Method::POST, "/api/admin/products"),
    (Method::GET, "/api/admin/products/x"),
    (Method::PUT, "/api/admin/products/x"),
    (Method::POST, "/api/admin/products/x/assets"),
    (Method::DELETE, "/api/admin/products/x/assets/y"),
    (Method::GET, "/api/admin/quotations"),
    (Method::GET, "/api/admin/quotations/x"),
    (Method::PATCH, "/api/admin/quotations/x/status"),
    (Method::GET, "/api/auth/me"),
];

async fn product_id(app: &Api, sku: &str) -> String {
    let (_, page) = call(
        app,
        Method::GET,
        &format!("/api/admin/products?q={sku}"),
        None,
    )
    .await;
    page["items"][0]["id"].as_str().unwrap().to_owned()
}

async fn stock_of(app: &Api, sku: &str) -> i64 {
    let (_, page) = call(
        app,
        Method::GET,
        &format!("/api/admin/inventory?q={sku}"),
        None,
    )
    .await;
    page["items"][0]["stock_quantity"].as_i64().unwrap()
}

#[sqlx::test]
async fn every_admin_endpoint_requires_a_session(pool: PgPool) {
    let app = anonymous(pool);
    for (method, uri) in ADMIN_ENDPOINTS {
        let (status, body) = call(&app, method, uri, Some(json!({}))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(body["error"]["code"], "unauthorized");
    }
    // Una cookie inventada tampoco sirve.
    let reply = send(
        &app,
        Method::GET,
        "/api/admin/dashboard",
        None,
        Some("nc_session=abc"),
        None,
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn login_sets_secure_cookie_and_hides_credentials(pool: PgPool) {
    let mut app = anonymous(pool.clone());
    common::login(&mut app, &pool).await;

    let reply = send(
        &app,
        Method::POST,
        "/api/auth/login",
        Some(json!({ "email": ADMIN_EMAIL.to_uppercase(), "password": ADMIN_PASSWORD })),
        None,
        None,
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);
    let cookie = reply.set_cookie.unwrap();
    assert!(cookie.contains("HttpOnly"));
    assert!(cookie.contains("SameSite=Strict"));
    assert!(
        !cookie.contains("Secure"),
        "la app de pruebas usa cookie_secure=false"
    );
    assert!(reply.body.get("password_hash").is_none());
    assert_eq!(reply.body["user"]["role"], "admin");

    // La BD guarda el hash Argon2id y no el token de sesión.
    let hash: String = sqlx::query_scalar("SELECT password_hash FROM users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(hash.starts_with("$argon2id$"));
    let token = cookie
        .split(';')
        .next()
        .unwrap()
        .split('=')
        .nth(1)
        .unwrap()
        .to_owned();
    let stored: i64 =
        sqlx::query_scalar("SELECT count(*) FROM sessions WHERE encode(token_hash, 'hex') = $1")
            .bind(&token)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, 0);

    let (status, me) = call(&app, Method::GET, "/api/auth/me", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["user"]["email"], ADMIN_EMAIL);
}

#[sqlx::test]
async fn secure_attribute_follows_config(pool: PgPool) {
    api::auth::upsert_admin(&pool, ADMIN_EMAIL, ADMIN_PASSWORD)
        .await
        .unwrap();
    let app = Api {
        router: api::app(pool, true, common::upload_dir()),
        cookie: None,
        csrf: None,
    };
    let reply = send(
        &app,
        Method::POST,
        "/api/auth/login",
        Some(json!({ "email": ADMIN_EMAIL, "password": ADMIN_PASSWORD })),
        None,
        None,
    )
    .await;
    assert!(reply.set_cookie.unwrap().contains("; Secure"));
}

#[sqlx::test]
async fn bad_credentials_get_the_same_generic_error(pool: PgPool) {
    api::auth::upsert_admin(&pool, ADMIN_EMAIL, ADMIN_PASSWORD)
        .await
        .unwrap();
    let app = anonymous(pool);
    let wrong_password = json!({ "email": ADMIN_EMAIL, "password": "otra-clave-123456" });
    let unknown_user = json!({ "email": "nadie@example.test", "password": ADMIN_PASSWORD });
    let (s1, b1) = call(&app, Method::POST, "/api/auth/login", Some(wrong_password)).await;
    let (s2, b2) = call(&app, Method::POST, "/api/auth/login", Some(unknown_user)).await;
    assert_eq!(
        (s1, s2),
        (StatusCode::UNAUTHORIZED, StatusCode::UNAUTHORIZED)
    );
    assert_eq!(b1, b2);
    assert_eq!(b1["error"]["code"], "invalid_credentials");
}

#[sqlx::test]
async fn login_is_rate_limited_per_email(pool: PgPool) {
    api::auth::upsert_admin(&pool, ADMIN_EMAIL, ADMIN_PASSWORD)
        .await
        .unwrap();
    let app = anonymous(pool);
    let attempt = |password: &str| Some(json!({ "email": ADMIN_EMAIL, "password": password }));
    for _ in 0..5 {
        let (status, _) = call(
            &app,
            Method::POST,
            "/api/auth/login",
            attempt("incorrecta-123456"),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    // Ni siquiera la clave correcta pasa mientras dure el bloqueo.
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/auth/login",
        attempt(ADMIN_PASSWORD),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["error"]["code"], "too_many_requests");
}

#[sqlx::test]
async fn mutations_require_the_csrf_token(pool: PgPool) {
    let app = common::seeded_admin(pool).await;
    let id = product_id(&app, "SAL-001").await;
    let body = json!({ "product_id": id, "movement_type": "in", "quantity": 1, "reason": "x" });
    let uri = "/api/admin/inventory/movements";

    let missing = send(
        &app,
        Method::POST,
        uri,
        Some(body.clone()),
        app.cookie.as_deref(),
        None,
    )
    .await;
    assert_eq!(missing.status, StatusCode::FORBIDDEN);
    assert_eq!(missing.body["error"]["code"], "csrf_invalid");
    let wrong = send(
        &app,
        Method::POST,
        uri,
        Some(body.clone()),
        app.cookie.as_deref(),
        Some("falso"),
    )
    .await;
    assert_eq!(wrong.status, StatusCode::FORBIDDEN);

    let ok = send(
        &app,
        Method::POST,
        uri,
        Some(body),
        app.cookie.as_deref(),
        app.csrf.as_deref(),
    )
    .await;
    assert_eq!(ok.status, StatusCode::CREATED);
}

#[sqlx::test]
async fn logout_invalidates_the_session(pool: PgPool) {
    let app = common::seeded_admin(pool).await;
    let (status, _) = call(&app, Method::POST, "/api/auth/logout", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(&app, Method::GET, "/api/admin/dashboard", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn deactivated_admin_loses_access(pool: PgPool) {
    let app = common::seeded_admin(pool.clone()).await;
    sqlx::query("UPDATE users SET is_active = false")
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = call(&app, Method::GET, "/api/admin/dashboard", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn expired_session_is_rejected(pool: PgPool) {
    let app = common::seeded_admin(pool.clone()).await;
    sqlx::query("UPDATE sessions SET expires_at = now() - interval '1 minute'")
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = call(&app, Method::GET, "/api/admin/dashboard", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn seed_stock_is_backed_by_opening_movements(pool: PgPool) {
    api::seed::run(&pool).await.unwrap();
    api::seed::run(&pool).await.unwrap();
    let mismatched: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM products p WHERE p.stock_quantity <> \
         COALESCE((SELECT sum(quantity_delta) FROM inventory_movements m WHERE m.product_id = p.id), 0)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(mismatched, 0);
    let movements: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory_movements")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(movements, 10, "el seed repetido no duplica aperturas");
}

#[sqlx::test]
async fn movements_update_stock_and_record_history(pool: PgPool) {
    let app = common::seeded_admin(pool.clone()).await;
    let id = product_id(&app, "SAL-001").await;
    let uri = "/api/admin/inventory/movements";
    let start = stock_of(&app, "SAL-001").await;
    assert_eq!(start, 6);

    let (status, entry) = call(
        &app,
        Method::POST,
        uri,
        Some(
            json!({ "product_id": id, "movement_type": "in", "quantity": 4,
                     "reason": "Compra a proveedor", "reference": "OC-1" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(entry["quantity_delta"], 4);
    assert_eq!(entry["stock_after"], 10);
    assert_eq!(entry["created_by_email"], ADMIN_EMAIL);

    let (_, exit) = call(
        &app,
        Method::POST,
        uri,
        Some(json!({ "product_id": id, "movement_type": "out", "quantity": 3, "reason": "Merma" })),
    )
    .await;
    assert_eq!(exit["quantity_delta"], -3);
    assert_eq!(exit["stock_after"], 7);

    let (_, adjust) = call(
        &app,
        Method::POST,
        uri,
        Some(
            json!({ "product_id": id, "movement_type": "adjustment", "quantity": 5,
                     "reason": "Conteo físico" }),
        ),
    )
    .await;
    assert_eq!(adjust["quantity_delta"], -2);
    assert_eq!(adjust["stock_after"], 5);
    assert_eq!(stock_of(&app, "SAL-001").await, 5);

    let (_, history) = call(&app, Method::GET, &format!("{uri}?product_id={id}"), None).await;
    assert_eq!(history["total"], 4, "apertura + 3 movimientos");
    assert_eq!(history["items"][0]["movement_type"], "adjustment");

    // El stock siempre coincide con la suma de movimientos.
    let drift: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM products p WHERE p.stock_quantity <> \
         COALESCE((SELECT sum(quantity_delta) FROM inventory_movements m WHERE m.product_id = p.id), 0)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(drift, 0);
}

#[sqlx::test]
async fn rejected_movements_leave_no_trace(pool: PgPool) {
    let app = common::seeded_admin(pool.clone()).await;
    let id = product_id(&app, "SAL-001").await;
    let uri = "/api/admin/inventory/movements";
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory_movements")
        .fetch_one(&pool)
        .await
        .unwrap();

    let cases: [(Value, StatusCode, &str); 7] = [
        (
            json!({ "product_id": id, "movement_type": "out", "quantity": 7, "reason": "x" }),
            StatusCode::CONFLICT,
            "conflict",
        ),
        (
            json!({ "product_id": id, "movement_type": "in", "quantity": 0, "reason": "x" }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_error",
        ),
        (
            json!({ "product_id": id, "movement_type": "in", "quantity": -3, "reason": "x" }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_error",
        ),
        (
            json!({ "product_id": id, "movement_type": "adjustment", "quantity": 6, "reason": "x" }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_error",
        ),
        (
            json!({ "product_id": id, "movement_type": "move", "quantity": 1, "reason": "x" }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_error",
        ),
        (
            json!({ "product_id": id, "movement_type": "in", "quantity": 1, "reason": "  " }),
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_error",
        ),
        (
            json!({ "product_id": "00000000-0000-0000-0000-000000000000", "movement_type": "in",
                 "quantity": 1, "reason": "x" }),
            StatusCode::NOT_FOUND,
            "not_found",
        ),
    ];
    for (body, status, code) in cases {
        let (got, err) = call(&app, Method::POST, uri, Some(body.clone())).await;
        assert_eq!(got, status, "{body}");
        assert_eq!(err["error"]["code"], code, "{body}");
    }
    // El cuerpo no puede fijar el stock directamente.
    let (status, _) = call(
        &app,
        Method::POST,
        uri,
        Some(
            json!({ "product_id": id, "movement_type": "in", "quantity": 1, "reason": "x",
                     "stock_quantity": 999 }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    assert_eq!(stock_of(&app, "SAL-001").await, 6);
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory_movements")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(after, before);
}

#[sqlx::test]
async fn concurrent_exits_never_oversell(pool: PgPool) {
    let app = common::seeded_admin(pool.clone()).await;
    let id = product_id(&app, "SAL-001").await; // stock 6
    let app = std::sync::Arc::new(app);
    let mut tasks = Vec::new();
    for _ in 0..4 {
        let (app, id) = (app.clone(), id.clone());
        tasks.push(tokio::spawn(async move {
            call(
                &app,
                Method::POST,
                "/api/admin/inventory/movements",
                Some(json!({ "product_id": id, "movement_type": "out", "quantity": 2, "reason": "carrera" })),
            )
            .await
            .0
        }));
    }
    let mut created = 0;
    for task in tasks {
        if task.await.unwrap() == StatusCode::CREATED {
            created += 1;
        }
    }
    assert_eq!(created, 3, "con stock 6 solo caben tres salidas de 2");
    assert_eq!(stock_of(&app, "SAL-001").await, 0);
}

#[sqlx::test]
async fn stock_cannot_go_negative_at_database_level(pool: PgPool) {
    api::seed::run(&pool).await.unwrap();
    let result = sqlx::query("UPDATE products SET stock_quantity = -1")
        .execute(&pool)
        .await;
    assert!(result.is_err());
}

#[sqlx::test]
async fn product_update_cannot_change_stock(pool: PgPool) {
    let app = common::seeded_admin(pool).await;
    let (_, product) = call(&app, Method::GET, "/api/admin/products?q=SAL-001", None).await;
    let item = &product["items"][0];
    let body = json!({
        "category_id": item["category"]["id"], "sku": item["sku"], "slug": item["slug"],
        "name": item["name"], "description": item["description"], "price": item["price"],
        "width_cm": 220, "height_cm": 85, "depth_cm": 95, "min_stock": 2, "stock_quantity": 999
    });
    let id = item["id"].as_str().unwrap();
    let (status, _) = call(
        &app,
        Method::PUT,
        &format!("/api/admin/products/{id}"),
        Some(body),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(stock_of(&app, "SAL-001").await, 6);
}

#[sqlx::test]
async fn dashboard_and_low_stock_alerts(pool: PgPool) {
    let app = common::seeded_admin(pool).await;
    let (status, dash) = call(&app, Method::GET, "/api/admin/dashboard", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(dash["products_total"], 10);
    // DOR-003 (stock 1, mínimo 2) arranca bajo mínimo.
    assert_eq!(dash["low_stock"], 1);
    assert_eq!(dash["out_of_stock"], 0);
    assert_eq!(dash["recent_movements"].as_array().unwrap().len(), 5);

    let (_, low) = call(
        &app,
        Method::GET,
        "/api/admin/inventory?low_stock=true",
        None,
    )
    .await;
    assert_eq!(low["total"], 1);
    assert_eq!(low["items"][0]["sku"], "DOR-003");
    assert_eq!(low["items"][0]["low_stock"], true);
}

#[sqlx::test]
async fn demo_quotations_are_idempotent_and_keep_stock(pool: PgPool) {
    api::seed::run(&pool).await.unwrap();
    let stock_before: i64 = sqlx::query_scalar("SELECT sum(stock_quantity) FROM products")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(api::seed::run_demo_quotations(&pool).await.unwrap(), 3);
    assert_eq!(api::seed::run_demo_quotations(&pool).await.unwrap(), 0);
    let bad_totals: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM quotations q WHERE q.total <> \
         (SELECT sum(unit_price_snapshot * quantity) FROM quotation_items WHERE quotation_id = q.id)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(bad_totals, 0);
    let stock_after: i64 = sqlx::query_scalar("SELECT sum(stock_quantity) FROM products")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stock_before, stock_after);
}
