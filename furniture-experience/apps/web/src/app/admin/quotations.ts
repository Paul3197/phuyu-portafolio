import { DatePipe } from '@angular/common';
import { Component, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { AdminApi } from '../core/admin-api.service';
import { DesignApi } from '../core/design-api.service';
import { describeError } from '../core/errors';
import {
  QuotationDetail,
  QuotationStatus,
  QuotationSummary,
  ROOM_TYPE_LABEL,
  STATUS_LABEL,
  STATUS_ORDER,
} from '../core/quote.models';
import { PricePipe } from '../shared/price.pipe';
import { EmptyState, ErrorState, Loading } from '../shared/state';

const PER_PAGE = 20;

@Component({
  selector: 'app-admin-quotations',
  imports: [FormsModule, RouterLink, DatePipe, PricePipe, Loading, ErrorState, EmptyState],
  template: `
    <h1 class="mb-4 font-display text-3xl">Cotizaciones</h1>

    <form class="mb-4 flex flex-wrap items-end gap-3 text-sm" (submit)="$event.preventDefault()">
      <label class="flex flex-col"
        >Estado
        <select
          name="status"
          class="rounded border border-brand-300 px-2 py-1"
          [ngModel]="status()"
          (ngModelChange)="setStatus($event)"
        >
          <option value="">Todos</option>
          @for (s of statuses; track s) {
            <option [value]="s">{{ label(s) }}</option>
          }
        </select>
      </label>
      <label class="flex flex-col"
        >Buscar (cliente, teléfono o referencia)
        <input
          name="q"
          type="search"
          class="w-64 rounded border border-brand-300 px-2 py-1"
          [ngModel]="q()"
          (ngModelChange)="q.set($event)"
        />
      </label>
      <button
        type="button"
        class="rounded-full border border-brand-300 px-4 py-1"
        (click)="search()"
      >
        Buscar
      </button>
    </form>

    <div class="grid gap-6 lg:grid-cols-[1fr_26rem]">
      <section aria-label="Bandeja de cotizaciones" class="min-w-0">
        @if (loading()) {
          <app-loading />
        } @else if (error()) {
          <app-error (retry)="load()" />
        } @else if (rows().length === 0) {
          <app-empty message="No hay cotizaciones con esos filtros." />
        } @else {
          <div class="overflow-x-auto rounded-lg border border-brand-100 bg-white">
            <table class="w-full text-left text-sm">
              <caption class="sr-only">
                Solicitudes de cotización
              </caption>
              <thead class="border-b border-brand-100 text-xs uppercase text-brand-600">
                <tr>
                  <th scope="col" class="px-3 py-2">Referencia</th>
                  <th scope="col" class="px-3 py-2">Cliente</th>
                  <th scope="col" class="px-3 py-2">Estado</th>
                  <th scope="col" class="px-3 py-2 text-right">Total ref.</th>
                  <th scope="col" class="px-3 py-2">Fecha</th>
                </tr>
              </thead>
              <tbody>
                @for (r of rows(); track r.id) {
                  <tr
                    class="border-b border-brand-100 last:border-0"
                    [class.bg-brand-100]="r.id === selectedId()"
                  >
                    <td class="px-3 py-2">
                      <button
                        type="button"
                        class="font-medium underline"
                        [attr.aria-label]="'Abrir cotización ' + r.reference"
                        (click)="open(r.id)"
                      >
                        {{ r.reference }}
                      </button>
                    </td>
                    <td class="px-3 py-2">
                      {{ r.customer_name }}
                      <span class="block text-xs text-brand-600">{{ r.customer_phone }}</span>
                    </td>
                    <td class="px-3 py-2">{{ label(r.status) }}</td>
                    <td class="px-3 py-2 text-right">{{ r.total | price }}</td>
                    <td class="px-3 py-2">{{ r.created_at | date: 'short' }}</td>
                  </tr>
                }
              </tbody>
            </table>
          </div>
          <div class="mt-3 flex items-center justify-between text-sm">
            <span>{{ total() }} resultado(s)</span>
            <span class="flex items-center gap-2">
              <button
                type="button"
                class="rounded-full border border-brand-300 px-3 py-1 disabled:opacity-50"
                [disabled]="page() <= 1"
                (click)="goTo(page() - 1)"
              >
                Anterior
              </button>
              Página {{ page() }}
              <button
                type="button"
                class="rounded-full border border-brand-300 px-3 py-1 disabled:opacity-50"
                [disabled]="page() * perPage >= total()"
                (click)="goTo(page() + 1)"
              >
                Siguiente
              </button>
            </span>
          </div>
        }
      </section>

      <aside
        aria-label="Detalle de cotización"
        class="min-w-0 rounded-lg border border-brand-100 bg-white p-4 text-sm"
      >
        @if (detailLoading()) {
          <app-loading />
        } @else if (detailError()) {
          <app-error [message]="detailError()" (retry)="reloadDetail()" />
        } @else if (detail(); as d) {
          <h2 class="font-display text-xl">{{ d.reference }}</h2>
          <p class="mb-3 text-xs text-brand-600">
            Creada {{ d.created_at | date: 'medium' }} · Estado:
            <strong>{{ label(d.status) }}</strong>
          </p>

          <h3 class="font-medium">Cliente</h3>
          <p>{{ d.customer.name }}</p>
          <p>{{ d.customer.phone }}</p>
          @if (d.customer.email) {
            <p>{{ d.customer.email }}</p>
          }
          @if (d.notes) {
            <p class="mt-2 rounded bg-brand-50 p-2 text-xs">{{ d.notes }}</p>
          }

          <h3 class="mt-4 font-medium">Productos (snapshot al cotizar)</h3>
          <ul class="divide-y divide-brand-100">
            @for (i of d.items; track $index) {
              <li class="py-2">
                <p>{{ i.quantity }} × {{ i.product_name }}</p>
                <p class="text-xs text-brand-600">
                  SKU {{ i.sku }} · {{ i.dimensions.width_cm }}×{{ i.dimensions.depth_cm }}×{{
                    i.dimensions.height_cm
                  }}
                  cm · {{ i.unit_price | price }} c/u = {{ i.line_total | price }}
                </p>
              </li>
            }
          </ul>
          <p class="mt-2 text-right">
            Total referencial: <strong>{{ d.total | price }}</strong>
          </p>

          @if (d.design; as g) {
            <h3 class="mt-4 font-medium">Diseño asociado</h3>
            <p class="text-xs">
              {{ roomLabel(g.room_type) }} · {{ g.length_cm }}×{{ g.width_cm }}×{{ g.height_cm }} cm
              · {{ g.furniture_count }} mueble(s). Posiciones aproximadas.
            </p>
            @if (g.has_reference_image) {
              <a [href]="images.referenceImageUrl(g.id)" target="_blank" rel="noopener">
                <img
                  [src]="images.referenceImageUrl(g.id)"
                  alt="Foto de referencia del cliente"
                  class="mt-2 max-h-40 rounded border border-brand-100"
                />
              </a>
            }
          }

          <a
            [routerLink]="['/admin/cotizaciones', d.id, 'imprimir']"
            class="mt-4 inline-block rounded-full border border-brand-300 px-3 py-1 text-xs"
            >Vista imprimible / PDF</a
          >

          <h3 class="mt-4 font-medium">Cambiar estado</h3>
          @if (d.allowed_transitions.length === 0) {
            <p class="text-xs text-brand-600">Estado final: no admite más cambios.</p>
          } @else {
            <div class="mt-1 flex flex-wrap gap-2">
              @for (t of d.allowed_transitions; track t) {
                <button
                  type="button"
                  class="rounded-full border border-brand-300 px-3 py-1 text-xs disabled:opacity-50"
                  [disabled]="updating()"
                  (click)="changeStatus(d, t)"
                >
                  Pasar a «{{ label(t) }}»
                </button>
              }
            </div>
          }
          @if (message()) {
            <p role="status" class="mt-2 text-xs">{{ message() }}</p>
          }
        } @else {
          <p class="text-brand-600">Selecciona una cotización para ver su detalle.</p>
        }
      </aside>
    </div>
  `,
})
export class AdminQuotations {
  private readonly api = inject(AdminApi);
  protected readonly images = inject(DesignApi);
  private readonly route = inject(ActivatedRoute);

  protected readonly statuses = STATUS_ORDER;
  protected readonly perPage = PER_PAGE;

  protected readonly status = signal('');
  protected readonly q = signal('');
  protected readonly page = signal(1);
  protected readonly total = signal(0);
  protected readonly rows = signal<QuotationSummary[]>([]);
  protected readonly loading = signal(true);
  protected readonly error = signal(false);

  protected readonly selectedId = signal<string | null>(null);
  protected readonly detail = signal<QuotationDetail | null>(null);
  protected readonly detailLoading = signal(false);
  protected readonly detailError = signal('');
  protected readonly updating = signal(false);
  protected readonly message = signal('');

  constructor() {
    const initial = this.route.snapshot.queryParamMap.get('estado');
    if (initial && (STATUS_ORDER as string[]).includes(initial)) this.status.set(initial);
    this.load();
  }

  protected label(s: string): string {
    return STATUS_LABEL[s as QuotationStatus] ?? s;
  }

  protected roomLabel(t: keyof typeof ROOM_TYPE_LABEL): string {
    return ROOM_TYPE_LABEL[t] ?? t;
  }

  protected setStatus(value: string): void {
    this.status.set(value);
    this.page.set(1);
    this.load();
  }

  protected search(): void {
    this.page.set(1);
    this.load();
  }

  protected goTo(page: number): void {
    this.page.set(page);
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(false);
    this.api
      .quotations({
        status: this.status(),
        q: this.q().trim(),
        page: this.page(),
        per_page: PER_PAGE,
      })
      .subscribe({
        next: (p) => {
          this.rows.set(p.items);
          this.total.set(p.total);
          this.loading.set(false);
        },
        error: () => {
          this.error.set(true);
          this.loading.set(false);
        },
      });
  }

  protected open(id: string): void {
    this.selectedId.set(id);
    this.message.set('');
    this.fetchDetail(id);
  }

  protected reloadDetail(): void {
    const id = this.selectedId();
    if (id) this.fetchDetail(id);
  }

  private fetchDetail(id: string): void {
    this.detailLoading.set(true);
    this.detailError.set('');
    this.api.quotation(id).subscribe({
      next: (d) => {
        this.detail.set(d);
        this.detailLoading.set(false);
      },
      error: (e: unknown) => {
        this.detail.set(null);
        this.detailError.set(describeError(e, 'No se pudo cargar el detalle.'));
        this.detailLoading.set(false);
      },
    });
  }

  protected changeStatus(d: QuotationDetail, next: QuotationStatus): void {
    this.updating.set(true);
    this.message.set('');
    this.api.setQuotationStatus(d.id, next).subscribe({
      next: (updated) => {
        this.detail.set(updated);
        this.updating.set(false);
        this.message.set(`Estado actualizado a «${this.label(updated.status)}».`);
        this.rows.update((rows) =>
          rows.map((r) => (r.id === updated.id ? { ...r, status: updated.status } : r)),
        );
      },
      error: (e: unknown) => {
        this.updating.set(false);
        this.message.set(describeError(e, 'No se pudo cambiar el estado.'));
        this.reloadDetail();
      },
    });
  }
}
