//! Seed idempotente del catálogo demo (marca ficticia NÓRDICA CASA).
//! `cargo run -- seed` restaura estos registros sin duplicarlos: la clave natural
//! es el slug (categorías) y el SKU (productos). Ejecutarlo de nuevo también
//! restablece sus precios, dimensiones y stock de demostración.
//!
//! El stock inicial entra como un movimiento de apertura (`reference = 'seed-opening'`)
//! solo si el producto aún no tiene movimientos; volver a ejecutar el seed no
//! reinicia el stock (para eso, registrar un ajuste desde el panel).
//! Los GLB `models/*.glb` son referencias: los archivos aún no existen y el
//! diseñador (Hito 5) usará un placeholder geométrico mientras falten.

use sqlx::PgPool;

struct SeedProduct {
    category: &'static str,
    sku: &'static str,
    slug: &'static str,
    name: &'static str,
    description: &'static str,
    price: &'static str,
    dims: (i32, i32, i32),
    stock: i32,
    min_stock: i32,
    model3d: bool,
}

const CATEGORIES: [(&str, &str, i32); 4] = [
    ("salas", "Salas", 1),
    ("comedores", "Comedores", 2),
    ("dormitorios", "Dormitorios", 3),
    ("complementos", "Complementos", 4),
];

const PRODUCTS: [SeedProduct; 10] = [
    SeedProduct {
        category: "salas",
        sku: "SAL-001",
        slug: "sofa-oslo",
        name: "Sofá Oslo 3 plazas",
        description: "Sofá tapizado en lino con patas de roble.",
        price: "1890.00",
        dims: (220, 85, 95),
        stock: 6,
        min_stock: 2,
        model3d: true,
    },
    SeedProduct {
        category: "salas",
        sku: "SAL-002",
        slug: "sillon-fjord",
        name: "Sillón Fjord",
        description: "Sillón de lectura con respaldo curvo.",
        price: "790.00",
        dims: (80, 90, 85),
        stock: 8,
        min_stock: 2,
        model3d: true,
    },
    SeedProduct {
        category: "salas",
        sku: "SAL-003",
        slug: "mesa-centro-lund",
        name: "Mesa de centro Lund",
        description: "Mesa baja de roble con tapa redondeada.",
        price: "420.00",
        dims: (110, 40, 60),
        stock: 10,
        min_stock: 3,
        model3d: true,
    },
    SeedProduct {
        category: "salas",
        sku: "SAL-004",
        slug: "mueble-tv-malmo",
        name: "Mueble TV Malmö",
        description: "Mueble bajo con dos puertas y pasacables.",
        price: "650.00",
        dims: (180, 50, 40),
        stock: 4,
        min_stock: 2,
        model3d: false,
    },
    SeedProduct {
        category: "comedores",
        sku: "COM-001",
        slug: "mesa-comedor-visby",
        name: "Mesa comedor Visby",
        description: "Mesa para seis personas en roble macizo.",
        price: "1150.00",
        dims: (180, 75, 90),
        stock: 3,
        min_stock: 1,
        model3d: true,
    },
    SeedProduct {
        category: "comedores",
        sku: "COM-002",
        slug: "silla-aros",
        name: "Silla Aros",
        description: "Silla con asiento tapizado y estructura de madera.",
        price: "190.00",
        dims: (45, 85, 50),
        stock: 24,
        min_stock: 8,
        model3d: true,
    },
    SeedProduct {
        category: "dormitorios",
        sku: "DOR-001",
        slug: "cama-nordik-queen",
        name: "Cama Nordik Queen",
        description: "Cama queen con cabecero tapizado.",
        price: "1450.00",
        dims: (160, 100, 210),
        stock: 5,
        min_stock: 2,
        model3d: true,
    },
    SeedProduct {
        category: "dormitorios",
        sku: "DOR-002",
        slug: "velador-sture",
        name: "Velador Sture",
        description: "Velador con un cajón y estante inferior.",
        price: "180.00",
        dims: (45, 55, 40),
        stock: 12,
        min_stock: 4,
        model3d: true,
    },
    SeedProduct {
        category: "dormitorios",
        sku: "DOR-003",
        slug: "comoda-gotland",
        name: "Cómoda Gotland",
        description: "Cómoda de cuatro cajones con tirador oculto.",
        price: "780.00",
        dims: (120, 85, 45),
        stock: 1,
        min_stock: 2,
        model3d: false,
    },
    SeedProduct {
        category: "complementos",
        sku: "CMP-001",
        slug: "estante-lulea",
        name: "Estante Luleå",
        description: "Estante abierto de cinco niveles.",
        price: "340.00",
        dims: (80, 180, 30),
        stock: 7,
        min_stock: 2,
        model3d: false,
    },
];

