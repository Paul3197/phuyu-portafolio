# Furniture Experience Platform

Demo comercial para mueblerías. Especificación en `docs/`, estado en `docs/STATUS.md`.

## Requisitos

- Node `^22.12` (Angular 21), Rust stable (probado con 1.94).
- PostgreSQL 17 instalado en `C:\Program Files\PostgreSQL\17`, o Docker.

## Arranque (PowerShell, desde la raíz)

1. Base de datos, puerto 5433:

       powershell -ExecutionPolicy Bypass -File infra\postgres\dev.ps1 start

   La primera vez crea `.env` con una clave aleatoria y un clúster propio en `infra/postgres/data`.
   Para detenerlo, usa `stop`.

   Con Docker: copia `.env.example` a `.env`, cambia la clave y, desde `infra/`,
   `docker compose --env-file ../.env up -d` (no probado).

2. API, en http://127.0.0.1:3000:

       cd services\api
       cargo run

   Al arrancar aplica las migraciones de `services/api/migrations/`. Comprobación:
   `curl http://127.0.0.1:3000/health` → `{"status":"ok"}`. Variables: `DATABASE_URL`
   (obligatoria), `API_PORT` (3000), `RUST_LOG` (`info`) y `COOKIE_SECURE` (por defecto
   la cookie de sesión lleva `Secure`; `false` solo para probar por HTTP fuera de localhost).

   Datos demo (idempotente): `cargo run -- seed` (catálogo y 3 cotizaciones de ejemplo; los clientes demo usan correos `*.demo.test`). Catálogo: `GET /api/products`,
   `GET /api/products/sofa-oslo`, `GET /api/categories`.

   Administrador (no hay registro público; clave de 12 a 200 caracteres, elígela tú y
   no la subas a Git). Crea o actualiza el usuario y cierra sus sesiones abiertas:

       $env:ADMIN_EMAIL = "admin@example.test"; $env:ADMIN_PASSWORD = "<tu clave>"
       cargo run -- create-admin

   Antes de cualquier despliegue público, cambia esta clave y no uses la de desarrollo.
   Sesión: cookie `nc_session` HttpOnly + SameSite=Strict, 8 h; CSRF con cabecera
   `X-CSRF-Token` (se obtiene en `POST /api/auth/login` o `GET /api/auth/me`).
   Límite de login: 5 fallos por correo y 20 por IP cada 15 min (en memoria, un solo proceso).

   Diseños y cotizaciones (públicos): `POST /api/designs`, `GET /api/designs/{id}`,
   `PUT /api/designs/{id}/reference-image` (cuerpo binario JPEG/PNG/WebP, máx. 5 MB, firma
   verificada), `POST /api/quotations`. Admin: `GET /api/admin/quotations[/{id}]` y
   `PATCH /api/admin/quotations/{id}/status`. Las fotos se guardan con nombre aleatorio en
   `UPLOAD_DIR` (por defecto `storage/uploads`, fuera del directorio público, ignorado por Git).
   Límites por IP cada 15 min: 10 cotizaciones y 60 operaciones de diseño (en memoria).

3. Web, en http://localhost:4200 (administración en `/admin/login`):

       cd apps\web
       npm ci
       npm start

   `npm start` redirige `/api` a la API en el puerto 3000 (`proxy.conf.json`); arranca antes la BD y la API, y ejecuta `cargo run -- seed` para ver productos.

## Demo

Guion de 3 minutos y limitaciones conocidas: `docs/DEMO.md`. La vista imprimible de cada cotización está en `/admin/cotizaciones` → «Vista imprimible / PDF».

## Verificación

    cd services\api; cargo fmt --check; cargo clippy --all-targets -- -D warnings; cargo test
    cd apps\web; npx prettier --check "src/**/*.{ts,html,css}"; npx ng build; npx ng test --watch=false

No hay linter configurado en Angular. Las pruebas de integración de la API necesitan
PostgreSQL en marcha (paso 1): crean y borran bases temporales.
