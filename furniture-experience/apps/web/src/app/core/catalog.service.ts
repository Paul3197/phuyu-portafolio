import { HttpClient, HttpParams } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { Observable } from 'rxjs';
import { CategoryRef, Page, Product, ProductQuery } from './catalog.models';

@Injectable({ providedIn: 'root' })
export class CatalogService {
  private readonly http = inject(HttpClient);

  categories(): Observable<CategoryRef[]> {
    return this.http.get<CategoryRef[]>('/api/categories');
  }

  products(query: ProductQuery = {}): Observable<Page<Product>> {
    let params = new HttpParams();
    for (const [key, value] of Object.entries(query)) {
      if (value !== undefined && value !== '') params = params.set(key, String(value));
    }
    return this.http.get<Page<Product>>('/api/products', { params });
  }

  product(idOrSlug: string): Observable<Product> {
    return this.http.get<Product>(`/api/products/${encodeURIComponent(idOrSlug)}`);
  }
}
