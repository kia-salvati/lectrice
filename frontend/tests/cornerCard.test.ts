import './harness/browser.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';

const app = await openApp();
after(() => app.close());
const { DesktopCornerCard } = await app.load<typeof import('../src/desktop/DesktopCornerCard.tsx')>('/src/desktop/DesktopCornerCard.tsx');
const { DesktopExportToast } = await app.load<typeof import('../src/desktop/DesktopExportToast.tsx')>('/src/desktop/DesktopExportToast.tsx');
const { ImportCard } = await app.load<typeof import('../src/components/ImportCard/ImportCard.tsx')>('/src/components/ImportCard/ImportCard.tsx');

type Props = Parameters<typeof DesktopCornerCard>[0];
const REPORT = { phase: 'ended', total: 3, failures: [{ fileName: 'notes.pdf' }], leftOut: 0 };
const ADDING = { phase: 'importing', fileName: 'kite.pdf', number: 1, total: 3, leftOut: 0 };

/** The card in the corner while an audiobook is ready, too. */
const cardWith = async (t: TestContext, importCard: object | null): Promise<unknown> => {
  const props = {
    commandErrors: { current: null },
    removal: { removed: [] },
    toasts: { current: { id: 'x', documentId: 'lamp', title: 'The Lamp', status: 'done' } },
    saves: { saveStateOf: () => ({ kind: 'idle' }) },
    imports: { card: importCard },
    phone: { status: null, actions: {} },
    bookInPanel: null,
  } as unknown as Props;
  const corner = await renderHook(DesktopCornerCard, props);
  t.after(() => corner.unmount());
  return corner.now?.type;
};

test('PDFs that could not be opened are told before an audiobook that is ready; one that is being added waits', async (t) => {
  assert.equal(await cardWith(t, REPORT), ImportCard);
  assert.equal(await cardWith(t, null), DesktopExportToast, 'it stands there again once the report is dismissed');
  assert.equal(await cardWith(t, ADDING), DesktopExportToast);
});
