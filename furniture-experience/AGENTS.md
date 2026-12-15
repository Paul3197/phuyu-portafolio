<!-- bmad:context -->
<!-- Verificado 2026-12-14; repositorio sin commits. Gestionado por bmad-project-context: lo que edites dentro de este bloque se reemplaza al refrescar. -->

## furniture-experience

Demo comercial para mueblerías (marca ficticia NÓRDICA CASA): catálogo → diseñador 3D → cotización → panel admin.
Angular + Tailwind + Three.js; Rust + Axum + SQLx + PostgreSQL; monolito modular, sin microservicios.
Especificación: `docs/Especificaciones_Demo_Furniture_Experience_PHUYU.pdf`.

## Política

- Implementa solo el hito pedido (PDF §13); no avances si no compila.
- Pide confirmación antes de cambiar la arquitectura.
- Fuera de alcance: multiempresa, pagos, facturación SUNAT, AR, IA de imágenes y medición desde fotos.
- No prometas precisión arquitectónica: la vista 3D es aproximada.
- Autorización en el backend en cada endpoint admin; sin registro público de administradores.
- Sesión en cookie HttpOnly con SameSite (Secure en producción) y CSRF en operaciones mutables; no guardes tokens en localStorage. Contraseñas con Argon2id.
- Rate limit en login y en creación de cotizaciones.
- Archivos subidos: fuera del directorio público, nombre aleatorio, límite de tamaño y firma real verificada.
- Sin secretos en código, logs ni commits; usa `.env` (ignorado) y `.env.example`.
- Fotos, marcas y modelos 3D solo con licencia compatible; si falta un GLB, usa un placeholder geométrico.

## Dónde está cada cosa

- Estructura prevista: `apps/web/` (Angular), `services/api/` (Rust), `infra/`.
- Antes de crear endpoints, tablas o pantallas, lee PDF §5–8 y §10.

## Ejecutar y verificar

- TODO: comandos de arranque (Angular, cargo, Docker Compose); aún no existen.
- Al cerrar un hito: formatter, linter, build y tests (en Rust: `cargo fmt --check`, `cargo clippy`, `cargo test`). No declares aprobado lo que no ejecutaste.
- Actualiza `docs/STATUS.md` y `README.md` al cerrar cada hito.
- Prueba autorización, movimientos de stock, cotización y snapshots.

## Convenciones

- Dinero en NUMERIC/DECIMAL, nunca float. Dimensiones en cm; convierte a unidades Three.js solo en el frontend.
- UUID como IDs; timestamps en UTC.
- El stock cambia solo mediante un `inventory_movement`, en la misma transacción.
- Crear una cotización no descuenta stock; sus ítems guardan snapshot de nombre, SKU, precio y dimensiones.
- No borres productos cotizados; desactívalos.
- Nunca deformes un modelo 3D para que quepa; la escala sale de las dimensiones del producto.
- La cotización debe funcionar aunque fallen WebGL o un GLB.
- Las reglas de negocio viven en el backend; no las dupliques en Angular.
- Cambios de esquema solo con migraciones versionadas.

<!-- /bmad:context -->
