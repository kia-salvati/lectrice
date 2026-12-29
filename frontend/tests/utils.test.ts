import { parseReadAloud, TEXT_ONLY } from '../src/utils/readAloud.ts';
import { test } from 'node:test';
import type { TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { formatClock, formatTimeLeft, formatTimeLeftWithClock, formatRelativeTime } from '../src/utils/time.ts';
import { buildPlaybackOrder, firstPlayableFromBlock, listeningStart, prefetchWindow, resolvePlayable, secondsBetween, startingSentenceId, stepFrom } from '../src/utils/playbackOrder.ts';
import { planPageMarkers } from '../src/utils/pages.ts';
import { isSkippedBlock } from '../src/utils/blocks.ts';
import { captionAfter, enlargeLabel, figureAltText, figureBox, missingImageNote } from '../src/utils/figures.ts';
import { sentenceIdEnd } from '../src/utils/sentences.ts';
import { checkPdfFile, hasPdfHeader } from '../src/utils/pdfFile.ts';
import { createDialogSettleGate, waitForFileDialogToClose } from '../src/utils/fileDialogSettle.ts';
import type { DialogSettleEnv } from '../src/utils/fileDialogSettle.ts';
import { playerState, playerStatusParts } from '../src/utils/playerStatus.ts';
import type { PlayerState, StatusLocation, StatusPart } from '../src/utils/playerStatus.ts';
import { exportTimeLeftText, pauseReasonText, unreadText } from '../src/utils/exportStatus.ts';
import { exportPhase } from '../src/utils/exportPhase.ts';
import { focusMovedByKeyboard } from '../src/utils/events.ts';
import { hasOwnMarker } from '../src/utils/listItems.ts';
import { formatPages } from '../src/utils/numbers.ts';
import { addedNewsText, addedPdfs, addingText, failedText, leftOutText, progressText, tooManyText } from '../src/utils/importQueueText.ts';
import { safeFileName } from '../src/utils/fileName.ts';
import { serializeFormData } from '../src/utils/multipart.ts';
import { percentRead } from '../src/utils/progress.ts';
import { formatVoiceOption, groupVoices, voiceToUse } from '../src/utils/voices.ts';
import { buildTocTree, chapterLabel, formatChapterPercent, childrenText, currentEntryIndex, entryEndSentenceId, entryLength, entryProgress, flattenTocTree, isChapterNode, isPartNode, nodeView, percentThrough, tocLocation, tocPath } from '../src/utils/toc.ts';
import { secondsToHear } from '../src/utils/timeLeft.ts';
import type { PauseStyle } from '../src/utils/timeLeft.ts';
import type { CleanDocument, SpokenLength, TocEntry, TocLevel } from '../src/types/document.ts';
import type { AudioExport, ExportStatus } from '../src/types/api.ts';
import type { Voice } from '../src/types/voice.ts';

test('one page is not "1 pages"', () => {
  assert.equal(formatPages(1), '1 page');
  assert.equal(formatPages(1284), '1,284 pages');
});

test('Space belongs to a button only after Tab moved the focus, and a click takes it back', () => {
  const after = (...events: { type: string; key?: string }[]) => events.reduce(focusMovedByKeyboard, false);
  const click = { type: 'pointerdown' };
  const tab = { type: 'keydown', key: 'Tab' };
  const escape = { type: 'keydown', key: 'Escape' };
  assert.equal(after(click), false);
  assert.equal(after(click, escape), false, 'closing the panel opened with the mouse');
  assert.equal(after(tab, { type: 'keydown', key: 'Enter' }), true);
  assert.equal(after(tab, click), false);
});

// Ids: heading 0; code cue 1 + code lines 2, 3; paragraph 4, 5; caption 6 (no cue); paragraph 7.
const doc: CleanDocument = { id: 'd', title: 't', sourceFileName: 'f.pdf', pageCount: 3, cleanerVersion: 1, pages: [], toc: [], blocks: [
  { id: 0, kind: 'heading', level: 1, pageIndex: 1, sentences: [{ id: 0, text: 'Hi', pageIndex: 1 }] },
  { id: 1, kind: 'code', spoken: false, pageIndex: 2, text: 'a\nb', cue: { id: 1, text: 'Code example.', pageIndex: 2 }, sentences: [{ id: 2, text: 'a', pageIndex: 2 }, { id: 3, text: 'b', pageIndex: 2 }] },
  { id: 2, kind: 'paragraph', pageIndex: 2, sentences: [{ id: 4, text: 'abc', pageIndex: 2 }, { id: 5, text: 'de', pageIndex: 3 }] },
  { id: 3, kind: 'caption', spoken: false, pageIndex: 3, text: 'Fig.', sentences: [{ id: 6, text: 'Fig.', pageIndex: 3 }] },
  { id: 4, kind: 'paragraph', pageIndex: 3, sentences: [{ id: 7, text: 'End.', pageIndex: 3 }] },
] };

test('time left', () => {
  assert.equal(formatTimeLeft(30), 'under a minute left');
  assert.equal(formatTimeLeft(12 * 60), '12 min left');
  assert.equal(formatTimeLeft(185 * 60), '3 h 5 min left');
  assert.equal(formatTimeLeft(2106 * 60), '35 h 6 min left');
  assert.equal(formatChapterPercent(38), '38 % of this chapter');
  assert.equal(formatRelativeTime('2026-10-20T10:00:00Z', new Date('2026-10-21T11:00:00Z')), 'yesterday');
});

test('when the book is done: the minutes that are shown, from now on, over midnight too, and not beyond 12 hours', () => {
  const clock = (hours: number, minutes: number) => formatClock(new Date(2026, 11, 26, hours, minutes));
  const at = (hours: number, minutes: number, seconds = 0) => new Date(2026, 11, 26, hours, minutes, seconds);
  assert.equal(formatTimeLeftWithClock(239 * 60, at(19, 41)), `3 h 59 min left · done at ${clock(23, 40)}`);
  assert.equal(formatTimeLeftWithClock(238 * 60 + 5, at(19, 41, 55)), `3 h 59 min left · done at ${clock(23, 40)}`, 'the clock on the wall and the minutes add up');
  assert.equal(formatTimeLeftWithClock(90 * 60, at(23, 10)), `1 h 30 min left · done at ${clock(0, 40)}`);
  assert.equal(formatTimeLeftWithClock(20, at(23, 59)), `under a minute left · done at ${clock(0, 0)}`);
  assert.equal(formatTimeLeftWithClock(720 * 60, at(8, 0)), `12 h 0 min left · done at ${clock(20, 0)}`);
  assert.equal(formatTimeLeftWithClock(720 * 60 + 1, at(8, 0)), '12 h 1 min left');
  // 36,000 letters with 800 pauses between sentences.
  const length: SpokenLength = { chars: 36_000, sentenceBreaks: 800, paragraphBreaks: 0, titleBreaks: 0 };
  const doneAt = (pauses: PauseStyle, rate: number) => formatTimeLeftWithClock(secondsToHear(length, { pauses, rate }), at(23, 0));
  assert.deepEqual([doneAt('short', 1), doneAt('natural', 1), doneAt('long', 1), doneAt('natural', 2)], [
    `34 min left · done at ${clock(23, 34)}`, `38 min left · done at ${clock(23, 38)}`, `42 min left · done at ${clock(23, 42)}`, `19 min left · done at ${clock(23, 19)}`,
  ]);
});

test('skipped blocks off: cue instead of code, caption skipped silently', () => {
  const order = buildPlaybackOrder(doc, TEXT_ONLY);
  assert.deepEqual(order.sentenceIds, [0, 1, 4, 5, 7]);
  assert.deepEqual(order.blockIndexAt, [0, 1, 2, 2, 4]);
  assert.deepEqual(order.lengthFrom.map(({ chars }) => chars), [2 + 13 + 3 + 2 + 4, 13 + 3 + 2 + 4, 3 + 2 + 4, 2 + 4, 4, 0]);
  assert.equal(stepFrom(order, 0, 1), 1);
  assert.equal(stepFrom(order, 7, 1), null);
  assert.deepEqual(prefetchWindow(order, 1, 2), [1, 4, 5]);
});

test('skipped blocks on: own sentences, never the cue', () => {
  const order = buildPlaybackOrder(doc, { ...TEXT_ONLY, skippedBlocks: true });
  assert.deepEqual(order.sentenceIds, [0, 2, 3, 4, 5, 6, 7]);
});

test('footnotes are read where they stand, and only on request', () => {
  const note = { id: 9, kind: 'footnote', spoken: false, pageIndex: 1, sentences: [{ id: 90, text: '¹ A note.', pageIndex: 1, speechText: 'A note.' }] } as const;
  const noted = { ...doc, blocks: doc.blocks.flatMap((block, index) => (index === 0 ? [block, { ...note, sentences: [...note.sentences] }] : [block])) };
  const on = buildPlaybackOrder(noted, { ...TEXT_ONLY, footnotes: true });
  const off = buildPlaybackOrder(noted, TEXT_ONLY);
  assert.deepEqual(on.sentenceIds.slice(0, 3), [0, 90, 1]);
  assert.deepEqual(off.sentenceIds, buildPlaybackOrder(doc, TEXT_ONLY).sentenceIds);
  assert.equal(on.lengthFrom[0].chars - off.lengthFrom[0].chars, 'A note.'.length);
  assert.equal(resolvePlayable(off, 90), 1);   // turned off while a note is read: the text goes on
});

test('the stored switches', () => {
  assert.deepEqual(parseReadAloud(null), TEXT_ONLY);
  assert.deepEqual(parseReadAloud('not json'), TEXT_ONLY);
  assert.deepEqual(parseReadAloud('{"footnotes":true,"skippedBlocks":"yes"}'), { skippedBlocks: false, footnotes: true });
});

test('any id resolves onto the current order', () => {
  const off = buildPlaybackOrder(doc, TEXT_ONLY);
  const on = buildPlaybackOrder(doc, { ...TEXT_ONLY, skippedBlocks: true });
  assert.equal(resolvePlayable(off, 3), 1);   // a code line → the code block's cue
  assert.equal(resolvePlayable(on, 1), 2);    // the cue → the code's first line
  assert.equal(resolvePlayable(off, 6), 7);   // a caption → the next playable block
  assert.equal(resolvePlayable(off, 99), null);
  assert.equal(startingSentenceId(off, null), 0);
  assert.equal(startingSentenceId(off, 99), 0);
  assert.equal(firstPlayableFromBlock(off, 3), 7);
});

test('page markers', () => {
  const plan = planPageMarkers(doc);
  assert.deepEqual([...plan.beforeSentence], [0, 5]);
  assert.deepEqual([...plan.beforeBlock], [1]);
});

test('pdf checks', () => {
  assert.equal(checkPdfFile({ name: 'a.pdf', type: '', size: 10 }, 100), null);
  assert.equal(checkPdfFile({ name: 'a.txt', type: 'text/plain', size: 10 }, 100), 'FileNotPdf');
  assert.equal(checkPdfFile({ name: 'a.pdf', type: 'application/pdf', size: 101 }, 100), 'FileTooLarge');
  assert.ok(hasPdfHeader('\n\n<!-- stray -->\n%PDF-1.7'));
  assert.ok(!hasPdfHeader('Dear keeper,'));
});

// Ids: note 0; table cue 1 + cells 2, 3.
const tableDoc: CleanDocument = { id: 'd2', title: 't', sourceFileName: 'f.pdf', pageCount: 1, cleanerVersion: 1, pages: [], toc: [], blocks: [
  { id: 0, kind: 'note', pageIndex: 1, sentences: [{ id: 0, text: 'Note.', pageIndex: 1 }] },
  { id: 1, kind: 'table', spoken: false, pageIndex: 1, text: 'a  b', cue: { id: 1, text: 'Table.', pageIndex: 1 }, sentences: [{ id: 2, text: 'a', pageIndex: 1 }, { id: 3, text: 'b', pageIndex: 1 }] },
] };

test('a note always plays; a table plays its cue when off and its sentences when on', () => {
  assert.deepEqual(buildPlaybackOrder(tableDoc, TEXT_ONLY).sentenceIds, [0, 1]);
  assert.deepEqual(buildPlaybackOrder(tableDoc, { ...TEXT_ONLY, skippedBlocks: true }).sentenceIds, [0, 2, 3]);
  assert.deepEqual([...planPageMarkers(tableDoc).beforeSentence], [0]);
  assert.deepEqual([...planPageMarkers(tableDoc).beforeBlock], []);
});

// Ids: paragraph 0, silent 1, 2 (spoken as "Go."); silent code line 4 (cue 3) + line 5; silent paragraph 6.
const silentDoc: CleanDocument = { id: 'd3', title: 't', sourceFileName: 'f.pdf', pageCount: 1, cleanerVersion: 1, pages: [], toc: [], blocks: [
  { id: 0, kind: 'paragraph', pageIndex: 1, sentences: [{ id: 0, text: 'One.', pageIndex: 1 }, { id: 1, text: 'https://x.io', speechText: '', pageIndex: 1 }, { id: 2, text: 'Go [3].', speechText: 'Go.', pageIndex: 1 }] },
  { id: 1, kind: 'code', spoken: false, pageIndex: 1, text: 'x\ny', cue: { id: 3, text: 'Code example.', pageIndex: 1 }, sentences: [{ id: 4, text: 'x', speechText: '', pageIndex: 1 }, { id: 5, text: 'y', pageIndex: 1 }] },
  { id: 2, kind: 'paragraph', pageIndex: 1, sentences: [{ id: 6, text: 'Smith, J. (2020).', speechText: '', pageIndex: 1 }] },
] };

test('silent sentences are skipped by playback but still resolve to the next playable one', () => {
  const off = buildPlaybackOrder(silentDoc, TEXT_ONLY);
  const on = buildPlaybackOrder(silentDoc, { ...TEXT_ONLY, skippedBlocks: true });
  assert.deepEqual(off.sentenceIds, [0, 2, 3]);
  assert.deepEqual(on.sentenceIds, [0, 2, 5]);
  assert.deepEqual(off.lengthFrom.map(({ chars }) => chars), [4 + 3 + 13, 3 + 13, 13, 0]);   // speechText sizes the time left
  assert.equal(resolvePlayable(off, 1), 2);   // mid-paragraph: the next sentence, not the paragraph's start
  assert.equal(resolvePlayable(on, 4), 5);
  assert.equal(resolvePlayable(off, 4), 3);   // switch off: a code line still maps to the cue
  assert.equal(resolvePlayable(off, 6), null);
  assert.equal(startingSentenceId(off, 6), 3, 'behind the last one that is read: there, and not back to the beginning');
  assert.deepEqual([null, 0, 3, 6, 99].map((left) => listeningStart(off, left)), [null, null, 0, 0, null], '"Listen to" a finished book: from its first sentence, as with ▶ in the library');
  assert.equal(stepFrom(off, 0, 1), 2);
});

test('player state and status parts', () => {
  assert.equal(playerState('failed', 'playing'), 'engineFailed');
  assert.equal(playerState('unreachable', 'paused'), 'engineFailed');
  assert.equal(playerState('checking', 'paused'), 'paused');
  assert.equal(playerState('ready', 'preparing'), 'preparing');
  const partsOf = (state: PlayerState, location: StatusLocation, speedPercent: number) => playerStatusParts(state, location, speedPercent, 'The Long Book');
  const text = (parts: StatusPart[]) => parts.map((part) => part.text).join(' · ');
  const noChapter: StatusLocation = { pageText: 'p. 37', lastPageText: '412', chapter: null };
  const expected: Record<PlayerState, string> = {
    engineFailed: 'The voice stopped',
    preparing: 'Preparing audio…',
    playing: 'p. 37 of 412',
    paused: 'Paused · p. 37 of 412',
    ended: 'Finished · The Long Book',
  };
  for (const [state, line] of Object.entries(expected)) assert.equal(text(partsOf(state as PlayerState, noChapter, 100)), line);
  assert.equal(text(partsOf('playing', noChapter, 125)), 'p. 37 of 412 · 1.25×');
  // With a chapter the "of 412" goes and only the name may shrink.
  const inChapter: StatusLocation = { pageText: 'p. 213', lastPageText: '412', chapter: { number: '7', name: 'Long Documents' } };
  assert.deepEqual(partsOf('playing', inChapter, 150), [
    { text: 'Ch. 7', shrinks: false }, { text: 'Long Documents', shrinks: true }, { text: 'p. 213', shrinks: false }, { text: '1.5×', shrinks: false },
  ]);
  assert.equal(text(partsOf('paused', inChapter, 100)), 'Paused · Ch. 7 · Long Documents · p. 213');
  const unnumbered: StatusLocation = { ...inChapter, chapter: { number: null, name: 'Preface' } };
  assert.deepEqual(partsOf('playing', unnumbered, 100), [{ text: 'Preface', shrinks: true }, { text: 'p. 213', shrinks: false }]);
});

test('export phase', () => {
  const job = (status: ExportStatus): AudioExport => ({
    id: 'e', documentId: 'd', voiceId: 'af_heart', format: 'mp3', speedPercent: 100, engineId: 'x', range: null, rangeLabel: null, title: 't', status,
    pausedBy: null, stage: 'parts', error: null, sentencesDone: 0, sentencesTotal: 10, partsDone: 0, partsTotal: 1, estimatedSecondsLeft: null,
    fileBytes: null, location: null, waitingForEngine: false, waitingForOtherSpeech: false,
  });
  assert.equal(exportPhase(null, false), 'idle');
  assert.equal(exportPhase(null, true), 'starting');
  assert.equal(exportPhase(job('running'), true), 'starting');
  const statuses: ExportStatus[] = ['queued', 'running', 'done', 'failed', 'cancelled'];
  for (const status of statuses) assert.equal(exportPhase(job(status), false), status);
  const paused = (pausedBy: AudioExport['pausedBy'], error: AudioExport['error'] = null): AudioExport => ({ ...job('paused'), pausedBy, error });
  assert.deepEqual([paused('system'), paused('storageFull'), paused('user'), paused('engineSwitch')].map((export_) => exportPhase(export_, false)), ['failed', 'failed', 'paused', 'waitingForVoice']);
  assert.equal(pauseReasonText(paused('user')), null, 'somebody pressed Pause');
  assert.equal(pauseReasonText(paused('user', 'SpeechSynthesisFailed')), 'The voice could not read three sentences in a row.');
  assert.equal(pauseReasonText(paused('user', 'SpeechEngineUnavailable')), 'The voice stopped.');
  assert.equal(pauseReasonText(paused('engineSwitch', 'SpeechEngineUnavailable')), null, 'it goes on by itself');
  const leftOut = (sentencesLeftOut?: number) => unreadText({ ...job('done'), sentencesLeftOut });
  assert.deepEqual([undefined, 0, 1, 3].map(leftOut), [null, null, '1 sentence could not be read.', '3 sentences could not be read.']);
  const behind = { ...job('running'), waitingForOtherSpeech: true };
  assert.equal(exportPhase(behind, false), 'queued', 'other speech goes first, nothing of it is made yet');
  assert.equal(exportPhase({ ...behind, sentencesDone: 4 }, false), 'running', 'its progress stays');
  const timeLeft = (patch: Partial<AudioExport>) => exportTimeLeftText({ ...job('running'), sentencesDone: 4, ...patch }, (seconds) => `${seconds} s`);
  assert.deepEqual([timeLeft({}), timeLeft({ estimatedSecondsLeft: 60 }), timeLeft({ estimatedSecondsLeft: 60, waitingForOtherSpeech: true })], [null, '60 s', 'Waiting…']);
});

test('the import queue in words', () => {
  assert.equal(progressText(2, 5), '2 of 5 PDFs');
  assert.deepEqual([addingText(1), addingText(5)], ['Adding 1 PDF', 'Adding 5 PDFs']);
  const lamp = { documentId: 'l', fileName: 'lamp.pdf', wasThere: false };
  assert.deepEqual([addedPdfs([lamp, lamp]), addedPdfs([lamp, { documentId: 'k', fileName: 'kite.pdf', wasThere: true }])], [{ count: 1, known: 0, documentId: 'l', fileName: 'lamp.pdf' }, { count: 1, known: 1, fileName: 'lamp.pdf', documentId: null }]);
  assert.deepEqual([addedNewsText({ count: 1, known: 0, fileName: 'lamp.pdf' }), addedNewsText({ count: 5, known: 0, fileName: 'lamp.pdf' })], ['lamp.pdf was added', '5 PDFs were added']);
  assert.equal(failedText(1, 5), '1 of 5 PDFs could not be opened');
  assert.equal(tooManyText(50), 'Lectrice takes 50 files at a time. The first 50 are being added.');
  assert.deepEqual([leftOutText(1, 50), leftOutText(10, 50)], ['1 file was left out. Lectrice takes 50 files at a time.', '10 files were left out. Lectrice takes 50 files at a time.']);
});

test('safe file name', () => {
  assert.equal(safeFileName('A/B: C? (Heart).mp3'), 'A-B- C- (Heart).mp3');
  assert.equal(safeFileName('  many   spaces  '), 'many spaces');
  assert.equal(safeFileName('x'.repeat(200)).length, 120);
});

test('percent read', () => {
  assert.equal(percentRead(null, 70), null);
  assert.equal(percentRead(0, 70), 1);
  assert.equal(percentRead(69, 70), 100);
  assert.equal(percentRead(997, 1000), 99, 'not all of it');
  assert.equal(percentRead(23, 70), 34);
});

test('the voice picked last is used, and the default while the model does not have it', () => {
  const voice = (id: string) => ({ id, name: id, language: 'en-US', gender: 'female' }) as const;
  const list = { defaultVoiceId: 'af_heart', voices: [voice('af_heart'), voice('af_bella')] };
  assert.equal(voiceToUse(list, null), 'af_heart');
  assert.equal(voiceToUse(list, 'af_bella'), 'af_bella');
  assert.equal(voiceToUse(list, 'af_gone'), 'af_heart');
});

test('voices: option text and grouping by first appearance', () => {
  const heart: Voice = { id: 'af_heart', name: 'Heart', language: 'en-US', gender: 'female' };
  const adam: Voice = { id: 'am_adam', name: 'Adam', language: 'en-US', gender: 'male' };
  const emma: Voice = { id: 'bf_emma', name: 'Emma', language: 'en-GB', gender: 'female' };
  assert.equal(formatVoiceOption(heart), 'Heart (US, female)');
  assert.equal(formatVoiceOption(emma), 'Emma (UK, female)');
  assert.deepEqual(groupVoices([emma, heart, adam]), [
    { label: 'British English', voices: [emma] },
    { label: 'American English', voices: [heart, adam] },
  ]);
});

test('seconds between two sentences, resolving silent and skipped ids', () => {
  const order = buildPlaybackOrder(doc, TEXT_ONLY); // ids 0,1,4,5,7 with 2,13,3,2,4 characters
  const pace = { pauses: 'short', rate: 1 } as const; // 18 characters a second, and the pauses are in the clips
  assert.equal(secondsBetween(order, 0, 4, pace), 15 / 18);
  assert.equal(secondsBetween(order, 4, null, { ...pace, rate: 2 }), 9 / 18 / 2);
  assert.equal(secondsBetween(order, 2, 6, pace), 18 / 18); // code line 2 → its block's cue (1); caption 6 → the next playable, 7
  assert.equal(secondsBetween(order, 7, 0, pace), 0);
  assert.ok(secondsBetween(order, 0, 4, { ...pace, pauses: 'natural' }) > 15 / 17.5, 'the pause after a sentence is part of the time');
});

// A parts › chapters › sections book (book A's shape) over sentences 0–99.
const entry = (id: number, title: string, level: TocLevel, sentenceId: number): TocEntry => ({ id, title, level, sentenceId, pageIndex: sentenceId + 1 });
const partsToc: TocEntry[] = [
  entry(0, 'Preface', 1, 2),
  entry(1, 'PART I Introduction', 1, 10),
  entry(2, 'Chapter 1 What Is Light and Shadow?', 2, 12),
  entry(3, 'The Aim?', 3, 15),
  entry(4, 'Conclusion', 3, 20),
  entry(5, 'Chapter 2 A Story of Two Lamps', 2, 30),
  entry(6, 'PART II Starting with the Stones', 1, 50),
  entry(7, 'Chapter 4 Steady Harbours', 2, 52),
  entry(8, 'Proof', 3, 60),
];
const SENTENCES = 100;

test('toc tree: three levels and a flat list', () => {
  const roots = buildTocTree(partsToc);
  assert.deepEqual(roots.map((node) => node.entry.id), [0, 1, 6]);
  assert.deepEqual(roots[1].children.map((node) => node.entry.id), [2, 5]);
  assert.deepEqual(roots[1].children[0].children.map((node) => node.entry.id), [3, 4]);
  assert.equal(roots[1].children[0].children[1].parentIndex, 2);
  assert.deepEqual(flattenTocTree(roots).map((node) => node.index), [0, 1, 2, 3, 4, 5, 6, 7, 8]);
  assert.ok(isPartNode(roots[1]));
  assert.ok(!isChapterNode(roots[1]));
  assert.ok(isChapterNode(roots[0])); // a top-level entry that is not a part
  assert.ok(isChapterNode(roots[1].children[0]));
  assert.ok(!isChapterNode(roots[1].children[0].children[0]));
  assert.equal(childrenText(roots[1]), '2 chapters');
  assert.equal(childrenText(roots[1].children[0]), '2 sections');
  assert.equal(childrenText(roots[2]), '1 chapter');
  const flatToc = [entry(0, 'Big Lamps vs Little Lamps', 1, 0), entry(1, 'How can Lamp Systems go wrong', 1, 40)];
  const flat = buildTocTree(flatToc);
  assert.equal(flat.length, 2);
  assert.ok(flat.every((node) => node.children.length === 0 && node.parentIndex === null && isChapterNode(node)));
});

test('current entry, path and end ids', () => {
  assert.equal(currentEntryIndex(partsToc, null), null);
  assert.equal(currentEntryIndex(partsToc, 1), null); // before the first entry (cover)
  assert.equal(currentEntryIndex(partsToc, 2), 0); // an entry's first sentence
  assert.equal(currentEntryIndex(partsToc, 17), 3); // mid-part
  assert.equal(currentEntryIndex(partsToc, 99), 8); // after the last
  assert.deepEqual(tocPath(partsToc, 8), [6, 7, 8]);
  assert.deepEqual(tocPath(partsToc, 5), [1, 5]);
  assert.deepEqual(tocPath(partsToc, 0), [0]);
  assert.equal(entryEndSentenceId(partsToc, 0), 10);
  assert.equal(entryEndSentenceId(partsToc, 2), 30); // chapter 1 ends where chapter 2 starts, not at its own sections
  assert.equal(entryEndSentenceId(partsToc, 5), 50); // the last chapter of a part ends with the part
  assert.equal(entryEndSentenceId(partsToc, 8), null);
  assert.equal(entryLength(partsToc, 1, SENTENCES), 40);
  assert.equal(entryLength(partsToc, 8, SENTENCES), 40);
});

test('current chapter: the nearest chapter-like title, else the top of the path', () => {
  const titles = (toc: TocEntry[], sentenceId: number) => {
    const found = tocLocation(toc, sentenceId);
    return found && [toc[found.chapterIndex].title, found.sectionIndex === null ? null : toc[found.sectionIndex].title];
  };
  assert.equal(titles(partsToc, 0), null);
  assert.deepEqual(tocLocation(partsToc, 65), { path: [6, 7, 8], chapterIndex: 7, sectionIndex: 8 });
  assert.deepEqual(titles(partsToc, 65), ['Chapter 4 Steady Harbours', 'Proof']);
  assert.deepEqual(titles(partsToc, 11), ['PART I Introduction', null]);
  assert.deepEqual(titles(partsToc, 5), ['Preface', null]);
  const bookE = [entry(0, '2: Lighthouse principles of operation', 1, 0), entry(1, 'Lamps', 2, 8), entry(2, '3: Getting lighthouses', 1, 20)];
  assert.deepEqual(titles(bookE, 9), ['2: Lighthouse principles of operation', 'Lamps']);
  const bookB = [entry(0, 'Chapter 1. Introduction', 1, 0), entry(1, 'Part I. Single-Lamp Patterns', 1, 20), entry(2, 'Motivations', 2, 22), entry(3, 'Chapter 2. The Lantern Pattern', 2, 30)];
  assert.deepEqual(titles(bookB, 25), ['Part I. Single-Lamp Patterns', 'Motivations']);
  assert.deepEqual(titles(bookB, 31), ['Chapter 2. The Lantern Pattern', null]);
  const posts = [entry(0, 'Big Lamps vs Little Lamps', 1, 0), entry(1, 'How can Lamp Systems go wrong', 1, 40)];
  assert.deepEqual(titles(posts, 45), ['How can Lamp Systems go wrong', null]);
  const longBook = [entry(0, '7. Long Documents', 1, 0), entry(1, '7.3 Tables of contents that tell the truth', 2, 10), entry(2, 'Why it matters', 3, 12)];
  assert.deepEqual(titles(longBook, 13), ['7. Long Documents', '7.3 Tables of contents that tell the truth']);
});

test('chapter label: every title style, and two that only start with a number', () => {
  assert.deepEqual(chapterLabel('Chapter 4 Steady Harbours'), { number: '4', name: 'Steady Harbours' });
  assert.deepEqual(chapterLabel('Chapter 2. The Lantern Pattern'), { number: '2', name: 'The Lantern Pattern' });
  assert.deepEqual(chapterLabel('CHAPTER 12: Deployments'), { number: '12', name: 'Deployments' });
  assert.deepEqual(chapterLabel('Ch. IV Proof'), { number: 'IV', name: 'Proof' });
  assert.deepEqual(chapterLabel('4: Working with Lamps'), { number: '4', name: 'Working with Lamps' });
  assert.deepEqual(chapterLabel('1. Introduction'), { number: '1', name: 'Introduction' });
  assert.deepEqual(chapterLabel('7. Long Documents'), { number: '7', name: 'Long Documents' });
  for (const title of ['Preface', 'PART II Starting with the Stones', 'Appendix A Harbour Archaeology', '7.3 Tables of contents', '20 Popular Garden Paths', '10 years ago, everyone moved']) {
    assert.deepEqual(chapterLabel(title), { number: null, name: title }, title);
  }
});

test('entry progress and percent through', () => {
  assert.equal(entryProgress(partsToc, 2, null), 'unread');
  assert.equal(entryProgress(partsToc, 2, 11), 'unread');
  assert.equal(entryProgress(partsToc, 2, 12), 'current');
  assert.equal(entryProgress(partsToc, 2, 29), 'current');
  assert.equal(entryProgress(partsToc, 2, 30), 'read');
  assert.equal(entryProgress(partsToc, 1, 30), 'current'); // the part stays current through chapter 2
  assert.equal(entryProgress(partsToc, 8, 99), 'current'); // the last entry never reads as finished
  assert.equal(percentThrough(partsToc, 2, 12, SENTENCES), 0);
  assert.equal(percentThrough(partsToc, 2, 21, SENTENCES), 50);
  assert.equal(percentThrough(partsToc, 8, 80, SENTENCES), 50); // open end: measured to the book's end
  assert.equal(percentThrough(partsToc, 2, 40, SENTENCES), 100);
});

test('node view: what a row shows', () => {
  const nodes = flattenTocTree(buildTocTree(partsToc));
  const at65 = tocLocation(partsToc, 65);
  const view = (index: number) => nodeView(partsToc, nodes[index], at65, 65, SENTENCES);
  assert.deepEqual(view(7), { progress: 'current', isHere: false, isPart: false, percent: 27, fillPercent: 27 });
  assert.deepEqual(view(8), { progress: 'current', isHere: true, isPart: false, percent: null, fillPercent: null });
  assert.deepEqual(view(6), { progress: 'current', isHere: false, isPart: true, percent: null, fillPercent: null });
  assert.deepEqual(view(2), { progress: 'read', isHere: false, isPart: false, percent: null, fillPercent: 100 });
  assert.deepEqual(nodeView(partsToc, nodes[7], null, null, SENTENCES), { progress: 'unread', isHere: false, isPart: false, percent: null, fillPercent: 0 });
});

test('form data becomes plain bytes with its multipart boundary', async () => {
  const bytes = new Uint8Array([37, 80, 68, 70, 0, 255]);
  const form = new FormData();
  form.append('file', new File([bytes], 'invented.pdf', { type: 'application/pdf' }));
  const { body, contentType } = await serializeFormData(form);
  assert.ok(body instanceof ArrayBuffer);
  assert.match(contentType, /^multipart\/form-data; boundary=.+/);
  const decoded = await new Response(body, { headers: { 'Content-Type': contentType } }).formData();
  const file = decoded.get('file');
  assert.ok(file instanceof File);
  assert.equal(file.name, 'invented.pdf');
  assert.equal(file.type, 'application/pdf');
  assert.deepEqual(new Uint8Array(await file.arrayBuffer()), bytes);
});

// File-dialog settle: the fake env plays the window; mock timers play the clock.
const SETTLE = { settleMs: 250, maxMs: 1000 };

const fakeDialogEnv = (state: { focused: boolean; reducedMotion?: boolean }) => {
  let listener: (() => void) | null = null;
  let removals = 0;
  const env: DialogSettleEnv = {
    hasFocus: () => state.focused,
    onFocus: (next) => {
      listener = next;
      return () => {
        listener = null;
        removals += 1;
      };
    },
    reducedMotion: () => state.reducedMotion ?? false,
  };
  return { env, focus: () => listener?.(), get listening() { return listener !== null; }, get removals() { return removals; } };
};

/** Counts how often the promise settled, so "resolved yet?" and "only once" are the same check. */
const resolutions = (promise: Promise<void>) => {
  let count = 0;
  promise.then(() => { count += 1; });
  return () => count;
};

const tick = async (t: TestContext, ms: number) => {
  t.mock.timers.tick(ms);
  await Promise.resolve();
};

test('dialog settle: focused at change resolves after the settle time', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const resolved = resolutions(waitForFileDialogToClose(fakeDialogEnv({ focused: true }).env, SETTLE));
  await tick(t, 249);
  assert.equal(resolved(), 0);
  await tick(t, 1);
  assert.equal(resolved(), 1);
});

