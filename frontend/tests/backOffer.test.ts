import './harness/browser.ts';
import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { openApp, renderHook } from './harness/hooks.ts';

const app = await openApp();
after(() => app.close());
const { useBackOffer } = await app.load<typeof import('../src/pages/ReaderPage/useBackOffer.ts')>('/src/pages/ReaderPage/useBackOffer.ts');

test('the Back button goes after ten seconds, stands still under the pointer, and comes again with the next jump', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  let clock = 0;
  t.mock.method(performance, 'now', () => clock);
  const jumped = (arrival: number, backTo: number | null = 5) => ({ backTo, finished: 0, arrival });
  const offer = await renderHook((jumps: ReturnType<typeof jumped>) => useBackOffer(jumps, 'p. 37'), jumped(0, null));
  t.after(() => offer.unmount());
  const wait = (ms: number) => offer.after(() => {
    clock += ms;
    t.mock.timers.tick(ms);
  });
  assert.equal(offer.now.isShown, false);

  await offer.rerender(jumped(1));
  await wait(6000);
  await offer.after(() => offer.now.setHeld(true));
  await wait(60_000);
  assert.equal(offer.now.isShown, true);
  await offer.after(() => offer.now.setHeld(false));
  await wait(3999);
  assert.equal(offer.now.isShown, true);
  await wait(1);
  assert.equal(offer.now.isShown, false);

  await offer.rerender(jumped(2));
  assert.equal(offer.now.isShown, true);
  await wait(9999);
  assert.equal(offer.now.isShown, true);
  await offer.rerender(jumped(2, null));
  assert.equal(offer.now.isShown, false, 'settled: nothing to go back to');
});
