//! Diseños de ambiente: habitación + muebles colocados + foto de referencia (PDF §6, §7.3, §8).
//!
//! Públicos: el visitante no tiene cuenta, así que el UUID del diseño actúa como
//! enlace privado (no secuencial, no listable). Las reglas se validan aquí aunque el
//! diseñador ya las aplique en Angular. La posición es aproximada y no impide guardar
//! un mueble fuera de la habitación (el visor solo advierte).

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::ClientIp,
    error::{ApiError, ApiJson, FieldError},
    state::AppState,
    storage::{ImageKind, MAX_IMAGE_BYTES},
};

const MAX_ITEMS: usize = 60;
/// Tope de seguridad de la posición (cm); el visor ya limita el arrastre a la habitación.
const MAX_COORD_CM: f64 = 2000.0;
const ROOM_TYPES: [&str; 3] = ["living", "dining", "bedroom"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/designs", post(create_design))
        .route("/api/designs/{id}", get(get_design))
        .route(
            "/api/designs/{id}/reference-image",
            get(get_reference_image)
                .put(put_reference_image)
                .layer(DefaultBodyLimit::max(MAX_IMAGE_BYTES)),
        )
}

#[derive(Deserialize, Serialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct SceneItem {
    pub product_id: Uuid,
    pub x_cm: f64,
    pub z_cm: f64,
    pub rotation_deg: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DesignInput {
    room_type: String,
    length_cm: i32,
    width_cm: i32,
    height_cm: i32,
    items: Vec<SceneItem>,
}

#[derive(Serialize, Deserialize)]
struct Scene {
    items: Vec<SceneItem>,
}

#[derive(Serialize)]
struct DesignView {
    id: Uuid,
    room_type: String,
    length_cm: i32,
    width_cm: i32,
    height_cm: i32,
    items: Vec<SceneItem>,
    has_reference_image: bool,
    created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct DesignRow {
    id: Uuid,
    room_type: String,
    length_cm: i32,
    width_cm: i32,
    height_cm: i32,
    reference_image_key: Option<String>,
    scene_json: serde_json::Value,
    created_at: DateTime<Utc>,
}

impl DesignRow {
    fn into_view(self) -> Result<DesignView, ApiError> {
        let scene: Scene = serde_json::from_value(self.scene_json)
            .map_err(|e| ApiError::Fault(format!("scene_json corrupto: {e}")))?;
        Ok(DesignView {
            id: self.id,
            room_type: self.room_type,
            length_cm: self.length_cm,
            width_cm: self.width_cm,
            height_cm: self.height_cm,
            items: scene.items,
            has_reference_image: self.reference_image_key.is_some(),
            created_at: self.created_at,
        })
    }
}

fn check_range(
    errors: &mut Vec<FieldError>,
    field: &'static str,
    value: i32,
    min: i32,
    max: i32,
    message: &'static str,
) {
    if !(min..=max).contains(&value) {
        errors.push(FieldError::new(field, message));
    }
}

/// Valida el cuerpo y normaliza la escena. Los límites de la habitación (2–12 m, 2–4 m)
/// son los de PDF §6.1.
fn validate(input: &mut DesignInput) -> Result<(), ApiError> {
    let mut errors = Vec::new();
    if !ROOM_TYPES.contains(&input.room_type.as_str()) {
        errors.push(FieldError::new(
            "room_type",
            "debe ser living, dining o bedroom",
        ));
    }
    check_range(
        &mut errors,
        "length_cm",
        input.length_cm,
        200,
        1200,
        "entre 200 y 1200 cm",
    );
    check_range(
        &mut errors,
        "width_cm",
        input.width_cm,
        200,
        1200,
        "entre 200 y 1200 cm",
    );
    check_range(
        &mut errors,
        "height_cm",
        input.height_cm,
        200,
        400,
        "entre 200 y 400 cm",
    );
    if input.items.len() > MAX_ITEMS {
        errors.push(FieldError::new("items", "demasiados muebles (máximo 60)"));
    }
    let mut bad_item = false;
    for item in &mut input.items {
        let finite =
            item.x_cm.is_finite() && item.z_cm.is_finite() && item.rotation_deg.is_finite();
        if !finite || item.x_cm.abs() > MAX_COORD_CM || item.z_cm.abs() > MAX_COORD_CM {
            bad_item = true;
        } else {
            item.rotation_deg = item.rotation_deg.rem_euclid(360.0);
        }
    }
    if bad_item {
        errors.push(FieldError::new("items", "posición o rotación no válida"));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(ApiError::Validation(errors))
    }
}

/// Todos los productos de la escena deben existir, estar activos y tener modelo 3D
/// (PDF §10: sin modelo 3D no se coloca en el diseñador).
async fn check_products(pool: &PgPool, items: &[SceneItem]) -> Result<(), ApiError> {
    let mut ids: Vec<Uuid> = items.iter().map(|i| i.product_id).collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Ok(());
    }
    let valid: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM products p WHERE p.id = ANY($1) AND p.is_active AND EXISTS \
         (SELECT 1 FROM product_assets a WHERE a.product_id = p.id AND a.\"type\" = 'model3d')",
    )
    .bind(&ids)
    .fetch_one(pool)
    .await?;
    if valid == ids.len() as i64 {
        Ok(())
    } else {
        Err(ApiError::Validation(vec![FieldError::new(
            "items",
            "hay productos inexistentes, inactivos o sin modelo 3D",
        )]))
    }
}