test('dialog settle: focus that comes back later starts the settle time', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const fake = fakeDialogEnv({ focused: false });
  const resolved = resolutions(waitForFileDialogToClose(fake.env, SETTLE));
  await tick(t, 600);
  assert.equal(resolved(), 0);
  fake.focus();
  await tick(t, 249);
  assert.equal(resolved(), 0);
  await tick(t, 1);
  assert.equal(resolved(), 1);
});

test('dialog settle: a second focus restarts the settle time', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const fake = fakeDialogEnv({ focused: true });
  const resolved = resolutions(waitForFileDialogToClose(fake.env, SETTLE));
  await tick(t, 200);
  fake.focus();
  await tick(t, 50);
  assert.equal(resolved(), 0, 'not at 250');
  await tick(t, 199);
  assert.equal(resolved(), 0);
  await tick(t, 1);
  assert.equal(resolved(), 1, 'at 450');
});

test('dialog settle: no focus ever ends at the cap', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const resolved = resolutions(waitForFileDialogToClose(fakeDialogEnv({ focused: false }).env, SETTLE));
  await tick(t, 999);
  assert.equal(resolved(), 0);
  await tick(t, 1);
  assert.equal(resolved(), 1);
});

test('dialog settle: the cap wins over a late focus', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const fake = fakeDialogEnv({ focused: false });
  const resolved = resolutions(waitForFileDialogToClose(fake.env, SETTLE));
  await tick(t, 900);
  fake.focus();
  await tick(t, 99);
  assert.equal(resolved(), 0);
  await tick(t, 1);
  assert.equal(resolved(), 1, 'at 1000, not 1150');
});

