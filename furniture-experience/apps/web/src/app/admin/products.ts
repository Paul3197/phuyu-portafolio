import { Component, effect, inject, input, signal } from '@angular/core';
import { Router, RouterLink } from '@angular/router';
import { AdminApi } from '../core/admin-api.service';
import { AdminProduct, productToInput } from '../core/admin.models';
import { Page } from '../core/catalog.models';
import { describeError } from '../core/errors';
import { PricePipe } from '../shared/price.pipe';
import { EmptyState, ErrorState, Loading } from '../shared/state';

const PER_PAGE = 15;

/** Tabla de productos; filtros en la URL (?q=&estado=&pagina=). */
@Component({
  selector: 'app-admin-products',
  imports: [RouterLink, PricePipe, Loading, ErrorState, EmptyState],
  template: `
    <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
      <h1 class="font-display text-3xl">Productos</h1>
      <a
        routerLink="/admin/productos/nuevo"
        class="rounded-full bg-brand-900 px-5 py-2 text-sm text-white"
        >Nuevo producto</a
      >
    </div>

    <form
      (submit)="search($event, box.value, status.value)"
      class="mb-4 flex flex-wrap gap-2"
      role="search"
    >
      <label for="q" class="sr-only">Buscar por nombre o SKU</label>
      <input
        #box
        id="q"
        type="search"
        [value]="q() ?? ''"
        placeholder="Nombre o SKU…"
        class="rounded-full border border-brand-300 bg-white px-4 py-2 text-sm"
      />
      <label for="estado" class="sr-only">Estado</label>
      <select
        #status
        id="estado"
        class="rounded-full border border-brand-300 bg-white px-4 py-2 text-sm"
      >
        <option value="" [selected]="!estado()">Todos</option>
        <option value="activos" [selected]="estado() === 'activos'">Activos</option>
        <option value="inactivos" [selected]="estado() === 'inactivos'">Inactivos</option>
      </select>
      <button class="rounded-full bg-brand-900 px-5 py-2 text-sm text-white">Filtrar</button>
    </form>

    @if (message()) {
      <p role="status" class="mb-3 text-sm text-brand-600">{{ message() }}</p>
    }
    @if (loading()) {
      <app-loading />
    } @else if (error()) {
      <app-error (retry)="fetch()" />
    } @else if (result(); as r) {
      @if (r.items.length === 0) {
        <app-empty message="No hay productos con esos filtros." />
      } @else {
        <div class="overflow-x-auto rounded-lg border border-brand-100 bg-white">
          <table class="w-full text-left text-sm">
            <caption class="sr-only">
              Productos del catálogo
            </caption>
            <thead class="bg-brand-100 text-xs uppercase">
              <tr>
                <th scope="col" class="px-3 py-2">SKU</th>
                <th scope="col" class="px-3 py-2">Nombre</th>
                <th scope="col" class="px-3 py-2">Categoría</th>
                <th scope="col" class="px-3 py-2">Precio</th>
                <th scope="col" class="px-3 py-2">Stock</th>
                <th scope="col" class="px-3 py-2">Estado</th>
                <th scope="col" class="px-3 py-2"><span class="sr-only">Acciones</span></th>
              </tr>
            </thead>
            <tbody class="divide-y divide-brand-100">
              @for (p of r.items; track p.id) {
                <tr>
                  <td class="px-3 py-2">{{ p.sku }}</td>
                  <td class="px-3 py-2">{{ p.name }}</td>
                  <td class="px-3 py-2">{{ p.category.name }}</td>
                  <td class="px-3 py-2">{{ p.price | price }}</td>
                  <td class="px-3 py-2">{{ p.stock_quantity }}</td>
                  <td class="px-3 py-2">{{ p.is_active ? 'Activo' : 'Inactivo' }}</td>
                  <td class="space-x-3 px-3 py-2 text-right">
                    <a [routerLink]="['/admin/productos', p.id]" class="underline">Editar</a>
                    <button
                      type="button"
                      class="underline"
                      [disabled]="busyId() === p.id"
                      (click)="toggle(p)"
                    >
                      {{ p.is_active ? 'Desactivar' : 'Activar' }}
                    </button>
                  </td>
                </tr>
              }
            </tbody>
          </table>
        </div>
        <nav class="mt-4 flex items-center justify-center gap-4 text-sm" aria-label="Paginación">
          <button
            type="button"
            class="rounded-full border border-brand-300 px-4 py-1 disabled:opacity-40"
            [disabled]="r.page <= 1"
            (click)="go({ pagina: r.page - 1 })"
          >
            Anterior
          </button>
          <span>Página {{ r.page }} de {{ totalPages(r) }} · {{ r.total }} producto(s)</span>
          <button
            type="button"
            class="rounded-full border border-brand-300 px-4 py-1 disabled:opacity-40"
            [disabled]="r.page >= totalPages(r)"
            (click)="go({ pagina: r.page + 1 })"
          >
            Siguiente
          </button>
        </nav>
      }
    }
  `,
})
export class AdminProducts {
  private readonly api = inject(AdminApi);
  private readonly router = inject(Router);

  readonly q = input<string>();
  readonly estado = input<string>();
  readonly pagina = input<string>();

  protected readonly result = signal<Page<AdminProduct> | null>(null);
  protected readonly loading = signal(true);
  protected readonly error = signal(false);
  protected readonly message = signal('');
  protected readonly busyId = signal('');

  constructor() {
    effect(() => {
      this.q();
      this.estado();
      this.pagina();
      this.fetch();
    });
  }

  protected fetch(): void {
    this.loading.set(true);
    this.error.set(false);
    const estado = this.estado();
    this.api
      .products({
        q: this.q(),
        active: estado === 'activos' ? true : estado === 'inactivos' ? false : undefined,
        page: Number(this.pagina()) || 1,
        per_page: PER_PAGE,
      })
      .subscribe({
        next: (r) => {
          this.result.set(r);
          this.loading.set(false);
        },
        error: () => {
          this.error.set(true);
          this.loading.set(false);
        },
      });
  }

  protected toggle(product: AdminProduct): void {
    this.busyId.set(product.id);
    this.message.set('');
    this.api
      .updateProduct(product.id, productToInput(product, { is_active: !product.is_active }))
      .subscribe({
        next: () => {
          this.busyId.set('');
          this.message.set(`${product.name}: ${product.is_active ? 'desactivado' : 'activado'}.`);
          this.fetch();
        },
        error: (e: unknown) => {
          this.busyId.set('');
          this.message.set(describeError(e));
        },
      });
  }

  protected totalPages(r: Page<AdminProduct>): number {
    return Math.max(1, Math.ceil(r.total / r.per_page));
  }

  protected search(event: Event, q: string, estado: string): void {
    event.preventDefault();
    this.go({ q: q.trim() || null, estado: estado || null, pagina: null });
  }

  protected go(params: Record<string, string | number | null>): void {
    void this.router.navigate([], { queryParams: params, queryParamsHandling: 'merge' });
  }
}
