// Makes a made-up Steam, and a library of SUL with made-up games, to look at SUL without a real Steam or a real game.
//
//     node tools/made-up-steam.mjs FOLDER [HOW MANY MORE GAMES]
//
// FOLDER becomes a portable folder of SUL (start SUL with SUL_APP_ROOT=FOLDER) with a Steam folder inside. SUL finds that Steam on
// Linux with ProgramFiles=FOLDER, and on Windows when the registry value SteamPath of HKCU\Software\Valve\Steam names it. On Linux
// SUL_CRASH_NOTES=FOLDER/crash-notes.txt stands for what Windows writes down about programs that crash.
// Every name, hour, achievement and picture is invented, and nothing outside FOLDER is touched. How Steam lays out its files: see LINKS.md.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { crc32, deflateSync } from "node:zlib";

const ACCOUNT = 1001;
/** The number of the newest version of every game. */
const NEWEST = 200;
const DAY = 86_400;

/**
 * Games that SUL's library lists. `picture` says how Steam keeps the picture of each, `out` how many days ago its newest version came
 * out, and `left` how many bytes of that Steam still has to load.
 */
const LISTED = [
  { app: 9000001, name: "Soup Quest", picture: "upright", out: 1 },
  { app: 9000002, name: "Ladle Racer", picture: "upright, one folder deeper", out: 0, left: 1_610_612_736 },
  { app: 9000003, name: "Crouton Craft", picture: "wide", out: 300 },
  { app: 9000004, name: "Broth of War" },
];
/** What was played too and is not installed. `kind`: 1 is a game, 2 a program. `mark` 3 is Steam's "adults only". */
const PLAYED = [
  { app: 9000010, name: "The Last Noodle", picture: "upright" },
  { app: 9000011, name: "Spoon Simulator", picture: "wide" },
  { app: 9000012, name: "Minestrone Manor" },
  { app: 9000013, name: "Return to Ramen" },
  { app: 9000014, name: "Bisque Bay" },
  { app: 9000015, name: "Chowder Champions" },
  { app: 9000016, name: "Bubbling Wallpaper", kind: 2 },
  { app: 9000017, name: "Not for the Dinner Table", mark: 3 },
];

/** What Steam's store says about some of them. The texts and the tags' names stand in files of their own; the rest is as Steam writes it. */
const STORE = {
  9000001: {
    about: "Travel through nine kingdoms with a spoon and a friend. Cook what you find, trade what you cook, and win back the soup that the Fork King took.",
    text: "[h2]Nine kingdoms, one soup[/h2]\n[list][*]Cook alone, or online with [b]up to 4 players[/b].[/list]",
    tags: ["Cooking", "RPG", "Online Co-Op", "Open World", "Exploration", "Cute", "Funny", "Trading"],
    values: {
      oslist: "windows,linux",
      controller_support: "full",
      category: features(1, 2, 9, 13, 22, 23, 27, 30, 38, 39, 44, 57, 61, 62, 64, 65, 66, 78, 79),
      associations: { 0: { type: "developer", name: "Ladle Works" }, 1: { type: "publisher", name: "Big Bowl Games" } },
      supported_languages: {
        english: { supported: "true", full_audio: "true", subtitles: "true" },
        french: { supported: "true", subtitles: "true" },
        german: { supported: "1", subtitles: "1" },
        japanese: { supported: "true", full_audio: "true" },
        schinese: { supported: "1" },
      },
      steam_deck_compatibility: { category: 3, steam_machine_compatibility: 3 },
      steam_release_date: 1_710_435_600,
      review_score: 8,
      review_percentage: 91,
      metacritic_score: 84,
    },
  },
  // Its page was never opened in Steam.
  9000002: {
    tags: ["Racing", "Arcade", "Physics"],
    values: { oslist: "windows", category: features(1, 2, 24, 36, 37, 22, 35), associations: { 0: { type: "developer", name: "Pan and Pot" }, 1: { type: "publisher", name: "Pan and Pot" } }, review_score: 5, review_percentage: 58 },
  },
};

