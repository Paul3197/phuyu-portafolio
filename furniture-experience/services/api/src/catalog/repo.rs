use sqlx::PgPool;
use uuid::Uuid;

use super::model::{Asset, AssetInput, Category, ListQuery, ProductRow, ValidProduct};
use crate::error::ApiError;

macro_rules! select_product {
    () => {
        "SELECT p.id, p.category_id, c.name AS category_name, \
         c.slug AS category_slug, p.sku, p.slug, p.name, p.description, p.price, \
         p.width_cm, p.height_cm, p.depth_cm, p.stock_quantity, p.min_stock, \
         p.is_active, p.created_at, p.updated_at \
         FROM products p JOIN categories c ON c.id = p.category_id"
    };
}

macro_rules! list_filter {
    () => {
        " WHERE ($1::text IS NULL OR c.slug = $1) \
         AND ($2::text IS NULL OR p.name ILIKE $2 OR p.sku ILIKE $2) \
         AND ($3::bool IS NULL OR p.is_active = $3) \
         AND ($4::bool = false OR (p.is_active AND c.is_active))"
    };
}

const DEFAULT_PER_PAGE: i64 = 12;
const MAX_PER_PAGE: i64 = 50;

pub struct Paging {
    pub page: i64,
    pub per_page: i64,
}

impl Paging {
    pub fn from_query(query: &ListQuery) -> Self {
        Self {
            page: query.page.unwrap_or(1).max(1),
            per_page: query
                .per_page
                .unwrap_or(DEFAULT_PER_PAGE)
                .clamp(1, MAX_PER_PAGE),
        }
    }
}

