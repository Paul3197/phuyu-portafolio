import { HttpClient, provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { Router, provideRouter } from '@angular/router';
import { authInterceptor } from './auth.interceptor';
import { AuthService } from './auth.service';

const SESSION = { user: { id: 'u1', email: 'a@x.test', role: 'admin' }, csrf_token: 'tok123' };

describe('autenticación de administración', () => {
  let http: HttpClient;
  let backend: HttpTestingController;
  let auth: AuthService;

  beforeEach(() => {
    TestBed.configureTestingModule({
      providers: [
        provideRouter([]),
        provideHttpClient(withInterceptors([authInterceptor])),
        provideHttpClientTesting(),
      ],
    });
    http = TestBed.inject(HttpClient);
    backend = TestBed.inject(HttpTestingController);
    auth = TestBed.inject(AuthService);
  });

  afterEach(() => backend.verify());

  it('guarda el token CSRF solo en memoria tras el login', () => {
    auth.login('a@x.test', 'x').subscribe();
    backend.expectOne('/api/auth/login').flush(SESSION);
    expect(auth.csrfToken()).toBe('tok123');
    expect(localStorage.length).toBe(0);
    expect(sessionStorage.length).toBe(0);
  });

  it('firma las operaciones mutables y no las lecturas', () => {
    auth.login('a@x.test', 'x').subscribe();
    backend.expectOne('/api/auth/login').flush(SESSION);

    http.get('/api/admin/products').subscribe();
    expect(backend.expectOne('/api/admin/products').request.headers.has('X-CSRF-Token')).toBe(
      false,
    );

    http.post('/api/admin/inventory/movements', {}).subscribe();
    const post = backend.expectOne('/api/admin/inventory/movements');
    expect(post.request.headers.get('X-CSRF-Token')).toBe('tok123');
    post.flush({});
  });

  it('un 401 en un endpoint admin cierra la sesión local y vuelve al login', () => {
    const navigate = vi.spyOn(TestBed.inject(Router), 'navigateByUrl').mockResolvedValue(true);
    auth.login('a@x.test', 'x').subscribe();
    backend.expectOne('/api/auth/login').flush(SESSION);

    http.get('/api/admin/dashboard').subscribe({ error: () => undefined });
    backend
      .expectOne('/api/admin/dashboard')
      .flush({ error: { code: 'unauthorized' } }, { status: 401, statusText: 'Unauthorized' });

    expect(auth.user()).toBeNull();
    expect(navigate).toHaveBeenCalledWith('/admin/login');
  });

  it('restore() devuelve false sin sesión en el servidor', () => {
    let result: boolean | undefined;
    auth.restore().subscribe((ok) => (result = ok));
    backend
      .expectOne('/api/auth/me')
      .flush({ error: { code: 'unauthorized' } }, { status: 401, statusText: 'Unauthorized' });
    expect(result).toBe(false);
  });
});
