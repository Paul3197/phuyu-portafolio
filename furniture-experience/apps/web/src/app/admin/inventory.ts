import { DatePipe } from '@angular/common';
import { Component, effect, inject, input, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { Router } from '@angular/router';
import { AdminApi } from '../core/admin-api.service';
import { Movement, MovementType, StockItem } from '../core/admin.models';
import { Page } from '../core/catalog.models';
import { describeError } from '../core/errors';
import { EmptyState, ErrorState, Loading } from '../shared/state';

const PER_PAGE = 15;
const FIELD = 'w-full rounded border border-brand-300 bg-white px-3 py-2 text-sm';
const TYPE_LABEL: Record<MovementType, string> = {
  in: 'Entrada',
  out: 'Salida',
  adjustment: 'Ajuste',
};

/** Existencias, alertas de mínimo y registro de movimientos (el stock solo cambia así). */
@Component({
  selector: 'app-admin-inventory',
  imports: [ReactiveFormsModule, DatePipe, Loading, ErrorState, EmptyState],
  template: `
    <h1 class="mb-4 font-display text-3xl">Inventario</h1>

    <form
      (submit)="search($event, box.value, low.checked)"
      class="mb-4 flex flex-wrap items-center gap-3"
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
      <label class="flex items-center gap-2 text-sm">
        <input #low type="checkbox" [checked]="bajo() === 'true'" /> Solo bajo mínimo
      </label>
      <button class="rounded-full bg-brand-900 px-5 py-2 text-sm text-white">Filtrar</button>
    </form>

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
              Existencias por producto
            </caption>
            <thead class="bg-brand-100 text-xs uppercase">
              <tr>
                <th scope="col" class="px-3 py-2">SKU</th>
                <th scope="col" class="px-3 py-2">Producto</th>
                <th scope="col" class="px-3 py-2">Stock</th>
                <th scope="col" class="px-3 py-2">Mínimo</th>
                <th scope="col" class="px-3 py-2">Alerta</th>
                <th scope="col" class="px-3 py-2"><span class="sr-only">Acciones</span></th>
              </tr>
            </thead>
            <tbody class="divide-y divide-brand-100">
              @for (p of r.items; track p.id) {
                <tr [class.bg-amber-50]="p.low_stock">
                  <td class="px-3 py-2">{{ p.sku }}</td>
                  <td class="px-3 py-2">{{ p.name }}{{ p.is_active ? '' : ' (inactivo)' }}</td>
                  <td class="px-3 py-2 font-medium">{{ p.stock_quantity }}</td>
                  <td class="px-3 py-2">{{ p.min_stock }}</td>
                  <td class="px-3 py-2">
                    @if (p.low_stock) {
                      <span class="font-medium text-amber-800">
                        {{ p.stock_quantity === 0 ? 'Sin stock' : 'Bajo mínimo' }}
                      </span>
                    }
                  </td>
                  <td class="px-3 py-2 text-right">
                    <button type="button" class="underline" (click)="select(p)">
                      Registrar movimiento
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
          <span>Página {{ r.page }} de {{ totalPages(r) }}</span>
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

    @if (selected(); as s) {
      <section
        class="mt-8 max-w-2xl rounded-lg border border-brand-300 bg-white p-4"
        aria-labelledby="mov-title"
      >
        <h2 id="mov-title" class="mb-1 font-display text-xl">Movimiento: {{ s.name }}</h2>
        <p class="mb-3 text-sm text-brand-600">Stock actual: {{ s.stock_quantity }}</p>
        <form
          [formGroup]="form"
          (ngSubmit)="submit(s)"
          class="grid gap-3 sm:grid-cols-2"
          novalidate
        >
          <div>
            <label for="mtype" class="mb-1 block text-sm">Tipo</label>
            <select id="mtype" formControlName="movement_type" [class]="field">
              <option value="in">Entrada</option>
              <option value="out">Salida</option>
              <option value="adjustment">Ajuste (stock contado)</option>
            </select>
          </div>
          <div>
            <label for="mqty" class="mb-1 block text-sm">
              {{
                form.controls.movement_type.value === 'adjustment' ? 'Stock contado' : 'Cantidad'
              }}
            </label>
            <input id="mqty" type="number" formControlName="quantity" [class]="field" />
          </div>
          <div class="sm:col-span-2">
            <label for="mreason" class="mb-1 block text-sm">Motivo</label>
            <input id="mreason" formControlName="reason" [class]="field" />
          </div>
          <div class="sm:col-span-2">
            <label for="mref" class="mb-1 block text-sm">Referencia (opcional)</label>
            <input id="mref" formControlName="reference" [class]="field" />
          </div>
          @if (formError()) {
            <p role="alert" class="text-sm text-red-700 sm:col-span-2">{{ formError() }}</p>
          }
          <div class="flex gap-3 sm:col-span-2">
            <button
              class="rounded-full bg-brand-900 px-5 py-2 text-sm text-white disabled:opacity-50"
              [disabled]="busy() || form.invalid"
            >
              {{ busy() ? 'Registrando…' : 'Registrar' }}
            </button>
            <button
              type="button"
              class="rounded-full border border-brand-300 px-5 py-2 text-sm"
              (click)="selected.set(null)"
            >
              Cancelar
            </button>
          </div>
        </form>
      </section>
    }
    @if (notice()) {
      <p role="status" class="mt-4 text-sm text-green-800">{{ notice() }}</p>
    }

    <h2 class="mb-3 mt-10 font-display text-xl">Movimientos recientes</h2>
    @if (movements().length === 0) {
      <p class="text-sm text-brand-600">Aún no hay movimientos.</p>
    } @else {
      <ul class="divide-y divide-brand-100 rounded-lg border border-brand-100 bg-white text-sm">
        @for (m of movements(); track m.id) {
          <li class="flex flex-wrap justify-between gap-2 px-4 py-2">
            <span>
              {{ label(m.movement_type) }} · {{ m.product_name }} ({{ m.sku }}) — {{ m.reason }}
              @if (m.reference) {
                [{{ m.reference }}]
              }
            </span>
            <span>
              {{ m.quantity_delta > 0 ? '+' : '' }}{{ m.quantity_delta }} → {{ m.stock_after }} ·
              {{ m.created_at | date: 'short' }} · {{ m.created_by_email ?? 'sistema' }}
            </span>
          </li>
        }
      </ul>
    }
  `,
})
export class AdminInventory {
  private readonly api = inject(AdminApi);
  private readonly router = inject(Router);

  readonly q = input<string>();
  readonly bajo = input<string>();
  readonly pagina = input<string>();

  protected readonly field = FIELD;
  protected readonly result = signal<Page<StockItem> | null>(null);
  protected readonly movements = signal<Movement[]>([]);
  protected readonly loading = signal(true);
  protected readonly error = signal(false);
  protected readonly selected = signal<StockItem | null>(null);
  protected readonly busy = signal(false);
  protected readonly formError = signal('');
  protected readonly notice = signal('');

  protected readonly form = inject(FormBuilder).nonNullable.group({
    movement_type: ['in' as MovementType],
    quantity: [1, [Validators.required, Validators.min(0)]],
    reason: ['', [Validators.required, Validators.maxLength(200)]],
    reference: ['', Validators.maxLength(100)],
  });

  constructor() {
    effect(() => {
      this.q();
      this.bajo();
      this.pagina();
      this.fetch();
    });
  }

  protected label(type: MovementType): string {
    return TYPE_LABEL[type];
  }

  protected fetch(): void {
    this.loading.set(true);
    this.error.set(false);
    this.api
      .stock({
        q: this.q(),
        low_stock: this.bajo() === 'true' ? true : undefined,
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
    this.api.movements({ per_page: 10 }).subscribe({ next: (m) => this.movements.set(m.items) });
  }

  protected select(item: StockItem): void {
    this.selected.set(item);
    this.formError.set('');
    this.notice.set('');
    this.form.reset({ movement_type: 'in', quantity: 1, reason: '', reference: '' });
  }

  protected submit(item: StockItem): void {
    if (this.form.invalid || this.busy()) return;
    this.busy.set(true);
    this.formError.set('');
    const { reference, ...rest } = this.form.getRawValue();
    this.api
      .createMovement({ product_id: item.id, ...rest, reference: reference.trim() || undefined })
      .subscribe({
        next: (m) => {
          this.busy.set(false);
          this.selected.set(null);
          this.notice.set(
            `Movimiento registrado: ${item.name} queda con ${m.stock_after} unidades.`,
          );
          this.fetch();
        },
        error: (e: unknown) => {
          this.busy.set(false);
          this.formError.set(describeError(e));
        },
      });
  }

  protected totalPages(r: Page<StockItem>): number {
    return Math.max(1, Math.ceil(r.total / r.per_page));
  }

  protected search(event: Event, q: string, low: boolean): void {
    event.preventDefault();
    this.go({ q: q.trim() || null, bajo: low ? 'true' : null, pagina: null });
  }

  protected go(params: Record<string, string | number | null>): void {
    void this.router.navigate([], { queryParams: params, queryParamsHandling: 'merge' });
  }
}
