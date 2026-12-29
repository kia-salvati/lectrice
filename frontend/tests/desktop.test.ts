import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createMockDesktopCommands } from './mocks/desktopCommands.ts';
import { hasDesktopErrorName } from '../src/desktop/commands/errors.ts';
import type { ModelBundle, ModelStatus, ModelTransfer, PairedPhone } from '../src/desktop/commands/types.ts';
import { toDesktopError, toExportAvailability, toModelStatus } from '../src/desktop/commands/wire.ts';
import { downloadFailedText, stoppedText, waitingText } from '../src/desktop/utils/transferText.ts';
import type { ModelStatusDto } from '../src/desktop/commands/wire.ts';
import { removalText } from '../src/desktop/utils/bookRemoval.ts';
import { awakeText, desktopExportPhase, exportChoicesText, noSpaceText } from '../src/desktop/utils/exportPhase.ts';
import { afterRevealed, afterRevealFailed, savedPathOfEntry, saveStateOfEntry } from '../src/desktop/utils/exportSaves.ts';
import { newlyEnded, toastKindOf } from '../src/desktop/utils/exportToasts.ts';
import { downloadHelps, switchFailedText, voiceTroubleText } from '../src/desktop/utils/engineText.ts';
import { exportSeconds, folderNameOf, formatApproxTimeLeft, formatDuration, formatMb, formatProgressMb, formatRetryIn, formatSpace, m4bSeconds, percentOf, versionLine } from '../src/desktop/utils/format.ts';
import { importFileLabel, importText } from '../src/desktop/utils/importText.ts';
import { alreadyInstalledText, modelBuildLine, modelTitle, withModelTitle } from '../src/desktop/utils/modelName.ts';
import { installNeedsBytes, installPhase, setupNeedsWayBack, sharedVoiceCount, smallerThatFits } from '../src/desktop/utils/modelSetup.ts';
import { chipText, codeAriaLabel, coolDownMinutes, countdownPercent, formatCountdown, groupCode, lastSeenText, makingAudioText, otherNetworkText, parsePort, phoneMetaText, tryingText, versionToastText, wrongCodesText } from '../src/desktop/utils/phoneHelper.ts';
import { toastPlacement } from '../src/utils/toastPlacement.ts';
import { voiceStatusText } from '../src/desktop/utils/voiceStatus.ts';
import type { AudioExport } from '../src/types/api.ts';

const MB = 1_000_000;
const FP32 = 'kokoro-en-v1_0-fp32';
const FAST = 'kokoro-en-v1_0-fast';

const untilStatus = (commands: ReturnType<typeof createMockDesktopCommands>, matches: (status: ModelStatus) => boolean): Promise<ModelStatus> => new Promise((resolve) => {
  const stop = commands.onModelStatus((status) => {
    if (!matches(status)) return;
    stop();
    resolve(status);
  });
});

test('the question before a removal says what goes and what stays', () => {
  const facts = { freedBytes: 16 * MB, hasUnfinishedExport: false, exportFiles: 0, exportBytes: 0 };
  assert.deepEqual(removalText(facts, false), { body: 'This removes the book with its reading place, its bookmarks and notes, any name you gave it and its audio from this computer, and frees about 16 MB. You can open the PDF again later.', unfinishedExport: null, voiceStops: null, keptExports: null });
  assert.equal(removalText(facts, true).voiceStops, 'The voice stops reading it.', 'the words of the phone');
  assert.equal(removalText({ ...facts, hasUnfinishedExport: true }, false).unfinishedExport, 'Its unfinished export is cancelled.');
  assert.equal(removalText({ ...facts, exportFiles: 1, exportBytes: 231 * MB }, false).keptExports?.deleteLabel, 'Also delete its exported audiobook (231 MB)');
  assert.equal(removalText({ ...facts, exportFiles: 2, exportBytes: 462 * MB }, false).keptExports?.deleteLabel, 'Also delete its 2 exported audiobooks (462 MB)');
  assert.ok(!removalText(null, false).body.includes('frees'), 'not measured yet');
});