test('dialog settle: reduced motion resolves at once without listening for focus', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const fake = fakeDialogEnv({ focused: false, reducedMotion: true });
  const resolved = resolutions(waitForFileDialogToClose(fake.env, SETTLE));
  await Promise.resolve();
  assert.equal(resolved(), 1);
  assert.equal(fake.listening, false);
});

test('dialog settle: the focus listener is removed once resolved', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const fake = fakeDialogEnv({ focused: true });
  const resolved = resolutions(waitForFileDialogToClose(fake.env, SETTLE));
  await tick(t, 250);
  assert.equal(resolved(), 1);
  assert.equal(fake.removals, 1);
  assert.equal(fake.listening, false);
  fake.focus();
  await tick(t, 2000);
  assert.equal(resolved(), 1);
});

test('dialog settle gate: delivers once after the wait, ignores a second pick, drops the action when disposed', async () => {
  let release = () => {};
  const gate = createDialogSettleGate(() => new Promise<void>((resolve) => { release = resolve; }));
  let delivered = 0;
  gate.run(() => { delivered += 1; });
  gate.run(() => { delivered += 10; });
  assert.equal(delivered, 0, 'nothing shows before the dialog has settled');
  release();
  await Promise.resolve();
  assert.equal(delivered, 1);

  gate.run(() => { delivered += 100; });
  gate.dispose();
  release();
  await Promise.resolve();
  assert.equal(delivered, 1, 'an unmounted component never imports');
});

