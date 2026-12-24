/** Speeds are whole percent, because 1.1 has no exact binary number and adding 0.05 drifts. Mirrored by the phone; `shared-cases/speed-grid.json` holds both to it. */
export const MIN_SPEED_PERCENT = 75;
export const MAX_SPEED_PERCENT = 200;
export const SPEED_STEP_PERCENT = 5;
export const DEFAULT_SPEED_PERCENT = 100;
export const SPEED_SHORTCUTS: readonly number[] = [75, 100, 125, 150, 175, 200];

/** The nearest step inside the range. */
export const toSpeedStep = (percent: number): number => Math.min(MAX_SPEED_PERCENT, Math.max(MIN_SPEED_PERCENT, Math.round(percent / SPEED_STEP_PERCENT) * SPEED_STEP_PERCENT));

const WHOLE_PERCENT = /^[1-9]\d{0,3}$/;

/** What the last start stored. Anything but a whole percent is no speed at all, so it is 1×. */
export const parseSpeedPercent = (stored: string | null): number => (stored !== null && WHOLE_PERCENT.test(stored) ? toSpeedStep(Number(stored)) : DEFAULT_SPEED_PERCENT);

export const slowerSpeed = (percent: number): number => toSpeedStep(percent - SPEED_STEP_PERCENT);
export const fasterSpeed = (percent: number): number => toSpeedStep(percent + SPEED_STEP_PERCENT);

/** 110 → 1.1, for the audio element and the time that is left. */
export const speedRate = (percent: number): number => percent / 100;

/** "1.1×" */
export const formatSpeed = (percent: number): string => `${speedRate(percent)}×`;

export const speedAnnouncement = (percent: number): string => `Speed ${speedRate(percent)} times`;