/** What can be achieved in some of them. `ago` is how many days ago it was unlocked, `goal` what the game counts for it, and `gone` that nobody can get it any more. */
const ACHIEVEMENTS = {
  9000001: [
    { name: "First Spoon", about: "Eat a soup.", ago: 900 },
    { name: "Night Soup", about: "Eat a soup after midnight.", ago: 410 },
    { name: "Big Bowl", about: "Carry a bowl that is larger than you are.", ago: 200 },
    { name: "Too Hot", about: "Burn your tongue.", ago: 64 },
    { name: "Back for More", about: "Eat the same soup three times.", ago: 63 },
    { name: "Regular Guest", about: "Eat at the inn on ten days.", ago: 9 },
    { name: "Chef", about: "Win the cook-off." },
    { name: "Ten Soups", about: "Cook ten different soups.", soFar: 8, goal: 10 },
    { name: "A Thousand Spoons", about: "Find a thousand spoons.", soFar: 412, goal: 1000 },
    { name: "The Secret of the Stew", about: "Find out what is in it.", hidden: true },
    { name: "Soup of the Year 2024", about: "Eat it before the year is over.", gone: true },
    { name: "Extra Hot", about: "Finish the red soup.", ago: 30, dlc: true },
    { name: "Even Hotter", about: "Finish the other red soup.", dlc: true },
  ],
  9000002: ["Green Light", "Clean Lap", "Ladle Drift", "Photo Finish"].map((name, n) => ({ name, ago: 100 - 2 * n })),
  9000003: ["First Loaf", "Bread Tower", "Butter Side Up"].map((name) => ({ name })),
  9000011: Array.from({ length: 50 }, (_, n) => ({ name: `Spoon ${n + 1}`, about: `Find spoon number ${n + 1}.`, ago: n % 5 ? 1200 - 23 * n : undefined })),
};

/**
 * How some of them crashed. `ago` is how many hours ago, `ran` how many seconds after the start, and `at` how far into the `file`.
 * Without a file, the game only did not answer any more.
 */
const [DRIVER, NTDLL] = ["System32\\DriverStore\\FileRepository\\nv_dispi.inf_amd64_1\\nvwgf2umx.dll", "SYSTEM32\\ntdll.dll"].map((file) => `C:\\WINDOWS\\${file}`);
const CRASHES = {
  9000001: [
    { ago: 700, ran: 4000, file: NTDLL, at: "1f0a4" },
    { ago: 90, ran: 1260, file: DRIVER, at: "3b2c1e" },
    { ago: 40, ran: 95, file: DRIVER, at: "3b2c1e" },
    { ago: 0.2, ran: 2530, file: DRIVER, at: "3b2c1e" },
  ],
  9000002: [{ ago: 1000, ran: 600 }],
  9000003: [{ ago: 0.1, ran: 8, file: "mods\\better-bread\\bread.dll", at: "77c" }],
  9000004: ["a1", "b2f", "9c04", "77", "1e5"].map((at, n) => ({ ago: 0.3 + 30 * n, ran: 300 + 700 * n, file: NTDLL, at })),
};

/** Numbers that look random and are the same every time. */
let seed = 4;
function random(from, to) {
  seed = (Math.imul(seed, 1_103_515_245) + 12_345) & 0x7fff_ffff;
  return from + (seed % (to - from + 1));
}