test('dialog settle gate: end to end through the real wait', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const fake = fakeDialogEnv({ focused: true });
  const gate = createDialogSettleGate(() => waitForFileDialogToClose(fake.env, SETTLE));
  let delivered = 0;
  gate.run(() => { delivered += 1; });
  await tick(t, 249);
  assert.equal(delivered, 0);
  await tick(t, 1);
  assert.equal(delivered, 1);
});

// Ids: paragraph 0 (page 1); figure with a caption 1 (page 2); paragraph 2 (page 2); figure with no picture, then a paragraph 3 (page 3).
const figureDoc: CleanDocument = { id: 'd', title: 't', sourceFileName: 'f.pdf', pageCount: 3, cleanerVersion: 1, pages: [], toc: [], blocks: [
  { id: 0, kind: 'paragraph', pageIndex: 1, sentences: [{ id: 0, text: 'One.', pageIndex: 1 }] },
  { id: 1, kind: 'figure', spoken: false, pageIndex: 2, sentences: [], image: { id: 'a.png', width: 600, height: 300, columnShare: 0.5 } },
  { id: 2, kind: 'caption', spoken: false, pageIndex: 2, text: 'Figure 1. A plan. ', sentences: [{ id: 1, text: 'Figure 1. A plan.', pageIndex: 2 }] },
  { id: 3, kind: 'paragraph', pageIndex: 2, sentences: [{ id: 2, text: 'Two.', pageIndex: 2 }] },
  { id: 4, kind: 'figure', spoken: false, pageIndex: 3, sentences: [] },
  { id: 5, kind: 'paragraph', pageIndex: 3, sentences: [{ id: 3, text: 'Three.', pageIndex: 3 }] },
] };