test('the export text names only what is known, and a refusal says how much room is missing', () => {
  const choices = { readAloud: { skippedBlocks: false, footnotes: true }, durationText: '8 h' };
  assert.doesNotMatch(exportChoicesText({ ...choices, voiceName: '', modelName: '', durationText: '' }), /of audio/, 'the length of a book that is not open');
  assert.equal(exportChoicesText({ ...choices, voiceName: 'Heart', modelName: 'Fast' }), 'Heart voice · Fast · code and tables: cue only, footnotes: read aloud · about 8 h of audio');
  assert.equal(exportChoicesText({ ...choices, voiceName: '', modelName: '' }), 'code and tables: cue only, footnotes: read aloud · about 8 h of audio');
  assert.match(noSpaceText({ neededBytes: 1_800 * MB, freeBytes: 3 * MB }), /needs about 1\.8 GB on this drive, and 3 MB is free/);
});

test('the setup page has a way back whenever its own buttons offer none', () => {
  const withTransfer = (download: ModelStatusDto['download'], patch: Partial<ModelStatusDto> = {}) => setupNeedsWayBack(toModelStatus(statusDto(download, patch)));
  const refused = { state: 'failed', bundleId: null, source: 'import', step: 'check', error: { name: 'ModelChecksumMismatch', code: 4003, message: '' } } as const;
  const installed = { bundles: [bundleDto({ installed: true, active: true })] };
  assert.equal(withTransfer(refused), true);
  assert.equal(withTransfer(refused, { ...installed, engine: { state: 'ready', bundleId: FP32 } }), true);
  assert.equal(withTransfer({ state: 'idle' }, { ...installed, engine: { state: 'loading', bundleId: FP32 } }), true);
  assert.equal(withTransfer({ state: 'idle' }), false, '"Not now, just read"');
  assert.equal(withTransfer({ state: 'idle' }, { ...installed, engine: { state: 'ready', bundleId: FP32 } }), false, '"Go to library"');
});

test('formats sizes, progress and time left the way the screens show them', () => {
  assert.equal(formatMb(349.9 * MB), '350 MB');
  assert.equal(formatSpace(23.4 * 1_000 * MB), '23.4 GB');
  assert.equal(formatSpace(610 * MB), '610 MB');
  assert.equal(formatProgressMb(142.7 * MB, 350 * MB), '142 MB of 350 MB');
  assert.equal(formatProgressMb(140_295_500, 140_395_500), 'almost 140 MB of 140 MB');
  assert.equal(formatProgressMb(140_395_500, 140_395_500), '140 MB of 140 MB');
  assert.equal(percentOf(142 * MB, 350 * MB), 40);
  assert.equal(percentOf(2914, 6940), 41);
  assert.equal(percentOf(140_395_499, 140_395_500), 99, 'one byte is missing');
  assert.equal(percentOf(140_395_500, 140_395_500), 100);
  assert.equal(formatApproxTimeLeft(43), 'under a minute left');
  assert.equal(formatApproxTimeLeft(99), 'about 2 min left');
  assert.equal(formatApproxTimeLeft(3900), 'about 1 h 5 min left');
  assert.equal(formatApproxTimeLeft(7200), 'about 2 h left');
  assert.equal(formatRetryIn(30), '30 s');
  assert.equal(formatRetryIn(120), '2 min');
  assert.equal(folderNameOf('/home/sam/Music/Book.m4b'), 'Music');
  assert.equal(folderNameOf('C:\\Users\\Sam\\Music\\Book.m4b'), 'Music');
  assert.equal(versionLine({ appVersion: '0.3.0', coreVersion: '0.5.0', os: 'windows', arch: 'x64' }), 'Version 0.3.0 · core and UI 0.5.0 · Windows x64');
});

test('the mock shell downloads a bundle, pauses, resumes and ends with a ready engine', async () => {
  const commands = createMockDesktopCommands({ timeScale: 0.01 });
  const initial = await commands.modelStatus();
  assert.equal(installPhase(initial), 'choosing');
  assert.equal(installNeedsBytes(initial.bundles[1]), 934 * MB);

  const downloading = untilStatus(commands, (status) => status.transfer.kind === 'downloading');
  await commands.modelDownloadStart(FP32);
  assert.equal((await commands.modelStatus()).transfer.kind, 'starting');
  const progress = (await downloading).transfer as Extract<ModelTransfer, { kind: 'downloading' }>;
  assert.equal(progress.totalBytes, 350 * MB);

  await commands.modelDownloadPause();
  const paused = (await commands.modelStatus()).transfer;
  assert.equal(paused.kind, 'paused');

  const ready = untilStatus(commands, (status) => status.engine === 'ready');
  await commands.modelDownloadStart(FP32);
  const final = await ready;
  assert.equal(final.transfer.kind, 'none');
  assert.deepEqual(final.bundles.map((bundle) => [bundle.installed, bundle.active]), [[false, false], [true, true], [false, false]]);
  assert.equal(installPhase(final), 'ready');
});