pub(crate) fn throttle(
    limiter: &crate::ratelimit::RateLimiter,
    ip: &ClientIp,
) -> Result<(), ApiError> {
    if limiter.is_limited(&ip.0) {
        return Err(ApiError::TooManyRequests);
    }
    limiter.record(&ip.0);
    Ok(())
}

async fn create_design(
    State(state): State<AppState>,
    ip: ClientIp,
    ApiJson(mut input): ApiJson<DesignInput>,
) -> Result<(StatusCode, Json<DesignView>), ApiError> {
    throttle(&state.designs_by_ip, &ip)?;
    validate(&mut input)?;
    check_products(&state.pool, &input.items).await?;
    let scene = serde_json::to_value(Scene { items: input.items })
        .map_err(|e| ApiError::Fault(e.to_string()))?;
    let row: DesignRow = sqlx::query_as(
        "INSERT INTO room_designs (room_type, length_cm, width_cm, height_cm, scene_json) \
         VALUES ($1, $2, $3, $4, $5) \
         RETURNING id, room_type, length_cm, width_cm, height_cm, reference_image_key, \
         scene_json, created_at",
    )
    .bind(&input.room_type)
    .bind(input.length_cm)
    .bind(input.width_cm)
    .bind(input.height_cm)
    .bind(scene)
    .fetch_one(&state.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row.into_view()?)))
}

fn parse_id(raw: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(raw).map_err(|_| ApiError::NotFound)
}

async fn get_design(
    State(pool): State<PgPool>,
    Path(id): Path<String>,
) -> Result<Json<DesignView>, ApiError> {
    let row: DesignRow = sqlx::query_as(
        "SELECT id, room_type, length_cm, width_cm, height_cm, reference_image_key, \
         scene_json, created_at FROM room_designs WHERE id = $1",
    )
    .bind(parse_id(&id)?)
    .fetch_optional(&pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    Ok(Json(row.into_view()?))
}

/// Cuerpo binario crudo (no multipart). El tipo se decide por la firma real del
/// archivo; el `Content-Type` del cliente se ignora.
async fn put_reference_image(
    State(state): State<AppState>,
    ip: ClientIp,
    Path(id): Path<String>,
    body: Result<Bytes, axum::extract::rejection::BytesRejection>,
) -> Result<StatusCode, ApiError> {
    throttle(&state.designs_by_ip, &ip)?;
    let id = parse_id(&id)?;
    let bytes = body.map_err(|_| ApiError::PayloadTooLarge)?;
    let Some(kind) = ImageKind::sniff(&bytes) else {
        return Err(ApiError::Validation(vec![FieldError::new(
            "image",
            "solo se admiten imágenes JPEG, PNG o WebP",
        )]));
    };
    let exists: Option<Option<String>> =
        sqlx::query_scalar("SELECT reference_image_key FROM room_designs WHERE id = $1")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;
    let previous = exists.ok_or(ApiError::NotFound)?;
    let key = state
        .storage
        .put_image(kind, &bytes)
        .await
        .map_err(|e| ApiError::Fault(format!("no se pudo guardar la imagen: {e}")))?;
    sqlx::query("UPDATE room_designs SET reference_image_key = $2 WHERE id = $1")
        .bind(id)
        .bind(&key)
        .execute(&state.pool)
        .await?;
    if let Some(previous) = previous {
        state.storage.delete(&previous).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn get_reference_image(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let key: Option<String> =
        sqlx::query_scalar("SELECT reference_image_key FROM room_designs WHERE id = $1")
            .bind(parse_id(&id)?)
            .fetch_optional(&state.pool)
            .await?
            .flatten();
    let key = key.ok_or(ApiError::NotFound)?;
    let kind = ImageKind::from_key(&key).ok_or(ApiError::NotFound)?;
    let bytes = state.storage.get(&key).await.ok_or(ApiError::NotFound)?;
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind.mime()));
    headers.insert(
        HeaderName::from_static("x-content-type-options"),
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'"),
    );
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    Ok((headers, bytes).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> DesignInput {
        DesignInput {
            room_type: "living".into(),
            length_cm: 500,
            width_cm: 400,
            height_cm: 260,
            items: vec![SceneItem {
                product_id: Uuid::nil(),
                x_cm: 10.0,
                z_cm: -20.0,
                rotation_deg: -90.0,
            }],
        }
    }

    #[test]
    fn normalizes_rotation() {
        let mut i = input();
        validate(&mut i).unwrap();
        assert_eq!(i.items[0].rotation_deg, 270.0);
    }

    #[test]
    fn rejects_bad_room_and_positions() {
        let mut i = input();
        i.room_type = "garage".into();
        i.length_cm = 100;
        i.items[0].x_cm = f64::NAN;
        let Err(ApiError::Validation(errors)) = validate(&mut i) else {
            panic!("debía fallar");
        };
        let fields: Vec<_> = errors.iter().map(|e| e.field).collect();
        assert_eq!(fields, ["room_type", "length_cm", "items"]);
    }

    #[test]
    fn rejects_far_away_item() {
        let mut i = input();
        i.items[0].z_cm = 9999.0;
        assert!(validate(&mut i).is_err());
    }
}
