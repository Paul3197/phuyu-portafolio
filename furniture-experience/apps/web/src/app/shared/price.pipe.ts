import { Pipe, PipeTransform } from '@angular/core';

/** Formatea el precio decimal (texto) de la API solo para mostrarlo; no calcula. */
@Pipe({ name: 'price' })
export class PricePipe implements PipeTransform {
  transform(value: string): string {
    const [int, dec = '00'] = value.split('.');
    const grouped = int.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
    return `S/ ${grouped}.${dec.padEnd(2, '0').slice(0, 2)}`;
  }
}