test('a figure is not a skipped block and is never played, with the switch off or on', () => {
  assert.deepEqual(figureDoc.blocks.map(isSkippedBlock), [false, false, true, false, false, false]);
  const off = buildPlaybackOrder(figureDoc, TEXT_ONLY);
  assert.deepEqual(off.sentenceIds, [0, 2, 3]);
  assert.deepEqual(off.blockIndexAt, [0, 3, 5]);
  const on = buildPlaybackOrder(figureDoc, { ...TEXT_ONLY, skippedBlocks: true });
  assert.deepEqual(on.sentenceIds, [0, 1, 2, 3]);
  assert.deepEqual(on.blockIndexAt, [0, 2, 3, 5]);
  assert.equal(firstPlayableFromBlock(off, 1), 2);   // from a figure → the next playable block
  assert.equal(firstPlayableFromBlock(off, 4), 3);
  assert.equal(sentenceIdEnd(figureDoc), 4);
});

test('a page that starts with a figure gets its marker before the figure, once', () => {
  const plan = planPageMarkers(figureDoc);
  assert.deepEqual([...plan.beforeBlock], [1, 4]);
  assert.deepEqual([...plan.beforeSentence], [0]);
});

test('figure box: the share of the column and the shape, with a safe fallback', () => {
  assert.deepEqual(figureBox({ id: 'a.png', width: 600, height: 300, columnShare: 0.5 }), { widthPercent: 50, aspectRatio: '600 / 300' });
  assert.deepEqual(figureBox({ id: 'a.png', width: 600, height: 300, columnShare: 1 }), { widthPercent: 100, aspectRatio: '600 / 300' });
  for (const columnShare of [0, -0.2, 1.4, Number.NaN]) assert.equal(figureBox({ id: 'a.png', width: 600, height: 300, columnShare }).widthPercent, 100);
  for (const height of [0, -5, Number.NaN, Number.POSITIVE_INFINITY]) assert.equal(figureBox({ id: 'a.png', width: 600, height, columnShare: 0.5 }).aspectRatio, 'auto');
});