test('the mock shell refuses a download that does not fit and offers the smaller bundle', async () => {
  const commands = createMockDesktopCommands({ freeBytes: 610 * MB, timeScale: 0.01 });
  await commands.modelDownloadStart(FP32);
  const status = await commands.modelStatus();
  assert.deepEqual(status.transfer, { kind: 'failed', bundleId: FP32, source: 'download', step: 'download', error: 'StorageFull' });
  assert.equal(smallerThatFits(status, status.bundles[1])?.id, FAST);
  assert.equal(smallerThatFits({ ...status, freeBytes: 300 * MB }, status.bundles[1]), null);
  assert.equal(smallerThatFits(status, status.bundles[2]), null, 'Small is no bigger than Fast');
});

test('the mock shell switches, refuses to delete a bundle an export uses, and saves an export', async () => {
  const commands = createMockDesktopCommands({ bundleUsedByExport: FAST, timeScale: 0.01 });
  await commands.modelImport('archive');
  const imported = await untilStatus(commands, (status) => status.engine === 'ready');
  assert.equal(imported.bundles.find((bundle) => bundle.id === FAST)?.active, true);

  const refused = await commands.modelDelete(FAST);
  assert.equal(refused.deleted, false);
  assert.equal(refused.blockingExports.length, 1);
  assert.deepEqual(await commands.exportSaveAs('export-1'), { outcome: 'saved', path: '/home/sam/Music/Audiobook.m4b' });
});

test('the mock shell fails an import, a save and a reveal the way the real shell reports them', async () => {
  const commands = createMockDesktopCommands({ importError: 'ModelChecksumMismatch', saveAsError: 'StorageFull', revealError: 'ExportNotFound', timeScale: 0.01 });
  const failed = untilStatus(commands, (status) => status.transfer.kind === 'failed');
  assert.equal(await commands.modelImport('folder'), true);
  assert.deepEqual((await failed).transfer, { kind: 'failed', bundleId: null, source: 'import', step: 'check', error: 'ModelChecksumMismatch' });

  await assert.rejects(commands.exportSaveAs('export-1'), (cause: unknown) => hasDesktopErrorName(cause, 'StorageFull'));
  await assert.rejects(commands.exportReveal('export-1'), (cause: unknown) => hasDesktopErrorName(cause, 'ExportNotFound'));
});

const bundleDto = (patch: Partial<ModelStatusDto['bundles'][number]> = {}): ModelStatusDto['bundles'][number] => ({
  id: FP32, variant: 'fp32', name: 'Full quality', modelName: 'Test Model v1', buildName: 'original', archiveName: 'model-full.tar.bz2', folderName: 'model-full', voiceCount: 28, downloadBytes: 350 * MB, installedBytes: 384 * MB, installed: false, active: false, usedByExports: [], ...patch,
});
const statusDto = (download: ModelStatusDto['download'], patch: Partial<ModelStatusDto> = {}): ModelStatusDto => ({
  bundles: [bundleDto()], engine: { state: 'missing' }, failedSwitch: null, download, freeBytes: 23_400 * MB, setupDismissed: false, ...patch,
});
const progressDto = { bundleId: FP32, bytesDone: 142 * MB, bytesTotal: 350 * MB } as const;

