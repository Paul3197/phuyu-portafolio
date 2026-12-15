import { Dimensions } from '../core/catalog.models';

/** Unidades del diseño en cm; la conversión a unidades Three.js ocurre solo en el visor. */
export interface RoomSize {
  length_cm: number;
  width_cm: number;
  height_cm: number;
}

export interface PlacedItem {
  uid: string;
  productId: string;
  /** Posición del centro en el plano X/Z de la habitación (cm, origen en el centro). */
  x_cm: number;
  z_cm: number;
  rotation_deg: number;
}

export const ROOM_LIMITS = {
  length: { min: 200, max: 1200 },
  width: { min: 200, max: 1200 },
  height: { min: 200, max: 400 },
} as const;

export const DEFAULT_ROOM: RoomSize = { length_cm: 500, width_cm: 400, height_cm: 260 };
export const ROTATION_STEP_DEG = 15;

export function clamp(v: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, v));
}

export function normalizeRoom(r: RoomSize): RoomSize {
  const n = (v: number, l: { min: number; max: number }) =>
    clamp(Number.isFinite(v) ? Math.round(v) : l.min, l.min, l.max);
  return {
    length_cm: n(r.length_cm, ROOM_LIMITS.length),
    width_cm: n(r.width_cm, ROOM_LIMITS.width),
    height_cm: n(r.height_cm, ROOM_LIMITS.height),
  };
}

export function normalizeDeg(deg: number): number {
  return ((deg % 360) + 360) % 360;
}

/** Semiancho/semiprofundidad de la caja alineada a los ejes tras rotar sobre Y. */
export function rotatedHalfExtents(d: Dimensions, rotationDeg: number): { hx: number; hz: number } {
  const r = (rotationDeg * Math.PI) / 180;
  const c = Math.abs(Math.cos(r));
  const s = Math.abs(Math.sin(r));
  return {
    hx: (d.width_cm * c + d.depth_cm * s) / 2,
    hz: (d.width_cm * s + d.depth_cm * c) / 2,
  };
}

/** true si el bounding box (en planta) sale del área de la habitación. */
export function exceedsRoom(item: PlacedItem, d: Dimensions, room: RoomSize): boolean {
  const { hx, hz } = rotatedHalfExtents(d, item.rotation_deg);
  const eps = 0.01;
  return (
    item.x_cm - hx < -room.length_cm / 2 - eps ||
    item.x_cm + hx > room.length_cm / 2 + eps ||
    item.z_cm - hz < -room.width_cm / 2 - eps ||
    item.z_cm + hz > room.width_cm / 2 + eps ||
    d.height_cm > room.height_cm + eps
  );
}

/** Escala del modelo: sale de las dimensiones reales, nunca se deforma. */
export function targetSize(d: Dimensions): { x: number; y: number; z: number } {
  return { x: d.width_cm, y: d.height_cm, z: d.depth_cm };
}
