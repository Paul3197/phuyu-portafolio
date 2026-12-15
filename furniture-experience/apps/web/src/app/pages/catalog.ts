import { Component, effect, inject, input, signal } from '@angular/core';
import { Router } from '@angular/router';
import { CategoryRef, Page, Product } from '../core/catalog.models';
import { CatalogService } from '../core/catalog.service';
import { ProductCard } from '../shared/product-card';
import { EmptyState, ErrorState, Loading } from '../shared/state';

const PER_PAGE = 9;

/** Filtros en la URL (?categoria=&q=&pagina=) para poder compartir y volver atrás. */
@Component({
  selector: 'app-catalog',
  imports: [ProductCard, Loading, ErrorState, EmptyState],
  template: `
    <h1 class="mb-6 font-display text-3xl">Catálogo</h1>

    <div class="mb-6 flex flex-col gap-4 md:flex-row md:items-center md:justify-between">
      <div class="flex flex-wrap gap-2" role="group" aria-label="Categorías">
        <button type="button" [class]="chip(!categoria())" (click)="go({ categoria: null })">
          Todas
        </button>
        @for (c of categories(); track c.id) {
          <button
            type="button"
            [class]="chip(categoria() === c.slug)"
            [attr.aria-pressed]="categoria() === c.slug"
            (click)="go({ categoria: c.slug })"
          >
            {{ c.name }}
          </button>
        }
      </div>
      <form (submit)="search($event, box.value)" class="flex gap-2" role="search">
        <label for="q" class="sr-only">Buscar productos</label>
        <input
          #box
          id="q"
          type="search"
          [value]="q() ?? ''"
          placeholder="Buscar…"
          class="w-full rounded-full border border-brand-300 bg-white px-4 py-2 text-sm md:w-64"
        />
        <button class="rounded-full bg-brand-900 px-5 py-2 text-sm text-white">Buscar</button>
      </form>
    </div>

    @if (loading()) {
      <app-loading />
    } @else if (error()) {
      <app-error (retry)="fetch()" />
    } @else if (result(); as r) {
      @if (r.items.length === 0) {
        <app-empty message="No encontramos productos con esos filtros." />
      } @else {
        <p class="mb-4 text-sm text-brand-600" aria-live="polite">{{ r.total }} producto(s)</p>
        <div class="grid gap-6 sm:grid-cols-2 lg:grid-cols-3">
          @for (p of r.items; track p.id) {
            <app-product-card [product]="p" />
          }
        </div>
        @if (totalPages(r) > 1) {
          <nav class="mt-8 flex items-center justify-center gap-4 text-sm" aria-label="Paginación">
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
    }
  `,
})
export class Catalog {
  private readonly api = inject(CatalogService);
  private readonly router = inject(Router);

  // Enlazados desde los query params (withComponentInputBinding).
  readonly categoria = input<string>();
  readonly q = input<string>();
  readonly pagina = input<string>();

  protected readonly categories = signal<CategoryRef[]>([]);
  protected readonly result = signal<Page<Product> | null>(null);
  protected readonly loading = signal(true);
  protected readonly error = signal(false);

  constructor() {
    this.api.categories().subscribe({ next: (c) => this.categories.set(c) });
    effect(() => {
      this.categoria();
      this.q();
      this.pagina();
      this.fetch();
    });
  }

  protected fetch(): void {
    this.loading.set(true);
    this.error.set(false);
    const page = Number(this.pagina()) || 1;
    this.api
      .products({ category: this.categoria(), q: this.q(), page, per_page: PER_PAGE })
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

  protected totalPages(r: Page<Product>): number {
    return Math.max(1, Math.ceil(r.total / r.per_page));
  }

  protected chip(active: boolean): string {
    return (
      'rounded-full border px-4 py-1.5 text-sm ' +
      (active ? 'border-brand-900 bg-brand-900 text-white' : 'border-brand-300 hover:bg-brand-100')
    );
  }

  protected search(event: Event, value: string): void {
    event.preventDefault();
    this.go({ q: value.trim() || null });
  }

  protected go(change: Record<string, string | number | null>): void {
    const resetsPage = !('pagina' in change);
    this.router.navigate([], {
      queryParams: { ...change, ...(resetsPage ? { pagina: null } : {}) },
      queryParamsHandling: 'merge',
    });
  }
}
