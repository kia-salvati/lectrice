/** In percent. Never less than the first: a volume of nothing would look as if the voice were broken. */
export const MIN_VOLUME_PERCENT = 5;
export const MAX_VOLUME_PERCENT = 100;
export const VOLUME_STEP_PERCENT = 5;

const WHOLE_PERCENT = /^\d{1,3}$/;

/** What the last start stored. Anything that is no volume counts as the full one. */
export const parseVolumePercent = (stored: string | null): number => {
  const percent = stored !== null && WHOLE_PERCENT.test(stored) ? Number(stored) : MAX_VOLUME_PERCENT;
  if (percent < MIN_VOLUME_PERCENT || percent > MAX_VOLUME_PERCENT) return MAX_VOLUME_PERCENT;
  return Math.round(percent / VOLUME_STEP_PERCENT) * VOLUME_STEP_PERCENT;
};
