-- Autenticación de administración e inventario (Hito 4).
CREATE TABLE users (
    id            uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    email         text NOT NULL CHECK (char_length(email) BETWEEN 3 AND 254),
    password_hash text NOT NULL,
    role          text NOT NULL DEFAULT 'admin' CHECK (role IN ('admin')),
    is_active     boolean NOT NULL DEFAULT true,
    created_at    timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX users_email_key ON users (lower(email));

-- Solo se guarda el hash SHA-256 del token de sesión; el token viaja en cookie HttpOnly.
CREATE TABLE sessions (
    token_hash bytea PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    csrf_token text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL
);
CREATE INDEX sessions_user_idx ON sessions (user_id);
CREATE INDEX sessions_expires_idx ON sessions (expires_at);

-- quantity_delta: positivo = entrada, negativo = salida; el ajuste guarda la diferencia.
CREATE TABLE inventory_movements (
    id             uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    product_id     uuid NOT NULL REFERENCES products (id) ON DELETE RESTRICT,
    movement_type  text NOT NULL CHECK (movement_type IN ('in', 'out', 'adjustment')),
    quantity_delta integer NOT NULL CHECK (quantity_delta <> 0),
    stock_after    integer NOT NULL CHECK (stock_after >= 0),
    reason         text NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 200),
    reference      text CHECK (reference IS NULL OR char_length(reference) <= 100),
    created_by     uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    CHECK ((movement_type = 'in' AND quantity_delta > 0)
        OR (movement_type = 'out' AND quantity_delta < 0)
        OR movement_type = 'adjustment')
);
CREATE INDEX inventory_movements_product_idx ON inventory_movements (product_id, created_at DESC);
CREATE INDEX inventory_movements_created_idx ON inventory_movements (created_at DESC);

-- El stock previo (el Hito 2 escribía stock_quantity directo) queda respaldado por un movimiento de apertura.
INSERT INTO inventory_movements (product_id, movement_type, quantity_delta, stock_after, reason, reference)
SELECT id, 'in', stock_quantity, stock_quantity, 'Stock de apertura', 'opening'
FROM products WHERE stock_quantity > 0;
