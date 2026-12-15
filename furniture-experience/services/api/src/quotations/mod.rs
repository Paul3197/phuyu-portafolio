//! Cotizaciones: solicitud pública, bandeja admin y estados (PDF §4, §7.3, §8, §10).
//!
//! - Crear una cotización NO toca el stock (solo una venta confirmada, fuera del MVP).
//! - Cada ítem guarda un snapshot de nombre, SKU, precio y dimensiones: el precio y los
//!   datos los decide el servidor a partir del catálogo; el cliente solo envía producto y cantidad.
//! - Los estados y sus transiciones viven aquí; Angular recibe `allowed_transitions`.

use std::collections::BTreeMap;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, patch, post},
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{
    auth::{AdminUser, ClientIp},
    catalog::{like_pattern, model::Page},
    designs::throttle,
    error::{ApiError, ApiJson, ApiQuery, FieldError},
    state::AppState,
};

const MAX_LINES: usize = 50;
const MAX_QUANTITY: i32 = 99;
const MAX_TOTAL: &str = "9999999999.99";
const DEFAULT_PER_PAGE: i64 = 20;
const MAX_PER_PAGE: i64 = 100;

pub const STATUSES: [&str; 6] = [
    "new",
    "reviewing",
    "sent",
    "approved",
    "rejected",
    "cancelled",
];

pub fn public_routes() -> Router<AppState> {
    Router::new().route("/api/quotations", post(create_quotation))
}

pub fn admin_routes() -> Router<AppState> {
    Router::new()
        .route("/api/admin/quotations", get(list_quotations))
        .route("/api/admin/quotations/{id}", get(get_quotation))
        .route("/api/admin/quotations/{id}/status", patch(update_status))
}

/// Estados a los que se puede pasar desde `from` (rechazada y cancelada son finales).
pub fn allowed_transitions(from: &str) -> &'static [&'static str] {
    match from {
        "new" => &["reviewing", "cancelled"],
        "reviewing" => &["sent", "rejected", "cancelled"],
        "sent" => &["approved", "rejected", "cancelled"],
        "approved" => &["cancelled"],
        _ => &[],
    }
}

fn reference(number: i64) -> String {
    format!("NC-{number}")
}

// ---------------------------------------------------------------- creación pública

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CustomerInput {
    name: String,
    phone: String,
    email: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineInput {
    product_id: Uuid,
    quantity: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuotationInput {
    customer: CustomerInput,
    design_id: Option<Uuid>,
    notes: Option<String>,
    items: Vec<LineInput>,
}

struct ValidQuotation {
    name: String,
    phone: String,
    email: Option<String>,
    design_id: Option<Uuid>,
    notes: String,
    /// Cantidad por producto (las líneas repetidas se suman).
    lines: BTreeMap<Uuid, i32>,
}

fn valid_phone(phone: &str) -> bool {
    let len = phone.chars().count();
    (6..=30).contains(&len)
        && phone
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | ' ' | '(' | ')'))
        && phone.chars().filter(char::is_ascii_digit).count() >= 6
}

fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    email.chars().count() <= 254
        && !local.is_empty()
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

impl QuotationInput {
    fn validate(self) -> Result<ValidQuotation, ApiError> {
        let mut errors = Vec::new();
        let name = self.customer.name.trim().to_owned();
        if !(2..=120).contains(&name.chars().count()) || name.chars().any(char::is_control) {
            errors.push(FieldError::new("customer.name", "entre 2 y 120 caracteres"));
        }
        let phone = self.customer.phone.trim().to_owned();
        if !valid_phone(&phone) {
            errors.push(FieldError::new(
                "customer.phone",
                "teléfono no válido (6 a 30 caracteres; dígitos, +, -, espacios)",
            ));
        }
        let email = self
            .customer
            .email
            .map(|e| e.trim().to_owned())
            .filter(|e| !e.is_empty());
        if email.as_deref().is_some_and(|e| !valid_email(e)) {
            errors.push(FieldError::new("customer.email", "correo no válido"));
        }
        let notes = self.notes.unwrap_or_default().trim().to_owned();
        if notes.chars().count() > 1000 {
            errors.push(FieldError::new("notes", "hasta 1000 caracteres"));
        }
        if self.items.is_empty() || self.items.len() > MAX_LINES {
            errors.push(FieldError::new("items", "entre 1 y 50 productos"));
        }
        let mut lines: BTreeMap<Uuid, i32> = BTreeMap::new();
        for line in &self.items {
            if !(1..=MAX_QUANTITY).contains(&line.quantity) {
                errors.push(FieldError::new("items", "cantidad entre 1 y 99"));
                break;
            }
            let entry = lines.entry(line.product_id).or_insert(0);
            *entry += line.quantity;
            if *entry > MAX_QUANTITY {
                errors.push(FieldError::new(
                    "items",
                    "cantidad entre 1 y 99 por producto",
                ));
                break;
            }
        }
        if errors.is_empty() {
            Ok(ValidQuotation {
                name,
                phone,
                email,
                design_id: self.design_id,
                notes,
                lines,
            })
        } else {
            Err(ApiError::Validation(errors))
        }
    }
}

