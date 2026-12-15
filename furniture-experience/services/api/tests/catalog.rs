//! Necesitan PostgreSQL en marcha y DATABASE_URL (ver tests/health.rs).

mod common;

use axum::http::{Method, StatusCode};
use common::{Api, call};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn seeded(pool: PgPool) -> Api {
    common::seeded_admin(pool).await
}

fn product_body(category_id: &Value, sku: &str, slug: &str) -> Value {
    json!({
        "category_id": category_id, "sku": sku, "slug": slug, "name": "Banco Test",
        "description": "Banco de prueba", "price": "250.50",
        "width_cm": 100, "height_cm": 45, "depth_cm": 35, "min_stock": 1
    })
}

async fn first_category_id(app: &Api) -> Value {
    let (_, categories) = call(app, Method::GET, "/api/categories", None).await;
    categories[0]["id"].clone()
}

#[sqlx::test]
async fn seed_is_idempotent(pool: PgPool) {
    api::seed::run(&pool).await.unwrap();
    api::seed::run(&pool).await.unwrap();
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM categories), (SELECT count(*) FROM products), \
         (SELECT count(*) FROM product_assets)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts.0, 4);
    assert_eq!(counts.1, 10);
    assert!(counts.2 >= 6);
}

#[sqlx::test]
async fn public_list_filters_and_paginates(pool: PgPool) {
    let app = seeded(pool).await;

    let (status, all) = call(&app, Method::GET, "/api/products?per_page=4", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(all["total"], 10);
    assert_eq!(all["items"].as_array().unwrap().len(), 4);

    let (_, salas) = call(&app, Method::GET, "/api/products?category=salas", None).await;
    assert_eq!(salas["total"], 4);

    let (_, found) = call(&app, Method::GET, "/api/products?q=OSLO", None).await;
    assert_eq!(found["total"], 1);
    assert_eq!(found["items"][0]["sku"], "SAL-001");
    assert_eq!(found["items"][0]["price"], "1890.00");

    // `%` se trata como texto literal, no como comodín.
    let (_, wildcard) = call(&app, Method::GET, "/api/products?q=%25", None).await;
    assert_eq!(wildcard["total"], 0);

    let (status, _) = call(&app, Method::GET, "/api/products?page=abc", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn public_detail_by_id_or_slug_hides_internal_data(pool: PgPool) {
    let app = seeded(pool).await;

    let (status, by_slug) = call(&app, Method::GET, "/api/products/sofa-oslo", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(by_slug["dimensions"]["width_cm"], 220);
    assert_eq!(by_slug["has_model3d"], true);
    assert_eq!(by_slug["in_stock"], true);
    assert!(by_slug.get("stock_quantity").is_none());

    let id = by_slug["id"].as_str().unwrap();
    let (status, by_id) = call(&app, Method::GET, &format!("/api/products/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(by_id["slug"], "sofa-oslo");

    let (_, no_model) = call(&app, Method::GET, "/api/products/mueble-tv-malmo", None).await;
    assert_eq!(no_model["has_model3d"], false);

    let (status, _) = call(&app, Method::GET, "/api/products/no-existe", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn admin_catalog_endpoints_reject_anonymous_requests(pool: PgPool) {
    let app = common::anonymous(pool);
    for (method, uri) in [
        (Method::GET, "/api/admin/products"),
        (Method::POST, "/api/admin/products"),
        (Method::GET, "/api/admin/products/x"),
        (Method::PUT, "/api/admin/products/x"),
        (Method::POST, "/api/admin/products/x/assets"),
        (Method::DELETE, "/api/admin/products/x/assets/y"),
    ] {
        let (status, body) = call(&app, method, uri, Some(json!({}))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(body["error"]["code"], "unauthorized");
    }
}

#[sqlx::test]
async fn admin_crud_and_deactivation(pool: PgPool) {
    let app = seeded(pool).await;
    let category = first_category_id(&app).await;

    let (status, created) = call(
        &app,
        Method::POST,
        "/api/admin/products",
        Some(product_body(&category, "TST-001", "banco-test")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["price"], "250.50");
    assert_eq!(created["stock_quantity"], 0);
    let id = created["id"].as_str().unwrap().to_string();

    let mut edit = product_body(&category, "TST-001", "banco-test");
    edit["name"] = json!("Banco Test v2");
    edit["price"] = json!("300");
    let (status, updated) = call(
        &app,
        Method::PUT,
        &format!("/api/admin/products/{id}"),
        Some(edit.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["name"], "Banco Test v2");

    let (status, _) = call(&app, Method::GET, "/api/products/banco-test", None).await;
    assert_eq!(status, StatusCode::OK);

    edit["is_active"] = json!(false);
    let (_, off) = call(
        &app,
        Method::PUT,
        &format!("/api/admin/products/{id}"),
        Some(edit),
    )
    .await;
    assert_eq!(off["is_active"], false);

    let (status, _) = call(&app, Method::GET, "/api/products/banco-test", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, public) = call(&app, Method::GET, "/api/products?per_page=50", None).await;
    assert_eq!(public["total"], 10);
    let (_, admin) = call(&app, Method::GET, "/api/admin/products?per_page=50", None).await;
    assert_eq!(admin["total"], 11);
    let (_, inactive) = call(&app, Method::GET, "/api/admin/products?active=false", None).await;
    assert_eq!(inactive["total"], 1);

    // No hay DELETE de productos.
    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/admin/products/{id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

#[sqlx::test]
async fn admin_validation_and_conflicts(pool: PgPool) {
    let app = seeded(pool).await;
    let category = first_category_id(&app).await;

    let mut bad = product_body(&category, "TST-002", "Mal Slug");
    bad["price"] = json!("12.345");
    let (status, body) = call(&app, Method::POST, "/api/admin/products", Some(bad)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "validation_error");
    assert_eq!(body["error"]["fields"].as_array().unwrap().len(), 2);

    let (status, body) = call(
        &app,
        Method::POST,
        "/api/admin/products",
        Some(product_body(&category, "SAL-001", "otro-slug")),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["message"], "El SKU ya existe");

    let (status, _) = call(
        &app,
        Method::POST,
        "/api/admin/products",
        Some(product_body(&json!(uuid_nil()), "TST-003", "sin-categoria")),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // El stock no se puede fijar por la API de productos.
    let mut with_stock = product_body(&category, "TST-004", "con-stock");
    with_stock["stock_quantity"] = json!(99);
    let (status, _) = call(&app, Method::POST, "/api/admin/products", Some(with_stock)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let ok_body = product_body(&category, "TST-005", "inexistente");
    let (status, _) = call(
        &app,
        Method::PUT,
        "/api/admin/products/no-uuid",
        Some(ok_body),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

fn uuid_nil() -> &'static str {
    "00000000-0000-0000-0000-000000000000"
}

#[sqlx::test]
async fn admin_assets_add_and_remove(pool: PgPool) {
    let app = seeded(pool).await;
    let (_, product) = call(&app, Method::GET, "/api/products/mueble-tv-malmo", None).await;
    let id = product["id"].as_str().unwrap();
    let uri = format!("/api/admin/products/{id}/assets");

    let (status, _) = call(
        &app,
        Method::POST,
        &uri,
        Some(json!({"type": "model3d", "storage_key": "../evil.glb"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let asset = json!({"type": "model3d", "storage_key": "models/mueble-tv-malmo.glb"});
    let (status, created) = call(&app, Method::POST, &uri, Some(asset.clone())).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = call(&app, Method::POST, &uri, Some(asset)).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (_, product) = call(&app, Method::GET, "/api/products/mueble-tv-malmo", None).await;
    assert_eq!(product["has_model3d"], true);

    let asset_id = created["id"].as_str().unwrap();
    let (status, _) = call(&app, Method::DELETE, &format!("{uri}/{asset_id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, product) = call(&app, Method::GET, "/api/products/mueble-tv-malmo", None).await;
    assert_eq!(product["has_model3d"], false);
}
