const underWay = new Set<Promise<void>>();

/** A place that is being saved. */
export const track = (saving: Promise<void>): Promise<void> => {
  underWay.add(saving);
  void saving.finally(() => underWay.delete(saving));
  return saving;
};

/** The places sent so far have arrived or were refused: what the server says about a book counts from here. */
export const placesSaved = async (): Promise<void> => {
  await Promise.allSettled(underWay);
};
