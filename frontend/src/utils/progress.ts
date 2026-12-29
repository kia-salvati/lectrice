/** Share of a document read, 0–100, from the saved sentence id (ids are sequential from 0). Null if never started. 100 only at the last sentence. */
export const percentRead = (lastSentenceId: number | null, sentenceCount: number): number | null => {
  if (lastSentenceId === null || sentenceCount <= 0) return null;
  const read = lastSentenceId + 1;
  return read >= sentenceCount ? 100 : Math.min(99, Math.round((read / sentenceCount) * 100));
};
