export interface CategoryRef {
  id: string;
  name: string;
  slug: string;
}

export interface Asset {
  id: string;
  type: string;
  storage_key: string;
  alt_text: string;
  sort_order: number;
}

export interface Dimensions {
  width_cm: number;
  height_cm: number;
  depth_cm: number;
}

export interface Product {
  id: string;
  slug: string;
  sku: string;
  name: string;
  description: string;
  /** Decimal como texto; referencial. */
  price: string;
  category: CategoryRef;
  dimensions: Dimensions;
  in_stock: boolean;
  has_model3d: boolean;
  assets: Asset[];
}

export interface Page<T> {
  items: T[];
  page: number;
  per_page: number;
  total: number;
}

export interface ProductQuery {
  category?: string;
  q?: string;
  page?: number;
  per_page?: number;
}
