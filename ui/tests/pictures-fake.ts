// A made-up app that keeps the pictures of one game in memory.
import type { PicturesApi, PicturesView, Which } from "../src/lib/pictures";

/** What a game can have; what a test does not name is empty. */
export const picturesView = (about: Partial<PicturesView> = {}): PicturesView => ({ chosen: null, automatic: null, tiles: [], others: 0, online: "here", ...about });

/** `now` is what the game can have. Every question is noted down. `fails` makes each one fail with these words. */
export function fakePicturesApi(start: Partial<PicturesView> = {}) {
  const fake = { now: picturesView(start), fails: null as string | null, asked: [] as unknown[][] };
  let gate = Promise.resolve();
  let held: string | undefined;
  /** The answer is made when the question comes, and given when nothing holds it any longer. */
  const said = async <T>(question: unknown[], answer: () => T): Promise<T> => {
    fake.asked.push(question);
    const { fails } = fake;
    const found = fails === null ? structuredClone(answer()) : null;
    if (held === undefined || held === question[0]) await gate;
    if (fails !== null) throw fails; // `invoke` rejects with a plain string
    return found as T;
  };
  const chosen = (which: Which | null) => (fake.now = { ...fake.now, chosen: which });
  const api: PicturesApi = {
    of: (id) => said(["of", id], () => fake.now),
    small: (id, which) => said(["small", id, which], () => new ArrayBuffer(which === null ? 1 : 2)),
    use: (id, which) => said(["use", id, which], () => chosen(which)),
    add: (id, picture) =>
      said(["add", id, picture.byteLength], () => {
        const which: Which = { from: "own", file: `added-${picture.byteLength}.png` };
        fake.now = { ...fake.now, tiles: [{ which, shows: null }, ...fake.now.tiles] };
        return chosen(which);
      }),
    openFolder: (id) => said(["openFolder", id], () => undefined),
  };
  return Object.assign(fake, {
    api,
    /** What was asked since this was called last. */
    heard: () => fake.asked.splice(0),
    /** Whatever is asked from now on, or only this question, waits until the returned function is called. */
    hold(only?: string): () => void {
      let release!: () => void;
      held = only;
      gate = new Promise<void>((resolve) => (release = resolve));
      return () => {
        gate = Promise.resolve();
        release();
      };
    },
  });
}
