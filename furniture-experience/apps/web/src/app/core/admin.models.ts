import { Product } from './catalog.models';

export interface AdminUser {
  id: string;
  email: string;
  role: 'admin';
}

export interface SessionInfo {
  user: AdminUser;
  csrf_token: string;
}

export interface AdminProduct extends Product {
  stock_quantity: number;
  min_stock: number;
  is_active: boolean;
  created_at: string;
  updated_at: string;
}

/** Cuerpo de POST/PUT; el stock no se envía (solo cambia con movimientos). */
export interface ProductInput {
  category_id: string;
  sku: string;
  slug: string;
  name: string;
  description: string;
  /** Decimal como texto, p. ej. "1299.90". */
  price: string;
  width_cm: number;
  height_cm: number;
  depth_cm: number;
  min_stock: number;
  is_active: boolean;
}

export interface AssetInput {
  type: 'image' | 'model3d';
  storage_key: string;
  alt_text: string;
}

export interface StockItem {
  id: string;
  sku: string;
  name: string;
  stock_quantity: number;
  min_stock: number;
  is_active: boolean;
  low_stock: boolean;
}

export type MovementType = 'in' | 'out' | 'adjustment';

export interface Movement {
  id: string;
  product_id: string;
  sku: string;
  product_name: string;
  movement_type: MovementType;
  quantity_delta: number;
  stock_after: number;
  reason: string;
  reference: string | null;
  created_by_email: string | null;
  created_at: string;
}

export interface MovementInput {
  product_id: string;
  movement_type: MovementType;
  quantity: number;
  reason: string;
  reference?: string;
}

export interface Dashboard {
  products_total: number;
  products_active: number;
  low_stock: number;
  out_of_stock: number;
  quotations_new: number;
  recent_movements: Movement[];
}

export interface ApiErrorBody {
  error: { code: string; message: string; fields?: { field: string; message: string }[] };
}

/** Convierte un producto en el cuerpo de PUT (solo mapeo de campos). */
export function productToInput(
  p: AdminProduct,
  overrides: Partial<ProductInput> = {},
): ProductInput {
  return {
    category_id: p.category.id,
    sku: p.sku,
    slug: p.slug,
    name: p.name,
    description: p.description,
    price: p.price,
    width_cm: p.dimensions.width_cm,
    height_cm: p.dimensions.height_cm,
    depth_cm: p.dimensions.depth_cm,
    min_stock: p.min_stock,
    is_active: p.is_active,
    ...overrides,
  };
}
