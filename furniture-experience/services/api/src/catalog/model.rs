use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

use crate::error::{ApiError, FieldError};

const MAX_PRICE: &str = "99999999.99";
const MAX_DIMENSION_CM: i32 = 1000;
const MAX_STOCK: i32 = 1_000_000;

#[derive(Serialize, FromRow)]
pub struct Category {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
}

#[derive(FromRow)]
pub struct ProductRow {
    pub id: Uuid,
    pub category_id: Uuid,
    pub category_name: String,
    pub category_slug: String,
    pub sku: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub price: Decimal,
    pub width_cm: i32,
    pub height_cm: i32,
    pub depth_cm: i32,
    pub stock_quantity: i32,
    pub min_stock: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Serialize, FromRow, Clone)]
pub struct Asset {
    pub id: Uuid,
    #[serde(skip)]
    pub product_id: Uuid,
    #[serde(rename = "type")]
    pub asset_type: String,
    pub storage_key: String,
    pub alt_text: String,
    pub sort_order: i32,
}

#[derive(Serialize)]
pub struct Dimensions {
    pub width_cm: i32,
    pub height_cm: i32,
    pub depth_cm: i32,
}

#[derive(Serialize)]
pub struct CategoryRef {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
}

/// Vista pública: sin stock exacto ni datos internos.
#[derive(Serialize)]
pub struct PublicProduct {
    pub id: Uuid,
    pub slug: String,
    pub sku: String,
    pub name: String,
    pub description: String,
    /// Referencial, sujeto a confirmación comercial.
    pub price: Decimal,
    pub category: CategoryRef,
    pub dimensions: Dimensions,
    pub in_stock: bool,
    pub has_model3d: bool,
    pub assets: Vec<Asset>,
}

