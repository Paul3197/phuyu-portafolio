//! Catálogo: categorías, productos y assets (PDF §5–8, §10).

pub(crate) mod model;
mod repo;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get},
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::AdminUser,
    error::{ApiError, ApiJson, ApiQuery},
    state::AppState,
};
use model::{
    AdminProduct, Asset, AssetInput, Category, ListQuery, Page, ProductInput, ProductRow,
    PublicProduct,
};
use repo::Paging;
pub(crate) use repo::like_pattern;

pub fn public_routes() -> Router<AppState> {
    Router::new()
        .route("/api/categories", get(categories))
        .route("/api/products", get(products))
        .route("/api/products/{id}", get(product))
}

/// Cada handler recibe `AdminUser` (sesión + rol + CSRF) antes de leer nada más.
pub fn admin_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/admin/products",
            get(admin_products).post(create_product),
        )
        .route(
            "/api/admin/products/{id}",
            get(admin_product).put(update_product),
        )
        .route(
            "/api/admin/products/{id}/assets",
            axum::routing::post(add_asset),
        )
        .route(
            "/api/admin/products/{id}/assets/{asset_id}",
            delete(remove_asset),
        )
}

/// Un identificador mal formado equivale a un recurso inexistente.
fn parse_id(raw: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(raw).map_err(|_| ApiError::NotFound)
}

async fn with_assets<T>(
    pool: &PgPool,
    rows: &[ProductRow],
    build: impl Fn(&ProductRow, Vec<Asset>) -> T,
) -> Result<Vec<T>, ApiError> {
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let assets = repo::assets_for(pool, &ids).await?;
    Ok(rows
        .iter()
        .map(|row| {
            let own = assets
                .iter()
                .filter(|a| a.product_id == row.id)
                .cloned()
                .collect();
            build(row, own)
        })
        .collect())
}

async fn categories(State(pool): State<PgPool>) -> Result<Json<Vec<Category>>, ApiError> {
    Ok(Json(repo::list_categories(&pool).await?))
}

async fn list(
    pool: &PgPool,
    query: ListQuery,
    public_only: bool,
) -> Result<(Vec<ProductRow>, Paging, i64), ApiError> {
    let paging = Paging::from_query(&query);
    let (rows, total) = repo::list_products(pool, &query, &paging, public_only).await?;
    Ok((rows, paging, total))
}

async fn products(
    State(pool): State<PgPool>,
    ApiQuery(query): ApiQuery<ListQuery>,
) -> Result<Json<Page<PublicProduct>>, ApiError> {
    let (rows, paging, total) = list(&pool, query, true).await?;
    let items = with_assets(&pool, &rows, PublicProduct::from_row).await?;
    Ok(Json(Page {
        items,
        page: paging.page,
        per_page: paging.per_page,
        total,
    }))
}

/// Acepta UUID o slug.
async fn product(
    State(pool): State<PgPool>,
    Path(id): Path<String>,
) -> Result<Json<PublicProduct>, ApiError> {
    let row = repo::find_product(&pool, Uuid::parse_str(&id).ok(), &id, true)
        .await?
        .ok_or(ApiError::NotFound)?;
    let assets = repo::assets_for(&pool, &[row.id]).await?;
    Ok(Json(PublicProduct::from_row(&row, assets)))
}

async fn admin_products(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    ApiQuery(query): ApiQuery<ListQuery>,
) -> Result<Json<Page<AdminProduct>>, ApiError> {
    let (rows, paging, total) = list(&pool, query, false).await?;
    let items = with_assets(&pool, &rows, AdminProduct::from_row).await?;
    Ok(Json(Page {
        items,
        page: paging.page,
        per_page: paging.per_page,
        total,
    }))
}

async fn load_admin(pool: &PgPool, id: Uuid) -> Result<AdminProduct, ApiError> {
    let row = repo::find_product(pool, Some(id), "", false)
        .await?
        .ok_or(ApiError::NotFound)?;
    let assets = repo::assets_for(pool, &[id]).await?;
    Ok(AdminProduct::from_row(&row, assets))
}

async fn admin_product(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    Path(id): Path<String>,
) -> Result<Json<AdminProduct>, ApiError> {
    Ok(Json(load_admin(&pool, parse_id(&id)?).await?))
}

async fn create_product(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    ApiJson(input): ApiJson<ProductInput>,
) -> Result<(StatusCode, Json<AdminProduct>), ApiError> {
    let valid = input.validate()?;
    let id = repo::insert_product(&pool, &valid).await?;
    Ok((StatusCode::CREATED, Json(load_admin(&pool, id).await?)))
}

/// Reemplaza los datos del producto (también `is_active`: así se desactiva).
/// No existe DELETE: los productos cotizados no se borran.
async fn update_product(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    Path(id): Path<String>,
    ApiJson(input): ApiJson<ProductInput>,
) -> Result<Json<AdminProduct>, ApiError> {
    let id = parse_id(&id)?;
    let valid = input.validate()?;
    if !repo::update_product(&pool, id, &valid).await? {
        return Err(ApiError::NotFound);
    }
    Ok(Json(load_admin(&pool, id).await?))
}

async fn add_asset(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    Path(id): Path<String>,
    ApiJson(input): ApiJson<AssetInput>,
) -> Result<(StatusCode, Json<Asset>), ApiError> {
    let id = parse_id(&id)?;
    input.validate()?;
    repo::find_product(&pool, Some(id), "", false)
        .await?
        .ok_or(ApiError::NotFound)?;
    let asset = repo::insert_asset(&pool, id, &input).await?;
    Ok((StatusCode::CREATED, Json(asset)))
}

async fn remove_asset(
    _admin: AdminUser,
    State(pool): State<PgPool>,
    Path((id, asset_id)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    if repo::delete_asset(&pool, parse_id(&id)?, parse_id(&asset_id)?).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}