/** A PNG of a colour that runs from `top` to `bottom`, with bubbles on it. */
function picture(width, height, top, bottom) {
  const bubbles = Array.from({ length: 7 }, () => [random(0, width), random(0, height), random(width / 20, width / 4)]);
  const rows = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0, at = 0; y < height; y++) {
    at++; // each row begins with a 0: its colours are written out in full
    for (let x = 0; x < width; x++) {
      const edge = bubbles.some(([bx, by, r]) => Math.abs(Math.hypot(x - bx, y - by) - r) < 1.5);
      for (let c = 0; c < 3; c++) rows[at++] = edge ? 255 : top[c] + ((bottom[c] - top[c]) * y) / height;
    }
  }
  const chunk = (kind, data) => {
    const body = Buffer.concat([Buffer.from(kind), data]);
    return Buffer.concat([be32(data.length), body, be32(crc32(body))]);
  };
  const header = Buffer.concat([be32(width), be32(height), Buffer.from([8, 2, 0, 0, 0])]);
  return Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n", "latin1"), chunk("IHDR", header), chunk("IDAT", deflateSync(rows)), chunk("IEND", Buffer.alloc(0))]);
}

/** What a game can do, by Steam's numbers. */
function features(...numbers) {
  return Object.fromEntries(numbers.map((number) => [`category_${number}`, 1]));
}

const be32 = (n) => Buffer.from([n >>> 24, n >>> 16, n >>> 8, n]);
const le32 = (...numbers) => Buffer.concat(numbers.map((n) => be32(n).reverse()));
const text = (s) => Buffer.from(`${s}\0`);

/** How Steam writes down names with a text, a whole number or more such names behind each. `spell` writes a name. */
function written(names, spell = text) {
  const each = Object.entries(names).map(([name, value]) => {
    const [sort, content] = typeof value === "string" ? [1, text(value)] : typeof value === "number" ? [2, le32(value)] : [0, written(value, spell)];
    return Buffer.concat([Buffer.from([sort]), spell(name), content]);
  });
  return Buffer.concat([...each, Buffer.from([8])]);
}

/** Steam's two files about the achievements of a game: which there are, and which are unlocked since when. */
function achievementFiles(app, all) {
  const [stats, mine] = [{}, { crc: 1, PendingChanges: 0 }];
  let at = 0;
  for (const { name, soFar } of all.filter((a) => a.goal)) {
    stats[++at] = { name, type: "INT" };
    mine[at] = { data: soFar };
  }
  // One number has room for 32 of them.
  for (let first = 0; first < all.length; first += 32) {
    const some = all.slice(first, first + 32);
    const bits = some.map(({ name, about = "", hidden, dlc, goal, gone }, bit) => ({
      name: `ACHIEVEMENT_${first + bit}`,
      display: { name: { english: name }, desc: { english: about }, hidden: hidden ? "1" : "0" },
      ...(dlc && { groupid: "1" }),
      ...(gone && { archived: 1 }),
      ...(goal && { progress: { min_val: "0", max_val: String(goal), value: { operation: "statvalue", operand1: name } } }),
    }));
    const got = some.flatMap(({ ago }, bit) => (ago === undefined ? [] : [[bit, Math.floor(Date.now() / 1000) - ago * DAY]]));
    stats[++at] = { type: "ACHIEVEMENTS", bits };
    mine[at] = { data: got.reduce((sum, [bit]) => sum + 2 ** bit, 0), AchievementTimes: Object.fromEntries(got) };
  }
  const groups = { 1: { name: { english: "The Hot Pack" }, dlcappid: app + 500 } };
  return { schema: written({ [app]: { gamename: "Made up", version: "1", stats, groups } }), own: written({ cache: mine }) };
}

/** Which of Steam's 256 lists holds a game. */
function listOf(app) {
  let h = app ^ (app >>> 16);
  h = Math.imul(h, 0x85ebca6b);
  h ^= h >>> 13;
  h = Math.imul(h, 0xc2b2ae35);
  return ((h ^ (h >>> 16)) >>> 0) % 256;
}

/** The names that Steam's players gave the games. Steam's lists know them by their numbers. */
const TAGS = [...new Set(Object.values(STORE).flatMap(({ tags }) => tags))];

