import { Component, inject } from '@angular/core';
import { RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';
import { AuthService } from '../core/auth.service';

@Component({
  selector: 'app-admin-shell',
  imports: [RouterOutlet, RouterLink, RouterLinkActive],
  template: `
    <div
      class="mb-6 flex flex-wrap print:hidden items-center justify-between gap-3 border-b border-brand-100 pb-3"
    >
      <nav class="flex gap-5 text-sm" aria-label="Administración">
        <a
          routerLink="/admin"
          routerLinkActive="underline"
          [routerLinkActiveOptions]="{ exact: true }"
          >Panel</a
        >
        <a routerLink="/admin/productos" routerLinkActive="underline">Productos</a>
        <a routerLink="/admin/inventario" routerLinkActive="underline">Inventario</a>
        <a routerLink="/admin/cotizaciones" routerLinkActive="underline">Cotizaciones</a>
      </nav>
      <div class="flex items-center gap-3 text-sm">
        <span class="text-brand-600">{{ auth.user()?.email }}</span>
        <button
          type="button"
          class="rounded-full border border-brand-300 px-4 py-1"
          (click)="auth.logout()"
        >
          Cerrar sesión
        </button>
      </div>
    </div>
    <router-outlet />
  `,
})
export class AdminShell {
  protected readonly auth = inject(AuthService);
}
