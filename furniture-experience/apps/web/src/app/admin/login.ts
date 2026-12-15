import { Component, inject, signal } from '@angular/core';
import { FormBuilder, ReactiveFormsModule, Validators } from '@angular/forms';
import { Router } from '@angular/router';
import { AuthService } from '../core/auth.service';
import { describeError } from '../core/errors';

@Component({
  selector: 'app-admin-login',
  imports: [ReactiveFormsModule],
  template: `
    <section class="mx-auto max-w-sm py-12">
      <h1 class="mb-6 font-display text-3xl">Acceso administración</h1>
      <form [formGroup]="form" (ngSubmit)="submit()" class="space-y-4" novalidate>
        <div>
          <label for="email" class="mb-1 block text-sm">Correo</label>
          <input
            id="email"
            type="email"
            formControlName="email"
            autocomplete="username"
            class="w-full rounded border border-brand-300 bg-white px-3 py-2"
          />
        </div>
        <div>
          <label for="password" class="mb-1 block text-sm">Contraseña</label>
          <input
            id="password"
            type="password"
            formControlName="password"
            autocomplete="current-password"
            class="w-full rounded border border-brand-300 bg-white px-3 py-2"
          />
        </div>
        @if (error()) {
          <p role="alert" class="text-sm text-red-700">{{ error() }}</p>
        }
        <button
          class="w-full rounded-full bg-brand-900 px-5 py-2 text-white disabled:opacity-50"
          [disabled]="busy() || form.invalid"
        >
          {{ busy() ? 'Ingresando…' : 'Ingresar' }}
        </button>
      </form>
    </section>
  `,
})
export class AdminLogin {
  private readonly auth = inject(AuthService);
  private readonly router = inject(Router);

  protected readonly busy = signal(false);
  protected readonly error = signal('');
  protected readonly form = inject(FormBuilder).nonNullable.group({
    email: ['', [Validators.required, Validators.email]],
    password: ['', Validators.required],
  });

  protected submit(): void {
    if (this.form.invalid || this.busy()) return;
    this.busy.set(true);
    this.error.set('');
    const { email, password } = this.form.getRawValue();
    this.auth.login(email, password).subscribe({
      next: () => void this.router.navigateByUrl('/admin'),
      error: (e: unknown) => {
        this.busy.set(false);
        this.form.controls.password.reset();
        this.error.set(describeError(e, 'No se pudo iniciar sesión.'));
      },
    });
  }
}
