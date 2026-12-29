import { useAnnounce } from '../../components/Announcer/useAnnounce';
import { foundRanges } from '../../components/ReadingView/foundRanges';
import { roomOfStrip } from '../../hooks/reservedRoom';
import { useBookSearch } from '../../hooks/useBookSearch';
import type { BookSearch } from '../../hooks/useBookSearch';
import type { FollowScroll } from '../../hooks/useFollowScroll';
import { useFoundSteps } from '../../hooks/useFoundSteps';
import type { FoundSteps } from '../../hooks/useFoundSteps';
import type { OpenedDocument } from '../../types/document';
import { firstSentenceBelow } from '../../utils/firstInView';
import { placeNumberText } from '../../utils/foundText';
import { formatPageMarker } from '../../utils/pages';
import type { PlaybackOrder } from '../../utils/playbackOrder';

interface Args {
  document: OpenedDocument;
  order: PlaybackOrder;
  /** Another number: a note was changed. */
  notesVersion: number;
  follow: FollowScroll;
  pageLabelOf: (pageIndex: number) => string;
}

/** Looking for words in the book on the screen. A place found comes into view and is marked; the voice and the place in the book stay where they are. */
export const useFind = ({ document, order, notesVersion, follow, pageLabelOf }: Args): { search: BookSearch; steps: FoundSteps } => {
  const announce = useAnnounce();
  const search = useBookSearch(document.id, document.blocks, notesVersion);
  const steps = useFoundSteps({
    search,
    blockIndexOf: (sentenceId) => order.blockIndexOfAny.get(sentenceId),
    firstInView: () => firstSentenceBelow(window.document, document.blocks, roomOfStrip.get()),
    onShow: ({ index, sentenceId, blockIndex, nthInBlock, pageIndex }) => {
      follow.lookAtWords(sentenceId, blockIndex, (block) => foundRanges(block, search.answeredQuery)[nthInBlock]);
      announce(`${placeNumberText(index, search.results?.total ?? 0)}, ${formatPageMarker(pageLabelOf(pageIndex))}`);
    },
  });
  return { search, steps };
};
