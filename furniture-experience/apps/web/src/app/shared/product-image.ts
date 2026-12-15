import { Component, computed, input } from '@angular/core';
import { Product } from '../core/catalog.models';

/**
 * Muestra la primera imagen con URL http(s) del producto; si no hay (aún no hay
 * fotos con licencia), dibuja una silueta geométrica proporcional a sus dimensiones.
 */
@Component({
  selector: 'app-product-image',
  template: `
    @if (url(); as src) {
      <img [src]="src" [alt]="alt()" loading="lazy" class="h-full w-full object-cover" />
    } @else {
      <div
        class="flex h-full w-full items-center justify-center bg-brand-100"
        role="img"
        [attr.aria-label]="'Ilustración referencial de ' + product().name"
      >
        <svg viewBox="0 0 100 75" class="h-3/5 w-3/5" aria-hidden="true">
          <rect
            [attr.x]="50 - w() / 2"
            [attr.y]="68 - h()"
            [attr.width]="w()"
            [attr.height]="h()"
            rx="3"
            fill="#c8b79c"
            stroke="#8a6f4d"
            stroke-width="1.2"
          />
          <line x1="8" y1="68" x2="92" y2="68" stroke="#8a6f4d" stroke-width="0.8" />
        </svg>
      </div>
    }
  `,
})
export class ProductImage {
  readonly product = input.required<Product>();

  protected readonly url = computed(
    () =>
      this.product().assets.find((a) => a.type === 'image' && /^https?:\/\//.test(a.storage_key))
        ?.storage_key ?? null,
  );
  protected readonly alt = computed(
    () => this.product().assets.find((a) => a.type === 'image')?.alt_text || this.product().name,
  );

  private readonly scale = computed(() => {
    const d = this.product().dimensions;
    return Math.min(80 / Math.max(d.width_cm, 1), 55 / Math.max(d.height_cm, 1));
  });
  protected readonly w = computed(() => this.product().dimensions.width_cm * this.scale());
  protected readonly h = computed(() => this.product().dimensions.height_cm * this.scale());
}
