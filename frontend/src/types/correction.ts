/** What is read in other words than it is written: an entry of the list that comes with Lectrice. A newer server may send more fields. */
export interface Correction {
  /** Never changes. Not for people. */
  id: string;
  /** `word`: just the words of its examples. `rule`, and any kind this version doesn't know: a pattern, of which the examples show one or two cases. */
  kind: string;
  name: string;
  explanation: string;
  examples: readonly { written: string; spoken: string }[];
  on: boolean;
}