pub async fn run(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    for (slug, name, sort_order) in CATEGORIES {
        sqlx::query(
            "INSERT INTO categories (slug, name, sort_order) VALUES ($1, $2, $3) \
             ON CONFLICT (slug) DO UPDATE SET name = $2, sort_order = $3, is_active = true",
        )
        .bind(slug)
        .bind(name)
        .bind(sort_order)
        .execute(&mut *tx)
        .await?;
    }
    for p in &PRODUCTS {
        let (id, current): (uuid::Uuid, i32) = sqlx::query_as(
            "INSERT INTO products (category_id, sku, slug, name, description, price, \
             width_cm, height_cm, depth_cm, stock_quantity, min_stock, is_active) \
             VALUES ((SELECT id FROM categories WHERE slug = $1), $2, $3, $4, $5, $6::numeric, \
             $7, $8, $9, 0, $10, true) \
             ON CONFLICT (sku) DO UPDATE SET category_id = EXCLUDED.category_id, \
             slug = EXCLUDED.slug, name = EXCLUDED.name, description = EXCLUDED.description, \
             price = EXCLUDED.price, width_cm = EXCLUDED.width_cm, \
             height_cm = EXCLUDED.height_cm, depth_cm = EXCLUDED.depth_cm, \
             min_stock = EXCLUDED.min_stock, is_active = true \
             RETURNING id, stock_quantity",
        )
        .bind(p.category)
        .bind(p.sku)
        .bind(p.slug)
        .bind(p.name)
        .bind(p.description)
        .bind(p.price)
        .bind(p.dims.0)
        .bind(p.dims.1)
        .bind(p.dims.2)
        .bind(p.min_stock)
        .fetch_one(&mut *tx)
        .await?;
        let has_movements: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM inventory_movements WHERE product_id = $1)",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if !has_movements && p.stock > current {
            sqlx::query("UPDATE products SET stock_quantity = $2 WHERE id = $1")
                .bind(id)
                .bind(p.stock)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "INSERT INTO inventory_movements (product_id, movement_type, quantity_delta, \
                 stock_after, reason, reference) VALUES ($1, 'in', $2, $3, 'Stock de apertura', \
                 'seed-opening')",
            )
            .bind(id)
            .bind(p.stock - current)
            .bind(p.stock)
            .execute(&mut *tx)
            .await?;
        }
        if p.model3d {
            sqlx::query(
                "INSERT INTO product_assets (product_id, \"type\", storage_key, alt_text) \
                 VALUES ($1, 'model3d', $2, $3) \
                 ON CONFLICT (product_id, \"type\", storage_key) DO NOTHING",
            )
            .bind(id)
            .bind(format!("models/{}.glb", p.slug))
            .bind(format!("Modelo 3D de {}", p.name))
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await
}

/// Cotizaciones de ejemplo para la demo. Idempotente: el cliente demo se identifica por
/// `email` con dominio `.demo.test`; si ya existe, no se vuelve a crear nada.
/// Requiere el catálogo (`run`). No toca el stock.
type DemoQuotation = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [(&'static str, i32)],
);

const DEMO_QUOTATIONS: [DemoQuotation; 3] = [
    (
        "Lucía Paredes",
        "987654321",
        "lucia@clientes.demo.test",
        "new",
        &[("SAL-001", 1), ("SAL-003", 1)],
    ),
    (
        "Carlos Medina",
        "912345678",
        "carlos@clientes.demo.test",
        "sent",
        &[("SAL-002", 2), ("SAL-004", 1)],
    ),
    (
        "Andrea Quispe",
        "955512345",
        "andrea@clientes.demo.test",
        "approved",
        &[("SAL-001", 1), ("SAL-002", 1), ("SAL-003", 1)],
    ),
];

pub async fn run_demo_quotations(pool: &PgPool) -> Result<u32, sqlx::Error> {
    let mut created = 0;
    for (name, phone, email, status, items) in DEMO_QUOTATIONS {
        let mut tx = pool.begin().await?;
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM customers WHERE email = $1)")
                .bind(email)
                .fetch_one(&mut *tx)
                .await?;
        if exists {
            continue;
        }
        let rows: Vec<(uuid::Uuid, String, String, String, i32, i32, i32)> = sqlx::query_as(
            "SELECT id, name, sku, price::text, width_cm, height_cm, depth_cm \
             FROM products WHERE sku = ANY($1)",
        )
        .bind(items.iter().map(|(s, _)| s.to_string()).collect::<Vec<_>>())
        .fetch_all(&mut *tx)
        .await?;
        if rows.len() != items.len() {
            return Err(sqlx::Error::RowNotFound); // falta el catálogo: ejecutar `run` antes
        }
        let customer: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO customers (name, phone, email) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(name)
        .bind(phone)
        .bind(email)
        .fetch_one(&mut *tx)
        .await?;
        let quotation: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO quotations (customer_id, status, subtotal, total, notes) \
             VALUES ($1, $2, 0, 0, 'Cotización de ejemplo (demo).') RETURNING id",
        )
        .bind(customer)
        .bind(status)
        .fetch_one(&mut *tx)
        .await?;
        for (sku, qty) in items {
            let (pid, pname, psku, price, w, h, d) =
                rows.iter().find(|r| r.2 == *sku).expect("sku verificado");
            sqlx::query(
                "INSERT INTO quotation_items (quotation_id, product_id, product_name_snapshot, \
                 sku_snapshot, unit_price_snapshot, quantity, dimensions_snapshot) \
                 VALUES ($1, $2, $3, $4, $5::numeric, $6, \
                 jsonb_build_object('width_cm', $7::int, 'height_cm', $8::int, 'depth_cm', $9::int))",
            )
            .bind(quotation)
            .bind(pid)
            .bind(pname)
            .bind(psku)
            .bind(price)
            .bind(qty)
            .bind(w)
            .bind(h)
            .bind(d)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            "UPDATE quotations SET subtotal = t, total = t FROM \
             (SELECT COALESCE(SUM(unit_price_snapshot * quantity), 0) AS t \
              FROM quotation_items WHERE quotation_id = $1) s WHERE id = $1",
        )
        .bind(quotation)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        created += 1;
    }
    Ok(created)
}
