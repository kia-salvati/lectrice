import { FakeAudio } from './harness/browser.ts';
import { buttonsOn, click, newPage, textsOn } from './harness/tinyDom.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { openApp } from './harness/hooks.ts';
import { nothing, refused, serve } from './harness/server.ts';

const app = await openApp();
after(() => app.close());
const { PausesRow } = await app.load<typeof import('../src/components/PausesRow/PausesRow.tsx')>('/src/components/PausesRow/PausesRow.tsx');
const { AnnounceContext } = await app.load<typeof import('../src/components/Announcer/useAnnounce.ts')>('/src/components/Announcer/useAnnounce.ts');
const { PREPARING_SHOWN_AFTER_MS } = await app.load<typeof import('../src/hooks/useShownStatus.ts')>('/src/hooks/useShownStatus.ts');

const openRow = async (t: TestContext) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  t.mock.method(console, 'error', () => {});
  let answer = (_isGood: boolean) => {};
  serve(async ({ url }) => {
    if (!url.pathname.endsWith('/sample')) return nothing;
    const isGood = await new Promise<boolean>((resolve) => { answer = resolve; });
    return isGood ? { status: 200, body: 'sample' } : refused('SpeechSynthesisFailed', 2003, 'Speech generation failed.', 500);
  });
  const said: string[] = [];
  const page = newPage();
  const root = createRoot(page);
  const settle = (action: () => void) => act(async () => {
    action();
    for (let turn = 0; turn < 5; turn += 1) await new Promise((resolve) => { setImmediate(resolve); });
  });
  await settle(() => root.render(createElement(AnnounceContext, { value: (text: string) => { said.push(text); } }, createElement(PausesRow, { voiceId: 'heart' }))));
  t.after(() => settle(() => root.unmount()));
  const button = () => buttonsOn(page).at(-1)!;
  return {
    said,
    says: (words: string) => textsOn(page).some((text) => text.includes(words)),
    button: () => [textsOn(button()).at(-1), button().attributes?.get('aria-busy')],
    press: () => settle(() => click(button())),
    wait: (ms: number) => settle(() => t.mock.timers.tick(ms)),
    answers: (isGood = true) => settle(() => answer(isGood)),
  };
};
const WORDS = 'Preparing audio…';

test('"Hear it" says that its sentences are being made, until they are heard', async (t) => {
  const row = await openRow(t);
  await row.press();
  assert.deepEqual([row.button(), row.says(WORDS)], [['Stop', 'true'], false], 'the sign at once, the words not for a moment that nobody notices');
  await row.wait(PREPARING_SHOWN_AFTER_MS);
  assert.deepEqual([row.says(WORDS), row.said], [true, [WORDS]]);
  await row.answers();
  assert.deepEqual([FakeAudio.current.paused, row.says(WORDS), row.button(), row.said], [false, false, ['Stop', 'false'], [WORDS]]);
});

test('sentences that are there already are heard without a word about it', async (t) => {
  const row = await openRow(t);
  await row.press();
  await row.answers();
  await row.wait(PREPARING_SHOWN_AFTER_MS);
  assert.deepEqual([row.says(WORDS), row.said], [false, []]);
});

test('the words go with the wait: after Stop, and when the sentences can’t be made', async (t) => {
  const row = await openRow(t);
  await row.press();
  await row.wait(PREPARING_SHOWN_AFTER_MS);
  await row.press();
  assert.deepEqual([row.says(WORDS), row.button()[0]], [false, 'Hear it']);
  await row.press();
  assert.equal(row.says(WORDS), false, 'the next wait begins anew');
  await row.wait(PREPARING_SHOWN_AFTER_MS);
  assert.equal(row.says(WORDS), true);
  await row.answers(false);
  assert.deepEqual([row.says(WORDS), row.says('Couldn\'t play the sample'), row.said], [false, true, [WORDS, WORDS]]);
});
