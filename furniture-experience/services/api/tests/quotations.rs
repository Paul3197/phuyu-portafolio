//! Diseños, cotizaciones, snapshots, estados, subida de imagen y rate limit
//! (necesitan PostgreSQL; ver tests/health.rs).

mod common;

use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use common::{Api, anonymous, call, seeded_admin};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

/// Producto sembrado, con o sin modelo 3D.
async fn product(app: &Api, with_model: bool) -> Value {
    let (_, page) = call(app, Method::GET, "/api/products?per_page=100", None).await;
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["has_model3d"].as_bool().unwrap() == with_model)
        .expect("producto sembrado")
        .clone()
}

fn design_body(product_id: &Value) -> Value {
    json!({
        "room_type": "living", "length_cm": 500, "width_cm": 400, "height_cm": 260,
        "items": [
            { "product_id": product_id, "x_cm": 10.5, "z_cm": -20, "rotation_deg": 90 },
            { "product_id": product_id, "x_cm": -80, "z_cm": 40, "rotation_deg": 375 }
        ]
    })
}

fn quote_body(product_id: &Value, design_id: Option<&Value>) -> Value {
    json!({
        "customer": { "name": "Ana Torres", "phone": "+51 987 654 321", "email": "ana@correo.pe" },
        "design_id": design_id,
        "notes": "Entrega en Miraflores",
        "items": [{ "product_id": product_id, "quantity": 2 }]
    })
}

async fn put_image(app: &Api, design_id: &str, bytes: Vec<u8>) -> StatusCode {
    let request = Request::builder()
        .method(Method::PUT)
        .uri(format!("/api/designs/{design_id}/reference-image"))
        .header(header::CONTENT_TYPE, "image/png")
        .body(Body::from(bytes))
        .unwrap();
    app.router.clone().oneshot(request).await.unwrap().status()
}

