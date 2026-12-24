import './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { openApp } from './harness/hooks.ts';
import type { DesktopExportPanelProps } from '../src/desktop/components/ExportPanel/DesktopExportPanel.tsx';
import { isToldInPanel } from '../src/desktop/utils/exportToasts.ts';
import type { AudioExport } from '../src/types/api.ts';

const app = await openApp();
after(() => app.close());
const { DesktopExportPanel } = await app.load<typeof import('../src/desktop/components/ExportPanel/DesktopExportPanel.tsx')>('/src/desktop/components/ExportPanel/DesktopExportPanel.tsx');

const textOf = (markup: string): string => markup.replace(/<[^>]+>/g, '|').replace(/\|+/g, '|');

test('a running export takes a few lines of the panel: how far it is, the sleep line and its two buttons', () => {
  const props = { phase: 'running', sentencesDone: 18, sentencesTotal: 609, timeLeftText: 'about 8 min left', awakeText: 'The computer stays awake.', errorMessage: null, canStart: true } as DesktopExportPanelProps;
  assert.equal(textOf(renderToStaticMarkup(createElement(DesktopExportPanel, props))), '|Exporting · 2 %|about 8 min left|The computer stays awake.|Pause|Cancel export|');
});

test('the "Audiobook ready" card waits while the panel of its book says the same', () => {
  const job = { documentId: 'lamp-book' } as AudioExport;
  assert.deepEqual([null, 'another-book', 'lamp-book'].map((book) => isToldInPanel(job, book, { kind: 'idle' })), [false, false, true]);
  assert.equal(isToldInPanel(job, 'lamp-book', { kind: 'revealFailed' }), false, 'the panel does not tell this');
});
