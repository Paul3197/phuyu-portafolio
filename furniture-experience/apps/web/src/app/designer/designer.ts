import {
  Component,
  DestroyRef,
  ElementRef,
  computed,
  effect,
  inject,
  signal,
  viewChild,
} from '@angular/core';
import { FormsModule } from '@angular/forms';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { Dimensions, Product } from '../core/catalog.models';
import { CatalogService } from '../core/catalog.service';
import { DesignApi } from '../core/design-api.service';
import { describeError } from '../core/errors';
import { DraftLine, QuoteDraft } from '../core/quote-draft.service';
import { Design, RoomType } from '../core/quote.models';
import { PricePipe } from '../shared/price.pipe';
import { ErrorState, Loading } from '../shared/state';
import {
  DEFAULT_ROOM,
  PlacedItem,
  ROOM_LIMITS,
  ROTATION_STEP_DEG,
  RoomSize,
  exceedsRoom,
  normalizeDeg,
  normalizeRoom,
} from './design.model';
import { RoomViewer } from './room-viewer';

const LOCAL_KEY = 'nc.design';
const MAX_PHOTO_BYTES = 5 * 1024 * 1024;

@Component({
  selector: 'app-designer',
  imports: [FormsModule, RouterLink, PricePipe, Loading, ErrorState],
  template: `
    <h1 class="mb-1 font-display text-3xl">Diseñador de ambientes</h1>
    <p class="mb-4 text-sm text-brand-600">
      Vista 3D aproximada con fines ilustrativos; no sustituye un plano ni una medición real. Los
      modelos marcados como «placeholder» son cajas con las dimensiones reales del producto.
    </p>

    <div class="grid gap-4 lg:grid-cols-[16rem_1fr_16rem]">
      <!-- Catálogo lateral -->
      <aside aria-label="Catálogo" class="rounded border border-brand-100 bg-white p-3">
        <h2 class="mb-2 font-medium">Muebles</h2>
        @if (loading()) {
          <app-loading />
        } @else if (error()) {
          <app-error (retry)="load()" />
        } @else {
          <ul class="max-h-[28rem] space-y-2 overflow-auto">
            @for (p of products(); track p.id) {
              <li class="flex items-center justify-between gap-2 text-sm">
                <span>
                  {{ p.name }}
                  <span class="block text-xs text-brand-600">
                    {{ p.dimensions.width_cm }}×{{ p.dimensions.depth_cm }}×{{
                      p.dimensions.height_cm
                    }}
                    cm
                  </span>
                </span>
                <button
                  type="button"
                  class="rounded-full border border-brand-300 px-3 py-1 text-xs"
                  [attr.aria-label]="'Agregar ' + p.name"
                  (click)="add(p)"
                >
                  Agregar
                </button>
              </li>
            }
          </ul>
        }
      </aside>

      <!-- Escena -->
      <section aria-label="Habitación" class="min-w-0">
        <form
          class="mb-3 flex flex-wrap items-end gap-3 text-sm"
          (submit)="$event.preventDefault()"
        >
          <label class="flex flex-col"
            >Largo (cm)
            <input
              type="number"
              name="l"
              class="w-24 rounded border border-brand-300 px-2 py-1"
              [min]="limits.length.min"
              [max]="limits.length.max"
              [ngModel]="room().length_cm"
              (ngModelChange)="setRoom({ length_cm: $event })"
            />
          </label>
          <label class="flex flex-col"
            >Ancho (cm)
            <input
              type="number"
              name="w"
              class="w-24 rounded border border-brand-300 px-2 py-1"
              [min]="limits.width.min"
              [max]="limits.width.max"
              [ngModel]="room().width_cm"
              (ngModelChange)="setRoom({ width_cm: $event })"
            />
          </label>
          <label class="flex flex-col"
            >Alto (cm)
            <input
              type="number"
              name="h"
              class="w-24 rounded border border-brand-300 px-2 py-1"
              [min]="limits.height.min"
              [max]="limits.height.max"
              [ngModel]="room().height_cm"
              (ngModelChange)="setRoom({ height_cm: $event })"
            />
          </label>
          @if (webgl()) {
            <button
              type="button"
              class="rounded-full border border-brand-300 px-3 py-1"
              (click)="view('top')"
            >
              Vista superior
            </button>
            <button
              type="button"
              class="rounded-full border border-brand-300 px-3 py-1"
              (click)="view('persp')"
            >
              Perspectiva
            </button>
          }
          @if (confirmReset()) {
            <span
              role="alertdialog"
              aria-label="Confirmar reinicio"
              class="flex items-center gap-2"
            >
              Se perderán los cambios.
              <button
                type="button"
                class="rounded-full bg-brand-900 px-3 py-1 text-white"
                (click)="reset(true)"
              >
                Sí, resetear
              </button>
              <button
                type="button"
                class="rounded-full border border-brand-300 px-3 py-1"
                (click)="confirmReset.set(false)"
              >
                Cancelar
              </button>
            </span>
          } @else {
            <button
              type="button"
              class="rounded-full border border-brand-300 px-3 py-1"
              (click)="reset(false)"
            >
              Resetear
            </button>
          }
        </form>
        <p class="mb-2 text-xs text-brand-600">
          Rango: {{ limits.length.min / 100 }}–{{ limits.length.max / 100 }} m de largo/ancho y
          {{ limits.height.min / 100 }}–{{ limits.height.max / 100 }} m de alto.
        </p>

        @if (webgl()) {
          <div
            class="relative h-[28rem] w-full overflow-hidden rounded border border-brand-100 bg-white"
          >
            <canvas
              #canvas
              class="block h-full w-full touch-none"
              role="img"
              aria-label="Vista 3D de la habitación"
            ></canvas>
          </div>
        } @else {
          <div role="alert" class="rounded border border-brand-300 bg-white p-4 text-sm">
            <p class="mb-2 font-medium">No pudimos iniciar la vista 3D (WebGL no disponible).</p>
            <p class="mb-3">Puedes seguir con el plano simplificado y la lista de muebles.</p>
            <svg
              [attr.viewBox]="planViewBox()"
              class="w-full max-w-lg border border-brand-100 bg-brand-50"
              role="img"
              aria-label="Plano 2D de la habitación"
            >
              @for (i of items(); track i.uid) {
                <rect
                  [attr.x]="-dimsOf(i)!.width_cm / 2"
                  [attr.y]="-dimsOf(i)!.depth_cm / 2"
                  [attr.width]="dimsOf(i)!.width_cm"
                  [attr.height]="dimsOf(i)!.depth_cm"
                  [attr.transform]="
                    'translate(' + i.x_cm + ' ' + i.z_cm + ') rotate(' + i.rotation_deg + ')'
                  "
                  [attr.fill]="outside(i) ? '#fecaca' : '#b59f84'"
                  [attr.stroke]="i.uid === selectedUid() ? '#c2410c' : '#6b5d4a'"
                  stroke-width="2"
                  (click)="selectedUid.set(i.uid)"
                />
              }
            </svg>
          </div>
        }
        @if (modelNotice()) {
          <p class="mt-2 text-xs text-brand-600" role="status">{{ modelNotice() }}</p>
        }
      </section>

      <!-- Objetos y propiedades -->
      <aside aria-label="Objetos" class="rounded border border-brand-100 bg-white p-3 text-sm">
        <h2 class="mb-2 font-medium">En la habitación ({{ items().length }})</h2>
        @if (items().length === 0) {
          <p class="text-brand-600">Agrega muebles desde el catálogo.</p>
        } @else {
          <ul class="mb-3 space-y-1">
            @for (i of items(); track i.uid) {
              <li>
                <button
                  type="button"
                  class="w-full rounded px-2 py-1 text-left"
                  [class.bg-brand-100]="i.uid === selectedUid()"
                  [attr.aria-pressed]="i.uid === selectedUid()"
                  (click)="selectedUid.set(i.uid)"
                >
                  {{ productOf(i)?.name }}
                  @if (outside(i)) {
                    <span class="text-red-700" aria-label="fuera de la habitación"> ⚠</span>
                  }
                </button>
              </li>
            }
          </ul>
        }

        @if (selected(); as s) {
          @if (productOf(s); as p) {
            <h3 class="mb-1 font-medium">{{ p.name }}</h3>
            <dl class="mb-2 grid grid-cols-2 gap-x-2 text-xs">
              <dt>Ancho</dt>
              <dd>{{ p.dimensions.width_cm }} cm</dd>
              <dt>Alto</dt>
              <dd>{{ p.dimensions.height_cm }} cm</dd>
              <dt>Profundidad</dt>
              <dd>{{ p.dimensions.depth_cm }} cm</dd>
              <dt>Precio ref.</dt>
              <dd>{{ p.price | price }}</dd>
            </dl>
            @if (outside(s)) {
              <p role="alert" class="mb-2 rounded bg-red-50 p-2 text-xs text-red-800">
                Este mueble sale del área de la habitación. Puedes seguir moviéndolo.
              </p>
            }
            <label class="mb-2 flex flex-col text-xs"
              >Rotación (°)
              <input
                type="number"
                [step]="rotationStep"
                class="rounded border border-brand-300 px-2 py-1"
                [ngModel]="s.rotation_deg"
                (ngModelChange)="rotateTo(s.uid, $event)"
              />
            </label>
            <div class="flex flex-wrap gap-2">
              <button
                type="button"
                class="rounded-full border border-brand-300 px-3 py-1 text-xs"
                (click)="rotateBy(s.uid, -rotationStep)"
              >
                ⟲ 15°
              </button>
              <button
                type="button"
                class="rounded-full border border-brand-300 px-3 py-1 text-xs"
                (click)="rotateBy(s.uid, rotationStep)"
              >
                ⟳ 15°
              </button>
              <button
                type="button"
                class="rounded-full border border-red-300 px-3 py-1 text-xs text-red-800"
                (click)="remove(s.uid)"
              >
                Eliminar
              </button>
            </div>
            <div class="mt-2 grid grid-cols-2 gap-2 text-xs">
              <label class="flex flex-col"
                >X (cm)
                <input
                  type="number"
                  class="rounded border border-brand-300 px-2 py-1"
                  [ngModel]="s.x_cm"
                  (ngModelChange)="moveTo(s.uid, $event, s.z_cm)"
                />
              </label>
              <label class="flex flex-col"
                >Z (cm)
                <input
                  type="number"
                  class="rounded border border-brand-300 px-2 py-1"
                  [ngModel]="s.z_cm"
                  (ngModelChange)="moveTo(s.uid, s.x_cm, $event)"
                />
              </label>
            </div>
          }
        }
        <section aria-label="Guardar y cotizar" class="mt-4 border-t border-brand-100 pt-3">
          <label class="mb-2 flex flex-col text-xs"
            >Ambiente
            <select
              name="roomType"
              class="rounded border border-brand-300 px-2 py-1"
              [ngModel]="roomType()"
              (ngModelChange)="roomType.set($event)"
            >
              <option value="living">Sala</option>
              <option value="dining">Comedor</option>
              <option value="bedroom">Dormitorio</option>
            </select>
          </label>
          <label class="mb-2 flex flex-col text-xs"
            >Foto de referencia (JPG, PNG o WebP, máx. 5 MB)
            <input
              type="file"
              accept="image/jpeg,image/png,image/webp"
              class="text-xs"
              (change)="pickPhoto($event)"
            />
          </label>
          @if (photoUrl(); as url) {
            <img
              [src]="url"
              alt="Foto de referencia del ambiente"
              class="mb-1 max-h-32 rounded border border-brand-100"
            />
            <p class="mb-2 text-xs text-brand-600">
              Solo referencia visual: no se reconstruye en 3D ni se miden dimensiones.
              <button type="button" class="underline" (click)="clearPhoto()">Quitar foto</button>
            </p>
          }
          @if (photoError()) {
            <p role="alert" class="mb-2 text-xs text-red-800">{{ photoError() }}</p>
          }
          <div class="flex flex-wrap gap-2">
            <button
              type="button"
              class="rounded-full border border-brand-300 px-3 py-1 text-xs disabled:opacity-50"
              [disabled]="saving()"
              (click)="save()"
            >
              {{ saving() ? 'Guardando…' : 'Guardar diseño' }}
            </button>
            <button
              type="button"
              class="rounded-full bg-brand-900 px-3 py-1 text-xs text-white disabled:opacity-50"
              [disabled]="saving() || items().length === 0"
              (click)="requestQuote()"
            >
              Solicitar cotización
            </button>
          </div>
          @if (saveMessage()) {
            <p role="status" class="mt-2 text-xs">{{ saveMessage() }}</p>
          }
          @if (savedId(); as sid) {
            <p class="mt-1 break-all text-xs text-brand-600">
              Recupéralo con
              <a [routerLink]="['/disenador']" [queryParams]="{ design: sid }" class="underline"
                >este enlace</a
              >
              (guárdalo si quieres volver a él).
            </p>
          }
        </section>
        <p class="mt-4 text-xs text-brand-600">
          <a routerLink="/catalogo" class="underline">Volver al catálogo</a>
        </p>
      </aside>
    </div>
  `,
})
export class Designer {
  private readonly catalog = inject(CatalogService);
  private readonly destroyRef = inject(DestroyRef);
  private readonly designs = inject(DesignApi);
  private readonly draft = inject(QuoteDraft);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private photoFile: Blob | null = null;
  private photoObjectUrl: string | null = null;
  private viewer: RoomViewer | null = null;
  private seq = 0;