test("the shell's model status maps onto the screens' states", () => {
  const mapped = toModelStatus(statusDto({ state: 'idle' }, { setupDismissed: true }));
  assert.deepEqual(mapped.bundles[0], { id: FP32, variant: 'fp32', displayName: 'Full quality', modelName: 'Test Model v1', buildName: 'original', archiveName: 'model-full.tar.bz2', folderName: 'model-full', voiceCount: 28, downloadBytes: 350 * MB, installedBytes: 384 * MB, installed: false, active: false, usedByExports: [] });
  assert.equal(mapped.setupDismissed, true);
  assert.equal(mapped.transfer.kind, 'none');

  const transfer = (download: ModelStatusDto['download']) => toModelStatus(statusDto(download)).transfer;
  assert.deepEqual(transfer({ state: 'downloading', ...progressDto, bytesPerSecond: 2_100_000, secondsLeft: 99, retrying: false }), { kind: 'downloading', bytesPerSecond: 2_100_000, bundleId: FP32, doneBytes: 142 * MB, totalBytes: 350 * MB });
  assert.equal(transfer({ state: 'downloading', ...progressDto, bytesPerSecond: null, secondsLeft: null, retrying: true }).kind, 'retrying');
  assert.deepEqual(transfer({ state: 'checking', bundleId: null, source: 'import' }), { kind: 'verifying', bundleId: null, source: 'import', stage: 'checking' });
  assert.deepEqual(transfer({ state: 'unpacking', bundleId: FP32, source: 'download' }), { kind: 'verifying', bundleId: FP32, source: 'download', stage: 'unpacking' });
  assert.deepEqual(transfer({ state: 'failed', bundleId: null, source: 'import', step: 'check', error: { name: 'ModelChecksumMismatch', code: 4003, message: '' } }), { kind: 'failed', bundleId: null, source: 'import', step: 'check', error: 'ModelChecksumMismatch' });
  assert.deepEqual(transfer({ state: 'failed', bundleId: FP32, source: 'download', step: 'install', error: { name: 'StorageFailed', code: 9001, message: '' } }), { kind: 'failed', bundleId: FP32, source: 'download', step: 'install', error: 'StorageFailed' });

  const noSpace = toModelStatus(statusDto({ state: 'noSpace', bundleId: FP32, source: 'download', neededBytes: 934 * MB, freeBytes: 610 * MB }, { freeBytes: null }));
  assert.deepEqual(noSpace.transfer, { kind: 'failed', bundleId: FP32, source: 'download', step: 'download', error: 'StorageFull' });
  assert.equal(noSpace.freeBytes, 610 * MB, 'the refusal says how much is free');
});

test('a voice that could not start for lack of memory says how much it needs', () => {
  const memory = { neededBytes: 900 * MB, availableBytes: 250 * MB };
  const failed = toModelStatus(statusDto({ state: 'idle' }, { engine: { state: 'failed', bundleId: FP32, error: { name: 'SpeechEngineUnavailable', code: 2002, message: '' }, memory }, failedSwitch: { bundleId: FAST, memory: null } }));
  assert.deepEqual([failed.engine, failed.engineTrouble, failed.engineBundleId, failed.failedSwitch?.bundleId], ['failed', { reason: 'memory', memory }, FP32, FAST]);
  assert.match(voiceTroubleText(failed.engineTrouble), /^The voice needs about 900 MB of memory, and only 250 MB is available\. Close some programs/);
  assert.match(switchFailedText({ memory }), /900 MB.*The voice you had is still in use\.$/);
  assert.equal(switchFailedText({ memory: null }), "This model couldn't start. The voice you had is still in use.");
});

test('why there is no voice, as the shell says it, and what helps', () => {
  const troubleOf = (reason?: string) => toModelStatus(statusDto({ state: 'idle' }, { engine: { state: 'failed', bundleId: FAST, error: { name: 'SpeechEngineUnavailable', code: 2002, message: '' }, memory: null, ...(reason && { reason }) } })).engineTrouble;
  const told = (reason?: string) => [troubleOf(reason)?.reason, downloadHelps(troubleOf(reason)), voiceTroubleText(troubleOf(reason))];
  assert.deepEqual(told('memory'), ['memory', 'no', 'There was too little free memory. Close some programs, then try again.'], 'the system ended it: nobody has numbers');
  assert.deepEqual(told('voiceFiles'), ['voiceFiles', 'first', 'A voice file is damaged. Download the voice again.']);
  assert.deepEqual(told('program'), ['program', 'no', 'A part of Lectrice is missing or of another version. Install Lectrice again.']);
  const unknown = ['unknown', 'maybe', "Lectrice doesn't know why. Try again, or download the voice again."];
  assert.deepEqual([told('unknown'), told(), told('somethingNew')], [unknown, unknown, unknown], 'an older shell gives no reason, a newer one may have more');
});

test('export availability names the fix for each system', () => {
  assert.deepEqual(toExportAvailability({ available: true, problem: null }, 'linux'), { available: true });
  assert.deepEqual(toExportAvailability({ available: false, problem: 'notFound' }, 'linux'), { available: false, reason: 'ffmpegMissing' });
  assert.deepEqual(toExportAvailability({ available: false, problem: 'missingComponents' }, 'linux'), { available: false, reason: 'ffmpegCannotMakeM4b' });
  assert.deepEqual(toExportAvailability({ available: false, problem: 'notRunnable' }, 'windows'), { available: false, reason: 'bundledFfmpegMissing' });
});

