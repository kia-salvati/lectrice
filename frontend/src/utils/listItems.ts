/** The core strips drawn bullets but keeps printed numbers and letters: `NUMBERED_ITEM` in its `line_kinds.rs`. */
const OWN_MARKER = /^(\d{1,2}([.)]\s+|\s[-–]\s)|\([a-z0-9]{1,2}\)\s|[a-z][.)]\s)/;

/** "1. …", "2) …", "(a) …": the item shows its own number, so it gets no bullet. */
export const hasOwnMarker = (text: string): boolean => OWN_MARKER.test(text);
