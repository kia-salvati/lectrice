import type { LinkId, ModelVariant } from './commands/types';

/** The fixed sentence every voice sample says. */
export const SAMPLE_LINE = 'This is how I sound when I read your books aloud.';

/** The bundle the first-run screen recommends. */
export const RECOMMENDED_VARIANT: ModelVariant = 'fast';

/** The official int8 model is no longer offered: listed only while installed or partly downloaded. */
export const RETIRED_VARIANT: ModelVariant = 'int8';

/** What a card says about speed and size; which build it is stands in its own line above (`modelBuildLine`). Kept short: the first-run cards must leave room for the buttons under them. */
export const VARIANT_NOTE: Record<ModelVariant, string> = {
  fast: 'Fastest. Sounds the same as Full quality in our tests.',
  fp32: 'The largest download.',
  small: "Sounds like Full quality, at Full quality's speed.",
  int8: 'No longer offered: slower and a little less natural. Fast is better.',
};

export const FFMPEG_INSTALL_COMMANDS: readonly { label: string; command: string }[] = [
  { label: 'Fedora', command: 'sudo dnf install ffmpeg-free' },
  { label: 'Ubuntu, Debian, Mint', command: 'sudo apt install ffmpeg' },
];

/** How long "Copy" reads "Copied". */
export const COPIED_FEEDBACK_MS = 2000;

export const LINK_LABEL: Record<Extract<LinkId, 'releases' | 'source'>, string> = { releases: 'Newer versions on GitHub', source: 'Source code on GitHub' };

/** Characters of a path kept whole at its end when it is shortened in the middle. */
export const PATH_TAIL_LENGTH = 16;

/** How long a removed book can be brought back, as on the phone. */
export const UNDO_REMOVE_MS = 8000;

/** The pairing countdown's bar and "left" text are redrawn this often. */
export const PAIRING_TICK_MS = 250;
/** "Paired with …" stays this long before the pairing card closes by itself. */
export const PAIRED_CARD_CLOSES_MS = 2000;
/** "Last seen 5 min ago" and the cool-down minutes are counted again this often. */
export const RELATIVE_TIME_TICK_MS = 30_000;
export const COMPUTER_NAME_MAX_LENGTH = 40;