test("a command's rejection becomes a DesktopError with the registry name", () => {
  const known = toDesktopError({ error: { name: 'ExportNotFound', code: 3001, message: 'Export not found.' } });
  assert.ok(hasDesktopErrorName(known, 'ExportNotFound'));
  assert.equal(known.code, 3001);
  const original = console.error;
  console.error = () => {};
  try {
    assert.ok(hasDesktopErrorName(toDesktopError('command export_list not allowed'), 'Internal'));
  } finally {
    console.error = original;
  }
});

test('the pill says why there is no voice', () => {
  const status = (download: ModelStatusDto['download'], installed = false) => toModelStatus(statusDto(download, { bundles: [bundleDto({ installed })] }));
  assert.equal(voiceStatusText(status({ state: 'idle' })), 'No voice installed');
  assert.equal(voiceStatusText(status({ state: 'downloading', ...progressDto, bytesPerSecond: null, secondsLeft: null, retrying: false })), 'Getting the voice · 40 %');
  assert.equal(voiceStatusText(status({ state: 'starting', ...progressDto })), 'Getting the voice');
  assert.equal(voiceStatusText(status({ state: 'paused', ...progressDto })), 'No voice installed');
  assert.equal(voiceStatusText(status({ state: 'idle' }, true)), null);
});

test('a toast is due once per export that finishes or stops while the app watches', () => {
  const first = [job({ id: 'old', status: 'done' }), job({ id: 'a', status: 'running' }), job({ id: 'b', status: 'running' }), job({ id: 'c', status: 'queued' })];
  assert.deepEqual(newlyEnded(null, first), [], 'nothing at the first look');
  const seen = new Map(first.map((item) => [item.id, item.status]));
  const later = [
    job({ id: 'old', status: 'done' }),
    job({ id: 'a', status: 'done' }),
    job({ id: 'b', status: 'paused', pausedBy: 'storageFull' }),
    job({ id: 'c', status: 'paused', pausedBy: 'engineSwitch' }),
    job({ id: 'stuck', status: 'paused', pausedBy: 'user', error: 'SpeechSynthesisFailed' }),
    job({ id: 'pressed', status: 'paused', pausedBy: 'user' }),
    job({ id: 'quick', status: 'done' }),
  ];
  assert.deepEqual(newlyEnded(seen, later).map((item) => [item.id, toastKindOf(item)]), [['a', 'ready'], ['b', 'stopped'], ['stuck', 'stopped'], ['quick', 'ready']]);
});

test('a toast keeps out of the way of the open panel first, then of the chapters rail', () => {
  assert.equal(toastPlacement({ panelOpen: false, railOpen: false }), 'corner');
  assert.equal(toastPlacement({ panelOpen: false, railOpen: true }), 'abovePill');
  assert.equal(toastPlacement({ panelOpen: true, railOpen: false }), 'top');
  assert.equal(toastPlacement({ panelOpen: true, railOpen: true }), 'top');
});

test('durations read like the export panel and the toast show them', () => {
  assert.equal(formatDuration(20), '1 min');
  assert.equal(formatDuration(45 * 60), '45 min');
  assert.equal(formatDuration(8 * 3600), '8 h');
  assert.equal(formatDuration(8 * 3600 + 9.5 * 60), '8 h 10 min');
  assert.equal(formatDuration(m4bSeconds(8_000 * 3600)), '1 h', '64 kbit/s');
});

const job = (patch: Partial<AudioExport>): AudioExport => ({
  id: 'e1', documentId: 'd1', voiceId: 'af_heart', format: 'm4b', speedPercent: 100, engineId: 'kokoro-v1.0', range: null, rangeLabel: null, title: 'A Field Guide to Small Gardens',
  status: 'running', pausedBy: null, stage: 'parts', error: null, sentencesDone: 10, sentencesTotal: 100, partsDone: 0, partsTotal: 5, estimatedSecondsLeft: 60, fileBytes: null, location: null, waitingForEngine: false, waitingForOtherSpeech: false,
  ...patch,
});

