import { DatePipe } from '@angular/common';
import { Component, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { AdminApi } from '../core/admin-api.service';
import { Dashboard } from '../core/admin.models';
import { ErrorState, Loading } from '../shared/state';

@Component({
  selector: 'app-admin-dashboard',
  imports: [RouterLink, DatePipe, Loading, ErrorState],
  template: `
    <h1 class="mb-6 font-display text-3xl">Panel</h1>
    @if (loading()) {
      <app-loading />
    } @else if (error()) {
      <app-error (retry)="load()" />
    } @else if (data(); as d) {
      <div class="mb-8 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        @for (card of cards(d); track card.label) {
          <a
            [routerLink]="card.link"
            [queryParams]="card.query"
            class="rounded-lg border border-brand-100 bg-white p-4 hover:border-brand-300"
          >
            <p class="text-sm text-brand-600">{{ card.label }}</p>
            <p class="font-display text-3xl">{{ card.value }}</p>
          </a>
        }
      </div>
      <h2 class="mb-3 font-display text-xl">Últimos movimientos</h2>
      @if (d.recent_movements.length === 0) {
        <p class="text-brand-600">Aún no hay movimientos.</p>
      } @else {
        <ul class="divide-y divide-brand-100 rounded-lg border border-brand-100 bg-white text-sm">
          @for (m of d.recent_movements; track m.id) {
            <li class="flex flex-wrap justify-between gap-2 px-4 py-2">
              <span>{{ m.product_name }} ({{ m.sku }}) — {{ m.reason }}</span>
              <span>
                {{ m.quantity_delta > 0 ? '+' : '' }}{{ m.quantity_delta }} → {{ m.stock_after }} ·
                {{ m.created_at | date: 'short' }}
              </span>
            </li>
          }
        </ul>
      }
    }
  `,
})
export class AdminDashboard {
  private readonly api = inject(AdminApi);
  protected readonly data = signal<Dashboard | null>(null);
  protected readonly loading = signal(true);
  protected readonly error = signal(false);

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(false);
    this.api.dashboard().subscribe({
      next: (d) => {
        this.data.set(d);
        this.loading.set(false);
      },
      error: () => {
        this.error.set(true);
        this.loading.set(false);
      },
    });
  }

  protected cards(d: Dashboard) {
    return [
      { label: 'Productos', value: d.products_total, link: '/admin/productos', query: {} },
      { label: 'Activos', value: d.products_active, link: '/admin/productos', query: {} },
      {
        label: 'Bajo mínimo',
        value: d.low_stock,
        link: '/admin/inventario',
        query: { bajo: 'true' },
      },
      { label: 'Sin stock', value: d.out_of_stock, link: '/admin/inventario', query: {} },
      {
        label: 'Cotizaciones nuevas',
        value: d.quotations_new,
        link: '/admin/cotizaciones',
        query: { estado: 'new' },
      },
    ];
  }
}
