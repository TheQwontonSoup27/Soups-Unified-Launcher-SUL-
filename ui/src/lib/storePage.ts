import { invoke, isTauri } from "@tauri-apps/api/core";
import { dayOf } from "./achievements";
import { writeDate } from "./hours";
import { howManyPlay, type OnlinePage } from "./online";
import { has, isList, notUnderstood } from "./shape";

/** Whether a game runs on one of Valve's own devices, as Valve found when it tried. */
export type Rating = "unsupported" | "playable" | "verified";

/**
 * What Steam's store says about a game, as far as Steam keeps it on this PC. What Steam does not say is null or missing. Mirrors
 * `sul_launcher::registry::StorePage` (serde).
 */
export interface StorePage {
  /** A few sentences. */
  about: string | null;
  /** The whole description, with Steam's marks in it, such as [b]. */
  text: string | null;
  /** What kind of game it is, in the words of Steam's players, the best word first. */
  tags: string[];
  /** Steam's numbers for what it can do. */
  features: number[];
  controller: "partial" | "full" | null;
  systems: string[];
  deck: Rating | null;
  machine: Rating | null;
  frame: Rating | null;
  /** Also when one plays alone. */
  needs_internet: boolean;
  /** By Steam's names for them. `voices` means that it is spoken, not only written. */
  languages: { name: string; voices: boolean }[];
  developers: string[];
  publishers: string[];
  /** In seconds since 1970. */
  out: number | null;
  /** The score goes from 1 to 9, and `percent` says how many of 100 players recommend it. */
  reviews: { score: number; percent: number } | null;
  /** On Metacritic, of 100. */
  critics: number | null;
}

export interface StorePageApi {
  /** Null for a game that Steam does not know. */
  of(gameId: string): Promise<StorePage | null>;
  /** The tags of all games that Steam knows, by their ids. */
  tags(): Promise<Record<string, string[]>>;
}

/** The real backend, or null in a plain browser where there is none. */
export function tauriStorePageApi(): StorePageApi | null {
  if (!isTauri()) return null;
  return {
    of: async (gameId) => expectPage(await invoke<unknown>("store_page", { gameId })),
    tags: async () => expectTags(await invoke<unknown>("steam_tags")),
  };
}

function expectTags(answer: unknown): Record<string, string[]> {
  const isWords = (list: unknown) => Array.isArray(list) && list.every((word) => typeof word === "string");
  if (!has(answer, []) || !Object.values(answer as object).every(isWords)) throw notUnderstood("tags of the store");
  return answer as Record<string, string[]>;
}

function expectPage(answer: unknown): StorePage | null {
  const page = answer as StorePage;
  const whole =
    has(answer, ["about", "text", "controller", "deck", "machine", "frame", "needs_internet", "out", "reviews", "critics", "tags", "features", "languages"]) &&
    [page.tags, page.features, page.systems, page.developers, page.publishers].every(Array.isArray) &&
    isList(page.languages, ["name", "voices"]);
  if (answer !== null && !whole) throw notUnderstood("page of the store");
  return page;
}

/** What Steam means by some of its numbers, in our words. With `unless`, these words are only needed when none of those numbers is there, which say the same and more. */
type Feature = [numbers: number[], words: string, unless?: number[]];

const PLAYERS: Feature[] = [
  [[2], "single player"],
  [[38], "online co-op"],
  [[48], "LAN co-op"],
  [[39], "shared or split screen co-op"],
  [[9], "co-op", [38, 39, 48]],
  [[36], "online PvP"],
  [[47], "LAN PvP"],
  [[37], "shared or split screen PvP"],
  [[49], "PvP", [36, 37, 47]],
  [[24], "shared or split screen", [37, 39]],
  [[20], "MMO"],
  [[1], "multiplayer", [9, 20, 24, 36, 37, 38, 39, 47, 48, 49]],
  [[27], "cross-platform multiplayer"],
  [[44], "Remote Play Together"],
];

/** All of these but "single player". */
const TOGETHER = PLAYERS.flatMap(([numbers]) => numbers).slice(1);

const CONTROLLERS: Feature[] = [
  [[60], "recommended"],
  [[55, 56], "PlayStation 4 controller"],
  [[57, 58], "PlayStation 5 controller"],
  [[52], "VR controllers"],
];

const DEVICES: Feature[] = [
  [[54], "VR headsets (needed)"],
  [[31, 53], "VR headsets", [54]],
  [[61], "HDR screens"],
];

const EXTRAS: Feature[] = [
  [[22], "achievements"],
  [[23], "Steam Cloud"],
  [[30, 51], "Workshop"],
  [[17], "level editor"],
  [[25], "leaderboards"],
  [[62], "Family Sharing"],
  [[41], "Remote Play on a phone"],
  [[42], "Remote Play on a tablet"],
  [[43], "Remote Play on a TV"],
  [[14], "commentary"],
  [[29], "trading cards"],
  [[35], "in-app purchases"],
  [[8], "Valve Anti-Cheat"],
];

const ACCESSIBILITY: Feature[] = [
  [[78], "adjustable difficulty"],
  [[79], "save anytime"],
  [[80], "play at your own pace"],
  [[74], "no buttons to press in time"],
  [[65], "subtitle options"],
  [[13], "captions"],
  [[64], "adjustable text size"],
  [[66], "colour alternatives"],
  [[82], "contrast controls"],
  [[67], "camera comfort"],
  [[71], "menus read aloud"],
  [[73], "chat read aloud"],
  [[72], "spoken chat as text"],
  [[81], "playable without seeing"],
  [[68], "separate volume controls"],
  [[69], "stereo sound"],
  [[70], "surround sound"],
  [[75], "keyboard only"],
  [[76], "mouse only"],
  [[77], "touch only"],
];