test('figure texts: the caption right after it, else the page', () => {
  assert.equal(captionAfter(figureDoc.blocks, 1), 'Figure 1. A plan.');
  assert.equal(captionAfter(figureDoc.blocks, 4), null);   // a paragraph follows
  assert.equal(captionAfter(figureDoc.blocks, 5), null);   // the last block
  assert.equal(captionAfter([figureDoc.blocks[4], { id: 9, kind: 'caption', spoken: false, pageIndex: 3, text: '  ', sentences: [] }], 0), null);
  assert.equal(figureAltText('Figure 1. A plan.', '37'), 'Figure 1. A plan.');
  assert.equal(figureAltText(null, '37'), 'Figure on page 37');
  assert.equal(enlargeLabel('xii'), 'Enlarge image, page xii');
  assert.equal(missingImageNote('37'), 'This image couldn’t be shown. It’s on page 37 of the PDF.');
});

test('a list item with a printed number or letter gets no bullet', () => {
  for (const text of ['1. Light the lamp', '12) Close the gate', '2 - Caching', '(a) Copper', 'c. Copper lamps']) assert.ok(hasOwnMarker(text), text);
  for (const text of ['Light the lamp', '1.5 litres of oil', '2026. A good year', 'A. Keeper wrote it', 'e.g. a lamp', '']) assert.ok(!hasOwnMarker(text), text);
});