test('the desktop export phase follows the exporter, the start request, the job and the save', () => {
  const idle = { kind: 'idle' } as const;
  assert.equal(desktopExportPhase(null, false, idle, false), 'unavailable');
  assert.equal(desktopExportPhase(null, true, idle, true), 'starting');
  assert.equal(desktopExportPhase(null, false, idle, true), 'idle');
  assert.equal(desktopExportPhase(job({ status: 'queued' }), false, idle, true), 'queued');
  assert.equal(desktopExportPhase(job({ status: 'paused', pausedBy: 'engineSwitch' }), false, idle, true), 'waitingForVoice', 'it goes on by itself');
  assert.equal(desktopExportPhase(job({ waitingForEngine: true }), false, idle, true), 'waitingForModel');
  assert.equal(desktopExportPhase(job({ waitingForOtherSpeech: true, sentencesDone: 0 }), false, idle, true), 'queued', 'other speech goes first, nothing of it is made yet');
  assert.equal(desktopExportPhase(job({ waitingForOtherSpeech: true }), false, idle, true), 'running', 'its progress stays');
  assert.equal(desktopExportPhase(job({ status: 'paused', pausedBy: 'storageFull' }), false, idle, true), 'storageFull');
  assert.equal(desktopExportPhase(job({ status: 'paused', pausedBy: 'system' }), false, idle, true), 'failed');
  assert.equal(desktopExportPhase(job({ status: 'paused', pausedBy: 'user' }), false, idle, true), 'paused');
  assert.equal(desktopExportPhase(null, false, idle, true, true), 'noSpace');
  assert.equal(desktopExportPhase(job({ status: 'done', location: { kind: 'appStorage', path: '/x' } }), false, idle, true), 'done');
  assert.equal(desktopExportPhase(job({ status: 'done', location: { kind: 'shared', uri: '/home/sam/Music/x.m4b' } }), false, idle, true), 'saved');
  assert.equal(desktopExportPhase(job({ status: 'done' }), false, { kind: 'moving' }, true), 'moving');
  assert.equal(desktopExportPhase(job({ status: 'done' }), false, { kind: 'failed', storageFull: true }, true), 'saveFailed');
  assert.equal(desktopExportPhase(job({ status: 'done' }), false, { kind: 'fileGone' }, true), 'fileGone');
  assert.equal(desktopExportPhase(job({ status: 'done' }), false, { kind: 'revealFailed' }, true), 'done');
  assert.equal(desktopExportPhase(job({ status: 'done', location: { kind: 'shared', uri: '/home/sam/Music/x.m4b' } }), false, { kind: 'revealFailed' }, true), 'saved');
});

test("a file manager that didn't start is shown until a reveal works, and keeps where the file was saved", () => {
  const inLectrice = job({ status: 'done', location: { kind: 'appStorage', path: '/x' } });
  const saved = { kind: 'saved', path: '/home/sam/Music/Book.m4b' } as const;

  const failedAfterSave = afterRevealFailed(saved);
  assert.deepEqual(saveStateOfEntry(failedAfterSave), { kind: 'revealFailed' });
  assert.equal(savedPathOfEntry(failedAfterSave, inLectrice), '/home/sam/Music/Book.m4b');
  assert.deepEqual(afterRevealed(failedAfterSave), saved);

  const failedInLectrice = afterRevealFailed(undefined);
  assert.equal(savedPathOfEntry(failedInLectrice, inLectrice), null);
  assert.equal(afterRevealed(failedInLectrice), undefined);
  assert.deepEqual(saveStateOfEntry(afterRevealFailed({ kind: 'failed', storageFull: true })), { kind: 'revealFailed' });

  const gone = { kind: 'fileGone' } as const;
  assert.equal(afterRevealed(gone), gone);
  assert.deepEqual(saveStateOfEntry(saved), { kind: 'idle' });
  assert.equal(savedPathOfEntry(undefined, job({ status: 'done', location: { kind: 'shared', uri: '/media/usb/Book.m4b' } })), '/media/usb/Book.m4b');
});

test('the pairing card shows the code in two groups, its countdown, wrong tries and who is trying', () => {
  assert.equal(groupCode('482913'), '482\u2009913');
  assert.equal(codeAriaLabel('482913'), 'Pairing code 4 8 2 9 1 3');
  assert.equal(formatCountdown(120_000), '2:00');
  assert.equal(formatCountdown(64_200), '1:05');
  assert.equal(formatCountdown(-500), '0:00');
  assert.equal(countdownPercent(60_000, 120), 50);
  assert.equal(countdownPercent(-1, 120), 0);
  assert.equal(countdownPercent(130_000, 120), 100);
  assert.equal(wrongCodesText(2), 'A wrong code was typed (2 of 3).');
  assert.equal(tryingText(['192.168.1.34']), 'A device at 192.168.1.34 is pairing…');
  assert.equal(tryingText(['192.168.1.34', '192.168.1.40']), 'Devices at 192.168.1.34 and 192.168.1.40 are pairing…');
  assert.equal(coolDownMinutes(1_000_000 + 61_000, 1_000_000), 2);
  assert.equal(coolDownMinutes(1_000_000, 1_000_000), 1);
});