  readonly limits = ROOM_LIMITS;
  readonly rotationStep = ROTATION_STEP_DEG;
  readonly canvas = viewChild<ElementRef<HTMLCanvasElement>>('canvas');

  readonly products = signal<Product[]>([]);
  readonly loading = signal(true);
  readonly error = signal(false);
  readonly room = signal<RoomSize>(DEFAULT_ROOM);
  readonly items = signal<PlacedItem[]>([]);
  readonly selectedUid = signal<string | null>(null);
  readonly confirmReset = signal(false);
  readonly webgl = signal(RoomViewer.isWebGLAvailable());
  readonly modelNotice = signal('');
  readonly roomType = signal<RoomType>('living');
  readonly saving = signal(false);
  readonly saveMessage = signal('');
  readonly savedId = signal<string | null>(null);
  readonly photoUrl = signal<string | null>(null);
  readonly photoError = signal('');

  readonly selected = computed(
    () => this.items().find((i) => i.uid === this.selectedUid()) ?? null,
  );
  readonly planViewBox = computed(() => {
    const r = this.room();
    return `${-r.length_cm / 2} ${-r.width_cm / 2} ${r.length_cm} ${r.width_cm}`;
  });

  constructor() {
    this.load();
    this.destroyRef.onDestroy(() => {
      this.viewer?.dispose();
      this.viewer = null;
      this.revokePhoto();
    });

    // Respaldo de sesión: el diseño sobrevive a una recarga aunque no se haya guardado.
    effect(() => {
      const snapshot = {
        roomType: this.roomType(),
        room: this.room(),
        items: this.items().map(({ productId, x_cm, z_cm, rotation_deg }) => ({
          productId,
          x_cm,
          z_cm,
          rotation_deg,
        })),
      };
      if (this.restored) this.writeLocal(snapshot);
    });

    effect(() => {
      const el = this.canvas();
      if (!el || this.viewer) return;
      try {
        this.viewer = new RoomViewer(el.nativeElement, {
          select: (uid) => this.selectedUid.set(uid),
          move: (uid, x, z) => this.moveTo(uid, x, z),
        });
      } catch {
        this.viewer = null;
        this.webgl.set(false);
      }
    });

    effect(() => {
      const room = this.room();
      this.viewer?.setRoom(room);
    });

    effect(() => {
      const items = this.items();
      const products = this.products();
      const v = this.viewer;
      if (!v) return;
      const created = v.sync(items, (id) => products.find((p) => p.id === id)?.dimensions);
      for (const uid of created) {
        const item = items.find((i) => i.uid === uid);
        const url = item && this.modelUrl(products.find((p) => p.id === item.productId));
        if (url) {
          v.loadModel(uid, url).then((ok) => {
            if (!ok)
              this.modelNotice.set('Modelo 3D no disponible: se usa un placeholder geométrico.');
          });
        } else {
          this.modelNotice.set('Modelo 3D no disponible: se usa un placeholder geométrico.');
        }
      }
    });

    effect(() => {
      this.viewer?.select(this.selectedUid());
    });
  }

