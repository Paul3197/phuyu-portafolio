//! Necesitan PostgreSQL en marcha y DATABASE_URL: `sqlx::test` crea una base
//! temporal por prueba y le aplica las migraciones.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

async fn call(app: Router, method: Method, uri: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap())
}

#[sqlx::test]
async fn health_is_ok_with_database(pool: PgPool) {
    let (status, body) = call(
        api::app(pool, false, std::env::temp_dir()),
        Method::GET,
        "/health",
    )
    .await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn health_reports_unavailable_database_without_details() {
    let pool = api::pool_options()
        .connect_lazy("postgres://nadie:secreto@127.0.0.1:1/nada")
        .unwrap();

    let (status, body) = call(
        api::app(pool, false, std::env::temp_dir()),
        Method::GET,
        "/health",
    )
    .await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        body,
        json!({ "error": { "code": "service_unavailable", "message": "Servicio no disponible" } })
    );
}

#[sqlx::test]
async fn unknown_route_and_method_return_json_errors(pool: PgPool) {
    let app = api::app(pool, false, std::env::temp_dir());

    let (status, body) = call(app.clone(), Method::GET, "/no-existe").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");

    let (status, body) = call(app, Method::POST, "/health").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(body["error"]["code"], "method_not_allowed");
}
