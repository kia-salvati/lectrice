import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { flushSync } from 'react-dom';
import type { BookSearch } from '../../hooks/useBookSearch';
import type { PanelFocusRequest } from '../../hooks/useChaptersPanel';
import { useOpenDialog } from '../../hooks/openDialogs';
import { roomOfSheet } from '../../hooks/reservedRoom';
import type { FoundSteps } from '../../hooks/useFoundSteps';
import controls from '../../styles/controls.module.css';
import type { TocEntry } from '../../types/document';
import { openArticle, setRoomAbove } from '../../utils/roomAbove';
import { childrenText, flattenTocTree, nodeView } from '../../utils/toc';
import type { TocLocation, TocNode } from '../../utils/toc';
import { LiveRegions } from '../Announcer/Announcer';
import { ChevronIcon, CloseIcon } from '../icons/icons';
import { ChaptersEmpty } from './ChaptersEmpty';
import panel from './ChaptersPanel.module.css';
import styles from './ChaptersSheet.module.css';
import { centreIn, findDeepestRendered, focusList, findTitleButton, isChaptersKey, keepFoundInView, moveBetweenRows, rowOf } from './panelRows';
import { SearchField } from './SearchField';
import { StepsRow } from './StepsRow';
import { TocRow } from './TocRow';

interface ChaptersSheetProps {
  /** For aria-controls on the pill's chapters button. */
  id: string;
  bookTitle: string;
  toc: readonly TocEntry[];
  tree: readonly TocNode[];
  sentenceCount: number;
  currentSentenceId: number | null;
  location: TocLocation | null;
  pageLabelOf: (pageIndex: number) => string;
  /** Phones: a modal over an inert page. Elsewhere a disclosure the pill stays usable under. */
  isModal: boolean;
  /** Each new one takes the focus: to the field, or to the current chapter. */
  focusRequest: PanelFocusRequest;
  search: BookSearch;
  steps: FoundSteps;
  /** The <BookmarkList/> above the chapters. */
  bookmarkList: React.ReactNode;
  /** The <FoundList/>, in place of everything else while there is something to look for. */
  foundList: React.ReactNode;
  /** The <BackLine/> above the chapters while there is a way back after a jump. */
  backLine: React.ReactNode;
  onSelect: (sentenceId: number) => void;
  onClose: () => void;
}

const NO_PATH: readonly number[] = [];

/** Which level is shown (the children of `parentIndex`, or the top level) and which row should take focus. */
interface SheetView { parentIndex: number | null; focusIndex: number | null; }

/** Opens on the current chapter's sections, or on its siblings when it has none. */
const initialView = (nodeAt: ReadonlyMap<number, TocNode>, location: TocLocation | null): SheetView => {
  const chapter = location === null ? null : nodeAt.get(location.chapterIndex);
  if (!chapter) return { parentIndex: null, focusIndex: null };
  return { parentIndex: chapter.children.length > 0 ? chapter.index : chapter.parentIndex, focusIndex: null };
};

