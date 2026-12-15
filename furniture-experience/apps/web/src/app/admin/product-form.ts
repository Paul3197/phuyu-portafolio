import { Component, inject, input, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { Router, RouterLink } from '@angular/router';
import { AdminApi } from '../core/admin-api.service';
import { AdminProduct, ProductInput, productToInput } from '../core/admin.models';
import { Asset, CategoryRef } from '../core/catalog.models';
import { CatalogService } from '../core/catalog.service';
import { describeError } from '../core/errors';
import { ErrorState, Loading } from '../shared/state';

const FIELD = 'w-full rounded border border-brand-300 bg-white px-3 py-2';

/** Alta y edición. Las reglas (SKU único, rangos, precio) se validan en el backend. */
@Component({
  selector: 'app-admin-product-form',
  imports: [ReactiveFormsModule, RouterLink, Loading, ErrorState],
  template: `
    <a routerLink="/admin/productos" class="text-sm underline">← Productos</a>
    <h1 class="mb-6 mt-2 font-display text-3xl">
      {{ id() ? 'Editar producto' : 'Nuevo producto' }}
    </h1>

    @if (loading()) {
      <app-loading />
    } @else if (loadError()) {
      <app-error (retry)="load()" />
    } @else {
      <form
        [formGroup]="form"
        (ngSubmit)="save()"
        class="grid max-w-3xl gap-4 sm:grid-cols-2"
        novalidate
      >
        <div>
          <label for="sku" class="mb-1 block text-sm">SKU</label>
          <input id="sku" formControlName="sku" [class]="field" />
        </div>
        <div>
          <label for="slug" class="mb-1 block text-sm">Slug (URL)</label>
          <input id="slug" formControlName="slug" [class]="field" />
        </div>
        <div class="sm:col-span-2">
          <label for="name" class="mb-1 block text-sm">Nombre</label>
          <input id="name" formControlName="name" [class]="field" />
        </div>
        <div class="sm:col-span-2">
          <label for="description" class="mb-1 block text-sm">Descripción</label>
          <textarea
            id="description"
            rows="3"
            formControlName="description"
            [class]="field"
          ></textarea>
        </div>
        <div>
          <label for="category" class="mb-1 block text-sm">Categoría</label>
          <select id="category" formControlName="category_id" [class]="field">
            <option value="" disabled>Selecciona…</option>
            @for (c of categories(); track c.id) {
              <option [value]="c.id">{{ c.name }}</option>
            }
          </select>
        </div>
        <div>
          <label for="price" class="mb-1 block text-sm">Precio referencial (S/)</label>
          <input
            id="price"
            formControlName="price"
            inputmode="decimal"
            placeholder="1299.90"
            [class]="field"
          />
        </div>
        <div>
          <label for="width" class="mb-1 block text-sm">Ancho (cm)</label>
          <input id="width" type="number" formControlName="width_cm" [class]="field" />
        </div>
        <div>
          <label for="height" class="mb-1 block text-sm">Alto (cm)</label>
          <input id="height" type="number" formControlName="height_cm" [class]="field" />
        </div>
        <div>
          <label for="depth" class="mb-1 block text-sm">Profundidad (cm)</label>
          <input id="depth" type="number" formControlName="depth_cm" [class]="field" />
        </div>
        <div>
          <label for="min" class="mb-1 block text-sm">Stock mínimo</label>
          <input id="min" type="number" formControlName="min_stock" [class]="field" />
        </div>
        <label class="flex items-center gap-2 text-sm sm:col-span-2">
          <input type="checkbox" formControlName="is_active" /> Visible en el catálogo público
        </label>
        <p class="text-sm text-brand-600 sm:col-span-2">
          El stock no se edita aquí: se modifica con movimientos en
          <a routerLink="/admin/inventario" class="underline">Inventario</a>.
        </p>

        @if (error()) {
          <p role="alert" class="text-sm text-red-700 sm:col-span-2">{{ error() }}</p>
        }
        @if (saved()) {
          <p role="status" class="text-sm text-green-800 sm:col-span-2">Cambios guardados.</p>
        }
        <div class="sm:col-span-2">
          <button
            class="rounded-full bg-brand-900 px-6 py-2 text-white disabled:opacity-50"
            [disabled]="busy() || form.invalid"
          >
            {{ busy() ? 'Guardando…' : 'Guardar' }}
          </button>
        </div>
      </form>

      @if (id()) {
        <section class="mt-10 max-w-3xl" aria-labelledby="assets-title">
          <h2 id="assets-title" class="mb-3 font-display text-xl">Imágenes y modelo 3D</h2>
          <p class="mb-3 text-sm text-brand-600">
            Referencia por clave de almacenamiento o URL https (.jpg, .png, .webp, .glb). La subida
            de archivos llega con el diseñador 3D; sin GLB se usará un placeholder.
          </p>
          @if (assets().length === 0) {
            <p class="mb-3 text-sm">Sin assets.</p>
          } @else {
            <ul
              class="mb-4 divide-y divide-brand-100 rounded-lg border border-brand-100 bg-white text-sm"
            >
              @for (a of assets(); track a.id) {
                <li class="flex items-center justify-between gap-3 px-4 py-2">
                  <span class="break-all"
                    >{{ a.type === 'model3d' ? 'Modelo 3D' : 'Imagen' }} — {{ a.storage_key }}</span
                  >
                  <button type="button" class="underline" (click)="removeAsset(a)">Quitar</button>
                </li>
              }
            </ul>
          }
          <form
            [formGroup]="assetForm"
            (ngSubmit)="addAsset()"
            class="grid gap-3 sm:grid-cols-4"
            novalidate
          >
            <div>
              <label for="asset-type" class="mb-1 block text-sm">Tipo</label>
              <select id="asset-type" formControlName="type" [class]="field">
                <option value="image">Imagen</option>
                <option value="model3d">Modelo GLB</option>
              </select>
            </div>
            <div class="sm:col-span-2">
              <label for="asset-key" class="mb-1 block text-sm">Clave o URL</label>
              <input id="asset-key" formControlName="storage_key" [class]="field" />
            </div>
            <div>
              <label for="asset-alt" class="mb-1 block text-sm">Texto alternativo</label>
              <input id="asset-alt" formControlName="alt_text" [class]="field" />
            </div>
            @if (assetError()) {
              <p role="alert" class="text-sm text-red-700 sm:col-span-4">{{ assetError() }}</p>
            }
            <div class="sm:col-span-4">
              <button
                class="rounded-full border border-brand-900 px-5 py-1.5 text-sm"
                [disabled]="assetForm.invalid"
              >
                Agregar asset
              </button>
            </div>
          </form>
        </section>
      }
    }
  `,
})
export class AdminProductForm {
  private readonly api = inject(AdminApi);
  private readonly catalog = inject(CatalogService);
  private readonly router = inject(Router);

  /** Parámetro de ruta (`/admin/productos/:id`); ausente en `nuevo`. */
  readonly id = input<string>();

  protected readonly field = FIELD;
  protected readonly categories = signal<CategoryRef[]>([]);
  protected readonly assets = signal<Asset[]>([]);
  protected readonly loading = signal(true);
  protected readonly loadError = signal(false);
  protected readonly busy = signal(false);
  protected readonly saved = signal(false);
  protected readonly error = signal('');
  protected readonly assetError = signal('');

  protected readonly form = inject(FormBuilder).nonNullable.group({
    sku: ['', [Validators.required, Validators.maxLength(40)]],
    slug: ['', [Validators.required, Validators.pattern(/^[a-z0-9]+(-[a-z0-9]+)*$/)]],
    name: ['', [Validators.required, Validators.maxLength(120)]],
    description: ['', Validators.maxLength(2000)],
    category_id: ['', Validators.required],
    price: ['', [Validators.required, Validators.pattern(/^\d+(\.\d{1,2})?$/)]],
    width_cm: [0, [Validators.required, Validators.min(1)]],
    height_cm: [0, [Validators.required, Validators.min(1)]],
    depth_cm: [0, [Validators.required, Validators.min(1)]],
    min_stock: [0, [Validators.required, Validators.min(0)]],
    is_active: [true],
  });
  protected readonly assetForm = inject(FormBuilder).nonNullable.group({
    type: ['image' as 'image' | 'model3d'],
    storage_key: ['', Validators.required],
    alt_text: [''],
  });

  constructor() {
    queueMicrotask(() => this.load());
  }

  protected load(): void {
    this.loading.set(true);
    this.loadError.set(false);
    this.catalog.categories().subscribe({
      next: (c) => {
        this.categories.set(c);
        this.loadProduct();
      },
      error: () => this.fail(),
    });
  }

  private loadProduct(): void {
    const id = this.id();
    if (!id) {
      this.loading.set(false);
      return;
    }
    this.api.product(id).subscribe({
      next: (p) => this.fill(p),
      error: () => this.fail(),
    });
  }

  private fill(p: AdminProduct): void {
    this.form.reset(productToInput(p));
    this.assets.set(p.assets);
    this.loading.set(false);
  }

  private fail(): void {
    this.loadError.set(true);
    this.loading.set(false);
  }

  protected save(): void {
    if (this.form.invalid || this.busy()) return;
    this.busy.set(true);
    this.error.set('');
    this.saved.set(false);
    const input: ProductInput = this.form.getRawValue();
    const id = this.id();
    const request = id ? this.api.updateProduct(id, input) : this.api.createProduct(input);
    request.subscribe({
      next: (p) => {
        this.busy.set(false);
        if (id) {
          this.saved.set(true);
        } else {
          void this.router.navigate(['/admin/productos', p.id]);
        }
      },
      error: (e: unknown) => {
        this.busy.set(false);
        this.error.set(describeError(e));
      },
    });
  }

  protected addAsset(): void {
    const id = this.id();
    if (!id || this.assetForm.invalid) return;
    this.assetError.set('');
    this.api.addAsset(id, this.assetForm.getRawValue()).subscribe({
      next: (a) => {
        this.assets.update((list) => [...list, a]);
        this.assetForm.reset({ type: 'image', storage_key: '', alt_text: '' });
      },
      error: (e: unknown) => this.assetError.set(describeError(e)),
    });
  }

  protected removeAsset(asset: Asset): void {
    const id = this.id();
    if (!id) return;
    this.api.removeAsset(id, asset.id).subscribe({
      next: () => this.assets.update((list) => list.filter((a) => a.id !== asset.id)),
      error: (e: unknown) => this.assetError.set(describeError(e)),
    });
  }
}
