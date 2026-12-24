import type { EngineStatus, ModelBundle, ModelStatus } from '../commands/types';
import { RECOMMENDED_VARIANT, RETIRED_VARIANT } from '../config.ts';

/** The core keeps this much free beyond the archive and the unpacked files while installing (spec §9.2). */
export const INSTALL_SPARE_BYTES = 200 * 1_000_000;

/** What the first-run column shows when no download or import is running: the choice, or the engine's own state. */
export type InstallPhase = 'choosing' | 'engineLoading' | 'engineFailed' | 'ready';

/** An installed bundle without an engine ("missing") can only be helped by activating it again, like a failed start. */
const ENGINE_PHASE: Record<EngineStatus, InstallPhase> = { missing: 'engineFailed', loading: 'engineLoading', ready: 'ready', failed: 'engineFailed' };

export const installPhase = (status: ModelStatus): InstallPhase => (status.bundles.some((bundle) => bundle.installed) ? ENGINE_PHASE[status.engine] : 'choosing');

/** Free space the install of a bundle needs: the whole archive, the unpacked files and the spare (spec §9.2). */
export const installNeedsBytes = (bundle: ModelBundle): number => bundle.downloadBytes + bundle.installedBytes + INSTALL_SPARE_BYTES;

/** The models the shell offers: the retired one is still accepted on import but never named. */
export const offered = (bundles: readonly ModelBundle[]): ModelBundle[] => bundles.filter((bundle) => bundle.variant !== RETIRED_VARIANT);

/** How many voices every offered model has, or null when they differ (then no number is promised). */
export const sharedVoiceCount = (bundles: readonly ModelBundle[]): number | null => {
  const counts = new Set(offered(bundles).map((bundle) => bundle.voiceCount));
  return counts.size === 1 ? [...counts][0] : null;
};

export const bundleById = (status: ModelStatus, id: string | null): ModelBundle | null => status.bundles.find((bundle) => bundle.id === id) ?? null;

/** The recommended bundle when it is smaller than the one that didn't fit and would still install; what the no-space message offers instead. */
export const smallerThatFits = (status: ModelStatus, failedBundle: ModelBundle | null): ModelBundle | null => {
  if (failedBundle === null) return null;
  const smaller = status.bundles.find((bundle) => bundle.variant === RECOMMENDED_VARIANT) ?? null;
  if (smaller === null || status.freeBytes === null || installNeedsBytes(smaller) >= installNeedsBytes(failedBundle)) return null;
  return installNeedsBytes(smaller) <= status.freeBytes ? smaller : null;
};

/** The setup page offers a way back to the library, except where its own buttons do ("Not now, just read", "Go to library"). */
export const setupNeedsWayBack = (status: ModelStatus): boolean => {
  if (status.transfer.kind !== 'none') return true;
  const phase = installPhase(status);
  return phase === 'engineLoading' || phase === 'engineFailed';
};

/** A transfer blocks a second one, so "Import from file…" waits for it. A refused or unneeded import blocks nothing. */
export const isTransferBusy = (status: ModelStatus): boolean => !['none', 'failed', 'alreadyInstalled'].includes(status.transfer.kind);