test("a phone's row says what it is doing, or when it was last seen", () => {
  const now = Date.parse('2026-11-13T12:00:00.000Z');
  const ago = (ms: number) => new Date(now - ms).toISOString();
  const MINUTE = 60_000;
  const HOUR = 60 * MINUTE;
  assert.equal(lastSeenText(null, now), 'Paired, not connected yet');
  assert.equal(lastSeenText(ago(30_000), now), 'Last seen just now');
  assert.equal(lastSeenText(ago(5 * MINUTE), now), 'Last seen 5 min ago');
  assert.equal(lastSeenText(ago(2 * HOUR), now), 'Last seen 2 h ago');
  assert.equal(lastSeenText(ago(30 * HOUR), now), 'Last seen yesterday');
  assert.equal(lastSeenText(ago(3 * 24 * HOUR), now), 'Last seen 3 days ago');
  assert.equal(lastSeenText('2026-10-12T12:00:00.000Z', now), 'Last seen 12 Oct');

  const phone = (name: string, state: PairedPhone['state']): PairedPhone => ({ peerId: name, name, state, lastSeenAt: ago(5 * MINUTE) });
  assert.equal(phoneMetaText(phone('Galaxy S10+', 'making'), true, now), 'Connected · making audio');
  assert.equal(phoneMetaText(phone('Pixel 8', 'connected'), true, now), 'Connected');
  assert.equal(phoneMetaText(phone('Pixel 8', 'connected'), false, now), 'Last seen 5 min ago');
  assert.equal(phoneMetaText(phone('Old tablet', 'offline'), true, now), 'Last seen 5 min ago');

  const one = [phone('Galaxy S10+', 'making')];
  const two = [...one, phone('Pixel 8', 'making')];
  assert.equal(chipText(one), 'Galaxy S10+');
  assert.equal(chipText(two), 'Galaxy S10+ and 1 more');
  assert.equal(makingAudioText(one), 'Making audio for Galaxy S10+');
  assert.equal(makingAudioText(two), 'Making audio for 2 phones');
});

test('the Phone tab names the other network, checks the port and says which side to update', () => {
  assert.equal(otherNetworkText(null), "Not on your home network, so your phone can't use this computer here.");
  assert.equal(otherNetworkText('Cafe Wi-Fi'), "Not on your home network (Cafe Wi-Fi), so your phone can't use this computer here.");
  assert.equal(parsePort('47878'), 47878);
  assert.equal(parsePort(' 1024 '), 1024);
  assert.equal(parsePort('1023'), null);
  assert.equal(parsePort('65536'), null);
  assert.equal(parsePort('47.5'), null);
  assert.equal(parsePort(''), null);
  assert.equal(versionToastText({ update: 'computer', phoneName: 'Galaxy S10+' }).title, 'Update Lectrice on this computer');
  assert.equal(versionToastText({ update: 'phone', phoneName: 'Galaxy S10+' }).body, 'Galaxy S10+ has an older Lectrice. Update it to use this computer.');
});

test('every offered model says which model and build it is', async () => {
  const { bundles } = await createMockDesktopCommands().modelStatus();
  assert.ok(bundles.length > 0);
  for (const bundle of bundles) assert.ok(bundle.modelName !== '' && bundle.buildName !== '', bundle.id);
  assert.equal(new Set(bundles.map(modelBuildLine)).size, bundles.length, 'no two cards say the same');
});

test('a transfer and the voice menu name the model', () => {
  const fast = { displayName: 'Fast', modelName: 'Test Model v1', buildName: 'our build' };
  assert.equal(modelBuildLine(fast), 'Test Model v1 · our build');
  assert.equal(modelTitle(fast), 'Fast · Test Model v1');
  assert.equal(withModelTitle('Downloading the voice', fast), 'Downloading the voice: Fast · Test Model v1');
  assert.equal(withModelTitle('Importing the voice model', null), 'Importing the voice model', 'an import is not recognised yet');
  assert.equal(alreadyInstalledText(fast), 'The Fast voice (Test Model v1) is already installed. Nothing was changed.');
});

