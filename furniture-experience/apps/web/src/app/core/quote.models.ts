export type RoomType = 'living' | 'dining' | 'bedroom';

export const ROOM_TYPE_LABEL: Record<RoomType, string> = {
  living: 'Sala',
  dining: 'Comedor',
  bedroom: 'Dormitorio',
};

export interface SceneItem {
  product_id: string;
  x_cm: number;
  z_cm: number;
  rotation_deg: number;
}

export interface DesignInput {
  room_type: RoomType;
  length_cm: number;
  width_cm: number;
  height_cm: number;
  items: SceneItem[];
}

export interface Design extends DesignInput {
  id: string;
  has_reference_image: boolean;
  created_at: string;
}

export interface QuotationInput {
  customer: { name: string; phone: string; email?: string };
  design_id?: string | null;
  notes?: string;
  items: { product_id: string; quantity: number }[];
}

/** Respuesta pública: solo referencia, estado y total calculado por el servidor. */
export interface QuotationCreated {
  reference: string;
  status: string;
  total: string;
  created_at: string;
}

export type QuotationStatus = 'new' | 'reviewing' | 'sent' | 'approved' | 'rejected' | 'cancelled';

export const STATUS_LABEL: Record<QuotationStatus, string> = {
  new: 'Nueva',
  reviewing: 'En revisión',
  sent: 'Enviada',
  approved: 'Aprobada',
  rejected: 'Rechazada',
  cancelled: 'Cancelada',
};

export const STATUS_ORDER: QuotationStatus[] = [
  'new',
  'reviewing',
  'sent',
  'approved',
  'rejected',
  'cancelled',
];

export interface QuotationSummary {
  id: string;
  reference: string;
  status: QuotationStatus;
  customer_name: string;
  customer_phone: string;
  total: string;
  items_count: number;
  has_design: boolean;
  created_at: string;
}

export interface QuotationItem {
  product_id: string | null;
  product_name: string;
  sku: string;
  unit_price: string;
  quantity: number;
  line_total: string;
  dimensions: { width_cm: number; height_cm: number; depth_cm: number };
}

export interface QuotationDetail {
  id: string;
  reference: string;
  status: QuotationStatus;
  /** Transiciones válidas decididas por el backend. */
  allowed_transitions: QuotationStatus[];
  customer: { name: string; phone: string; email: string | null };
  notes: string;
  subtotal: string;
  discount: string;
  total: string;
  items: QuotationItem[];
  design: {
    id: string;
    room_type: RoomType;
    length_cm: number;
    width_cm: number;
    height_cm: number;
    furniture_count: number;
    has_reference_image: boolean;
  } | null;
  created_at: string;
  updated_at: string;
}
