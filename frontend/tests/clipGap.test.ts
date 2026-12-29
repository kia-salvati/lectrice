import { test } from 'node:test';
import assert from 'node:assert/strict';
import { clipGapMs } from '../src/utils/clipGap.ts';
import { QUIET_IN_CLIPS_MS, QUIET_MS } from '../src/utils/timeLeft.ts';

const GAPS: Record<string, [userAgent: string, gapMs: number]> = {
  'the desktop app on Linux': ['Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15', 80],
  'the desktop app on Windows, not measured yet': ['Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36 Edg/142.0.0.0', 0],
  'Chrome on Linux': ['Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36', 0],
  'Firefox on Linux': ['Mozilla/5.0 (X11; Linux x86_64; rv:145.0) Gecko/20100101 Firefox/145.0', 0],
  'Safari on a Mac': ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15', 0],
  'a phone': ['Mozilla/5.0 (Linux; Android 16) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Mobile Safari/537.36', 0],
};

for (const [name, [userAgent, gapMs]] of Object.entries(GAPS)) test(`the time between two clips: ${name}`, () => assert.equal(clipGapMs(userAgent), gapMs));

test('on Linux Natural and Long are as long as they should be up to 2×: the change of clip is shorter than every pause that is added', () => {
  const [userAgent] = GAPS['the desktop app on Linux'];
  const fastest = 2;
  for (const pauses of ['natural', 'long'] as const) {
    for (const quietMs of Object.values(QUIET_MS[pauses])) assert.ok(clipGapMs(userAgent) * fastest <= quietMs - QUIET_IN_CLIPS_MS);
  }
});
