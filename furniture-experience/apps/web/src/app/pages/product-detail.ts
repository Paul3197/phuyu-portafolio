import { Component, effect, inject, input, signal } from '@angular/core';
import { Title } from '@angular/platform-browser';
import { RouterLink } from '@angular/router';
import { Product } from '../core/catalog.models';
import { QuoteDraft } from '../core/quote-draft.service';
import { CatalogService } from '../core/catalog.service';
import { PricePipe } from '../shared/price.pipe';
import { ProductImage } from '../shared/product-image';
import { ErrorState, Loading } from '../shared/state';

@Component({
  selector: 'app-product-detail',
  imports: [RouterLink, PricePipe, ProductImage, Loading, ErrorState],
  template: `
    <a routerLink="/catalogo" class="text-sm text-brand-600 hover:underline"
      >← Volver al catálogo</a
    >

    @if (loading()) {
      <app-loading />
    } @else if (notFound()) {
      <div class="py-16 text-center" role="alert">
        <p class="mb-4">No encontramos este producto.</p>
        <a routerLink="/catalogo" class="underline">Ir al catálogo</a>
      </div>
    } @else if (error()) {
      <app-error (retry)="fetch()" />
    } @else if (product(); as p) {
      <article class="mt-6 grid gap-8 md:grid-cols-2">
        <app-product-image [product]="p" class="block aspect-4/3 overflow-hidden rounded-2xl" />
        <div>
          <p class="text-xs uppercase tracking-widest text-brand-600">{{ p.category.name }}</p>
          <h1 class="mt-1 font-display text-3xl">{{ p.name }}</h1>
          <p class="mt-3 text-2xl">{{ p.price | price }}</p>
          <p class="text-xs text-brand-600">Precio referencial, sujeto a confirmación.</p>
          <p class="mt-6 leading-relaxed">{{ p.description }}</p>

          <dl
            class="mt-6 grid grid-cols-3 gap-4 rounded-2xl bg-white p-4 text-sm ring-1 ring-brand-100"
          >
            <div>
              <dt class="text-brand-600">Ancho</dt>
              <dd>{{ p.dimensions.width_cm }} cm</dd>
            </div>
            <div>
              <dt class="text-brand-600">Alto</dt>
              <dd>{{ p.dimensions.height_cm }} cm</dd>
            </div>
            <div>
              <dt class="text-brand-600">Fondo</dt>
              <dd>{{ p.dimensions.depth_cm }} cm</dd>
            </div>
          </dl>

          <p class="mt-4 text-sm">
            SKU {{ p.sku }} ·
            @if (p.in_stock) {
              <span class="text-green-800">Disponible</span>
            } @else {
              <span class="text-brand-600">Consultar disponibilidad</span>
            }
          </p>
          <div class="mt-6 flex flex-wrap items-center gap-3">
            <button
              type="button"
              class="rounded-full bg-brand-900 px-6 py-2 text-white"
              (click)="addToQuote(p)"
            >
              Añadir a cotización
            </button>
            @if (p.has_model3d) {
              <a routerLink="/disenador" class="rounded-full border border-brand-300 px-6 py-2"
                >Probar en el diseñador</a
              >
            }
          </div>
          @if (added()) {
            <p role="status" class="mt-3 text-sm">
              Añadido a tu selección.
              <a routerLink="/cotizacion" class="underline">Ver cotización</a>
            </p>
          }
          <p class="mt-6 text-xs text-brand-600">
            La imagen es una ilustración aproximada; las medidas son las del producto.
          </p>
        </div>
      </article>
    }
  `,
})
export class ProductDetail {
  private readonly api = inject(CatalogService);
  private readonly title = inject(Title);
  private readonly quote = inject(QuoteDraft);

  readonly slug = input.required<string>();

  protected readonly product = signal<Product | null>(null);
  protected readonly loading = signal(true);
  protected readonly error = signal(false);
  protected readonly notFound = signal(false);
  protected readonly added = signal(false);

  protected addToQuote(p: Product): void {
    this.quote.add(p);
    this.added.set(true);
  }

  constructor() {
    effect(() => {
      this.slug();
      this.fetch();
    });
  }

  protected fetch(): void {
    this.loading.set(true);
    this.error.set(false);
    this.notFound.set(false);
    this.api.product(this.slug()).subscribe({
      next: (p) => {
        this.product.set(p);
        this.title.setTitle(`${p.name} — NÓRDICA CASA`);
        this.loading.set(false);
      },
      error: (e: { status?: number }) => {
        this.product.set(null);
        if (e.status === 404) this.notFound.set(true);
        else this.error.set(true);
        this.loading.set(false);
      },
    });
  }
}
