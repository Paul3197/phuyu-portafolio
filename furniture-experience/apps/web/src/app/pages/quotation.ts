import { Component, inject, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { RouterLink } from '@angular/router';
import { DesignApi } from '../core/design-api.service';
import { describeError } from '../core/errors';
import { MAX_QTY, QuoteDraft } from '../core/quote-draft.service';
import { QuotationCreated } from '../core/quote.models';
import { PricePipe } from '../shared/price.pipe';

const PHONE = /^[0-9+\-() ]{6,30}$/;

/**
 * Solicitud de cotización. No depende del visor 3D: funciona con una selección que
 * venga del diseñador, de una ficha de producto o aunque WebGL/GLB fallen.
 */
@Component({
  selector: 'app-quotation',
  imports: [ReactiveFormsModule, RouterLink, PricePipe],
  template: `
    <h1 class="mb-1 font-display text-3xl">Solicitar cotización</h1>
    <p class="mb-6 text-sm text-brand-600">
      Los precios son referenciales y están sujetos a confirmación comercial. El total final lo
      calcula y confirma nuestro equipo.
    </p>

    @if (done(); as q) {
      <section
        role="status"
        class="rounded-2xl bg-white p-6 ring-1 ring-brand-100"
        aria-labelledby="ok-title"
      >
        <h2 id="ok-title" class="font-display text-2xl">¡Solicitud enviada!</h2>
        <p class="mt-3">
          Tu número de referencia es <strong class="text-xl">{{ q.reference }}</strong>.
        </p>
        <p class="mt-1 text-sm">Total referencial: {{ q.total | price }}</p>
        <p class="mt-3 text-sm text-brand-600">
          Te contactaremos al teléfono indicado. Guarda tu número de referencia.
        </p>
        <div class="mt-6 flex gap-3">
          <a routerLink="/catalogo" class="rounded-full bg-brand-900 px-5 py-2 text-sm text-white"
            >Seguir explorando</a
          >
          <a routerLink="/disenador" class="rounded-full border border-brand-300 px-5 py-2 text-sm"
            >Nuevo diseño</a
          >
        </div>
      </section>
    } @else if (draft.lines().length === 0) {
      <div class="py-12 text-center">
        <p class="mb-4">Tu selección está vacía.</p>
        <div class="flex justify-center gap-3">
          <a routerLink="/catalogo" class="rounded-full bg-brand-900 px-5 py-2 text-sm text-white"
            >Ver catálogo</a
          >
          <a routerLink="/disenador" class="rounded-full border border-brand-300 px-5 py-2 text-sm"
            >Abrir diseñador</a
          >
        </div>
      </div>
    } @else {
      <div class="grid gap-8 md:grid-cols-[1fr_22rem]">
        <form [formGroup]="form" (ngSubmit)="submit()" class="space-y-4" novalidate>
          <h2 class="font-display text-xl">Tus datos</h2>
          <div>
            <label for="q-name" class="block text-sm">Nombre completo</label>
            <input
              id="q-name"
              formControlName="name"
              autocomplete="name"
              class="mt-1 w-full rounded border border-brand-300 px-3 py-2"
              [attr.aria-invalid]="invalid('name')"
              aria-describedby="q-name-err"
            />
            @if (invalid('name')) {
              <p id="q-name-err" class="mt-1 text-xs text-red-800">
                Ingresa tu nombre (2 a 120 caracteres).
              </p>
            }
          </div>
          <div>
            <label for="q-phone" class="block text-sm">Teléfono</label>
            <input
              id="q-phone"
              formControlName="phone"
              type="tel"
              autocomplete="tel"
              class="mt-1 w-full rounded border border-brand-300 px-3 py-2"
              [attr.aria-invalid]="invalid('phone')"
              aria-describedby="q-phone-err"
            />
            @if (invalid('phone')) {
              <p id="q-phone-err" class="mt-1 text-xs text-red-800">
                Teléfono no válido (solo dígitos, +, -, espacios y paréntesis).
              </p>
            }
          </div>
          <div>
            <label for="q-email" class="block text-sm">Correo (opcional)</label>
            <input
              id="q-email"
              formControlName="email"
              type="email"
              autocomplete="email"
              class="mt-1 w-full rounded border border-brand-300 px-3 py-2"
              [attr.aria-invalid]="invalid('email')"
              aria-describedby="q-email-err"
            />
            @if (invalid('email')) {
              <p id="q-email-err" class="mt-1 text-xs text-red-800">Correo no válido.</p>
            }
          </div>
          <div>
            <label for="q-notes" class="block text-sm">Comentarios (opcional)</label>
            <textarea
              id="q-notes"
              formControlName="notes"
              rows="3"
              maxlength="1000"
              class="mt-1 w-full rounded border border-brand-300 px-3 py-2"
            ></textarea>
          </div>
          @if (error()) {
            <p role="alert" class="rounded bg-red-50 p-3 text-sm text-red-800">{{ error() }}</p>
          }
          <button
            type="submit"
            class="rounded-full bg-brand-900 px-6 py-2 text-white disabled:opacity-60"
            [disabled]="submitting()"
          >
            {{ submitting() ? 'Enviando…' : 'Enviar solicitud' }}
          </button>
        </form>

        <aside
          aria-label="Resumen de selección"
          class="rounded-2xl bg-white p-4 ring-1 ring-brand-100"
        >
          <h2 class="mb-3 font-display text-xl">Tu selección</h2>
          <ul class="divide-y divide-brand-100 text-sm">
            @for (l of draft.lines(); track l.productId) {
              <li class="py-3">
                <p class="font-medium">{{ l.name }}</p>
                <p class="text-xs text-brand-600">SKU {{ l.sku }} · {{ l.price | price }} c/u</p>
                <div class="mt-2 flex items-center gap-2">
                  <label [for]="'qty-' + l.productId" class="text-xs">Cantidad</label>
                  <input
                    [id]="'qty-' + l.productId"
                    type="number"
                    min="1"
                    [max]="maxQty"
                    class="w-16 rounded border border-brand-300 px-2 py-1"
                    [value]="l.quantity"
                    (change)="setQty(l.productId, $event)"
                  />
                  <button
                    type="button"
                    class="ml-auto text-xs underline"
                    [attr.aria-label]="'Quitar ' + l.name"
                    (click)="draft.remove(l.productId)"
                  >
                    Quitar
                  </button>
                </div>
              </li>
            }
          </ul>
          @if (draft.designId()) {
            <p class="mt-3 text-xs text-brand-600">
              Se adjuntará tu diseño de ambiente (posiciones aproximadas).
              <a
                [routerLink]="['/disenador']"
                [queryParams]="{ design: draft.designId() }"
                class="underline"
                >Ver diseño</a
              >
            </p>
          }
        </aside>
      </div>
    }
  `,
})
export class Quotation {
  protected readonly draft = inject(QuoteDraft);
  private readonly api = inject(DesignApi);
  private readonly fb = inject(FormBuilder).nonNullable;

  protected readonly maxQty = MAX_QTY;
  protected readonly submitting = signal(false);
  protected readonly error = signal('');
  protected readonly done = signal<QuotationCreated | null>(null);

  protected readonly form = this.fb.group({
    name: ['', [Validators.required, Validators.minLength(2), Validators.maxLength(120)]],
    phone: ['', [Validators.required, Validators.pattern(PHONE)]],
    email: ['', [Validators.email, Validators.maxLength(254)]],
    notes: ['', [Validators.maxLength(1000)]],
  });

  protected invalid(name: 'name' | 'phone' | 'email'): boolean {
    const c = this.form.controls[name];
    return c.invalid && (c.touched || c.dirty);
  }

  protected setQty(productId: string, event: Event): void {
    this.draft.setQuantity(productId, Number((event.target as HTMLInputElement).value));
  }

  protected submit(): void {
    this.form.markAllAsTouched();
    if (this.form.invalid || this.submitting()) return;
    const v = this.form.getRawValue();
    this.submitting.set(true);
    this.error.set('');
    this.api
      .createQuotation({
        customer: {
          name: v.name.trim(),
          phone: v.phone.trim(),
          ...(v.email.trim() ? { email: v.email.trim() } : {}),
        },
        design_id: this.draft.designId(),
        notes: v.notes.trim() || undefined,
        items: this.draft.lines().map((l) => ({ product_id: l.productId, quantity: l.quantity })),
      })
      .subscribe({
        next: (created) => {
          this.draft.clear();
          this.done.set(created);
          this.submitting.set(false);
        },
        error: (e: unknown) => {
          this.error.set(describeError(e, 'No pudimos enviar tu solicitud. Inténtalo de nuevo.'));
          this.submitting.set(false);
        },
      });
  }
}
