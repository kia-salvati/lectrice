/** What the player has to tell by itself, on whatever screen. It goes after a few seconds. */
export type PlayerMessageKind = 'sentenceLeftOut' | 'sleepOffNoChapters' | 'nothingIsRead';

const TEXTS: Record<PlayerMessageKind, string> = {
  sentenceLeftOut: "One sentence couldn't be read. It was left out.",
  sleepOffNoChapters: 'The sleep timer is off: this book has no chapters.',
  nothingIsRead: 'Nothing is read in this book',
};

export const playerMessageText = (kind: PlayerMessageKind): string => TEXTS[kind];
