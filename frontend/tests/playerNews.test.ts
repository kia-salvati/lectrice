import './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';
import type { OpenedDocument } from '../src/types/document.ts';

const app = await openApp();
after(() => app.close());
const store = await app.load<typeof import('../src/player/playerStore.ts')>('/src/player/playerStore.ts');
const { useNews } = await app.load<typeof import('../src/player/useNews.ts')>('/src/player/useNews.ts');

const bookOf = (id: string): OpenedDocument => ({ id, title: `The ${id}`, sourceFileName: `${id}.pdf`, pageCount: 1, cleanerVersion: 1, pages: [], toc: [], blocks: [], lastSentenceId: null, listenedAt: null });

test('what the player tells goes after its time, and stands still while it is pointed at', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let clock = 0;
  t.mock.method(performance, 'now', () => clock);
  const news = await renderHook(() => {
    useNews();
    return { message: store.usePlayer((player) => player.message?.kind ?? null), waiting: store.usePlayer((player) => player.waiting?.document.id ?? null) };
  }, {});
  t.after(() => news.unmount());
  const wait = (ms: number) => news.after(() => {
    clock += ms;
    t.mock.timers.tick(ms);
  });

  await news.after(() => { store.listenTo(bookOf('kite')); });
  await news.after(() => { store.listenTo(bookOf('lamp')); });
  assert.deepEqual(news.now, { message: null, waiting: 'kite' });
  await wait(6000);
  await news.after(() => store.holdNews(true));
  await wait(60_000);
  assert.equal(news.now.waiting, 'kite');
  await news.after(() => store.holdNews(false));
  await news.after(() => store.renameBook('kite', 'Wind'));
  await wait(3999);
  assert.equal(news.now.waiting, 'kite', 'ten seconds without the time it was held; another name is no other message');
  await wait(1);
  assert.equal(news.now.waiting, null);

  await news.after(() => store.tellMessage('sentenceLeftOut'));
  await wait(5000);
  await news.after(() => store.tellMessage('sentenceLeftOut'));
  await wait(7999);
  assert.equal(news.now.message, 'sentenceLeftOut', 'the second one has its own eight seconds');
  await wait(1);
  assert.equal(news.now.message, null);
});

test('"Nothing is read in this book" goes with the book it is about', async (t) => {
  const kind = await renderHook(() => store.usePlayer((player) => player.message?.kind ?? null), {});
  t.after(() => kind.unmount());
  let leave = () => {};
  await kind.after(() => { leave = store.showBook(bookOf('boat')); });
  await kind.after(() => store.tellMessage('nothingIsRead'));
  assert.equal(kind.now, 'nothingIsRead');
  await kind.after(() => leave());
  assert.equal(kind.now, null);
  await kind.after(() => store.tellMessage('nothingIsRead'));
  await kind.after(() => { store.listenTo(bookOf('boat')); });
  assert.equal(kind.now, null, 'now it is read');
  await kind.after(() => store.tellMessage('sentenceLeftOut'));
  await kind.after(() => { store.listenTo(bookOf('kite')); });
  assert.equal(kind.now, 'sentenceLeftOut');
});