#[derive(Serialize)]
pub struct AdminProduct {
    #[serde(flatten)]
    pub product: PublicProduct,
    pub stock_quantity: i32,
    pub min_stock: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl PublicProduct {
    pub fn from_row(row: &ProductRow, assets: Vec<Asset>) -> Self {
        Self {
            id: row.id,
            slug: row.slug.clone(),
            sku: row.sku.clone(),
            name: row.name.clone(),
            description: row.description.clone(),
            price: row.price,
            category: CategoryRef {
                id: row.category_id,
                name: row.category_name.clone(),
                slug: row.category_slug.clone(),
            },
            dimensions: Dimensions {
                width_cm: row.width_cm,
                height_cm: row.height_cm,
                depth_cm: row.depth_cm,
            },
            in_stock: row.stock_quantity > 0,
            has_model3d: assets.iter().any(|a| a.asset_type == "model3d"),
            assets,
        }
    }
}

impl AdminProduct {
    pub fn from_row(row: &ProductRow, assets: Vec<Asset>) -> Self {
        Self {
            product: PublicProduct::from_row(row, assets),
            stock_quantity: row.stock_quantity,
            min_stock: row.min_stock,
            is_active: row.is_active,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Serialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub page: i64,
    pub per_page: i64,
    pub total: i64,
}

#[derive(Deserialize, Default)]
pub struct ListQuery {
    pub category: Option<String>,
    pub q: Option<String>,
    pub page: Option<i64>,
    pub per_page: Option<i64>,
    /// Solo admin: filtra por activos/inactivos.
    pub active: Option<bool>,
}

/// Cuerpo de POST/PUT de producto. El stock no se acepta: solo cambia con movimientos.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductInput {
    pub category_id: Uuid,
    pub sku: String,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Texto decimal con hasta 2 decimales, p. ej. "1299.90" (evita floats).
    pub price: String,
    pub width_cm: i32,
    pub height_cm: i32,
    pub depth_cm: i32,
    #[serde(default)]
    pub min_stock: i32,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_true() -> bool {
    true
}

pub struct ValidProduct {
    pub category_id: Uuid,
    pub sku: String,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub price: Decimal,
    pub width_cm: i32,
    pub height_cm: i32,
    pub depth_cm: i32,
    pub min_stock: i32,
    pub is_active: bool,
}

fn is_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 80
        && value.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

fn len_between(value: &str, max: usize) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && trimmed.chars().count() <= max
}

impl ProductInput {
    pub fn validate(self) -> Result<ValidProduct, ApiError> {
        let mut errors = Vec::new();
        let sku = self.sku.trim().to_string();
        if !len_between(&sku, 40)
            || !sku
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            errors.push(FieldError::new(
                "sku",
                "1–40 caracteres: letras, números, - o _",
            ));
        }
        if !is_slug(&self.slug) {
            errors.push(FieldError::new(
                "slug",
                "minúsculas, números y guiones (máx. 80)",
            ));
        }
        let name = self.name.trim().to_string();
        if !len_between(&name, 120) {
            errors.push(FieldError::new("name", "obligatorio, máx. 120 caracteres"));
        }
        if self.description.chars().count() > 2000 {
            errors.push(FieldError::new("description", "máx. 2000 caracteres"));
        }
        let max_price: Decimal = MAX_PRICE.parse().expect("constante válida");
        let price = match self.price.trim().parse::<Decimal>() {
            Ok(p) if p.scale() <= 2 && !p.is_sign_negative() && p <= max_price => p,
            _ => {
                errors.push(FieldError::new(
                    "price",
                    "decimal entre 0 y 99999999.99, máx. 2 decimales",
                ));
                Decimal::ZERO
            }
        };
        for (field, value) in [
            ("width_cm", self.width_cm),
            ("height_cm", self.height_cm),
            ("depth_cm", self.depth_cm),
        ] {
            if !(1..=MAX_DIMENSION_CM).contains(&value) {
                errors.push(FieldError::new(field, "entero entre 1 y 1000 cm"));
            }
        }
        if !(0..=MAX_STOCK).contains(&self.min_stock) {
            errors.push(FieldError::new("min_stock", "entero entre 0 y 1000000"));
        }
        if !errors.is_empty() {
            return Err(ApiError::Validation(errors));
        }
        Ok(ValidProduct {
            category_id: self.category_id,
            sku,
            slug: self.slug,
            name,
            description: self.description,
            price,
            width_cm: self.width_cm,
            height_cm: self.height_cm,
            depth_cm: self.depth_cm,
            min_stock: self.min_stock,
            is_active: self.is_active,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetInput {
    #[serde(rename = "type")]
    pub asset_type: String,
    pub storage_key: String,
    #[serde(default)]
    pub alt_text: String,
    #[serde(default)]
    pub sort_order: i32,
}

impl AssetInput {
    pub fn validate(&self) -> Result<(), ApiError> {
        let mut errors = Vec::new();
        let key = self.storage_key.as_str();
        let extensions: &[&str] = match self.asset_type.as_str() {
            "image" => &[".jpg", ".jpeg", ".png", ".webp"],
            "model3d" => &[".glb"],
            _ => {
                errors.push(FieldError::new("type", "debe ser image o model3d"));
                &[]
            }
        };
        let safe_chars = key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'));
        let lower = key.to_ascii_lowercase();
        if key.is_empty()
            || key.len() > 200
            || !safe_chars
            || key.starts_with('/')
            || key.contains("..")
            || (!extensions.is_empty() && !extensions.iter().any(|e| lower.ends_with(e)))
        {
            errors.push(FieldError::new(
                "storage_key",
                "ruta relativa segura con extensión permitida (image: jpg/png/webp, model3d: glb)",
            ));
        }
        if self.alt_text.chars().count() > 200 {
            errors.push(FieldError::new("alt_text", "máx. 200 caracteres"));
        }
        if !(0..=1000).contains(&self.sort_order) {
            errors.push(FieldError::new("sort_order", "entero entre 0 y 1000"));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(ApiError::Validation(errors))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> ProductInput {
        ProductInput {
            category_id: Uuid::nil(),
            sku: "SOF-001".into(),
            slug: "sofa-oslo".into(),
            name: "Sofá Oslo".into(),
            description: String::new(),
            price: "1299.90".into(),
            width_cm: 220,
            height_cm: 85,
            depth_cm: 95,
            min_stock: 0,
            is_active: true,
        }
    }

    fn fields(result: Result<ValidProduct, ApiError>) -> Vec<&'static str> {
        match result {
            Err(ApiError::Validation(errors)) => errors.iter().map(|e| e.field).collect(),
            _ => vec![],
        }
    }

    #[test]
    fn accepts_valid_product() {
        assert!(input().validate().is_ok());
    }

    #[test]
    fn rejects_bad_price_slug_and_dimensions() {
        let mut bad = input();
        bad.price = "10.999".into();
        bad.slug = "Sofa Oslo".into();
        bad.width_cm = 0;
        assert_eq!(fields(bad.validate()), ["slug", "price", "width_cm"]);
        for price in ["-1", "abc", "1e3x", "100000000"] {
            let mut bad = input();
            bad.price = price.into();
            assert_eq!(fields(bad.validate()), ["price"], "{price}");
        }
    }

    #[test]
    fn asset_key_must_be_safe() {
        let asset = |t: &str, k: &str| AssetInput {
            asset_type: t.into(),
            storage_key: k.into(),
            alt_text: String::new(),
            sort_order: 0,
        };
        assert!(asset("model3d", "models/sofa.glb").validate().is_ok());
        assert!(asset("model3d", "../sofa.glb").validate().is_err());
        assert!(asset("model3d", "/etc/sofa.glb").validate().is_err());
        assert!(asset("model3d", "sofa.exe").validate().is_err());
        assert!(asset("video", "a.glb").validate().is_err());
    }
}
