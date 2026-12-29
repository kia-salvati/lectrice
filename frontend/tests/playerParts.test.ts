import './harness/browser.ts';
import { after, test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { isValidElement } from 'react';
import type { ReactElement } from 'react';
import { openApp, renderHook } from './harness/hooks.ts';
import { buildPlaybackOrder } from '../src/utils/playbackOrder.ts';
import { smallPlayer } from '../src/utils/smallPlayer.ts';
import type { HeardBookFacts } from '../src/utils/smallPlayer.ts';

const app = await openApp();
after(() => app.close());
const { SmallPlayer } = await app.load<typeof import('../src/components/SmallPlayer/SmallPlayer.tsx')>('/src/components/SmallPlayer/SmallPlayer.tsx');
const { ListenButton } = await app.load<typeof import('../src/components/ListenButton/ListenButton.tsx')>('/src/components/ListenButton/ListenButton.tsx');
const { MiniPlayer } = await app.load<typeof import('../src/components/MiniPlayer/MiniPlayer.tsx')>('/src/components/MiniPlayer/MiniPlayer.tsx');
const { useKeptFocus } = await app.load<typeof import('../src/hooks/useKeptFocus.ts')>('/src/hooks/useKeptFocus.ts');

type Drawn = ReactElement<Record<string, unknown> & { children?: unknown }>;
/** Every element that is drawn, in the order of Tab; parts of other components stay closed. */
const elements = (node: unknown): Drawn[] => {
  if (Array.isArray(node)) return node.flatMap(elements);
  return isValidElement(node) ? [node as Drawn, ...elements((node as Drawn).props.children)] : [];
};
const textOf = (node: unknown): string => {
  if (Array.isArray(node)) return node.map(textOf).join('');
  if (isValidElement(node)) return textOf((node as Drawn).props.children);
  return typeof node === 'string' ? node : '';
};
const buttonsOf = (node: unknown) => elements(node).filter(({ type }) => type === 'button').map(({ props }) => props['aria-label'] ?? textOf(props.children));
const nothing = () => {};
const focus = { mainRef: { current: null }, onFocus: nothing, onBlur: nothing };

const LONG = 'A Field Guide to the Quiet Streets of Northern Towns';
const heard: HeardBookFacts = { title: LONG, pageLabel: '265', status: 'playing', isWaiting: false, hasFailed: false };

const drawSmall = async (t: TestContext, facts: Partial<HeardBookFacts>, more: object = {}) => {
  const props = { shown: smallPlayer({ ...heard, ...facts }, { isLibrary: false }), sleep: null, canGoBack: true, canGoForward: true, isInDialog: false, onTogglePlay: nothing, onPrevious: nothing, onNext: nothing, onStartAgain: nothing, onLibrary: nothing, onOpenBook: nothing, ...more };
  const drawn = await renderHook(SmallPlayer, props as Parameters<typeof SmallPlayer>[0]);
  t.after(() => drawn.unmount());
  return drawn.now;
};

test('the small player: its buttons in order, and a name for each', async (t) => {
  const name = `Back to ${LONG}, page 265`;
  const buttons = async (facts: Partial<HeardBookFacts>) => buttonsOf(await drawSmall(t, facts));
  assert.deepEqual(await buttons({}), ['Previous sentence', 'Pause', 'Next sentence', name]);
  assert.deepEqual(await buttons({ status: 'paused' }), ['Previous sentence', 'Play', 'Next sentence', name]);
  assert.deepEqual(await buttons({ status: 'ended' }), [name, 'Start again', 'Library']);
  assert.deepEqual(await buttons({ status: 'paused', hasFailed: true }), [name]);
});

test('the small player: only its state is told, and the bars are there while it plays', async (t) => {
  const told = (node: unknown) => elements(node).filter(({ props }) => props.role === 'status').map(textOf);
  const hasBars = (node: unknown) => elements(node).some(({ type }) => typeof type === 'function' && type.name === 'PlayingBars');
  const playing = await drawSmall(t, {});
  const paused = await drawSmall(t, { status: 'paused' });
  assert.deepEqual([told(playing), hasBars(playing), told(paused), hasBars(paused)], [['Playing'], true, ['Paused'], false]);
});

test('the small player: at the first sentence the button before keeps the focus and does nothing', async (t) => {
  const first = elements(await drawSmall(t, {}, { canGoBack: false })).find(({ props }) => props['aria-label'] === 'Previous sentence')!;
  assert.deepEqual([first.props['aria-disabled'], first.props.disabled, first.props.onClick], [true, undefined, undefined]);
});

test('"Listen to …": the eye gets the short name, set apart, the ear the whole one', async (t) => {
  const drawn = await renderHook(ListenButton, { title: LONG, onListen: nothing, focus, offers: null });
  t.after(() => drawn.unmount());
  const button = elements(drawn.now).find(({ type }) => type === 'button')!;
  const visible = elements(button.props.children).filter(({ type }) => type === 'span' || type === 'bdi').map((part) => [part.type, textOf(part)]);
  assert.deepEqual(visible, [['span', 'Listen to'], ['bdi', 'A Field Guide to the Quiet Streets of…']]);
  assert.deepEqual([button.props['aria-label'], button.props.title], [`Listen to ${LONG}`, `Listen to ${LONG}`]);
  assert.ok(String(button.props['aria-label']).startsWith(visible.map(([, text]) => text).join(' ').replace('…', '')));
});

test('the pill of the book itself: "Start again" and "Library" stand in place of the three buttons once it is finished', async (t) => {
  const pill = async (playerState: 'paused' | 'ended') => {
    const props = { playerState, statusParts: [], sleep: null, canGoBack: true, canGoForward: true, showBackToCurrent: false, focus, offers: null, popover: null, popoverId: 'p', isPopoverOpen: false, showChaptersButton: true, isChaptersOpen: false, chaptersPanelId: 'c' };
    const drawn = await renderHook(MiniPlayer, props as unknown as Parameters<typeof MiniPlayer>[0]);
    t.after(() => drawn.unmount());
    return buttonsOf(drawn.now);
  };
  assert.deepEqual(await pill('paused'), ['Previous sentence', 'Play', 'Next sentence', 'Chapters', 'More controls']);
  assert.deepEqual(await pill('ended'), ['Start again', 'Library', 'Chapters', 'More controls']);
});

test('buttons that take each other\'s place keep the focus, and take it from nowhere else', async (t) => {
  const kept = await renderHook(({ buttons }: { buttons: string }) => useKeptFocus(buttons), { buttons: 'pill' });
  t.after(() => kept.unmount());
  let focused = 0;
  kept.now.mainRef.current = { focus: () => { focused += 1; } } as unknown as HTMLButtonElement;
  await kept.rerender({ buttons: 'finished' });
  assert.equal(focused, 0, 'the focus was elsewhere');
  kept.now.onFocus();
  await kept.rerender({ buttons: 'pill' });
  assert.equal(focused, 1);
  kept.now.onBlur();
  await kept.rerender({ buttons: 'finished' });
  assert.equal(focused, 1);
});

test('a finished book has no time left, neither the whole of it nor its last chapter', async (t) => {
  const { TimeLeft } = await app.load<typeof import('../src/components/PlayerPopover/TimeLeft.tsx')>('/src/components/PlayerPopover/TimeLeft.tsx');
  const { chapterLine } = await app.load<typeof import('../src/pages/ReaderPage/readerText.ts')>('/src/pages/ReaderPage/readerText.ts');
  const timeLeft = await renderHook(TimeLeft, { seconds: 4, isFinished: false });
  t.after(() => timeLeft.unmount());
  assert.match(String(timeLeft.now), /^under a minute left/);
  await timeLeft.rerender({ seconds: 4, isFinished: true });
  assert.equal(timeLeft.now, 'Finished');

  const order = buildPlaybackOrder({ blocks: [{ id: 0, kind: 'paragraph', pageIndex: 1, sentences: [0, 1, 2, 3].map((id) => ({ id, text: 'The tide came in.', pageIndex: 1 })) }] }, { skippedBlocks: false, footnotes: false });
  const line = (isFinished: boolean) => chapterLine({ toc: [{ id: 0, title: 'The Tide', level: 1, sentenceId: 0, pageIndex: 1 }], location: { chapterIndex: 0, sectionIndex: null }, sentenceId: 3, sentenceCount: 4, order, pace: { pauses: 'natural', rate: 1 }, isFinished }).progressText;
  assert.deepEqual([line(false), line(true)], ['75 % of this chapter · under a minute left in it', '75 % of this chapter']);
});
