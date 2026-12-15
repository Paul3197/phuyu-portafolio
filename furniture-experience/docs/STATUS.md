# Estado

## Hecho
- **H0–H1:** Angular 21 + Tailwind 4 (`apps/web`); Axum 0.8 + SQLx 0.9 (`services/api`); config, tracing, migraciones al arrancar, `/health`, errores JSON.
- **H2 catálogo:** categories/products/product_assets; API pública y admin; seed idempotente (4 categorías, 10 productos, 7 con GLB referenciado).
- **H3 web comercial:** `/`, `/catalogo`, `/catalogo/:slug` con API real y estados loading/error/empty.
- **H4 admin e inventario:** auth Argon2id, cookie `nc_session` HttpOnly/SameSite=Strict, CSRF `X-CSRF-Token`, rate limit de login; stock solo vía `inventory_movements` (transacción, `FOR UPDATE`). Web `/admin/*`.
- **H5 diseñador 3D:** `/disenador` (`apps/web/src/app/designer/`). `RoomViewer` (Three.js, dispose completo); reglas puras en `design.model.ts` (cm, bounding box rotado, límites 2–12 m / 2–4 m). Habitación configurable, orbit, arrastre X/Z por raycast, rotación 15°, eliminar, ficha, aviso fuera de habitación, vista superior, reset con confirmación, fallback 2D + lista sin WebGL. GLB: intenta `/<storage_key>` y cae a caja placeholder; escala uniforme, sin deformar.
- **H5 verificado:** prettier, `ng build`, `ng test` (12) OK.
- **H6 diseños y cotizaciones:** migración 0004 (customers, room_designs, quotations con `reference_number` → `NC-1001`, quotation_items con snapshots). API pública: `POST/GET /api/designs`, `PUT/GET /api/designs/{id}/reference-image` (cuerpo binario, firma real, 5 MB, nombre aleatorio en `UPLOAD_DIR`), `POST /api/quotations` (el servidor fija precios/nombres/SKU/dimensiones; no toca stock; respuesta sin datos personales). Admin: bandeja filtrable, detalle y `PATCH .../status` con transiciones validadas en backend (`allowed_transitions`). Rate limit por IP (10 cotizaciones, 60 operaciones de diseño / 15 min). Dashboard con `quotations_new`. Web: `/cotizacion` (formulario reactivo, selección en sessionStorage, funciona sin WebGL), diseñador con guardar/recuperar (`?design=id`), foto de referencia y «Solicitar cotización», CTA en ficha de producto, `/admin/cotizaciones`.
- **Verificado al cerrar H6:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (20 unitarias + 16 + 7 + 3 + 7 integración) OK; prettier, `ng build`, `ng test` (15) OK.
- **H7 pulido (implementado, falta `/cerrar`):** `seed::run_demo_quotations` (3 cotizaciones de ejemplo idempotentes, clientes `*.demo.test`, sin tocar stock; se ejecuta con `cargo run -- seed`); vista imprimible `/admin/cotizaciones/:id/imprimir` (`window.print`, cabecera/pie ocultos con `print:`); `docs/DEMO.md` (guion 3 min + limitaciones); README. Nueva prueba de idempotencia. cargo fmt/clippy/test, prettier, ng build, ng test (15) OK.

## Decisiones
- Angular 21 (22 exige Node >= 22.22.3). PostgreSQL propio en 5433; API en 3000. `apps/web/.npmrc` con `legacy-peer-deps`. Three.js 0.180.
- `GET /api/products/{id}` acepta UUID o slug. Precio como texto decimal.
- Sin `ADMIN_AUTH_DISABLED`: 401 sin sesión, 403 `csrf_invalid`. `COOKIE_SECURE=false` solo para HTTP fuera de localhost.
- Sin fotos con licencia: `ProductImage` usa URL o silueta SVG placeholder.
- Diseños públicos: el UUID es el enlace privado (sin cuenta); cada «Guardar» crea un diseño nuevo (inmutable). Respaldo en sessionStorage si falla la API.
- La foto de referencia se sirve por `GET /api/designs/{id}/reference-image` (UUID como capacidad, `nosniff`, CSP `default-src 'none'`). Interfaz de almacenamiento: `LocalStorage` (sin trait aún; sustituir al migrar a S3).
- Estados: new→reviewing|cancelled; reviewing→sent|rejected|cancelled; sent→approved|rejected|cancelled; approved→cancelled; rejected/cancelled finales.
- Peticiones con cuerpo mal formado se rechazan antes del límite por IP (solo cuentan las que llegan al handler).

## Pendiente
- **UI (admin y diseñador) sin probar en navegador.** Sin tests E2E.
- Subida de archivos (firma, tamaño, nombre aleatorio, fuera del webroot): el admin solo registra clave/URL. No hay GLB ni imágenes reales.
- Chunk del diseñador 610 kB (129 kB transferido) por Three.js.
- El PDF es la impresión del navegador; no se probó visualmente en navegador.
- Sin prueba manual en navegador del flujo diseñador → cotización → admin; sin E2E.
- `.env.example`: añadir `COOKIE_SECURE`, `ADMIN_EMAIL`, `ADMIN_PASSWORD`, `RUST_LOG`, `UPLOAD_DIR` (no editable desde Claude por regla de permisos).
- `npm audit` (15 avisos), linter Angular, apagado ordenado de la API. Sin commits todavía.

## Comandos
- BD: `powershell -ExecutionPolicy Bypass -File infra\postgres\dev.ps1 start` (o `stop`).
- API: `cd services\api; cargo run`. `cargo run -- seed`. `cargo run -- create-admin` (con ADMIN_EMAIL/ADMIN_PASSWORD).
- Web: `cd apps\web; npm ci; npm start`.
- Verificar API: `cargo fmt --check; cargo clippy --all-targets -- -D warnings; cargo test`.
- Verificar web: `npx prettier --check "src/**/*.{ts,html,css}"; npx ng build; npx ng test --watch=false`.

## Siguiente paso
`/cerrar` el hito 7 (revisión de seguridad básica y prueba manual en navegador pendientes).
