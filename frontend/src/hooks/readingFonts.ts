import clear from '../assets/fonts/atkinson-hyperlegible/AtkinsonHyperlegible-Regular.ttf';
import clearBold from '../assets/fonts/atkinson-hyperlegible/AtkinsonHyperlegible-Bold.ttf';
import clearBoldItalic from '../assets/fonts/atkinson-hyperlegible/AtkinsonHyperlegible-BoldItalic.ttf';
import clearItalic from '../assets/fonts/atkinson-hyperlegible/AtkinsonHyperlegible-Italic.ttf';
import dyslexic from '../assets/fonts/opendyslexic/OpenDyslexic-Regular.otf';
import dyslexicBold from '../assets/fonts/opendyslexic/OpenDyslexic-Bold.otf';
import dyslexicBoldItalic from '../assets/fonts/opendyslexic/OpenDyslexic-BoldItalic.otf';
import dyslexicItalic from '../assets/fonts/opendyslexic/OpenDyslexic-Italic.otf';
import { FONTS } from '../utils/pageLook';

/** Regular, italic, bold, bold italic: as their makers released them, each with its licence beside it. OpenDyslexic's name may only be used for the unchanged file. */
const FILES: Record<keyof typeof FONTS, readonly string[]> = {
  clear: [clear, clearItalic, clearBold, clearBoldItalic],
  dyslexic: [dyslexic, dyslexicItalic, dyslexicBold, dyslexicBoldItalic],
};
const STYLES: readonly FontFaceDescriptors[] = [{}, { style: 'italic' }, { weight: 'bold' }, { weight: 'bold', style: 'italic' }];

const facesOf = (letters: keyof typeof FONTS): FontFace[] => {
  const { family, size } = FONTS[letters];
  // Only the letters are smaller: code, page numbers and signs beside them keep their size.
  return FILES[letters].map((url, at) => new FontFace(family, `url("${url}")`, { ...STYLES[at], sizeAdjust: `${size * 100}%` } as FontFaceDescriptors));
};

/** Never fails: a font that can't be loaded is missing, and its text has the usual letters. */
export const loadReadingFonts = async (): Promise<FontFace[]> => {
  const loaded = await Promise.allSettled((['clear', 'dyslexic'] as const).flatMap(facesOf).map((face) => face.load()));
  const faces = loaded.flatMap((result) => (result.status === 'fulfilled' ? [result.value] : []));
  if (faces.length < loaded.length) console.error('Fonts for the reading text failed', loaded.length - faces.length);
  return faces;
};
