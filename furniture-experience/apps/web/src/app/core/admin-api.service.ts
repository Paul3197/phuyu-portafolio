import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import {
  AdminProduct,
  AssetInput,
  Dashboard,
  Movement,
  MovementInput,
  ProductInput,
  StockItem,
} from './admin.models';
import { Asset, Page } from './catalog.models';
import { QuotationDetail, QuotationStatus, QuotationSummary } from './quote.models';

function toParams(query: Record<string, string | number | boolean | undefined>): HttpParams {
  let params = new HttpParams();
  for (const [key, value] of Object.entries(query)) {
    if (value !== undefined && value !== '') params = params.set(key, String(value));
  }
  return params;
}

@Injectable({ providedIn: 'root' })
export class AdminApi {
  private readonly http = inject(HttpClient);

  dashboard(): Observable<Dashboard> {
    return this.http.get<Dashboard>('/api/admin/dashboard');
  }

  products(query: {
    q?: string;
    active?: boolean;
    page?: number;
    per_page?: number;
  }): Observable<Page<AdminProduct>> {
    return this.http.get<Page<AdminProduct>>('/api/admin/products', { params: toParams(query) });
  }

  product(id: string): Observable<AdminProduct> {
    return this.http.get<AdminProduct>(`/api/admin/products/${id}`);
  }

  createProduct(input: ProductInput): Observable<AdminProduct> {
    return this.http.post<AdminProduct>('/api/admin/products', input);
  }

  updateProduct(id: string, input: ProductInput): Observable<AdminProduct> {
    return this.http.put<AdminProduct>(`/api/admin/products/${id}`, input);
  }

  addAsset(productId: string, input: AssetInput): Observable<Asset> {
    return this.http.post<Asset>(`/api/admin/products/${productId}/assets`, input);
  }

  removeAsset(productId: string, assetId: string): Observable<void> {
    return this.http.delete<void>(`/api/admin/products/${productId}/assets/${assetId}`);
  }

  stock(query: {
    q?: string;
    low_stock?: boolean;
    page?: number;
    per_page?: number;
  }): Observable<Page<StockItem>> {
    return this.http.get<Page<StockItem>>('/api/admin/inventory', { params: toParams(query) });
  }

  movements(query: {
    product_id?: string;
    page?: number;
    per_page?: number;
  }): Observable<Page<Movement>> {
    return this.http.get<Page<Movement>>('/api/admin/inventory/movements', {
      params: toParams(query),
    });
  }

  quotations(query: {
    status?: string;
    q?: string;
    page?: number;
    per_page?: number;
  }): Observable<Page<QuotationSummary>> {
    return this.http.get<Page<QuotationSummary>>('/api/admin/quotations', {
      params: toParams(query),
    });
  }

  quotation(id: string): Observable<QuotationDetail> {
    return this.http.get<QuotationDetail>(`/api/admin/quotations/${id}`);
  }

  setQuotationStatus(id: string, status: QuotationStatus): Observable<QuotationDetail> {
    return this.http.patch<QuotationDetail>(`/api/admin/quotations/${id}/status`, { status });
  }

  createMovement(input: MovementInput): Observable<Movement> {
    return this.http.post<Movement>('/api/admin/inventory/movements', input);
  }
}
