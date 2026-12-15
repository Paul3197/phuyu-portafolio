# Guion de demostración (3 minutos)

Preparación (antes de la reunión): BD y API en marcha, `cargo run -- seed` (catálogo + 3 cotizaciones de ejemplo), administrador creado, `npm start`. Deja abiertas dos pestañas: sitio público y `/admin/login`.

1. **Home y catálogo (0:00–0:40).** `/` → «Catálogo»: filtra por categoría, abre «Sofá Oslo». Mostrar medidas reales y «Cotizar».
2. **Diseñador 3D (0:40–1:40).** `/disenador`: define la habitación (p. ej. 5×4 m), agrega sofá, sillón y mesa de centro, arrastra y rota. Mostrar el aviso al sacar un mueble de la habitación. Decir: la vista es aproximada; los modelos son placeholders hasta tener GLB con licencia. Guardar el diseño.
3. **Cotización (1:40–2:10).** «Solicitar cotización» → datos del cliente (opcional: foto de referencia) → enviar. Se obtiene la referencia `NC-xxxx`. No descuenta stock.
4. **Panel admin (2:10–3:00).** Login → Panel (cotizaciones nuevas, stock bajo) → Cotizaciones: abrir la nueva y las de ejemplo, cambiar estado (solo transiciones válidas), «Vista imprimible / PDF». Inventario: registrar un movimiento y ver el stock cambiar solo por movimiento.

Plan B si falla WebGL: el diseñador ofrece vista 2D y lista; el flujo de cotización sigue funcionando.

## Limitaciones conocidas
- Sin GLB ni fotos reales: siluetas y cajas placeholder.
- Vista 3D aproximada; no es precisión arquitectónica.
- Rate limits en memoria (un solo proceso). Almacenamiento de archivos local.
- Sin pagos, facturación, multiempresa, AR ni IA de imágenes (fuera de alcance).
- Sin pruebas E2E ni prueba manual automatizada en navegador; `npm audit` con avisos pendientes.
- El PDF se genera con la impresión del navegador («Guardar como PDF»).
