/** What the server puts before the samples of a clip, which are 16 bit in one channel. */
const HEAD_BYTES = 44;
const SAMPLE_BYTES = 2;
/** Of the quiet that every clip ends with (0.09 s) this much always stays, so that there is something to play. */
const SHORTEST_BYTES = 4000;

const uint32 = (value: number): ArrayBuffer => {
  const view = new DataView(new ArrayBuffer(4));
  view.setUint32(0, value, true);
  return view.buffer;
};

/** The clip from a place on, as a clip of its own. `from`: 0 its start, 1 its end. Nothing is read, so it is there at once. */
export const restOfWav = (clip: Blob, from: number): Blob => {
  const soundBytes = Math.max(0, clip.size - HEAD_BYTES);
  const latest = Math.max(0, soundBytes - SHORTEST_BYTES);
  const start = Math.floor(Math.min(soundBytes * from, latest) / SAMPLE_BYTES) * SAMPLE_BYTES;
  const restBytes = soundBytes - start;
  // Two lengths stand in the head: that of all that follows them, and that of the sound.
  return new Blob([clip.slice(0, 4), uint32(HEAD_BYTES - 8 + restBytes), clip.slice(8, 40), uint32(restBytes), clip.slice(HEAD_BYTES + start)], { type: clip.type });
};
