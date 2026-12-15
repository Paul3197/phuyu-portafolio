import { Component, input, output } from '@angular/core';

@Component({
  selector: 'app-loading',
  template: `<p class="py-16 text-center text-brand-600" role="status">Cargando…</p>`,
})
export class Loading {}

@Component({
  selector: 'app-error',
  template: `
    <div class="py-16 text-center" role="alert">
      <p class="mb-4">{{ message() }}</p>
      <button
        type="button"
        class="rounded-full bg-brand-900 px-5 py-2 text-sm text-white"
        (click)="retry.emit()"
      >
        Reintentar
      </button>
    </div>
  `,
})
export class ErrorState {
  readonly message = input('No pudimos cargar la información.');
  readonly retry = output();
}

@Component({
  selector: 'app-empty',
  template: `<p class="py-16 text-center text-brand-600">{{ message() }}</p>`,
})
export class EmptyState {
  readonly message = input('No hay resultados.');
}
