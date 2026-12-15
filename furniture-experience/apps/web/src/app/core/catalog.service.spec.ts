import { provideHttpClient } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { PricePipe } from '../shared/price.pipe';
import { CatalogService } from './catalog.service';

describe('CatalogService', () => {
  let http: HttpTestingController;
  let service: CatalogService;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [provideHttpClient(), provideHttpClientTesting()],
    });
    http = TestBed.inject(HttpTestingController);
    service = TestBed.inject(CatalogService);
  });

  it('envía solo los filtros definidos', () => {
    service.products({ category: 'sofas', q: '', page: 2 }).subscribe();
    const req = http.expectOne((r) => r.url === '/api/products');
    expect(req.request.params.get('category')).toBe('sofas');
    expect(req.request.params.get('page')).toBe('2');
    expect(req.request.params.has('q')).toBe(false);
    req.flush({ items: [], page: 2, per_page: 9, total: 0 });
  });

  it('codifica el slug del producto', () => {
    service.product('a b').subscribe();
    http.expectOne('/api/products/a%20b').flush({});
  });
});

describe('PricePipe', () => {
  it('formatea sin usar floats', () => {
    const pipe = new PricePipe();
    expect(pipe.transform('1299.9')).toBe('S/ 1,299.90');
    expect(pipe.transform('850')).toBe('S/ 850.00');
  });
});
