import type { ModelBundle } from '../commands/types';

type Named = Pick<ModelBundle, 'displayName' | 'modelName'>;

/** "Kokoro 82M v1.0 · original, 32-bit": the quiet line under a card's title. */
export const modelBuildLine = ({ modelName, buildName }: Pick<ModelBundle, 'modelName' | 'buildName'>): string => `${modelName} · ${buildName}`;

/** "Fast · Kokoro 82M v1.0": a model where no card says which one it is. */
export const modelTitle = ({ displayName, modelName }: Named): string => `${displayName} · ${modelName}`;

/** "Downloading the voice: Fast · Kokoro 82M v1.0"; the text alone while the model isn't known yet. */
export const withModelTitle = (text: string, bundle: Named | null): string => (bundle === null ? text : `${text}: ${modelTitle(bundle)}`);

export const alreadyInstalledText = (bundle: Named | null): string =>
  bundle === null ? 'This voice is already installed. Nothing was changed.' : `The ${bundle.displayName} voice (${bundle.modelName}) is already installed. Nothing was changed.`;
