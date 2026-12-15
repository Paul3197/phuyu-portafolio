import { DatePipe } from '@angular/common';
import { Component, inject, signal } from '@angular/core';
import { ActivatedRoute, RouterLink } from '@angular/router';
import { AdminApi } from '../core/admin-api.service';
import { QuotationDetail, STATUS_LABEL } from '../core/quote.models';
import { PricePipe } from '../shared/price.pipe';
import { ErrorState, Loading } from '../shared/state';

@Component({
  selector: 'app-admin-quotation-print',
  imports: [DatePipe, PricePipe, RouterLink, Loading, ErrorState],
  template: `
    <div class="mb-4 flex gap-3 text-sm print:hidden">
      <a routerLink="/admin/cotizaciones" class="rounded-full border border-brand-300 px-4 py-1"
        >← Volver</a
      >
      <button
        type="button"
        class="rounded-full bg-brand-900 px-4 py-1 text-white disabled:opacity-50"
        [disabled]="!d()"
        (click)="print()"
      >
        Imprimir / guardar como PDF
      </button>
    </div>

    @if (loading()) {
      <app-loading />
    } @else if (error()) {
      <app-error (retry)="load()" />
    } @else if (d(); as q) {
      <article class="mx-auto max-w-3xl bg-white p-8 text-sm print:p-0">
        <header class="mb-6 flex items-start justify-between border-b border-brand-300 pb-4">
          <div>
            <p class="font-display text-2xl tracking-[0.25em]">NÓRDICA CASA</p>
            <p class="text-xs text-brand-600">Marca ficticia de demostración</p>
          </div>
          <div class="text-right">
            <h1 class="font-display text-xl">Cotización {{ q.reference }}</h1>
            <p>{{ q.created_at | date: 'dd/MM/yyyy' }} · {{ statusLabel(q.status) }}</p>
          </div>
        </header>

        <section class="mb-6" aria-label="Cliente">
          <h2 class="font-medium">Cliente</h2>
          <p>{{ q.customer.name }} · {{ q.customer.phone }}</p>
          @if (q.customer.email) {
            <p>{{ q.customer.email }}</p>
          }
        </section>

        <table class="w-full text-left">
          <thead class="border-b border-brand-300 text-xs uppercase">
            <tr>
              <th scope="col" class="py-2">Producto</th>
              <th scope="col" class="py-2 text-right">Cant.</th>
              <th scope="col" class="py-2 text-right">P. unitario</th>
              <th scope="col" class="py-2 text-right">Subtotal</th>
            </tr>
          </thead>
          <tbody>
            @for (i of q.items; track $index) {
              <tr class="border-b border-brand-100">
                <td class="py-2">
                  {{ i.product_name }}
                  <span class="block text-xs text-brand-600"
                    >SKU {{ i.sku }} · {{ i.dimensions.width_cm }}×{{ i.dimensions.depth_cm }}×{{
                      i.dimensions.height_cm
                    }}
                    cm</span
                  >
                </td>
                <td class="py-2 text-right">{{ i.quantity }}</td>
                <td class="py-2 text-right">{{ i.unit_price | price }}</td>
                <td class="py-2 text-right">{{ i.line_total | price }}</td>
              </tr>
            }
          </tbody>
          <tfoot>
            <tr>
              <th scope="row" colspan="3" class="py-2 text-right">Total referencial</th>
              <td class="py-2 text-right font-semibold">{{ q.total | price }}</td>
            </tr>
          </tfoot>
        </table>

        @if (q.notes) {
          <p class="mt-4 text-xs">Notas: {{ q.notes }}</p>
        }
        <p class="mt-8 text-xs text-brand-600">
          Documento referencial, no es un comprobante de pago. Precios y disponibilidad sujetos a
          confirmación. Las medidas son del producto; la vista 3D del diseño es aproximada.
        </p>
      </article>
    }
  `,
})
export class AdminQuotationPrint {
  private readonly api = inject(AdminApi);
  private readonly id = inject(ActivatedRoute).snapshot.paramMap.get('id') ?? '';

  protected readonly d = signal<QuotationDetail | null>(null);
  protected readonly loading = signal(true);
  protected readonly error = signal(false);

  constructor() {
    this.load();
  }

  protected statusLabel(s: string): string {
    return STATUS_LABEL[s as keyof typeof STATUS_LABEL] ?? s;
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(false);
    this.api.quotation(this.id).subscribe({
      next: (q) => {
        this.d.set(q);
        this.loading.set(false);
      },
      error: () => {
        this.error.set(true);
        this.loading.set(false);
      },
    });
  }

  protected print(): void {
    window.print();
  }
}
