import { HttpErrorResponse, HttpInterceptorFn } from '@angular/common/http';
import { inject } from '@angular/core';
import { catchError, throwError } from 'rxjs';
import { AuthService } from './auth.service';

const SAFE_METHODS = ['GET', 'HEAD', 'OPTIONS'];

/**
 * Añade `X-CSRF-Token` a las operaciones mutables de la API y, si el servidor
 * responde 401 en un endpoint protegido, cierra la sesión local.
 */
export const authInterceptor: HttpInterceptorFn = (req, next) => {
  if (!req.url.startsWith('/api/')) return next(req);
  const auth = inject(AuthService);
  const token = auth.csrfToken();
  if (token && !SAFE_METHODS.includes(req.method)) {
    req = req.clone({ setHeaders: { 'X-CSRF-Token': token } });
  }
  const protectedCall = req.url.startsWith('/api/admin/') || req.url === '/api/auth/logout';
  return next(req).pipe(
    catchError((error: unknown) => {
      if (error instanceof HttpErrorResponse && error.status === 401 && protectedCall) {
        auth.expire();
      }
      return throwError(() => error);
    }),
  );
};
