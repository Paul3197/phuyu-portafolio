//! Inventario: existencias, movimientos y dashboard (PDF §7.3, §8, §10).
//!
//! Regla central: `products.stock_quantity` solo cambia dentro de `record_movement`,
//! en la misma transacción que inserta el `inventory_movement` (fila bloqueada).

use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{
    auth::AdminUser,
    catalog::{like_pattern, model::Page},
    error::{ApiError, ApiJson, ApiQuery, FieldError},
    state::AppState,
};

const MAX_STOCK: i32 = 1_000_000;
const DEFAULT_PER_PAGE: i64 = 20;
const MAX_PER_PAGE: i64 = 100;

pub fn admin_routes() -> Router<AppState> {
    Router::new()
        .route("/api/admin/dashboard", get(dashboard))
        .route("/api/admin/inventory", get(list_stock))
        .route(
            "/api/admin/inventory/movements",
            get(list_movements).post(create_movement),
        )
}

#[derive(Serialize, sqlx::FromRow)]
pub struct StockItem {
    pub id: Uuid,
    pub sku: String,
    pub name: String,
    pub stock_quantity: i32,
    pub min_stock: i32,
    pub is_active: bool,
    /// `stock_quantity <= min_stock`.
    pub low_stock: bool,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Movement {
    pub id: Uuid,
    pub product_id: Uuid,
    pub sku: String,
    pub product_name: String,
    pub movement_type: String,
    pub quantity_delta: i32,
    pub stock_after: i32,
    pub reason: String,
    pub reference: Option<String>,
    pub created_by_email: Option<String>,
    pub created_at: DateTime<Utc>,
}

macro_rules! select_movement {
    () => {
        "SELECT m.id, m.product_id, p.sku, p.name AS product_name, m.movement_type, \
         m.quantity_delta, m.stock_after, m.reason, m.reference, \
         u.email AS created_by_email, m.created_at \
         FROM inventory_movements m JOIN products p ON p.id = m.product_id \
         LEFT JOIN users u ON u.id = m.created_by"
    };
}

macro_rules! stock_filter {
    () => {
        "WHERE ($1::text IS NULL OR p.name ILIKE $1 OR p.sku ILIKE $1) \
         AND ($2::bool = false OR p.stock_quantity <= p.min_stock)"
    };
}

#[derive(Deserialize, Default)]
struct StockQuery {
    q: Option<String>,
    low_stock: Option<bool>,
    page: Option<i64>,
    per_page: Option<i64>,
}

#[derive(Deserialize, Default)]
struct MovementQuery {
    product_id: Option<Uuid>,
    page: Option<i64>,
    per_page: Option<i64>,
}

fn paging(page: Option<i64>, per_page: Option<i64>) -> (i64, i64) {
    (
        page.unwrap_or(1).max(1),
        per_page.unwrap_or(DEFAULT_PER_PAGE).clamp(1, MAX_PER_PAGE),
    )
}

async fn list_stock(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    ApiQuery(query): ApiQuery<StockQuery>,
) -> Result<Json<Page<StockItem>>, ApiError> {
    let (page, per_page) = paging(query.page, query.per_page);
    let pattern = query
        .q
        .as_deref()
        .filter(|q| !q.trim().is_empty())
        .map(like_pattern);
    let low = query.low_stock.unwrap_or(false);
    let items = sqlx::query_as(concat!(
        "SELECT p.id, p.sku, p.name, p.stock_quantity, p.min_stock, p.is_active, \
         (p.stock_quantity <= p.min_stock) AS low_stock FROM products p ",
        stock_filter!(),
        " ORDER BY (p.stock_quantity <= p.min_stock) DESC, p.name LIMIT $3 OFFSET $4"
    ))
    .bind(&pattern)
    .bind(low)
    .bind(per_page)
    .bind((page - 1) * per_page)
    .fetch_all(&pool)
    .await?;
    let total = sqlx::query_scalar(concat!("SELECT count(*) FROM products p ", stock_filter!()))
        .bind(&pattern)
        .bind(low)
        .fetch_one(&pool)
        .await?;
    Ok(Json(Page {
        items,
        page,
        per_page,
        total,
    }))
}

async fn list_movements(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    ApiQuery(query): ApiQuery<MovementQuery>,
) -> Result<Json<Page<Movement>>, ApiError> {
    let (page, per_page) = paging(query.page, query.per_page);
    let items = sqlx::query_as(concat!(
        select_movement!(),
        " WHERE ($1::uuid IS NULL OR m.product_id = $1) \
          ORDER BY m.created_at DESC, m.id LIMIT $2 OFFSET $3"
    ))
    .bind(query.product_id)
    .bind(per_page)
    .bind((page - 1) * per_page)
    .fetch_all(&pool)
    .await?;
    let total = sqlx::query_scalar(
        "SELECT count(*) FROM inventory_movements WHERE ($1::uuid IS NULL OR product_id = $1)",
    )
    .bind(query.product_id)
    .fetch_one(&pool)
    .await?;
    Ok(Json(Page {
        items,
        page,
        per_page,
        total,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MovementInput {
    product_id: Uuid,
    /// `in` | `out` | `adjustment`.
    movement_type: String,
    /// `in`/`out`: unidades (> 0). `adjustment`: stock contado resultante (>= 0).
    quantity: i32,
    reason: String,
    reference: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    In,
    Out,
    Adjustment,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
            Self::Adjustment => "adjustment",
        }
    }
}

struct ValidMovement {
    product_id: Uuid,
    kind: Kind,
    quantity: i32,
    reason: String,
    reference: Option<String>,
}

impl MovementInput {
    fn validate(self) -> Result<ValidMovement, ApiError> {
        let mut errors = Vec::new();
        let kind = match self.movement_type.as_str() {
            "in" => Some(Kind::In),
            "out" => Some(Kind::Out),
            "adjustment" => Some(Kind::Adjustment),
            _ => {
                errors.push(FieldError::new(
                    "movement_type",
                    "debe ser in, out o adjustment",
                ));
                None
            }
        };
        let min = if kind == Some(Kind::Adjustment) { 0 } else { 1 };
        if !(min..=MAX_STOCK).contains(&self.quantity) {
            errors.push(FieldError::new(
                "quantity",
                "entero dentro del rango permitido (en/out >= 1; ajuste >= 0)",
            ));
        }
        let reason = self.reason.trim().to_owned();
        if reason.is_empty() || reason.chars().count() > 200 {
            errors.push(FieldError::new(
                "reason",
                "obligatorio, hasta 200 caracteres",
            ));
        }
        let reference = self
            .reference
            .map(|r| r.trim().to_owned())
            .filter(|r| !r.is_empty());
        if reference.as_ref().is_some_and(|r| r.chars().count() > 100) {
            errors.push(FieldError::new("reference", "hasta 100 caracteres"));
        }
        match kind {
            Some(kind) if errors.is_empty() => Ok(ValidMovement {
                product_id: self.product_id,
                kind,
                quantity: self.quantity,
                reason,
                reference,
            }),
            _ => Err(ApiError::Validation(errors)),
        }
    }
}

/// Única vía para cambiar el stock: bloquea la fila del producto, calcula el
/// nuevo valor, lo guarda e inserta el movimiento; todo en una transacción.
async fn record_movement(
    pool: &PgPool,
    admin: &AdminUser,
    m: &ValidMovement,
) -> Result<Movement, ApiError> {
    let mut tx: Transaction<'_, Postgres> = pool.begin().await?;
    let current: i32 =
        sqlx::query_scalar("SELECT stock_quantity FROM products WHERE id = $1 FOR UPDATE")
            .bind(m.product_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ApiError::NotFound)?;

    let new_stock = match m.kind {
        Kind::In => current.saturating_add(m.quantity),
        Kind::Out if m.quantity > current => {
            return Err(ApiError::Conflict("Stock insuficiente para la salida"));
        }
        Kind::Out => current - m.quantity,
        Kind::Adjustment => m.quantity,
    };
    let delta = new_stock - current;
    if new_stock > MAX_STOCK {
        return Err(ApiError::Validation(vec![FieldError::new(
            "quantity",
            "el stock resultante supera el máximo permitido",
        )]));
    }
    if delta == 0 {
        return Err(ApiError::Validation(vec![FieldError::new(
            "quantity",
            "el movimiento no cambia el stock",
        )]));
    }

    sqlx::query("UPDATE products SET stock_quantity = $2 WHERE id = $1")
        .bind(m.product_id)
        .bind(new_stock)
        .execute(&mut *tx)
        .await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO inventory_movements (product_id, movement_type, quantity_delta, \
         stock_after, reason, reference, created_by) VALUES ($1, $2, $3, $4, $5, $6, $7) \
         RETURNING id",
    )
    .bind(m.product_id)
    .bind(m.kind.as_str())
    .bind(delta)
    .bind(new_stock)
    .bind(&m.reason)
    .bind(&m.reference)
    .bind(admin.id)
    .fetch_one(&mut *tx)
    .await?;
    let movement = sqlx::query_as(concat!(select_movement!(), " WHERE m.id = $1"))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(movement)
}

async fn create_movement(
    admin: AdminUser,
    State(pool): State<PgPool>,
    ApiJson(input): ApiJson<MovementInput>,
) -> Result<(StatusCode, Json<Movement>), ApiError> {
    let valid = input.validate()?;
    let movement = record_movement(&pool, &admin, &valid).await?;
    Ok((StatusCode::CREATED, Json(movement)))
}

#[derive(Serialize)]
struct Dashboard {
    products_total: i64,
    products_active: i64,
    low_stock: i64,
    out_of_stock: i64,
    /// Cotizaciones en estado `new` (pendientes de atender).
    quotations_new: i64,
    recent_movements: Vec<Movement>,
}

async fn dashboard(
    _admin: AdminUser,
    State(pool): State<PgPool>,
) -> Result<Json<Dashboard>, ApiError> {
    let (products_total, products_active, low_stock, out_of_stock): (i64, i64, i64, i64) =
        sqlx::query_as(
            "SELECT count(*), count(*) FILTER (WHERE is_active), \
             count(*) FILTER (WHERE is_active AND stock_quantity <= min_stock), \
             count(*) FILTER (WHERE is_active AND stock_quantity = 0) FROM products",
        )
        .fetch_one(&pool)
        .await?;
    let quotations_new: i64 =
        sqlx::query_scalar("SELECT count(*) FROM quotations WHERE status = 'new'")
            .fetch_one(&pool)
            .await?;
    let recent_movements = sqlx::query_as(concat!(
        select_movement!(),
        " ORDER BY m.created_at DESC, m.id LIMIT 5"
    ))
    .fetch_all(&pool)
    .await?;
    Ok(Json(Dashboard {
        products_total,
        products_active,
        low_stock,
        out_of_stock,
        quotations_new,
        recent_movements,
    }))
}
