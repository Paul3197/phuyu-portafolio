import { TestBed } from '@angular/core/testing';
import { Product } from './catalog.models';
import { MAX_QTY, QuoteDraft } from './quote-draft.service';

function product(id: string): Product {
  return {
    id,
    slug: id,
    sku: `SKU-${id}`,
    name: `Mueble ${id}`,
    description: '',
    price: '100.00',
    category: { id: 'c', name: 'Salas', slug: 'salas' },
    dimensions: { width_cm: 100, height_cm: 50, depth_cm: 40 },
    in_stock: true,
    has_model3d: true,
    assets: [],
  };
}

describe('QuoteDraft', () => {
  beforeEach(() => {
    sessionStorage.clear();
    TestBed.resetTestingModule();
  });

  it('suma cantidades del mismo producto y limita a 99', () => {
    const draft = TestBed.inject(QuoteDraft);
    draft.add(product('a'));
    draft.add(product('a'), 2);
    expect(draft.lines()).toHaveLength(1);
    expect(draft.lines()[0].quantity).toBe(3);
    draft.setQuantity('a', 500);
    expect(draft.lines()[0].quantity).toBe(MAX_QTY);
    draft.setQuantity('a', 0);
    expect(draft.lines()[0].quantity).toBe(1);
  });

  it('sobrevive a una recarga (sessionStorage) y se vacía con clear', () => {
    TestBed.inject(QuoteDraft).setFromDesign(
      [{ productId: 'a', name: 'A', sku: 'S', price: '1.00', quantity: 2 }],
      'design-1',
    );
    TestBed.resetTestingModule();
    const reloaded = TestBed.inject(QuoteDraft);
    expect(reloaded.lines()[0].quantity).toBe(2);
    expect(reloaded.designId()).toBe('design-1');
    reloaded.clear();
    expect(reloaded.lines()).toEqual([]);
    expect(reloaded.designId()).toBeNull();
  });

  it('ignora contenido corrupto en sessionStorage', () => {
    sessionStorage.setItem('nc.quote-draft', '{"lines":[{"productId":1}],"designId":5}');
    const draft = TestBed.inject(QuoteDraft);
    expect(draft.lines()).toEqual([]);
    expect(draft.designId()).toBeNull();
  });
});
