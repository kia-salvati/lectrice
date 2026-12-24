import './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import type { ReaderShell } from '../src/pages/ReaderPage/readerShell.ts';

const app = await openApp();
after(() => app.close());
const { usePlayerPanel } = await app.load<typeof import('../src/pages/ReaderPage/usePlayerPanel.ts')>('/src/pages/ReaderPage/usePlayerPanel.ts');

const shellAsking = (openAtExport: boolean, onOpenedAtExport: () => void): ReaderShell => ({ renderExportPanel: () => null, noVoiceNotice: null, voiceModelName: null, openSettings: () => {}, panelNotice: null, voiceStatus: null, booksVersion: 0, onListeningChange: () => {}, openAtExport, onOpenedAtExport });

test('"Open book" on an export card opens the panel at its export, also when the panel is open with the export hidden', async (t) => {
  let answered = 0;
  const onOpenedAtExport = () => { answered += 1; };
  const panel = await renderHook(usePlayerPanel, shellAsking(true, onOpenedAtExport));
  t.after(() => panel.unmount());
  assert.deepEqual([panel.now.isOpen, panel.now.exportChoice, answered], [true, true, 1]);

  await panel.rerender(shellAsking(false, onOpenedAtExport));
  await panel.after(() => panel.now.chooseExport(false));
  assert.deepEqual([panel.now.isOpen, panel.now.exportChoice], [true, false]);
  await panel.rerender(shellAsking(true, onOpenedAtExport));
  assert.deepEqual([panel.now.isOpen, panel.now.exportChoice, answered], [true, true, 2]);

  await panel.rerender(shellAsking(false, onOpenedAtExport));
  await panel.after(() => panel.now.setOpen(false));
  assert.deepEqual([panel.now.isOpen, panel.now.exportChoice], [false, null], 'a closed panel forgets the choice');
});