  load(): void {
    this.loading.set(true);
    this.error.set(false);
    this.catalog.products({ per_page: 100 }).subscribe({
      next: (page) => {
        this.products.set(page.items.filter((p) => p.has_model3d));
        this.loading.set(false);
        this.restore();
      },
      error: () => {
        this.error.set(true);
        this.loading.set(false);
      },
    });
  }

  private restored = false;

  /** Carga `?design=<id>` desde la API; si no hay, recupera el respaldo de sesión. */
  private restore(): void {
    const id = this.route.snapshot.queryParamMap.get('design');
    if (!id) {
      this.readLocal();
      this.restored = true;
      return;
    }
    this.designs.design(id).subscribe({
      next: (d) => {
        this.applyDesign(d);
        this.restored = true;
        if (d.has_reference_image) {
          this.designs.referenceImage(id).subscribe({
            next: (blob) => this.setPhoto(blob),
            error: () => undefined,
          });
        }
      },
      error: () => {
        this.saveMessage.set('No se encontró ese diseño; puedes crear uno nuevo.');
        this.restored = true;
      },
    });
  }

  private applyDesign(d: Design): void {
    this.roomType.set(d.room_type);
    this.room.set(
      normalizeRoom({ length_cm: d.length_cm, width_cm: d.width_cm, height_cm: d.height_cm }),
    );
    const known = new Set(this.products().map((p) => p.id));
    const placed = d.items.filter((i) => known.has(i.product_id));
    this.items.set(
      placed.map((i) => ({
        uid: `i${++this.seq}`,
        productId: i.product_id,
        x_cm: i.x_cm,
        z_cm: i.z_cm,
        rotation_deg: i.rotation_deg,
      })),
    );
    this.savedId.set(d.id);
    this.saveMessage.set(
      placed.length < d.items.length
        ? 'Diseño recuperado; algunos muebles ya no están disponibles.'
        : 'Diseño recuperado.',
    );
  }

