import { Component, inject, signal } from '@angular/core';
import { RouterLink } from '@angular/router';
import { CategoryRef, Product } from '../core/catalog.models';
import { CatalogService } from '../core/catalog.service';
import { ProductCard } from '../shared/product-card';
import { EmptyState, ErrorState, Loading } from '../shared/state';

@Component({
  selector: 'app-home',
  imports: [RouterLink, ProductCard, Loading, ErrorState, EmptyState],
  template: `
    <section class="rounded-3xl bg-brand-900 px-6 py-16 text-center text-brand-50 md:py-24">
      <p class="mb-3 text-xs uppercase tracking-[0.4em] text-brand-300">Diseño nórdico</p>
      <h1 class="font-display text-4xl md:text-6xl">Muebles que dan calma a tu hogar</h1>
      <p class="mx-auto mt-4 max-w-xl text-brand-100">
        Líneas limpias, maderas claras y piezas pensadas para durar.
      </p>
      <a
        routerLink="/catalogo"
        class="mt-8 inline-block rounded-full bg-brand-50 px-8 py-3 text-sm font-medium text-brand-900"
        >Ver catálogo</a
      >
    </section>

    <section class="mt-14" aria-labelledby="cats">
      <h2 id="cats" class="mb-4 font-display text-2xl">Categorías</h2>
      @if (categories(); as cats) {
        <ul class="flex flex-wrap gap-3">
          @for (c of cats; track c.id) {
            <li>
              <a
                [routerLink]="['/catalogo']"
                [queryParams]="{ categoria: c.slug }"
                class="block rounded-full border border-brand-300 px-5 py-2 text-sm hover:bg-brand-100"
                >{{ c.name }}</a
              >
            </li>
          }
        </ul>
      }
    </section>

    <section class="mt-14" aria-labelledby="dest">
      <h2 id="dest" class="mb-6 font-display text-2xl">Destacados</h2>
      @if (loading()) {
        <app-loading />
      } @else if (error()) {
        <app-error (retry)="load()" />
      } @else if (featured().length === 0) {
        <app-empty message="Pronto tendremos productos para ti." />
      } @else {
        <div class="grid gap-6 sm:grid-cols-2 lg:grid-cols-4">
          @for (p of featured(); track p.id) {
            <app-product-card [product]="p" />
          }
        </div>
      }
    </section>
  `,
})
export class Home {
  private readonly catalog = inject(CatalogService);
  protected readonly categories = signal<CategoryRef[] | null>(null);
  protected readonly featured = signal<Product[]>([]);
  protected readonly loading = signal(true);
  protected readonly error = signal(false);

  constructor() {
    this.load();
  }

  protected load(): void {
    this.loading.set(true);
    this.error.set(false);
    this.catalog.categories().subscribe({
      next: (c) => this.categories.set(c),
      error: () => this.categories.set([]),
    });
    this.catalog.products({ per_page: 4 }).subscribe({
      next: (page) => {
        this.featured.set(page.items);
        this.loading.set(false);
      },
      error: () => {
        this.error.set(true);
        this.loading.set(false);
      },
    });
  }
}
