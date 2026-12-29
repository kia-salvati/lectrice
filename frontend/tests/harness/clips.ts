import { FakeAudio, WAV_HEAD_BYTES } from './browser.ts';

/** 24,000 samples a second for the ten seconds that every sentence takes. */
const SOUND_BYTES = 480_000;
/** Of the head only the lengths are true; its name stands where the format would be. */
const NAME = { from: 8, to: 40 };

/** From now on the fake element takes the length of a clip from its size. */
export const sendClipsWithSound = (): void => { FakeAudio.soundBytes = SOUND_BYTES; };

export const clipNamed = (name: string): Uint8Array<ArrayBuffer> => {
  const bytes = new Uint8Array(WAV_HEAD_BYTES + SOUND_BYTES);
  bytes.set(new TextEncoder().encode(name.padEnd(NAME.to - NAME.from)), NAME.from);
  const view = new DataView(bytes.buffer);
  view.setUint32(4, WAV_HEAD_BYTES - 8 + SOUND_BYTES, true);
  view.setUint32(NAME.to, SOUND_BYTES, true);
  return bytes;
};

/** Also of the rest of one. */
export const nameOf = async (clip: Blob): Promise<string> => (await clip.slice(NAME.from, NAME.to).text()).trim();
