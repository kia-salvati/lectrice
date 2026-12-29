/** The programs that play the clips, as far as it matters how long they take to change to the next one. */
type SoundSystem = 'webKitGtk' | 'windows' | 'other';

/**
 * From the last sample of one clip to the first of the next, in ms of real time at any speed. The core makes the pause after a sentence shorter by it.
 * Not the silence that is heard between two sentences: that holds the quiet inside the clips, too, which the core has counted already.
 * WebKitGTK: 55 to 125 in recordings, with GStreamer 1.20 and 1.28. 0: not measured.
 */
const CLIP_GAP_MS: Record<SoundSystem, number> = { webKitGtk: 80, windows: 0, other: 0 };

const soundSystem = (userAgent: string): SoundSystem => {
  if (userAgent.includes('Windows')) return 'windows';
  // Chrome names WebKit, too, and Safari has another system under it.
  return userAgent.includes('Linux') && userAgent.includes('AppleWebKit') && !userAgent.includes('Chrome') ? 'webKitGtk' : 'other';
};

export const isWebKitGtk = (userAgent: string): boolean => soundSystem(userAgent) === 'webKitGtk';

export const clipGapMs = (userAgent: string): number => CLIP_GAP_MS[soundSystem(userAgent)];
