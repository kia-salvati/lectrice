/** Times the size at which the whole page fits. */
export const ZOOM_STEPS = [1, 1.5, 2, 3] as const;
export const FIT = 0;

export const zoomIn = (step: number): number => Math.min(ZOOM_STEPS.length - 1, step + 1);
export const zoomOut = (step: number): number => Math.max(FIT, step - 1);