/** One level at a time, lifted out of the pill: tap "›" to drill into a chapter, "‹" to come back, a title to jump. */
export const ChaptersSheet = ({ id, bookTitle, toc, tree, sentenceCount, currentSentenceId, location, pageLabelOf, isModal, focusRequest, search, steps, bookmarkList, foundList, backLine, onSelect, onClose }: ChaptersSheetProps) => {
  const nodeAt = useMemo(() => new Map(flattenTocTree(tree).map((node) => [node.index, node])), [tree]);
  const [view, setView] = useState<SheetView>(() => initialView(nodeAt, location));
  const dialogRef = useRef<HTMLDialogElement>(null);
  useOpenDialog(isModal ? 'notice' : 'sheet');
  const bodyRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  const fieldRef = useRef<HTMLInputElement>(null);
  const nextRef = useRef<HTMLButtonElement>(null);
  const isFinding = search.foldedQuery !== '';
  /** The place that was shown when the list was asked for: another one folds it. */
  const [seenPlace, setSeenPlace] = useState(steps.shown);
  /** The list would cover the text, so it makes room while a place is shown. */
  const isFolded = isFinding && search.isAnswered && steps.shown !== null && steps.shown !== seenPlace;

  const parent = view.parentIndex === null ? null : nodeAt.get(view.parentIndex) ?? null;
  const shown = parent ? parent.children : tree;
  const grandparent = parent !== null && parent.parentIndex !== null ? nodeAt.get(parent.parentIndex) ?? null : null;
  const titleId = `${id}-title`;
  const path = location?.path ?? NO_PATH;
  const pathRef = useRef(path);
  useLayoutEffect(() => {
    pathRef.current = path;
  });

  // Before the focus effect below: opening a dialog focuses its first control, which the current row then replaces.
  useLayoutEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    if (isModal) dialog.showModal();
    else dialog.show();
    return () => dialog.close();
  }, [isModal]);

  // Outside the modal case the sheet is a disclosure: a click elsewhere closes it (the pill's own button toggles it itself).
  useEffect(() => {
    if (isModal) return;
    const handlePointerDown = (event: PointerEvent) => {
      if (!(event.target instanceof Element)) return;
      if (dialogRef.current?.contains(event.target) || event.target.closest('[data-chapters-trigger]')) return;
      onClose();
    };
    window.addEventListener('pointerdown', handlePointerDown);
    return () => window.removeEventListener('pointerdown', handlePointerDown);
  }, [isModal, onClose]);

  // On open and after each drill or back: centre and focus the row that matters at this level (the path of that moment).
  useLayoutEffect(() => {
    const body = bodyRef.current;
    if (!body) return;
    if (focusRequest.target === 'field') {
      fieldRef.current?.focus();
      fieldRef.current?.select();
      return;
    }
    const row = (view.focusIndex === null ? null : findTitleButton(body, view.focusIndex)) ?? findDeepestRendered(body, pathRef.current);
    if (row) {
      centreIn(body, row);
      row.focus();
    } else {
      closeRef.current?.focus();
    }
  }, [view, focusRequest]);

  useLayoutEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog || !bodyRef.current) return;
    if (!isFolded) {
      keepFoundInView(bodyRef.current);
      return;
    }
    if (bodyRef.current.contains(document.activeElement)) nextRef.current?.focus();
    const article = openArticle();
    roomOfSheet.set(dialog.getBoundingClientRect().bottom);
    if (article) setRoomAbove(article, dialog.offsetHeight);
    return () => {
      roomOfSheet.set(0);
      if (article) setRoomAbove(article, 0);
    };
  }, [isFolded]);
  const goToList = () => {
    if (!isFolded) {
      focusList(bodyRef.current);
      return;
    }
    flushSync(() => setSeenPlace(steps.shown));
    rowOf(bodyRef.current?.querySelector('[data-found-here]') ?? null)?.focus();
  };

  const drillInto = (node: TocNode) => setView({ parentIndex: node.index, focusIndex: null });
  const goBack = () => {
    if (parent === null) return;
    setView({ parentIndex: parent.parentIndex, focusIndex: parent.index });
  };

  const handleKeyDown = (event: React.KeyboardEvent<HTMLElement>) => {
    if (event.altKey || event.ctrlKey || event.metaKey || !bodyRef.current) return;
    if (event.target === fieldRef.current) return;
    if (event.key === 'Escape' && search.query) {
      event.preventDefault();
      search.setQuery('');
      fieldRef.current?.focus();
      return;
    }
    if (event.key === 'Escape' || isChaptersKey(event)) {
      event.preventDefault();
      onClose();
      return;
    }
    if (moveBetweenRows(event, bodyRef.current, fieldRef.current)) {
      event.preventDefault();
      return;
    }
    const title = rowOf(event.target);
    const node = title?.dataset.tocIndex === undefined ? undefined : nodeAt.get(Number(title.dataset.tocIndex));
    if (!node) return;
    switch (event.key) {
      case 'ArrowRight': if (node.children.length > 0) drillInto(node); break;
      case 'ArrowLeft': goBack(); break;
      default: return;
    }
    event.preventDefault();
  };

  return (
    // tabIndex: a click on the sheet's own background keeps focus (and so the key trap) inside it.
    <dialog ref={dialogRef} id={id} className={[styles.sheet, isFinding ? styles.finding : '', isFolded ? styles.folded : ''].join(' ')} aria-labelledby={titleId} tabIndex={-1} data-own-keys data-own-scroll onKeyDown={handleKeyDown} onCancel={(event) => { event.preventDefault(); onClose(); }}>
      {isModal && <LiveRegions />}
      <header className={styles.head}>
        {parent && <button type="button" className={styles.back} onClick={goBack}>‹ {grandparent ? grandparent.entry.title : 'All chapters'}</button>}
        <h2 id={titleId} className={styles.title}>{parent ? parent.entry.title : bookTitle}</h2>
        <button type="button" ref={closeRef} className={controls.iconButton} aria-label="Close chapters" onClick={onClose}><CloseIcon /></button>
      </header>
      <div className={styles.tools}>
        <SearchField search={search} fieldRef={fieldRef} onList={goToList} onStep={steps.step} onLeave={onClose} />
        {isFinding && <StepsRow search={search} steps={steps} nextRef={nextRef}>{isFolded && <button type="button" className={`${controls.button} ${styles.unfold}`} onClick={goToList}>Show the list</button>}</StepsRow>}
      </div>
      <div ref={bodyRef} className={styles.body} hidden={isFolded}>
        {isFinding ? foundList : <>{backLine}{bookmarkList}</>}
        {!isFinding && (tree.length === 0 ? <ChaptersEmpty /> : (
          <nav aria-label="Chapters">
            <ul className={panel.list}>
              {shown.map((node) => {
                const sheetView = nodeView(toc, node, location, currentSentenceId, sentenceCount);
                const trailing = node.children.length > 0
                  ? <button type="button" className={styles.drill} aria-label={`Show ${childrenText(node)} of ${node.entry.title}`} onClick={() => drillInto(node)}><span className={styles.drillSize}>{childrenText(node)}</span><ChevronIcon /></button>
                  : undefined;
                return (
                  <li key={node.index}>
                    <TocRow
                      node={node}
                      layout="drill"
                      pageLabel={pageLabelOf(node.entry.pageIndex)}
                      progress={sheetView.progress}
                      isHere={sheetView.isHere}
                      isPart={false}
                      percent={sheetView.percent}
                      bar={sheetView.fillPercent === null ? null : { fillPercent: sheetView.fillPercent, widthPercent: null }}
                      sizeText={null}
                      trailing={trailing}
                      onSelect={onSelect}
                    />
                  </li>
                );
              })}
            </ul>
          </nav>
        ))}
      </div>
    </dialog>
  );
};
