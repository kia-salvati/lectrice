import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import { MOST_COUNTED } from '../utils/foundText';
import type { BookSearch } from './useBookSearch';

/** A place found that the page shows. A new object each time it is shown. */
export interface ShownPlace {
  /** The answer it is of (`FoundPlaces.answer`). */
  answer: number;
  /** Among all places in the text, from 0. */
  index: number;
  sentenceId: number;
  pageIndex: number;
  blockIndex: number;
  /** The how manieth place in its block, from 0. */
  nthInBlock: number;
}

export interface FoundSteps {
  /** Null until one was asked for. */
  shown: ShownPlace | null;
  /** The next place, or the one before; round at the ends. The first one is looked for from the text in view. */
  step: (by: 1 | -1) => void;
  /** This place, counted from 0. */
  choose: (index: number) => void;
}

interface Args {
  search: BookSearch;
  blockIndexOf: (sentenceId: number) => number | undefined;
  /** The first sentence of the text in view, null after the end of the book. */
  firstInView: () => number | null;
  /** The place is marked, and the list has it. */
  onShow: (place: ShownPlace) => void;
}

/** What was asked for of the words in the field and isn't shown yet. Other words have another one. */
interface Wish {
  to: { kind: 'step'; by: number } | { kind: 'place'; index: number } | null;
  isBusy: boolean;
}

/** Between two places. With Enter held down the page would else do nothing but show places, and the voice could not go on to its next sentence. */
const REST_MS = 100;
const rest = () => new Promise<void>((resolve) => { setTimeout(resolve, REST_MS); });

type PlaceAt = BookSearch['placeAt'];

/** How many places stand before this sentence, by halving: a few pages of places are asked for and not all. */
const countBefore = async (sentenceId: number, count: number, placeAt: PlaceAt): Promise<number> => {
  let low = 0;
  let high = count;
  while (low < high) {
    const mid = (low + high) >> 1;
    const place = await placeAt(mid);
    if (place !== undefined && place.sentenceId < sentenceId) low = mid + 1;
    else high = mid;
  }
  return low;
};

/** Goes through the places found while the search still runs and more of them are loaded. It shows them and moves nothing else: not the voice, not the place in the book. */
export const useFoundSteps = ({ search, blockIndexOf, firstInView, onShow }: Args): FoundSteps => {
  const { results, isAnswered } = search;
  const [last, setLast] = useState<ShownPlace | null>(null);
  const shown = last !== null && last.answer === results?.answer ? last : null;
  const wishRef = useRef<Wish>({ to: null, isBusy: false });
  const latestRef = useRef({ search, shown, blockIndexOf, firstInView, onShow });
  useLayoutEffect(() => {
    latestRef.current = { search, shown, blockIndexOf, firstInView, onShow };
  });

  const words = search.query.trim();
  useEffect(() => () => {
    wishRef.current = { to: null, isBusy: false };
  }, [words]);

  const goOn = useCallback(async () => {
    const wish = wishRef.current;
    const { results: found, isAnswered: isReady, placeAt, reveal } = latestRef.current.search;
    if (wish.isBusy || !isReady || found === null) return;
    const count = Math.min(found.total, MOST_COUNTED);
    const indexOf = async (to: NonNullable<Wish['to']>): Promise<number> => {
      if (to.kind === 'place') return to.index;
      const { shown: from, firstInView: first } = latestRef.current;
      if (from !== null) return from.index + to.by;
      const sentenceId = first();
      const next = sentenceId === null ? count : await countBefore(sentenceId, count, placeAt);
      return to.by > 0 ? next + to.by - 1 : next + to.by;
    };
    const nthInBlock = async (index: number, blockIndex: number): Promise<number> => {
      let before = index - 1;
      while (before >= 0) {
        const place = await placeAt(before);
        if (place === undefined || latestRef.current.blockIndexOf(place.sentenceId) !== blockIndex) break;
        before -= 1;
      }
      return index - before - 1;
    };

    wish.isBusy = true;
    try {
      while (wish.to !== null && count > 0) {
        const { to } = wish;
        const index = (((await indexOf(to)) % count) + count) % count;
        const place = await placeAt(index);
        const blockIndex = place && latestRef.current.blockIndexOf(place.sentenceId);
        const nth = blockIndex === undefined ? 0 : await nthInBlock(index, blockIndex);
        // Pressed again meanwhile: only the last place is shown.
        if (wish.to !== to) continue;
        wish.to = null;
        if (place === undefined || blockIndex === undefined || wishRef.current !== wish) break;
        const next: ShownPlace = { answer: found.answer, index, sentenceId: place.sentenceId, pageIndex: place.pageIndex, blockIndex, nthInBlock: nth };
        // On the page before it is scrolled to: the open sheet folds and gives the text its room.
        flushSync(() => {
          setLast(next);
          reveal(index);
        });
        latestRef.current.onShow(next);
        await rest();
      }
    } catch {
      // Other words are looked for, or the server can't answer: the search says so.
    }
    wish.to = null;
    wish.isBusy = false;
  }, []);

  useEffect(() => {
    if (isAnswered) void goOn();
  }, [isAnswered, goOn]);

  const step = useCallback((by: 1 | -1) => {
    const { query: typed, error } = latestRef.current.search;
    if (typed.trim() === '' || error !== null) return;
    const { to } = wishRef.current;
    wishRef.current.to = to?.kind === 'place' ? { kind: 'place', index: to.index + by } : { kind: 'step', by: (to?.by ?? 0) + by };
    void goOn();
  }, [goOn]);
  const choose = useCallback((index: number) => {
    wishRef.current.to = { kind: 'place', index };
    void goOn();
  }, [goOn]);

  return { shown, step, choose };
};
