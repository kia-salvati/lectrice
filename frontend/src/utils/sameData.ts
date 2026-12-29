/** Both are answers of the server, so plain JSON. */
const isSame = (a: unknown, b: unknown): boolean => {
  if (a === b) return true;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return false;
  if (Array.isArray(a)) return Array.isArray(b) && a.length === b.length && a.every((item, at) => isSame(item, b[at]));
  const [before, now] = [a as Record<string, unknown>, b as Record<string, unknown>];
  const names = Object.keys(before);
  return names.length === Object.keys(now).length && names.every((name) => isSame(before[name], now[name]));
};

/** The object from before if the new one says the same: whatever was drawn or counted from it still holds. */
export const keepSame = <Data>(before: Data, now: Data): Data => (isSame(before, now) ? before : now);
