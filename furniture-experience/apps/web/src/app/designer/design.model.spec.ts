import { describe, expect, it } from 'vitest';
import { exceedsRoom, normalizeRoom, rotatedHalfExtents } from './design.model';

const room = { length_cm: 500, width_cm: 400, height_cm: 260 };
const sofa = { width_cm: 200, height_cm: 85, depth_cm: 90 };

describe('design.model', () => {
  it('detecta objetos dentro y fuera', () => {
    const it0 = { uid: 'a', productId: 'p', x_cm: 0, z_cm: 0, rotation_deg: 0 };
    expect(exceedsRoom(it0, sofa, room)).toBe(false);
    expect(exceedsRoom({ ...it0, x_cm: 160 }, sofa, room)).toBe(true);
    expect(exceedsRoom({ ...it0, x_cm: 150 }, sofa, room)).toBe(false);
  });
  it('considera la rotación', () => {
    const h = rotatedHalfExtents(sofa, 90);
    expect(h.hx).toBeCloseTo(45);
    expect(h.hz).toBeCloseTo(100);
  });
  it('avisa si el mueble es más alto que la habitación', () => {
    const it0 = { uid: 'a', productId: 'p', x_cm: 0, z_cm: 0, rotation_deg: 0 };
    expect(exceedsRoom(it0, { ...sofa, height_cm: 300 }, room)).toBe(true);
  });
  it('limita dimensiones de la habitación', () => {
    expect(normalizeRoom({ length_cm: 10, width_cm: 5000, height_cm: NaN })).toEqual({
      length_cm: 200,
      width_cm: 1200,
      height_cm: 200,
    });
  });
});