/** One of Steam's lists: eleven numbers, the index, the names that stand in it, and what is said about each game. */
function steamList(number, apps) {
  const names = [];
  const spell = (name) => {
    if (!names.includes(name)) names.push(name);
    return le32(names.indexOf(name));
  };
  const about = apps.map(({ app, name, mark = 0, out }) => {
    const { tags = [], values } = STORE[app] ?? {};
    const common = { name, content_descriptors: { 0: mark }, store_tags: Object.fromEntries(tags.map((tag, n) => [n, TAGS.indexOf(tag)])), ...values };
    const newest = { buildid: NEWEST, timeupdated: Math.floor(Date.now() / 1000) - out * DAY };
    const depots = out === undefined ? {} : { depots: { branches: { public: newest } } };
    return Buffer.concat([Buffer.alloc(20), written({ appinfo: { appid: app, common, ...depots } }, spell)]);
  });
  let at = 0;
  const index = apps.map(({ app, kind = 1 }, i) => {
    const entry = [le32(app, at, about[i].length, 0, 1, 1), Buffer.alloc(29), le32(kind), Buffer.alloc(5), le32(0), Buffer.alloc(13), text("")];
    at += about[i].length;
    return Buffer.concat(entry);
  });
  const [indexed, spelled] = [Buffer.concat(index), Buffer.concat(names.map(text))];
  const header = le32(0x0756442a, 1, number, 256, apps.length, indexed.length, names.length, spelled.length, at, 0, 0);
  return Buffer.concat([header, indexed, spelled, ...about]);
}

/** What Windows writes down when the game in `folder` crashes: Windows 10 gives the values no names. */
function crashNote(folder, name, { ago, ran, file, at }) {
  const ended = Math.floor(Date.now() / 1000 - ago * 3600);
  const started = `0x${((BigInt(ended - ran) + 11_644_473_600n) * 10_000_000n).toString(16)}`;
  const exe = `${name.replaceAll(" ", "")}.exe`;
  const [path, place] = [join(folder, exe), file && (/^C:/.test(file) ? file : join(folder, file))];
  const values = file ? [exe, "1.2.0.0", 0, file.split("\\").at(-1), "32.0.15.6614", 0, "c0000005", at.padStart(16, "0"), "0x1f", started, path, place] : [exe, "1.2.0.0", "1f", started, 9, path];
  const time = new Date(ended * 1000).toISOString();
  return `<Event><System><EventID>${file ? 1000 : 1002}</EventID><TimeCreated SystemTime='${time}'/></System><EventData>${values.map((v) => `<Data>${v}</Data>`).join("")}</EventData></Event>`;
}