  private writeLocal(snapshot: unknown): void {
    try {
      sessionStorage.setItem(LOCAL_KEY, JSON.stringify(snapshot));
    } catch {
      // Sin almacenamiento local: el diseño sigue en memoria.
    }
  }

  private readLocal(): void {
    try {
      const raw = sessionStorage.getItem(LOCAL_KEY);
      if (!raw) return;
      const s = JSON.parse(raw) as {
        roomType?: RoomType;
        room?: RoomSize;
        items?: Omit<PlacedItem, 'uid'>[];
      };
      const known = new Set(this.products().map((p) => p.id));
      if (s.roomType) this.roomType.set(s.roomType);
      if (s.room) this.room.set(normalizeRoom(s.room));
      this.items.set(
        (s.items ?? [])
          .filter((i) => known.has(i.productId))
          .map((i) => ({ ...i, uid: `i${++this.seq}` })),
      );
    } catch {
      // Respaldo corrupto: se ignora.
    }
  }

  pickPhoto(event: Event): void {
    const input = event.target as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    this.photoError.set('');
    if (!file) return;
    if (!['image/jpeg', 'image/png', 'image/webp'].includes(file.type)) {
      this.photoError.set('Formato no admitido: usa JPG, PNG o WebP.');
      return;
    }
    if (file.size > MAX_PHOTO_BYTES) {
      this.photoError.set('La foto supera los 5 MB.');
      return;
    }
    this.setPhoto(file);
  }

