import { HttpClient } from '@angular/common/http';
import { Injectable, computed, inject, signal } from '@angular/core';
import { Router } from '@angular/router';
import { Observable, catchError, map, of, tap } from 'rxjs';
import { AdminUser, SessionInfo } from './admin.models';

/**
 * Sesión de administración. La cookie HttpOnly la maneja el navegador; aquí solo
 * se guarda en memoria el token CSRF (nunca en localStorage/sessionStorage).
 */
@Injectable({ providedIn: 'root' })
export class AuthService {
  private readonly http = inject(HttpClient);
  private readonly router = inject(Router);

  private readonly session = signal<SessionInfo | null>(null);
  readonly user = computed<AdminUser | null>(() => this.session()?.user ?? null);
  /** Lo lee el interceptor para firmar las peticiones mutables. */
  readonly csrfToken = computed(() => this.session()?.csrf_token ?? null);

  login(email: string, password: string): Observable<SessionInfo> {
    return this.http
      .post<SessionInfo>('/api/auth/login', { email, password })
      .pipe(tap((s) => this.session.set(s)));
  }

  /** Restaura la sesión (p. ej. tras recargar) preguntando al servidor. */
  restore(): Observable<boolean> {
    if (this.session()) return of(true);
    return this.http.get<SessionInfo>('/api/auth/me').pipe(
      tap((s) => this.session.set(s)),
      map(() => true),
      catchError(() => of(false)),
    );
  }

  logout(): void {
    this.http.post('/api/auth/logout', {}).subscribe({
      complete: () => this.expire(),
      error: () => this.expire(),
    });
  }

  /** Descarta la sesión local y vuelve al login (también ante un 401). */
  expire(): void {
    this.session.set(null);
    void this.router.navigateByUrl('/admin/login');
  }
}
