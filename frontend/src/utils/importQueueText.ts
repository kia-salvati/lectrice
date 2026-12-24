const pdfs = (count: number): string => `${count} ${count === 1 ? 'PDF' : 'PDFs'}`;

/** "2 of 5 PDFs" */
export const progressText = (number: number, total: number): string => `${number} of ${pdfs(total)}`;

/** "Adding 5 PDFs" */
export const addingText = (total: number): string => `Adding ${pdfs(total)}`;

/** "4 PDFs added" */
export const addedText = (added: number): string => `${pdfs(added)} added`;

/** "1 of 5 PDFs could not be opened" */
export const failedText = (failed: number, total: number): string => `${progressText(failed, total)} could not be opened`;

/** While the queue runs. */
export const tooManyText = (maxAtOnce: number): string => `Lectrice takes ${maxAtOnce} files at a time. The first ${maxAtOnce} are being added.`;

/** Once it is through: "10 files were left out. …" */
export const leftOutText = (leftOut: number, maxAtOnce: number): string => `${leftOut === 1 ? '1 file was' : `${leftOut} files were`} left out. Lectrice takes ${maxAtOnce} files at a time.`;
