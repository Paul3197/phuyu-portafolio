import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';
import { map } from 'rxjs';
import { AuthService } from './auth.service';

/** Solo mejora la UX: la autorización real la aplica el backend en cada endpoint. */
export const adminGuard: CanActivateFn = () => {
  const router = inject(Router);
  return inject(AuthService)
    .restore()
    .pipe(map((ok) => ok || router.createUrlTree(['/admin/login'])));
};
