/** Where a toast sits: its bottom-left corner, centred above the pill, or centred at the top of the window. */
export type ToastPlacement = 'corner' | 'abovePill' | 'top';

/** What the reader has open that a toast must not cover. */
export interface OpenPanels { panelOpen: boolean; railOpen: boolean; }

export const NO_OPEN_PANELS: OpenPanels = { panelOpen: false, railOpen: false };

/** The toast keeps out of the way of what the reader has open: the "More controls" panel first (it stands on the pill), then the chapters rail. */
export const toastPlacement = ({ panelOpen, railOpen }: OpenPanels): ToastPlacement => {
  if (panelOpen) return 'top';
  if (railOpen) return 'abovePill';
  return 'corner';
};
