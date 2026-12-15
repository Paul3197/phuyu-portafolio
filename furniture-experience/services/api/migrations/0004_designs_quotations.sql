-- Diseños y cotizaciones (Hito 6). Dinero en NUMERIC; dimensiones en cm; IDs UUID.
CREATE TABLE customers (
    id         uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name       text NOT NULL CHECK (char_length(name) BETWEEN 2 AND 120),
    phone      text NOT NULL CHECK (char_length(phone) BETWEEN 6 AND 30),
    email      text CHECK (email IS NULL OR char_length(email) BETWEEN 3 AND 254),
    created_at timestamptz NOT NULL DEFAULT now()
);

-- scene_json: {"items":[{"product_id","x_cm","z_cm","rotation_deg"}]}; la validación vive en la API.
-- reference_image_key: nombre aleatorio dentro de UPLOAD_DIR (fuera del directorio público).
CREATE TABLE room_designs (
    id                  uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    customer_id         uuid REFERENCES customers (id) ON DELETE SET NULL,
    room_type           text NOT NULL CHECK (room_type IN ('living', 'dining', 'bedroom')),
    length_cm           integer NOT NULL CHECK (length_cm BETWEEN 200 AND 1200),
    width_cm            integer NOT NULL CHECK (width_cm BETWEEN 200 AND 1200),
    height_cm           integer NOT NULL CHECK (height_cm BETWEEN 200 AND 400),
    reference_image_key text CHECK (reference_image_key IS NULL OR char_length(reference_image_key) <= 100),
    scene_json          jsonb NOT NULL,
    created_at          timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE quotations (
    id               uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    reference_number bigint GENERATED ALWAYS AS IDENTITY (START WITH 1001) UNIQUE,
    customer_id      uuid NOT NULL REFERENCES customers (id) ON DELETE RESTRICT,
    room_design_id   uuid REFERENCES room_designs (id) ON DELETE SET NULL,
    status           text NOT NULL DEFAULT 'new'
        CHECK (status IN ('new', 'reviewing', 'sent', 'approved', 'rejected', 'cancelled')),
    subtotal         numeric(12, 2) NOT NULL CHECK (subtotal >= 0),
    discount         numeric(12, 2) NOT NULL DEFAULT 0 CHECK (discount >= 0),
    total            numeric(12, 2) NOT NULL CHECK (total >= 0),
    notes            text NOT NULL DEFAULT '' CHECK (char_length(notes) <= 1000),
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX quotations_status_idx ON quotations (status, created_at DESC);
CREATE INDEX quotations_created_idx ON quotations (created_at DESC);
CREATE TRIGGER quotations_updated_at BEFORE UPDATE ON quotations
    FOR EACH ROW EXECUTE FUNCTION set_updated_at();

-- Snapshots: la propuesta no cambia aunque el producto se edite o se desactive.
-- product_id RESTRICT: un producto cotizado no se borra (se desactiva).
CREATE TABLE quotation_items (
    id                     uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    quotation_id           uuid NOT NULL REFERENCES quotations (id) ON DELETE CASCADE,
    product_id             uuid REFERENCES products (id) ON DELETE RESTRICT,
    product_name_snapshot  text NOT NULL,
    sku_snapshot           text NOT NULL,
    unit_price_snapshot    numeric(12, 2) NOT NULL CHECK (unit_price_snapshot >= 0),
    quantity               integer NOT NULL CHECK (quantity BETWEEN 1 AND 99),
    dimensions_snapshot    jsonb NOT NULL
);
CREATE INDEX quotation_items_quotation_idx ON quotation_items (quotation_id);
