import { Routes } from '@angular/router';
import { adminGuard } from './core/admin.guard';

export const routes: Routes = [
  {
    path: '',
    title: 'NÓRDICA CASA',
    loadComponent: () => import('./pages/home').then((m) => m.Home),
  },
  {
    path: 'catalogo',
    title: 'Catálogo — NÓRDICA CASA',
    loadComponent: () => import('./pages/catalog').then((m) => m.Catalog),
  },
  {
    path: 'catalogo/:slug',
    title: 'Producto — NÓRDICA CASA',
    loadComponent: () => import('./pages/product-detail').then((m) => m.ProductDetail),
  },
  {
    path: 'disenador',
    title: 'Diseñador — NÓRDICA CASA',
    loadComponent: () => import('./designer/designer').then((m) => m.Designer),
  },
  {
    path: 'cotizacion',
    title: 'Cotización — NÓRDICA CASA',
    loadComponent: () => import('./pages/quotation').then((m) => m.Quotation),
  },
  {
    path: 'admin/login',
    title: 'Acceso — NÓRDICA CASA',
    loadComponent: () => import('./admin/login').then((m) => m.AdminLogin),
  },
  {
    path: 'admin',
    canActivate: [adminGuard],
    loadComponent: () => import('./admin/shell').then((m) => m.AdminShell),
    children: [
      {
        path: '',
        title: 'Panel — NÓRDICA CASA',
        loadComponent: () => import('./admin/dashboard').then((m) => m.AdminDashboard),
      },
      {
        path: 'productos',
        title: 'Productos — NÓRDICA CASA',
        loadComponent: () => import('./admin/products').then((m) => m.AdminProducts),
      },
      {
        path: 'productos/nuevo',
        title: 'Nuevo producto — NÓRDICA CASA',
        loadComponent: () => import('./admin/product-form').then((m) => m.AdminProductForm),
      },
      {
        path: 'productos/:id',
        title: 'Editar producto — NÓRDICA CASA',
        loadComponent: () => import('./admin/product-form').then((m) => m.AdminProductForm),
      },
      {
        path: 'inventario',
        title: 'Inventario — NÓRDICA CASA',
        loadComponent: () => import('./admin/inventory').then((m) => m.AdminInventory),
      },
      {
        path: 'cotizaciones',
        title: 'Cotizaciones — NÓRDICA CASA',
        loadComponent: () => import('./admin/quotations').then((m) => m.AdminQuotations),
      },
      {
        path: 'cotizaciones/:id/imprimir',
        title: 'Cotización imprimible — NÓRDICA CASA',
        loadComponent: () => import('./admin/quotation-print').then((m) => m.AdminQuotationPrint),
      },
    ],
  },
  { path: '**', redirectTo: '' },
];