#[derive(sqlx::FromRow)]
struct ProductSnapshot {
    id: Uuid,
    sku: String,
    name: String,
    price: Decimal,
    width_cm: i32,
    height_cm: i32,
    depth_cm: i32,
}

/// Respuesta pública mínima: sin datos personales ni IDs internos.
#[derive(Serialize)]
struct Created {
    reference: String,
    status: &'static str,
    total: Decimal,
    created_at: DateTime<Utc>,
}

async fn create_quotation(
    State(state): State<AppState>,
    ip: ClientIp,
    ApiJson(input): ApiJson<QuotationInput>,
) -> Result<(StatusCode, Json<Created>), ApiError> {
    throttle(&state.quotes_by_ip, &ip)?;
    let valid = input.validate()?;

    let mut tx: Transaction<'_, Postgres> = state.pool.begin().await?;

    let ids: Vec<Uuid> = valid.lines.keys().copied().collect();
    let products: Vec<ProductSnapshot> = sqlx::query_as(
        "SELECT id, sku, name, price, width_cm, height_cm, depth_cm FROM products \
         WHERE id = ANY($1) AND is_active",
    )
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    if products.len() != ids.len() {
        return Err(ApiError::Validation(vec![FieldError::new(
            "items",
            "hay productos inexistentes o no disponibles",
        )]));
    }
    if let Some(design_id) = valid.design_id {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM room_designs WHERE id = $1)")
                .bind(design_id)
                .fetch_one(&mut *tx)
                .await?;
        if !exists {
            return Err(ApiError::Validation(vec![FieldError::new(
                "design_id",
                "el diseño no existe",
            )]));
        }
    }

    let subtotal = products
        .iter()
        .map(|p| p.price * Decimal::from(valid.lines[&p.id]))
        .sum::<Decimal>();
    let max_total: Decimal = MAX_TOTAL.parse().expect("constante válida");
    if subtotal > max_total {
        return Err(ApiError::Validation(vec![FieldError::new(
            "items",
            "el total supera el máximo permitido",
        )]));
    }

    let customer_id: Uuid = sqlx::query_scalar(
        "INSERT INTO customers (name, phone, email) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(&valid.name)
    .bind(&valid.phone)
    .bind(&valid.email)
    .fetch_one(&mut *tx)
    .await?;
    let (quotation_id, number, created_at): (Uuid, i64, DateTime<Utc>) = sqlx::query_as(
        "INSERT INTO quotations (customer_id, room_design_id, subtotal, discount, total, notes) \
         VALUES ($1, $2, $3, 0, $3, $4) RETURNING id, reference_number, created_at",
    )
    .bind(customer_id)
    .bind(valid.design_id)
    .bind(subtotal)
    .bind(&valid.notes)
    .fetch_one(&mut *tx)
    .await?;
    for p in &products {
        let dimensions = serde_json::json!({
            "width_cm": p.width_cm, "height_cm": p.height_cm, "depth_cm": p.depth_cm
        });
        sqlx::query(
            "INSERT INTO quotation_items (quotation_id, product_id, product_name_snapshot, \
             sku_snapshot, unit_price_snapshot, quantity, dimensions_snapshot) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(quotation_id)
        .bind(p.id)
        .bind(&p.name)
        .bind(&p.sku)
        .bind(p.price)
        .bind(valid.lines[&p.id])
        .bind(dimensions)
        .execute(&mut *tx)
        .await?;
    }
    if let Some(design_id) = valid.design_id {
        sqlx::query(
            "UPDATE room_designs SET customer_id = $2 WHERE id = $1 AND customer_id IS NULL",
        )
        .bind(design_id)
        .bind(customer_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(Created {
            reference: reference(number),
            status: "new",
            total: subtotal,
            created_at,
        }),
    ))
}

// ---------------------------------------------------------------- bandeja admin

#[derive(Deserialize, Default)]
struct ListQuery {
    status: Option<String>,
    q: Option<String>,
    page: Option<i64>,
    per_page: Option<i64>,
}

#[derive(sqlx::FromRow)]
struct SummaryRow {
    id: Uuid,
    reference_number: i64,
    status: String,
    customer_name: String,
    customer_phone: String,
    total: Decimal,
    items_count: i64,
    has_design: bool,
    created_at: DateTime<Utc>,
}

#[derive(Serialize)]
struct Summary {
    id: Uuid,
    reference: String,
    status: String,
    customer_name: String,
    customer_phone: String,
    total: Decimal,
    items_count: i64,
    has_design: bool,
    created_at: DateTime<Utc>,
}

macro_rules! list_filter {
    () => {
        "FROM quotations q JOIN customers c ON c.id = q.customer_id \
         WHERE ($1::text IS NULL OR q.status = $1) \
         AND ($2::text IS NULL OR c.name ILIKE $2 OR c.phone ILIKE $2 \
              OR ('NC-' || q.reference_number) ILIKE $2)"
    };
}

async fn list_quotations(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    ApiQuery(query): ApiQuery<ListQuery>,
) -> Result<Json<Page<Summary>>, ApiError> {
    let status = match query.status.as_deref().filter(|s| !s.is_empty()) {
        Some(s) if STATUSES.contains(&s) => Some(s.to_owned()),
        Some(_) => {
            return Err(ApiError::Validation(vec![FieldError::new(
                "status",
                "estado no válido",
            )]));
        }
        None => None,
    };
    let pattern = query
        .q
        .as_deref()
        .filter(|q| !q.trim().is_empty())
        .map(like_pattern);
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query
        .per_page
        .unwrap_or(DEFAULT_PER_PAGE)
        .clamp(1, MAX_PER_PAGE);

    let rows: Vec<SummaryRow> = sqlx::query_as(concat!(
        "SELECT q.id, q.reference_number, q.status, c.name AS customer_name, \
         c.phone AS customer_phone, q.total, \
         (SELECT count(*) FROM quotation_items i WHERE i.quotation_id = q.id) AS items_count, \
         (q.room_design_id IS NOT NULL) AS has_design, q.created_at ",
        list_filter!(),
        " ORDER BY q.created_at DESC, q.id LIMIT $3 OFFSET $4"
    ))
    .bind(&status)
    .bind(&pattern)
    .bind(per_page)
    .bind((page - 1) * per_page)
    .fetch_all(&pool)
    .await?;
    let total = sqlx::query_scalar(concat!("SELECT count(*) ", list_filter!()))
        .bind(&status)
        .bind(&pattern)
        .fetch_one(&pool)
        .await?;
    let items = rows
        .into_iter()
        .map(|r| Summary {
            id: r.id,
            reference: reference(r.reference_number),
            status: r.status,
            customer_name: r.customer_name,
            customer_phone: r.customer_phone,
            total: r.total,
            items_count: r.items_count,
            has_design: r.has_design,
            created_at: r.created_at,
        })
        .collect();
    Ok(Json(Page {
        items,
        page,
        per_page,
        total,
    }))
}

#[derive(sqlx::FromRow)]
struct DetailRow {
    id: Uuid,
    reference_number: i64,
    status: String,
    subtotal: Decimal,
    discount: Decimal,
    total: Decimal,
    notes: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    customer_name: String,
    customer_phone: String,
    customer_email: Option<String>,
    room_design_id: Option<Uuid>,
    room_type: Option<String>,
    length_cm: Option<i32>,
    width_cm: Option<i32>,
    height_cm: Option<i32>,
    has_reference_image: Option<bool>,
    design_items: Option<i32>,
}

#[derive(Serialize, sqlx::FromRow)]
struct ItemView {
    product_id: Option<Uuid>,
    product_name: String,
    sku: String,
    unit_price: Decimal,
    quantity: i32,
    line_total: Decimal,
    dimensions: serde_json::Value,
}

#[derive(Serialize)]
struct CustomerView {
    name: String,
    phone: String,
    email: Option<String>,
}

#[derive(Serialize)]
struct DesignSummary {
    id: Uuid,
    room_type: String,
    length_cm: i32,
    width_cm: i32,
    height_cm: i32,
    furniture_count: i32,
    has_reference_image: bool,
}

#[derive(Serialize)]
struct Detail {
    id: Uuid,
    reference: String,
    status: String,
    allowed_transitions: &'static [&'static str],
    customer: CustomerView,
    notes: String,
    subtotal: Decimal,
    discount: Decimal,
    total: Decimal,
    items: Vec<ItemView>,
    design: Option<DesignSummary>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

async fn load_detail(pool: &PgPool, id: Uuid) -> Result<Detail, ApiError> {
    let row: DetailRow = sqlx::query_as(
        "SELECT q.id, q.reference_number, q.status, q.subtotal, q.discount, q.total, q.notes, \
         q.created_at, q.updated_at, c.name AS customer_name, c.phone AS customer_phone, \
         c.email AS customer_email, q.room_design_id, d.room_type, d.length_cm, d.width_cm, \
         d.height_cm, (d.reference_image_key IS NOT NULL) AS has_reference_image, \
         jsonb_array_length(d.scene_json -> 'items')::int AS design_items \
         FROM quotations q JOIN customers c ON c.id = q.customer_id \
         LEFT JOIN room_designs d ON d.id = q.room_design_id WHERE q.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(ApiError::NotFound)?;
    let items: Vec<ItemView> = sqlx::query_as(
        "SELECT product_id, product_name_snapshot AS product_name, sku_snapshot AS sku, \
         unit_price_snapshot AS unit_price, quantity, \
         (unit_price_snapshot * quantity) AS line_total, dimensions_snapshot AS dimensions \
         FROM quotation_items WHERE quotation_id = $1 ORDER BY product_name_snapshot, id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let design = match (row.room_design_id, row.room_type) {
        (Some(id), Some(room_type)) => Some(DesignSummary {
            id,
            room_type,
            length_cm: row.length_cm.unwrap_or_default(),
            width_cm: row.width_cm.unwrap_or_default(),
            height_cm: row.height_cm.unwrap_or_default(),
            furniture_count: row.design_items.unwrap_or_default(),
            has_reference_image: row.has_reference_image.unwrap_or(false),
        }),
        _ => None,
    };
    Ok(Detail {
        id: row.id,
        reference: reference(row.reference_number),
        allowed_transitions: allowed_transitions(&row.status),
        status: row.status,
        customer: CustomerView {
            name: row.customer_name,
            phone: row.customer_phone,
            email: row.customer_email,
        },
        notes: row.notes,
        subtotal: row.subtotal,
        discount: row.discount,
        total: row.total,
        items,
        design,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

fn parse_id(raw: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(raw).map_err(|_| ApiError::NotFound)
}

async fn get_quotation(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    Path(id): Path<String>,
) -> Result<Json<Detail>, ApiError> {
    Ok(Json(load_detail(&pool, parse_id(&id)?).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusInput {
    status: String,
}

async fn update_status(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    Path(id): Path<String>,
    ApiJson(input): ApiJson<StatusInput>,
) -> Result<Json<Detail>, ApiError> {
    let id = parse_id(&id)?;
    let Some(target) = STATUSES.iter().find(|s| **s == input.status) else {
        return Err(ApiError::Validation(vec![FieldError::new(
            "status",
            "estado no válido",
        )]));
    };
    let mut tx: Transaction<'_, Postgres> = pool.begin().await?;
    let current: String =
        sqlx::query_scalar("SELECT status FROM quotations WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ApiError::NotFound)?;
    if !allowed_transitions(&current).contains(target) {
        return Err(ApiError::Conflict("Transición de estado no permitida"));
    }
    sqlx::query("UPDATE quotations SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(target)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(load_detail(&pool, id).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_states_have_no_transitions() {
        assert!(allowed_transitions("rejected").is_empty());
        assert!(allowed_transitions("cancelled").is_empty());
        assert_eq!(allowed_transitions("new"), ["reviewing", "cancelled"]);
        for from in STATUSES {
            for to in allowed_transitions(from) {
                assert!(STATUSES.contains(to));
                assert_ne!(from, *to);
            }
        }
    }

    #[test]
    fn validates_contact_data() {
        assert!(valid_phone("+51 987 654 321"));
        assert!(!valid_phone("12345"));
        assert!(!valid_phone("abc123456"));
        assert!(valid_email("ana@correo.pe"));
        assert!(!valid_email("ana@correo"));
        assert!(!valid_email("@correo.pe"));
        assert!(!valid_email("a na@correo.pe"));
    }
}
