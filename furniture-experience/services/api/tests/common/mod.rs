//! Utilidades compartidas por las pruebas de integración (necesitan PostgreSQL).
#![allow(dead_code)]

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub const ADMIN_EMAIL: &str = "admin@example.test";
pub const ADMIN_PASSWORD: &str = "clave-de-prueba-123";

/// Aplicación + sesión opcional (cookie y token CSRF) que `call` adjunta.
pub struct Api {
    pub router: Router,
    pub cookie: Option<String>,
    pub csrf: Option<String>,
}

pub struct Reply {
    pub status: StatusCode,
    pub body: Value,
    pub set_cookie: Option<String>,
}

pub async fn send(
    app: &Api,
    method: Method,
    uri: &str,
    body: Option<Value>,
    cookie: Option<&str>,
    csrf: Option<&str>,
) -> Reply {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    if let Some(csrf) = csrf {
        builder = builder.header("x-csrf-token", csrf);
    }
    let body = match body {
        Some(json) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .router
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let set_cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().to_owned());
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    Reply {
        status,
        body,
        set_cookie,
    }
}

/// Llamada con la sesión de `app` (si la tiene).
pub async fn call(
    app: &Api,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let reply = send(
        app,
        method,
        uri,
        body,
        app.cookie.as_deref(),
        app.csrf.as_deref(),
    )
    .await;
    (reply.status, reply.body)
}

/// Carpeta temporal de subidas para pruebas.
pub fn upload_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("nc-test-uploads")
}

pub fn anonymous(pool: PgPool) -> Api {
    Api {
        router: api::app(pool, false, upload_dir()),
        cookie: None,
        csrf: None,
    }
}

pub async fn login(app: &mut Api, pool: &PgPool) {
    api::auth::upsert_admin(pool, ADMIN_EMAIL, ADMIN_PASSWORD)
        .await
        .unwrap();
    let reply = send(
        app,
        Method::POST,
        "/api/auth/login",
        Some(json!({ "email": ADMIN_EMAIL, "password": ADMIN_PASSWORD })),
        None,
        None,
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);
    let set_cookie = reply.set_cookie.unwrap();
    app.cookie = Some(set_cookie.split(';').next().unwrap().to_owned());
    app.csrf = Some(reply.body["csrf_token"].as_str().unwrap().to_owned());
}

/// Catálogo sembrado + administrador con sesión iniciada.
pub async fn seeded_admin(pool: PgPool) -> Api {
    api::seed::run(&pool).await.unwrap();
    let mut app = anonymous(pool.clone());
    login(&mut app, &pool).await;
    app
}
