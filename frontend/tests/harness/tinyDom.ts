/** Enough of a page for React to draw a few elements in the harness's browser, without finding any or knowing where they are. Import it after `browser.ts`. */
import { FakeElement } from './browser.ts';

class TinyElement extends FakeElement {
  namespaceURI = 'http://www.w3.org/1999/xhtml';
  childNodes: unknown[] = [];
  parentNode: TinyElement | null = null;
  style = { setProperty: () => {} };
  dataset: Record<string, string> = {};
  attributes = new Map<string, string>();
  textContent = '';
  offsetHeight = 40;
  offsetTop = 0;
  constructor(kind: string) {
    super(kind);
    this.nodeName = kind.toUpperCase();
    this.tagName = kind.toUpperCase();
    this.ownerDocument = document;
  }
  get firstChild() { return this.childNodes[0] ?? null; }
  get lastChild() { return this.childNodes.at(-1) ?? null; }
  appendChild(child: TinyElement) { this.childNodes.push(child); child.parentNode = this; return child; }
  insertBefore(child: TinyElement, before: TinyElement) { this.childNodes.splice(this.childNodes.indexOf(before), 0, child); child.parentNode = this; return child; }
  removeChild(child: TinyElement) { this.childNodes = this.childNodes.filter((other) => other !== child); child.parentNode = null; return child; }
  setAttribute(name: string, value: string) { this.attributes.set(name, String(value)); }
  removeAttribute(name: string) { this.attributes.delete(name); }
  toggleAttribute() {}
  getBoundingClientRect() { return { top: 0, bottom: 40, left: 0, right: 100, width: 100, height: 40 }; }
  contains() { return false; }
  querySelector() { return null; }
  querySelectorAll() { return []; }
  showModal() {}
  show() {}
  close() {}
  focus() {}
}

const text = (data: string) => ({ nodeType: 3, nodeValue: data, data, ownerDocument: document, parentNode: null });
Object.assign(document, {
  createElement: (kind: string) => new TinyElement(kind),
  createElementNS: (_space: string, kind: string) => new TinyElement(kind),
  createTextNode: text,
  documentElement: new TinyElement('html'),
});
Object.assign(globalThis, {
  history: { state: null, pushState: () => {}, back: () => {} },
  matchMedia: () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }),
  MutationObserver: class { observe() {} disconnect() {} },
  ResizeObserver: class { observe() {} unobserve() {} disconnect() {} },
  IntersectionObserver: class { observe() {} disconnect() {} },
  requestAnimationFrame: (frame: () => void) => setTimeout(frame, 0),
  getSelection: () => null,
});

interface Drawn { nodeName?: string; childNodes?: Drawn[]; textContent?: string; nodeValue?: string; attributes?: Map<string, string>; }
/** Every piece of text on it, in its order. */
export const textsOn = (page: object): string[] => {
  const { childNodes = [], nodeValue, textContent } = page as Drawn;
  return [nodeValue ?? textContent ?? '', ...childNodes.flatMap(textsOn)].filter(Boolean);
};

/** Every button on it, in its order. */
export const buttonsOn = (page: object): Drawn[] => {
  const { nodeName, childNodes = [] } = page as Drawn;
  return [...(nodeName === 'BUTTON' ? [page as Drawn] : []), ...childNodes.flatMap(buttonsOn)];
};
/** What React would call for a click: the harness has no events that rise through a page. */
export const click = (button: object): void => {
  const [, props] = Object.entries(button).find(([key]) => key.startsWith('__reactProps'))!;
  (props as { onClick: (event: object) => void }).onClick({ detail: 1 });
};

export const newPage = (): Element => new TinyElement('div') as unknown as Element;
