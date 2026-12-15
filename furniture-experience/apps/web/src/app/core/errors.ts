import { HttpErrorResponse } from '@angular/common/http';
import { ApiErrorBody } from './admin.models';

/** Mensaje legible para el usuario a partir de un error de la API. */
export function describeError(error: unknown, fallback = 'No se pudo completar la operación.') {
  if (!(error instanceof HttpErrorResponse)) return fallback;
  const body = error.error as Partial<ApiErrorBody> | null;
  const detail = body?.error;
  if (detail?.fields?.length) {
    return detail.fields.map((f) => `${f.field}: ${f.message}`).join(' · ');
  }
  if (error.status === 0) return 'Sin conexión con el servidor.';
  return detail?.message ?? fallback;
}