const NUMBER = "(?:[2-9]|[1-9]\\d{1,2}|two|three|four|five|six|seven|eight|nine|ten|twelve|sixteen)";
/** "1-4 players", "up to four friends", "5v5". Not "10,500 players", and not "two friends", who may be who the story is about. */
const HOW_MANY = new RegExp(`(?<![\\d.,])\\b(?:(?:up to )?(?:(?:1|one|${NUMBER})(?: ?[-–] ?| to | or ))?${NUMBER}\\+?[ -]players?|up to ${NUMBER} friends|\\d{1,2}v\\d{1,2})\\b`, "gi");

const SYSTEMS: Record<string, string> = { windows: "Windows", macos: "macOS", linux: "Linux" };
const RATINGS: Record<Rating, string> = { unsupported: "not supported", playable: "playable", verified: "verified" };
/** From 1 to 9. */
const REVIEWS = ["overwhelmingly negative", "very negative", "negative", "mostly negative", "mixed", "mostly positive", "positive", "very positive", "overwhelmingly positive"];
/** Those that Steam calls by another name than English does. */
const LANGUAGES: Record<string, string> = {
  brazilian: "Portuguese (Brazil)",
  koreana: "Korean",
  latam: "Spanish (Latin America)",
  schinese: "Chinese (simplified)",
  tchinese: "Chinese (traditional)",
};

const capital = (words: string): string => words.charAt(0).toUpperCase() + words.slice(1);

function languagesOf({ languages }: StorePage): string {
  const names = (voices: boolean) =>
    languages
      .filter((language) => language.voices === voices)
      .map(({ name }) => LANGUAGES[name] ?? capital(name))
      .join(", ");
  return [names(true), names(false)].filter(Boolean).join("; only as text: ");
}

/**
 * Steam does not say how many can play together. IGDB often does, and so do those who made the game: these are their words for it, each
 * only once.
 */
function howMany({ features, about, text }: StorePage, igdb: OnlinePage | null): string {
  const number = igdb ? howManyPlay(igdb.players) : "";
  const together = TOGETHER.some((number) => features.includes(number));
  const same = (quote: string) => quote.toLowerCase().replace(/[ -]players?$/, "");
  const quotes = ([about, text].join(" ").match(HOW_MANY) ?? []).filter((quote, i, all) => all.findIndex((other) => same(other) === same(quote)) === i);
  const few = together ? quotes.slice(0, 3).map((quote) => `“${quote}”`) : [];
  const said = capital([number, few.length > 0 && `its description says ${few.join(", ")}`].filter(Boolean).join("; "));
  return said || (igdb && (together || igdb.modes.some((mode) => mode !== "Singleplayer")) ? "IGDB does not say it" : "");
}

/** Of a game that Steam does not know. */
const NO_PAGE: StorePage = {
  ...{ about: null, text: null, controller: null, deck: null, machine: null, frame: null, needs_internet: false, out: null, reviews: null, critics: null },
  ...{ tags: [], features: [], systems: [], languages: [], developers: [], publishers: [] },
};

/** IGDB knows only the day, and gives the moment when it began in London. */
const dayOnIgdb = (out: number): string => new Date(out * 1000).toISOString().slice(0, 10);

/** What there is to say about a game, in rows like those on its page in Steam. What Steam does not say is what IGDB says, if it knows the game. */
export function factsOf(steam: StorePage | null, igdb: OnlinePage | null = null): [title: string, what: string][] {
  const page = steam ?? NO_PAGE;
  const { features, controller, reviews, critics } = page;
  const developers = page.developers.length > 0 ? page.developers : (igdb?.developers ?? []);
  const publishers = page.publishers.length > 0 ? page.publishers : (igdb?.publishers ?? []);
  const out = page.out ? dayOf(page.out) : igdb?.out && dayOnIgdb(igdb.out);
  const some = (numbers: number[] = []) => numbers.some((number) => features.includes(number));
  const can = (of: Feature[]) => of.filter(([numbers, , unless]) => some(numbers) && !some(unless)).map(([, words]) => words);
  const list = (...words: (string | false | null | undefined)[]) => capital(words.filter(Boolean).join(", "));
  const on = (device: string, rating: Rating | null) => rating && `${device} (${RATINGS[rating]})`;

  const rows: [string, string | 0 | null | undefined][] = [
    ["Players", list(...can(PLAYERS), page.needs_internet && "needs the internet also when you play alone") || igdb?.modes.join(", ")],
    ["How many", howMany(page, igdb)],
    ["Controller", list(controller && `${controller} support`, ...can(CONTROLLERS)) || (features.length > 0 && "Steam names none") || null],
    [
      "Works with",
      [...page.systems.map((system) => SYSTEMS[system]), on("Steam Deck", page.deck), on("Steam Machine", page.machine), on("Steam Frame", page.frame), ...can(DEVICES)].filter(Boolean).join(", "),
    ],
    ["Also has", list(...can(EXTRAS))],
    ["Accessibility", list(...can(ACCESSIBILITY))],
    ["Languages", languagesOf(page)],
    ["Made by", developers.join(", ")],
    ["Published by", publishers.filter((name) => !developers.includes(name)).join(", ")],
    ["Came out", out && writeDate(out)],
    ["Reviews", reviews && `${capital(REVIEWS[reviews.score - 1]!)}: ${reviews.percent} of 100 recommend it`],
    ["Critics", critics && `${critics} of 100 on Metacritic`],
  ];
  return rows.filter((row): row is [string, string] => Boolean(row[1]));
}
