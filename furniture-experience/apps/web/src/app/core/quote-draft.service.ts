import { Injectable, signal } from '@angular/core';
import { Product } from './catalog.models';

export interface DraftLine {
  productId: string;
  name: string;
  sku: string;
  /** Solo para mostrar; el servidor recalcula el precio desde el catálogo. */
  price: string;
  quantity: number;
}

interface Stored {
  lines: DraftLine[];
  designId: string | null;
}

const KEY = 'nc.quote-draft';
export const MAX_QTY = 99;

/**
 * Selección de productos para cotizar. Vive en sessionStorage (sin tokens ni datos
 * personales) para que sobreviva a una recarga y funcione sin el visor 3D.
 */
@Injectable({ providedIn: 'root' })
export class QuoteDraft {
  readonly lines = signal<DraftLine[]>([]);
  readonly designId = signal<string | null>(null);

  constructor() {
    try {
      const raw = sessionStorage.getItem(KEY);
      if (raw) {
        const stored = JSON.parse(raw) as Partial<Stored>;
        this.lines.set(Array.isArray(stored.lines) ? stored.lines.filter(isLine) : []);
        this.designId.set(typeof stored.designId === 'string' ? stored.designId : null);
      }
    } catch {
      // sessionStorage no disponible o contenido corrupto: se empieza vacío.
    }
  }

  add(product: Product, quantity = 1): void {
    this.lines.update((lines) => {
      const found = lines.find((l) => l.productId === product.id);
      if (found) {
        return lines.map((l) =>
          l === found ? { ...l, quantity: Math.min(MAX_QTY, l.quantity + quantity) } : l,
        );
      }
      return [
        ...lines,
        {
          productId: product.id,
          name: product.name,
          sku: product.sku,
          price: product.price,
          quantity: Math.min(MAX_QTY, quantity),
        },
      ];
    });
    this.persist();
  }

  /** Reemplaza la selección por la de un diseño (una línea por producto, con su cantidad). */
  setFromDesign(lines: DraftLine[], designId: string | null): void {
    this.lines.set(lines);
    this.designId.set(designId);
    this.persist();
  }

  setQuantity(productId: string, quantity: number): void {
    const q = Math.min(MAX_QTY, Math.max(1, Math.round(quantity) || 1));
    this.lines.update((lines) =>
      lines.map((l) => (l.productId === productId ? { ...l, quantity: q } : l)),
    );
    this.persist();
  }

  remove(productId: string): void {
    this.lines.update((lines) => lines.filter((l) => l.productId !== productId));
    this.persist();
  }

  detachDesign(): void {
    this.designId.set(null);
    this.persist();
  }

  clear(): void {
    this.lines.set([]);
    this.designId.set(null);
    this.persist();
  }

  private persist(): void {
    try {
      const stored: Stored = { lines: this.lines(), designId: this.designId() };
      sessionStorage.setItem(KEY, JSON.stringify(stored));
    } catch {
      // Sin almacenamiento: la selección sigue en memoria durante la visita.
    }
  }
}

function isLine(value: unknown): value is DraftLine {
  const l = value as DraftLine;
  return (
    !!l &&
    typeof l.productId === 'string' &&
    typeof l.name === 'string' &&
    typeof l.sku === 'string' &&
    typeof l.price === 'string' &&
    Number.isInteger(l.quantity)
  );
}
