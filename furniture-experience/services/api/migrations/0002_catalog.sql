-- Catálogo (PDF §8). Dimensiones en cm; dinero en NUMERIC; nunca se borran productos.
CREATE TABLE categories (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name       text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80),
    slug       text NOT NULL UNIQUE CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),
    sort_order integer NOT NULL DEFAULT 0,
    is_active  boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER categories_updated_at BEFORE UPDATE ON categories
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE products (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    category_id    uuid NOT NULL REFERENCES categories (id) ON DELETE RESTRICT,
    sku            text NOT NULL UNIQUE CHECK (char_length(sku) BETWEEN 1 AND 40),
    slug           text NOT NULL UNIQUE CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),
    name           text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 120),
    description    text NOT NULL DEFAULT '' CHECK (char_length(description) <= 2000),
    price          numeric(12, 2) NOT NULL CHECK (price >= 0),
    width_cm       integer NOT NULL CHECK (width_cm > 0),
    height_cm      integer NOT NULL CHECK (height_cm > 0),
    depth_cm       integer NOT NULL CHECK (depth_cm > 0),
    -- Solo cambia mediante un inventory_movement (Hito 4).
    stock_quantity integer NOT NULL DEFAULT 0 CHECK (stock_quantity >= 0),
    min_stock      integer NOT NULL DEFAULT 0 CHECK (min_stock >= 0),
    is_active      boolean NOT NULL DEFAULT true,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX products_category_idx ON products (category_id);
CREATE INDEX products_active_idx ON products (is_active);
CREATE TRIGGER products_updated_at BEFORE UPDATE ON products
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

CREATE TABLE product_assets (
    id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id  uuid NOT NULL REFERENCES products (id) ON DELETE RESTRICT,
    "type"      text NOT NULL CHECK ("type" IN ('image', 'model3d')),
    storage_key text NOT NULL CHECK (char_length(storage_key) BETWEEN 1 AND 200),
    alt_text    text NOT NULL DEFAULT '' CHECK (char_length(alt_text) <= 200),
    sort_order  integer NOT NULL DEFAULT 0,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (product_id, "type", storage_key)
);
CREATE INDEX product_assets_product_idx ON product_assets (product_id, sort_order);