test('the import messages name the archives and folders the shell offers, never the retired one', () => {
  const bundle = (variant: ModelBundle['variant'], archiveName: string): ModelBundle => ({ id: variant, variant, displayName: variant, modelName: 'Test Model v1', buildName: variant, archiveName, folderName: `${archiveName.split('.')[0]}-folder`, voiceCount: 28, downloadBytes: MB, installedBytes: MB, installed: false, active: false, usedByExports: [] });
  const bundles = [bundle('fast', 'model-a.tar.bz2'), bundle('fp32', 'model-b.tar.bz2'), bundle('small', 'model-c.tar.bz2'), bundle('int8', 'model-old.tar.bz2')];
  assert.equal(importText('archive', bundles).notAModel, "This file isn't a Lectrice voice model. Pick model-a.tar.bz2, model-b.tar.bz2 or model-c.tar.bz2.");
  assert.equal(importText('folder', bundles).notAModel, "This folder isn't a Lectrice voice model. Pick the unpacked model-a-folder, model-b-folder or model-c-folder folder.");
  assert.equal(importText('folder', bundles.slice(0, 1)).notAModel, "This folder isn't a Lectrice voice model. Pick the unpacked model-a-folder folder.");
  assert.equal(importFileLabel(bundles), 'Model file (.tar.bz2)…');
  assert.equal(importFileLabel([bundle('fast', 'model-a.zip')]), 'Model file (.zip)…');
  assert.equal(importFileLabel([]), 'Model file…');
  assert.equal(sharedVoiceCount(bundles), 28, 'the same in every offered model');
  assert.equal(sharedVoiceCount([...bundles, { ...bundle('small', 'model-d.tar.bz2'), voiceCount: 12 }]), null);
  assert.equal(sharedVoiceCount([...bundles.slice(0, 3), { ...bundle('int8', 'model-old.tar.bz2'), voiceCount: 12 }]), 28, 'the retired model does not count');
});

test("an audiobook's length is the one the core measured, else worked out from its size", () => {
  assert.equal(exportSeconds({ durationSeconds: 1140, fileBytes: 10_560_000 }), 1140);
  assert.equal(exportSeconds({ durationSeconds: null, fileBytes: 9_600_000 }), 1200);
  assert.equal(exportSeconds({ fileBytes: 9_600_000 }), 1200);
  assert.equal(exportSeconds({ durationSeconds: null, fileBytes: null }), null);
});

test('a download that ended is never headed as if it still ran', () => {
  assert.equal(stoppedText({ source: 'download', step: 'connection' }), 'The voice download stopped');
  assert.equal(stoppedText({ source: 'download', step: 'check' }), 'The voice download stopped');
  assert.equal(stoppedText({ source: 'download', step: 'unpack' }), "The voice couldn't be installed", 'the download itself was complete');
  assert.equal(stoppedText({ source: 'import', step: 'install' }), "The voice model wasn't imported");
});

test('a failed or waiting download says which step went wrong', () => {
  assert.match(downloadFailedText({ error: 'StorageFailed', step: 'install' }), /^The download is complete, but installing it failed\./);
  assert.match(downloadFailedText({ error: 'FileUnreadable', step: 'unpack' }), /^The download is complete, but unpacking it failed\./);
  assert.match(downloadFailedText({ error: 'StorageFailed', step: 'download' }), /couldn't save the download/);
  assert.match(downloadFailedText({ error: 'ModelChecksumMismatch', step: 'check' }), /damaged twice/);
  assert.match(downloadFailedText({ error: 'ModelDownloadFailed', step: 'download' }), /server has a problem/);
  assert.match(downloadFailedText({ error: 'ModelDownloadFailed', step: 'request' }), /doesn't have this file, or refuses/);
  assert.equal(waitingText({ reason: 'server' }), 'The download server has a problem.');
  assert.equal(waitingText({ reason: 'cut' }), 'The connection was lost.');
  assert.equal(waitingText({ reason: 'stalled' }), 'The connection got stuck.');
  assert.equal(waitingText({ reason: 'unreachable' }), "The download server can't be reached.");
  assert.match(downloadFailedText({ error: 'ModelDownloadFailed', step: 'connection' }), /What was loaded is kept/);
});

test('the export says what the computer does about its sleep, and nothing where it cannot promise', () => {
  assert.equal(awakeText('awake'), 'The computer stays awake until this is done, while it is plugged in.');
  assert.equal(awakeText('onBattery'), 'On battery the computer may fall asleep. The export goes on when it wakes up.');
  assert.deepEqual([awakeText('notNeeded'), awakeText('unavailable'), awakeText(null)], [null, null, null]);
});
