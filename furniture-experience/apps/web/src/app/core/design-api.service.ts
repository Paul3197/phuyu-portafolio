import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { Design, DesignInput, QuotationCreated, QuotationInput } from './quote.models';

/** Endpoints públicos de diseños y cotizaciones (sin sesión). */
@Injectable({ providedIn: 'root' })
export class DesignApi {
  private readonly http = inject(HttpClient);

  createDesign(input: DesignInput): Observable<Design> {
    return this.http.post<Design>('/api/designs', input);
  }

  design(id: string): Observable<Design> {
    return this.http.get<Design>(`/api/designs/${encodeURIComponent(id)}`);
  }

  referenceImageUrl(designId: string): string {
    return `/api/designs/${encodeURIComponent(designId)}/reference-image`;
  }

  /** Cuerpo binario crudo; el servidor decide el tipo por la firma real del archivo. */
  uploadReferenceImage(designId: string, file: Blob): Observable<void> {
    return this.http.put<void>(this.referenceImageUrl(designId), file);
  }

  referenceImage(designId: string): Observable<Blob> {
    return this.http.get(this.referenceImageUrl(designId), { responseType: 'blob' });
  }

  createQuotation(input: QuotationInput): Observable<QuotationCreated> {
    return this.http.post<QuotationCreated>('/api/quotations', input);
  }
}