export function makeUpSteam(folder, more = 0) {
  const put = (path, content) => {
    mkdirSync(dirname(join(folder, path)), { recursive: true });
    writeFileSync(join(folder, path), typeof content === "string" || Buffer.isBuffer(content) ? content : JSON.stringify(content));
  };
  // The library is sorted by name, so these come after the ones with pictures.
  const listed = [...LISTED, ...Array.from({ length: more }, (_, n) => ({ app: 9100000 + n, name: `Unseasoned Soup ${n + 1}` }))];
  const id = ({ app }) => `steam-${app}`;

  put("portable.marker", "");
  put("data/library.json", {
    schema: 1,
    games: Object.fromEntries(listed.map((g) => [id(g), {
      game: { id: id(g), name: g.name, install_dir: join(resolve(folder), "Steam", "steamapps", "common", g.name), source: "steam", store_id: String(g.app), publisher: null },
      matrix: { features: {} },
      present: true,
    }])),
  });

  // SUL has counted for half a year; Steam's own totals are a little ahead of what SUL wrote down.
  const today = Math.floor(Date.now() / 1000 / DAY);
  const counted = {};
  const steamSays = [...LISTED, ...PLAYED].map((g, n) => {
    let total = random(20, 20_000);
    const days = [[today - 200, total]];
    for (let back = 190; back > 1; back -= random(3, 21)) days.push([today - back, (total += random(5, 300))]);
    counted[id(g)] = days;
    return `"${g.app}" { "LastPlayed" "${days.at(-1)[0] * DAY + 64_800}" "Playtime" "${total + (n === 1 ? 30 : 0)}" "Playtime2wks" "${n < 6 ? random(1, 600) : 0}" }`;
  });
  put("data/play-time.json", { last: ACCOUNT, accounts: { [ACCOUNT]: { since: today - 190, looked: today - 1, games: counted } } });
  put("Steam/config/loginusers.vdf", `"users" { "${76561197960265728n + BigInt(ACCOUNT)}" { "PersonaName" "Someone" "MostRecent" "1" "timestamp" "1" } }`);
  put(`Steam/userdata/${ACCOUNT}/config/localconfig.vdf`, `"UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { ${steamSays.join("\n")} } } } } }`);

  for (const { app, name, left } of LISTED) {
    const version = left ? `"StateFlags" "6" "buildid" "${NEWEST - 1}" "BytesToDownload" "${left}" "BytesDownloaded" "0"` : `"StateFlags" "4" "buildid" "${NEWEST}"`;
    put(`Steam/steamapps/appmanifest_${app}.acf`, `"AppState" { "appid" "${app}" "name" "${name}" "installdir" "${name}" ${version} }`);
  }
  const lists = Map.groupBy([...LISTED, ...PLAYED], ({ app }) => listOf(app));
  for (const [number, apps] of lists) put(`Steam/appcache/appinfo/appinfo_${number.toString(16).padStart(2, "0")}.vdf`, steamList(number, apps));

  put("Steam/appcache/localization.vdf", `"localization" { "english" { "store_tags" { ${TAGS.map((tag, n) => `"${n}" "${tag}"`).join(" ")} } } }`);
  for (const [app, { about, text }] of Object.entries(STORE)) {
    if (about) put(`Steam/userdata/${ACCOUNT}/config/librarycache/${app}.json`, [["descriptions", { version: 1, data: { strFullDescription: text, strSnippet: about } }]]);
  }

  for (const [app, all] of Object.entries(ACHIEVEMENTS)) {
    const { schema, own } = achievementFiles(Number(app), all);
    put(`Steam/appcache/stats/UserGameStatsSchema_${app}.bin`, schema);
    put(`Steam/appcache/stats/UserGameStats_${ACCOUNT}_${app}.bin`, own);
  }

  const crashes = LISTED.flatMap(({ app, name }) => (CRASHES[app] ?? []).map((crash) => ({ name, ...crash }))).sort((a, b) => b.ago - a.ago);
  put("crash-notes.txt", crashes.map((crash) => crashNote(join(resolve(folder), "Steam", "steamapps", "common", crash.name), crash.name, crash)).join("\n"));

  const shapes = {
    upright: ["library_600x900.jpg", 300, 450],
    "upright, one folder deeper": [`${"ab".repeat(20)}/library_capsule.jpg`, 300, 450],
    wide: ["header.jpg", 460, 215],
  };
  const colours = [[[20, 24, 60], [230, 170, 20]], [[5, 5, 10], [230, 90, 10]], [[180, 30, 40], [250, 200, 120]], [[90, 60, 20], [240, 230, 190]], [[10, 60, 80], [190, 220, 230]]];
  for (const [n, g] of [...LISTED, ...PLAYED].filter((g) => g.picture).entries()) {
    const [file, width, height] = shapes[g.picture];
    put(`Steam/appcache/librarycache/${g.app}/${file}`, picture(width, height, ...colours[n]));
  }
  put("own-picture.png", picture(600, 900, [120, 10, 160], [40, 220, 220]));
}

if (process.argv[1] && import.meta.filename === resolve(process.argv[1])) {
  const [folder, more = "0"] = process.argv.slice(2);
  if (!folder) throw new Error("say which folder, for example: node tools/made-up-steam.mjs try-out");
  makeUpSteam(folder, Number(more));
  console.log(`made up: ${resolve(folder)}`);
}