/// Escapa `%`, `_` y `\` para usar el texto del usuario dentro de ILIKE.
pub(crate) fn like_pattern(q: &str) -> String {
    let mut out = String::from("%");
    for ch in q.trim().chars() {
        if matches!(ch, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

pub async fn list_categories(pool: &PgPool) -> Result<Vec<Category>, ApiError> {
    Ok(sqlx::query_as(
        "SELECT id, name, slug FROM categories WHERE is_active ORDER BY sort_order, name",
    )
    .fetch_all(pool)
    .await?)
}

/// `public_only`: solo productos y categorías activos. Si no, `query.active` filtra.
pub async fn list_products(
    pool: &PgPool,
    query: &ListQuery,
    paging: &Paging,
    public_only: bool,
) -> Result<(Vec<ProductRow>, i64), ApiError> {
    let category = query.category.as_deref().filter(|c| !c.is_empty());
    let pattern = query
        .q
        .as_deref()
        .filter(|q| !q.trim().is_empty())
        .map(like_pattern);
    let active = if public_only { None } else { query.active };

    let total: i64 = sqlx::query_scalar(concat!(
        "SELECT count(*) FROM products p JOIN categories c ON c.id = p.category_id",
        list_filter!()
    ))
    .bind(category)
    .bind(&pattern)
    .bind(active)
    .bind(public_only)
    .fetch_one(pool)
    .await?;

    let rows = sqlx::query_as(concat!(
        select_product!(),
        list_filter!(),
        " ORDER BY p.name, p.id LIMIT $5 OFFSET $6"
    ))
    .bind(category)
    .bind(&pattern)
    .bind(active)
    .bind(public_only)
    .bind(paging.per_page)
    .bind((paging.page - 1) * paging.per_page)
    .fetch_all(pool)
    .await?;
    Ok((rows, total))
}

pub async fn find_product(
    pool: &PgPool,
    id: Option<Uuid>,
    slug: &str,
    public_only: bool,
) -> Result<Option<ProductRow>, ApiError> {
    Ok(sqlx::query_as(concat!(
        select_product!(),
        " WHERE (p.id = $1 OR p.slug = $2) \
         AND ($3::bool = false OR (p.is_active AND c.is_active))"
    ))
    .bind(id)
    .bind(slug)
    .bind(public_only)
    .fetch_optional(pool)
    .await?)
}

pub async fn assets_for(pool: &PgPool, product_ids: &[Uuid]) -> Result<Vec<Asset>, ApiError> {
    Ok(sqlx::query_as(
        "SELECT id, product_id, \"type\" AS asset_type, storage_key, alt_text, sort_order \
         FROM product_assets WHERE product_id = ANY($1) ORDER BY sort_order, created_at, id",
    )
    .bind(product_ids)
    .fetch_all(pool)
    .await?)
}

fn map_write_error(error: sqlx::Error) -> ApiError {
    if let Some(db) = error.as_database_error() {
        match (db.constraint(), db.code().as_deref()) {
            (Some("products_sku_key"), _) => return ApiError::Conflict("El SKU ya existe"),
            (Some("products_slug_key"), _) => return ApiError::Conflict("El slug ya existe"),
            (Some("products_category_id_fkey"), _) => {
                return ApiError::Validation(vec![crate::error::FieldError::new(
                    "category_id",
                    "la categoría no existe",
                )]);
            }
            _ => {}
        }
    }
    ApiError::Internal(error)
}

pub async fn insert_product(pool: &PgPool, p: &ValidProduct) -> Result<Uuid, ApiError> {
    sqlx::query_scalar(
        "INSERT INTO products (category_id, sku, slug, name, description, price, \
         width_cm, height_cm, depth_cm, min_stock, is_active) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) RETURNING id",
    )
    .bind(p.category_id)
    .bind(&p.sku)
    .bind(&p.slug)
    .bind(&p.name)
    .bind(&p.description)
    .bind(p.price)
    .bind(p.width_cm)
    .bind(p.height_cm)
    .bind(p.depth_cm)
    .bind(p.min_stock)
    .bind(p.is_active)
    .fetch_one(pool)
    .await
    .map_err(map_write_error)
}

/// No toca `stock_quantity`. Devuelve `false` si el producto no existe.
pub async fn update_product(pool: &PgPool, id: Uuid, p: &ValidProduct) -> Result<bool, ApiError> {
    let result = sqlx::query(
        "UPDATE products SET category_id = $2, sku = $3, slug = $4, name = $5, \
         description = $6, price = $7, width_cm = $8, height_cm = $9, depth_cm = $10, \
         min_stock = $11, is_active = $12 WHERE id = $1",
    )
    .bind(id)
    .bind(p.category_id)
    .bind(&p.sku)
    .bind(&p.slug)
    .bind(&p.name)
    .bind(&p.description)
    .bind(p.price)
    .bind(p.width_cm)
    .bind(p.height_cm)
    .bind(p.depth_cm)
    .bind(p.min_stock)
    .bind(p.is_active)
    .execute(pool)
    .await
    .map_err(map_write_error)?;
    Ok(result.rows_affected() == 1)
}

pub async fn insert_asset(
    pool: &PgPool,
    product_id: Uuid,
    asset: &AssetInput,
) -> Result<Asset, ApiError> {
    sqlx::query_as(
        "INSERT INTO product_assets (product_id, \"type\", storage_key, alt_text, sort_order) \
         VALUES ($1, $2, $3, $4, $5) \
         RETURNING id, product_id, \"type\" AS asset_type, storage_key, alt_text, sort_order",
    )
    .bind(product_id)
    .bind(&asset.asset_type)
    .bind(&asset.storage_key)
    .bind(&asset.alt_text)
    .bind(asset.sort_order)
    .fetch_one(pool)
    .await
    .map_err(
        |error| match error.as_database_error().and_then(|d| d.constraint()) {
            Some("product_assets_product_id_type_storage_key_key") => {
                ApiError::Conflict("El asset ya está asociado al producto")
            }
            _ => ApiError::Internal(error),
        },
    )
}

pub async fn delete_asset(
    pool: &PgPool,
    product_id: Uuid,
    asset_id: Uuid,
) -> Result<bool, ApiError> {
    let result = sqlx::query("DELETE FROM product_assets WHERE id = $1 AND product_id = $2")
        .bind(asset_id)
        .bind(product_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() == 1)
}
