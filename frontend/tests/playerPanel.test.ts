import './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import type { ReaderShell } from '../src/pages/ReaderPage/readerShell.ts';

const app = await openApp();
after(() => app.close());
const { usePlayerPanel } = await app.load<typeof import('../src/pages/ReaderPage/usePlayerPanel.ts')>('/src/pages/ReaderPage/usePlayerPanel.ts');
const usePanel = ({ isHeard = true, ...shell }: ReaderShell & { isHeard?: boolean }) => usePlayerPanel(shell, isHeard);

const shellAsking = (openAtExport: boolean, onOpenedAtExport: () => void): ReaderShell => ({ renderExportPanel: () => null, noVoiceNotice: null, voiceModelName: null, openSettings: () => {}, panelNotice: null, voiceStatus: null, booksVersion: 0, openAtExport, onOpenedAtExport });

test('"Open book" on an export card opens the panel at its export, also when the panel is open with the export hidden', async (t) => {
  let answered = 0;
  const onOpenedAtExport = () => { answered += 1; };
  const panel = await renderHook(usePanel, shellAsking(true, onOpenedAtExport));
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

test('the list of voices takes the place of the panel until it is left, the panel closes, or an export is to be seen', async (t) => {
  const panel = await renderHook(usePanel, shellAsking(false, () => {}));
  t.after(() => panel.unmount());
  await panel.after(() => panel.now.setOpen(true));
  await panel.after(() => panel.now.openVoices());
  assert.equal(panel.now.voiceList, 'open');
  await panel.after(() => panel.now.leaveVoices());
  assert.equal(panel.now.voiceList, 'left', 'the focus goes back to where it was');
  await panel.after(() => panel.now.openVoices());
  await panel.after(() => panel.now.setOpen(false));
  await panel.after(() => panel.now.setOpen(true));
  assert.equal(panel.now.voiceList, 'unopened');
  await panel.after(() => panel.now.openVoices());
  await panel.rerender(shellAsking(true, () => {}));
  assert.deepEqual([panel.now.isOpen, panel.now.voiceList, panel.now.exportChoice], [true, 'unopened', true]);
});

test('the panel goes with the player when another book takes over, and does not come back by itself with the voice', async (t) => {
  const shell = shellAsking(false, () => {});
  const panel = await renderHook(usePanel, shell);
  t.after(() => panel.unmount());
  await panel.after(() => panel.now.setOpen(true));
  await panel.after(() => panel.now.openVoices());
  await panel.rerender({ ...shell, isHeard: false });
  assert.equal(panel.now.isOpen, false);
  await panel.rerender({ ...shell, isHeard: true });
  assert.deepEqual([panel.now.isOpen, panel.now.voiceList], [false, 'unopened']);
});
