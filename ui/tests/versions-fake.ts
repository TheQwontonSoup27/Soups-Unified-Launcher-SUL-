// A made-up app that knows which versions of a game were here, and a made-up Steam with what is written about it.
import type { GameNews, Line, Post, Version, VersionsApi } from "../src/lib/versions";

export const line = (text: string, about: Partial<Line> = {}): Line => ({ kind: "text", depth: 0, spoiler: false, text, ...about });

/** An update, unless the test says something else. */
export const post = (at: number, title: string, about: Partial<Post> = {}): Post => ({ at, title, update: true, lines: [line(`About ${title}`)], ...about });

type Written = Extract<GameNews, { state: "here" }>;
export const written = (posts: Post[], about: Partial<Written> = {}): Written => ({ state: "here", app: 553850, found: null, posts, older: null, ...about });

/** `pieces` are the answers of Steam, one after the other. Every question is noted down. `fails` makes the next ones fail with these words. */
export function fakeVersions(pieces: GameNews[] = [written([])], seen: Version[] = []) {
  const fake = { fails: null as string | null, asked: [] as unknown[][], closed: 0 };
  let gate = Promise.resolve();
  const said = async <T>(question: unknown[], answer: () => T): Promise<T> => {
    fake.asked.push(question);
    await gate;
    if (fake.fails !== null) throw fake.fails; // `invoke` rejects with a plain string
    return structuredClone(answer());
  };
  const api: VersionsApi = {
    seen: async (id) => (fake.asked.push(["seen", id]), structuredClone(seen)),
    news: (id, until) => said(["news", id, until], () => pieces.shift()!),
    showInSteam: (app) => said(["show", app], () => undefined),
  };
  return Object.assign(fake, {
    api,
    /** What was asked since this was called last. */
    heard: () => fake.asked.splice(0),
    /** Whatever is asked from now on waits until the returned function is called. */
    hold(): () => void {
      let release!: () => void;
      gate = new Promise<void>((resolve) => (release = resolve));
      return release;
    },
  });
}