  clearPhoto(): void {
    this.revokePhoto();
    this.photoFile = null;
    this.photoUrl.set(null);
  }

  private setPhoto(blob: Blob): void {
    this.revokePhoto();
    this.photoFile = blob;
    this.photoObjectUrl = URL.createObjectURL(blob);
    this.photoUrl.set(this.photoObjectUrl);
  }

  private revokePhoto(): void {
    if (this.photoObjectUrl) URL.revokeObjectURL(this.photoObjectUrl);
    this.photoObjectUrl = null;
  }

  /** Guarda el diseño (y la foto, si hay). Devuelve el id o `null` si falló. */
  private async persist(): Promise<string | null> {
    this.saving.set(true);
    this.saveMessage.set('');
    try {
      const r = this.room();
      const design = await firstValueFrom(
        this.designs.createDesign({
          room_type: this.roomType(),
          length_cm: r.length_cm,
          width_cm: r.width_cm,
          height_cm: r.height_cm,
          items: this.items().map((i) => ({
            product_id: i.productId,
            x_cm: i.x_cm,
            z_cm: i.z_cm,
            rotation_deg: i.rotation_deg,
          })),
        }),
      );
      this.savedId.set(design.id);
      let message = 'Diseño guardado.';
      if (this.photoFile) {
        try {
          await firstValueFrom(this.designs.uploadReferenceImage(design.id, this.photoFile));
        } catch (e) {
          message = `Diseño guardado, pero la foto no se subió: ${describeError(e)}`;
        }
      }
      this.saveMessage.set(message);
      return design.id;
    } catch (e) {
      this.saveMessage.set(
        `No se pudo guardar el diseño: ${describeError(e)} Tu diseño se conserva en esta sesión.`,
      );
      return null;
    } finally {
      this.saving.set(false);
    }
  }

