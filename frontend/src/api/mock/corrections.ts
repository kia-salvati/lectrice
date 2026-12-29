import type { Correction } from '../../types/correction';
import { mockError } from './mockError';
import { isScenarioActive } from './scenario';

/** The core's list (`spoken/entries.rs`). */
let items: Correction[] = [
  { id: 'titles', kind: 'rule', name: 'Titles before a name', explanation: 'Mr., Mrs., Ms., Dr. and Prof. are read in full, without a stop after the dot.', examples: [{ written: 'Dr. Smith', spoken: 'Doctor Smith' }, { written: 'Mr. Brown', spoken: 'Mister Brown' }], on: true },
  { id: 'rulers', kind: 'rule', name: 'Kings, queens and popes', explanation: 'The Roman numeral after a ruler’s name is read as “the Eighth”.', examples: [{ written: 'Henry VIII', spoken: 'Henry the Eighth' }, { written: 'Elizabeth II', spoken: 'Elizabeth the Second' }], on: true },
  { id: 'chapters', kind: 'rule', name: 'Numbered chapters and parts', explanation: 'A Roman numeral after a word like Chapter, Part or World War is read as a number.', examples: [{ written: 'Chapter IV', spoken: 'Chapter 4' }, { written: 'World War I', spoken: 'World War One' }], on: true },
  { id: 'money', kind: 'rule', name: 'Amounts of money', explanation: 'The currency is read after the number, as people say it.', examples: [{ written: '$3.5 million', spoken: '3.5 million dollars' }, { written: '£19.99', spoken: '19 pounds and 99 pence' }], on: true },
  { id: 'saints-and-streets', kind: 'rule', name: 'Saints and streets', explanation: 'St. is read as Saint before a name and as Street after one.', examples: [{ written: 'St. Paul', spoken: 'Saint Paul' }, { written: 'Baker St., London', spoken: 'Baker Street, London' }], on: true },
  { id: 'before-numbers', kind: 'rule', name: 'Short forms before a number', explanation: 'No., Fig., Vol. and p. are read in full when a number follows.', examples: [{ written: 'See No. 5', spoken: 'See Number 5' }, { written: 'Fig. 3', spoken: 'Figure 3' }], on: true },
  { id: 'comparisons', kind: 'rule', name: 'Less than and greater than', explanation: 'The signs < and > are read between numbers and single letters. In menus and code they stay silent.', examples: [{ written: 'n < 10', spoken: 'n less than 10' }, { written: 'a > b', spoken: 'a greater than b' }], on: true },
  { id: 'versus', kind: 'word', name: 'Versus', explanation: 'The short form is read as the whole word.', examples: [{ written: 'vs.', spoken: 'versus' }, { written: 'vs', spoken: 'versus' }], on: true },
  { id: 'approximately', kind: 'word', name: 'Approximately', explanation: 'The short form is read as the whole word.', examples: [{ written: 'approx.', spoken: 'approximately' }], on: true },
];

export const listMockCorrections = (): Correction[] => items;

export const switchMockCorrection = (id: string, on: boolean): Correction => {
  if (isScenarioActive('diskFull')) throw mockError('StorageFull', "There isn't enough free space.", 507);
  const entry = items.find((item) => item.id === id);
  if (!entry) throw mockError('CorrectionNotFound', 'Correction not found.', 404);
  const next = { ...entry, on };
  items = items.map((item) => (item.id === id ? next : item));
  return next;
};
