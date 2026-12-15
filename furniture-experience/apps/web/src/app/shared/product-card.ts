import { Component, input } from '@angular/core';
import { RouterLink } from '@angular/router';
import { Product } from '../core/catalog.models';
import { PricePipe } from './price.pipe';
import { ProductImage } from './product-image';

@Component({
  selector: 'app-product-card',
  imports: [RouterLink, PricePipe, ProductImage],
  template: `
    <a
      [routerLink]="['/catalogo', product().slug]"
      class="group block overflow-hidden rounded-2xl bg-white shadow-sm ring-1 ring-brand-100 transition hover:shadow-md focus-visible:outline-2 focus-visible:outline-brand-600"
    >
      <app-product-image [product]="product()" class="block aspect-4/3" />
      <div class="space-y-1 p-4">
        <p class="text-xs uppercase tracking-widest text-brand-600">
          {{ product().category.name }}
        </p>
        <h3 class="font-display text-lg group-hover:underline">{{ product().name }}</h3>
        <div class="flex items-center justify-between text-sm">
          <span class="font-medium">{{ product().price | price }}</span>
          @if (!product().in_stock) {
            <span class="rounded-full bg-brand-100 px-2 py-0.5 text-xs">Sin stock</span>
          }
        </div>
      </div>
    </a>
  `,
})
export class ProductCard {
  readonly product = input.required<Product>();
}