  async save(): Promise<void> {
    await this.persist();
  }

  /** Cuenta los muebles por producto y pasa a /cotizacion; si guardar falla, cotiza sin diseño. */
  async requestQuote(): Promise<void> {
    if (this.items().length === 0) return;
    const designId = await this.persist();
    const counts = new Map<string, number>();
    for (const i of this.items()) counts.set(i.productId, (counts.get(i.productId) ?? 0) + 1);
    const lines: DraftLine[] = [];
    for (const [productId, quantity] of counts) {
      const p = this.products().find((x) => x.id === productId);
      if (p) lines.push({ productId, name: p.name, sku: p.sku, price: p.price, quantity });
    }
    this.draft.setFromDesign(lines, designId);
    await this.router.navigate(['/cotizacion']);
  }

  productOf(i: PlacedItem): Product | undefined {
    return this.products().find((p) => p.id === i.productId);
  }

  dimsOf(i: PlacedItem): Dimensions | undefined {
    return this.productOf(i)?.dimensions;
  }

  outside(i: PlacedItem): boolean {
    const d = this.dimsOf(i);
    return d ? exceedsRoom(i, d, this.room()) : false;
  }

  setRoom(patch: Partial<RoomSize>): void {
    this.room.set(normalizeRoom({ ...this.room(), ...patch }));
  }

  add(p: Product): void {
    const uid = `i${++this.seq}`;
    const offset = (this.items().length % 5) * 20;
    this.items.update((l) => [
      ...l,
      { uid, productId: p.id, x_cm: offset, z_cm: offset, rotation_deg: 0 },
    ]);
    this.selectedUid.set(uid);
  }

  moveTo(uid: string, x: number, z: number): void {
    if (!Number.isFinite(x) || !Number.isFinite(z)) return;
    this.items.update((l) => l.map((i) => (i.uid === uid ? { ...i, x_cm: x, z_cm: z } : i)));
  }

  rotateTo(uid: string, deg: number): void {
    if (!Number.isFinite(deg)) return;
    this.items.update((l) =>
      l.map((i) => (i.uid === uid ? { ...i, rotation_deg: normalizeDeg(deg) } : i)),
    );
  }

  rotateBy(uid: string, delta: number): void {
    const cur = this.items().find((i) => i.uid === uid);
    if (cur) this.rotateTo(uid, cur.rotation_deg + delta);
  }

  remove(uid: string): void {
    this.items.update((l) => l.filter((i) => i.uid !== uid));
    if (this.selectedUid() === uid) this.selectedUid.set(null);
  }

  reset(confirmed: boolean): void {
    if (this.items().length > 0 && !confirmed) {
      this.confirmReset.set(true);
      return;
    }
    this.confirmReset.set(false);
    this.items.set([]);
    this.selectedUid.set(null);
    this.room.set(DEFAULT_ROOM);
    this.modelNotice.set('');
    this.savedId.set(null);
    this.saveMessage.set('');
    this.clearPhoto();
  }

  view(kind: 'top' | 'persp'): void {
    if (kind === 'top') this.viewer?.topView();
    else this.viewer?.perspectiveView();
  }

  private modelUrl(p: Product | undefined): string | null {
    const a = p?.assets.find((x) => x.type === 'model3d');
    if (!a) return null;
    return /^https?:\/\//.test(a.storage_key) ? a.storage_key : `/${a.storage_key}`;
  }
}