#[sqlx::test]
async fn design_is_saved_and_recovered(pool: PgPool) {
    let app = seeded_admin(pool).await;
    let anon = Api {
        cookie: None,
        csrf: None,
        router: app.router.clone(),
    };
    let model = product(&anon, true).await;
    let (status, created) = call(
        &anon,
        Method::POST,
        "/api/designs",
        Some(design_body(&model["id"])),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let (status, design) = call(
        &anon,
        Method::GET,
        &format!("/api/designs/{}", created["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(design["length_cm"], 500);
    assert_eq!(design["items"].as_array().unwrap().len(), 2);
    assert_eq!(design["items"][0]["x_cm"], 10.5);
    assert_eq!(
        design["items"][1]["rotation_deg"], 15.0,
        "rotación normalizada"
    );
    assert_eq!(design["has_reference_image"], false);

    let (status, _) = call(&anon, Method::GET, "/api/designs/no-es-uuid", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = call(
        &anon,
        Method::GET,
        "/api/designs/00000000-0000-0000-0000-000000000000",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn design_validation_rejects_bad_rooms_and_products(pool: PgPool) {
    let app = seeded_admin(pool).await;
    let model = product(&app, true).await;
    let plain = product(&app, false).await;

    let mut small = design_body(&model["id"]);
    small["length_cm"] = json!(100);
    let (status, body) = call(&app, Method::POST, "/api/designs", Some(small)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["fields"][0]["field"], "length_cm");

    // Sin modelo 3D no se coloca en el diseñador (PDF §10).
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/designs",
        Some(design_body(&plain["id"])),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let unknown = design_body(&json!("00000000-0000-0000-0000-000000000000"));
    let (status, _) = call(&app, Method::POST, "/api/designs", Some(unknown)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let mut extra = design_body(&model["id"]);
    extra["precio"] = json!(1);
    let (status, _) = call(&app, Method::POST, "/api/designs", Some(extra)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn full_flow_keeps_snapshots_and_never_touches_stock(pool: PgPool) {
    let admin = seeded_admin(pool.clone()).await;
    let anon = anonymous(pool.clone());
    let model = product(&anon, true).await;
    let pid = model["id"].as_str().unwrap().to_owned();
    let price = model["price"].as_str().unwrap().to_owned();
    let stock_before: i32 = sqlx::query_scalar("SELECT stock_quantity FROM products WHERE id = $1")
        .bind(uuid(&pid))
        .fetch_one(&pool)
        .await
        .unwrap();
    let movements_before: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory_movements")
        .fetch_one(&pool)
        .await
        .unwrap();

    let (_, design) = call(
        &anon,
        Method::POST,
        "/api/designs",
        Some(design_body(&model["id"])),
    )
    .await;
    let (status, created) = call(
        &anon,
        Method::POST,
        "/api/quotations",
        Some(quote_body(&model["id"], Some(&design["id"]))),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["status"], "new");
    let reference = created["reference"].as_str().unwrap().to_owned();
    assert!(reference.starts_with("NC-"));
    // Respuesta pública mínima: sin datos personales ni IDs.
    assert!(created.get("id").is_none() && created.get("customer").is_none());

    // El stock no cambia y no hay movimientos nuevos.
    let stock_after: i32 = sqlx::query_scalar("SELECT stock_quantity FROM products WHERE id = $1")
        .bind(uuid(&pid))
        .fetch_one(&pool)
        .await
        .unwrap();
    let movements_after: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory_movements")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stock_before, stock_after);
    assert_eq!(movements_before, movements_after);

    // El admin la ve en la bandeja.
    let (status, list) = call(
        &admin,
        Method::GET,
        "/api/admin/quotations?status=new",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["total"], 1);
    assert_eq!(list["items"][0]["reference"], reference.as_str());
    assert_eq!(list["items"][0]["customer_name"], "Ana Torres");
    assert_eq!(list["items"][0]["has_design"], true);
    let id = list["items"][0]["id"].as_str().unwrap().to_owned();
    let (_, by_name) = call(&admin, Method::GET, "/api/admin/quotations?q=torres", None).await;
    assert_eq!(by_name["total"], 1);
    let (_, none) = call(
        &admin,
        Method::GET,
        "/api/admin/quotations?status=sent",
        None,
    )
    .await;
    assert_eq!(none["total"], 0);
    let (status, _) = call(
        &admin,
        Method::GET,
        "/api/admin/quotations?status=raro",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Snapshots: el producto cambia y la cotización conserva sus datos.
    sqlx::query(
        "UPDATE products SET name = 'Renombrado', price = 1.00, is_active = false WHERE id = $1",
    )
    .bind(uuid(&pid))
    .execute(&pool)
    .await
    .unwrap();
    let (status, detail) = call(
        &admin,
        Method::GET,
        &format!("/api/admin/quotations/{id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let item = &detail["items"][0];
    assert_eq!(item["product_name"], model["name"]);
    assert_eq!(item["sku"], model["sku"]);
    assert_eq!(item["unit_price"].as_str().unwrap(), price);
    assert_eq!(item["quantity"], 2);
    assert_eq!(
        item["dimensions"]["width_cm"],
        model["dimensions"]["width_cm"]
    );
    let unit: f64 = price.parse().unwrap();
    let total: f64 = detail["total"].as_str().unwrap().parse().unwrap();
    assert!((total - unit * 2.0).abs() < 0.001);
    assert_eq!(detail["subtotal"], detail["total"]);
    assert_eq!(detail["customer"]["email"], "ana@correo.pe");
    assert_eq!(detail["notes"], "Entrega en Miraflores");
    assert_eq!(detail["design"]["furniture_count"], 2);
    assert_eq!(
        detail["allowed_transitions"],
        json!(["reviewing", "cancelled"])
    );

    // No se puede borrar un producto cotizado (la FK lo impide; solo se desactiva).
    let deleted = sqlx::query("DELETE FROM products WHERE id = $1")
        .bind(uuid(&pid))
        .execute(&pool)
        .await;
    assert!(deleted.is_err());
}

#[sqlx::test]
async fn status_transitions_follow_the_rules(pool: PgPool) {
    let admin = seeded_admin(pool.clone()).await;
    let anon = anonymous(pool);
    let model = product(&anon, false).await;
    let (_, created) = call(
        &anon,
        Method::POST,
        "/api/quotations",
        Some(quote_body(&model["id"], None)),
    )
    .await;
    assert_eq!(created["status"], "new");
    let (_, list) = call(&admin, Method::GET, "/api/admin/quotations", None).await;
    let id = list["items"][0]["id"].as_str().unwrap().to_owned();
    let uri = format!("/api/admin/quotations/{id}/status");

    let patch = |status: &'static str| {
        let uri = uri.clone();
        let admin = &admin;
        async move {
            call(
                admin,
                Method::PATCH,
                &uri,
                Some(json!({ "status": status })),
            )
            .await
        }
    };
    // new → approved no está permitido.
    let (status, body) = patch("approved").await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let (status, _) = patch("inventado").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    for next in ["reviewing", "sent", "approved"] {
        let (status, body) = patch(next).await;
        assert_eq!(status, StatusCode::OK, "{next}: {body}");
        assert_eq!(body["status"], next);
    }
    let (status, _) = patch("reviewing").await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, done) = patch("cancelled").await;
    assert_eq!(done["status"], "cancelled");
    assert_eq!(done["allowed_transitions"], json!([]));
    let (status, _) = patch("reviewing").await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Sin sesión o sin CSRF no se puede cambiar el estado.
    let no_session = Api {
        router: admin.router.clone(),
        cookie: None,
        csrf: None,
    };
    let (status, _) = call(
        &no_session,
        Method::PATCH,
        &uri,
        Some(json!({ "status": "reviewing" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let reply = common::send(
        &admin,
        Method::PATCH,
        &uri,
        Some(json!({ "status": "reviewing" })),
        admin.cookie.as_deref(),
        None,
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
}

#[sqlx::test]
async fn quotation_validation(pool: PgPool) {
    let anon = anonymous(pool.clone());
    api::seed::run(&pool).await.unwrap();
    let model = product(&anon, true).await;
    let id = &model["id"];

    let post = |body: Value| {
        let anon = &anon;
        async move { call(anon, Method::POST, "/api/quotations", Some(body)).await }
    };
    let mut cases: Vec<(&str, Value)> = Vec::new();
    let mut b = quote_body(id, None);
    b["customer"]["name"] = json!("A");
    cases.push(("customer.name", b));
    let mut b = quote_body(id, None);
    b["customer"]["phone"] = json!("abc");
    cases.push(("customer.phone", b));
    let mut b = quote_body(id, None);
    b["customer"]["email"] = json!("no-es-correo");
    cases.push(("customer.email", b));
    let mut b = quote_body(id, None);
    b["items"] = json!([]);
    cases.push(("items", b));
    let mut b = quote_body(id, None);
    b["items"][0]["quantity"] = json!(0);
    cases.push(("items", b));
    let mut b = quote_body(id, None);
    b["items"][0]["quantity"] = json!(100);
    cases.push(("items", b));
    let mut b = quote_body(id, None);
    b["items"] = json!([{ "product_id": "00000000-0000-0000-0000-000000000000", "quantity": 1 }]);
    cases.push(("items", b));
    let mut b = quote_body(id, None);
    b["design_id"] = json!("00000000-0000-0000-0000-000000000000");
    cases.push(("design_id", b));
    for (field, body) in cases {
        let (status, reply) = post(body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{field}: {reply}");
        assert_eq!(reply["error"]["fields"][0]["field"], field);
    }
    // El precio no lo decide el cliente: un campo extra se rechaza.
    let mut b = quote_body(id, None);
    b["items"][0]["unit_price"] = json!("0.01");
    let (status, _) = post(b).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Un producto inactivo no se puede cotizar.
    sqlx::query("UPDATE products SET is_active = false WHERE id = $1")
        .bind(uuid(id.as_str().unwrap()))
        .execute(&pool)
        .await
        .unwrap();
    let (status, _) = post(quote_body(id, None)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM quotations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0, "una solicitud rechazada no deja filas");
}

#[sqlx::test]
async fn quotation_creation_is_rate_limited(pool: PgPool) {
    let anon = anonymous(pool);
    // Cuerpo bien formado pero inválido: cuenta como intento igualmente.
    let body = json!({ "customer": { "name": "A", "phone": "1" }, "items": [] });
    for _ in 0..10 {
        let (status, _) = call(&anon, Method::POST, "/api/quotations", Some(body.clone())).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let (status, body) = call(&anon, Method::POST, "/api/quotations", Some(body)).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["error"]["code"], "too_many_requests");
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";

#[sqlx::test]
async fn reference_image_is_validated_and_served_safely(pool: PgPool) {
    let app = seeded_admin(pool.clone()).await;
    let anon = anonymous(pool.clone());
    let model = product(&anon, true).await;
    let (_, design) = call(
        &anon,
        Method::POST,
        "/api/designs",
        Some(design_body(&model["id"])),
    )
    .await;
    let id = design["id"].as_str().unwrap();

    // Firma falsa: un ejecutable o un SVG con extensión/Content-Type de imagen se rechazan.
    assert_eq!(
        put_image(&anon, id, b"MZ\x90\x00 no soy una imagen".to_vec()).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        put_image(&anon, id, b"<svg onload='alert(1)'/>".to_vec()).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    // Más de 5 MB.
    let mut big = PNG.to_vec();
    big.resize(5 * 1024 * 1024 + 1, 0);
    assert_eq!(
        put_image(&anon, id, big).await,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    // Diseño inexistente.
    assert_eq!(
        put_image(&anon, "00000000-0000-0000-0000-000000000000", PNG.to_vec()).await,
        StatusCode::NOT_FOUND
    );

    let mut png = PNG.to_vec();
    png.extend_from_slice(b"datos");
    assert_eq!(
        put_image(&anon, id, png.clone()).await,
        StatusCode::NO_CONTENT
    );
    let key: String =
        sqlx::query_scalar("SELECT reference_image_key FROM room_designs WHERE id = $1")
            .bind(uuid(id))
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(
        key.ends_with(".png") && key.len() == 36,
        "nombre aleatorio: {key}"
    );
    assert!(common::upload_dir().join(&key).exists());

    let response = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/designs/{id}/reference-image"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "image/png");
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    assert_eq!(bytes.as_ref(), png.as_slice());

    // Reemplazar la imagen borra la anterior.
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
    jpeg.extend_from_slice(b"jfif");
    assert_eq!(put_image(&anon, id, jpeg).await, StatusCode::NO_CONTENT);
    assert!(!common::upload_dir().join(&key).exists());
    let (_, design) = call(&anon, Method::GET, &format!("/api/designs/{id}"), None).await;
    assert_eq!(design["has_reference_image"], true);
}

fn uuid(s: &str) -> uuid::Uuid {
    uuid::Uuid::parse_str(s).unwrap()
}
