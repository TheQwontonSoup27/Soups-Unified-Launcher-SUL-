// Looks into SUL's open window on GitHub's Windows machine, through the debugging port of its page engine. Started by
// look-at-window.ps1, with the made-up Steam of tools/made-up-steam.mjs.
//
//     node .github/scripts/look-at-window.mjs PORT
//
// It checks that the made-up games, hours, achievements, new versions, pictures and what Steam's store says arrive on the page, and
// that SUL says why the one that crashed did so. It measures how long SUL's Rust side takes to answer the page, over Tauri's own
// channel and, for comparison, as text, which Tauri falls back to when it cannot use the channel. And it writes pictures of the
// window into the log as text: each line "PICTURE name part" holds the next part of a JPEG.
const port = process.argv[2];

async function pageOfSul() {
  let said;
  for (let i = 0; i < 120; i++) {
    said = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json()).catch((e) => String(e.cause ?? e));
    const page = Array.isArray(said) && said.find((p) => p.type === "page" && p.url.includes("tauri.localhost"));
    if (page) return page.webSocketDebuggerUrl;
    await sleep(500);
  }
  throw new Error(`SUL's page did not appear on the debugging port, which says: ${JSON.stringify(said)}`);
}
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

const socket = new WebSocket(await pageOfSul());
await new Promise((open, fail) => ((socket.onopen = open), (socket.onerror = () => fail(new Error("no connection to the page")))));
const answers = new Map();
socket.onmessage = ({ data }) => {
  const { id, result, error } = JSON.parse(data);
  answers.get(id)?.(error ? Promise.reject(new Error(error.message)) : result);
  answers.delete(id);
};
let asked = 0;
const send = (method, params = {}) => new Promise((done) => (answers.set(++asked, done), socket.send(JSON.stringify({ id: asked, method, params }))));

/** Runs `work` in SUL's page and gives its result. */
async function inPage(work, ...args) {
  const expression = `(${work})(...${JSON.stringify(args)})`;
  const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
  return result.value;
}
async function until(what, work, ...args) {
  for (let i = 0; i < 60; i++) {
    const found = await inPage(work, ...args);
    if (found) return found;
    await sleep(500);
  }
  throw new Error(`waited 30 seconds in vain: ${what}`);
}
async function picture(name) {
  const { data } = await send("Page.captureScreenshot", { format: "jpeg", quality: 70 });
  for (const part of data.match(/.{1,4000}/g)) console.log(`PICTURE ${name} ${part}`);
}
const press = (words) => until(`a button "${words}"`, (words) => {
  const button = [...document.querySelectorAll("button")].find((b) => b.textContent.trim() === words);
  button?.click();
  return !!button;
}, words);

// 1. The library with its pictures.
await until("the made-up games on the page", () => document.querySelectorAll(".game-card").length >= 4);
await sleep(3000); // past the opening picture
await picture("library-top.jpg");
await inPage(() => document.querySelector(".game-card").scrollIntoView());
const drawn = await until("three pictures on the cards", () => {
  const sizes = [...document.querySelectorAll(".cover img")].filter((i) => i.complete).map((i) => `${i.naturalWidth}x${i.naturalHeight}`);
  return sizes.length >= 3 && sizes;
});
await until("achievements on a card", () => /\d achievements/.test(document.querySelector(".game-library-grid").textContent));
await picture("library-cards.jpg");
await press("Crashed today: why?");
const why = await until("why it crashed, in the details", () => {
  const parts = [...document.querySelectorAll(".crash[open] :is(p, li)")];
  return parts.map((part) => part.textContent).join(" ");
});
for (const words of ["SoupQuest.exe crashed today at", "It happened in the game itself.", "0xc0000005"]) if (!why.includes(words)) throw new Error(`"${words}" is missing: ${why}`);
await sleep(500);
await picture("crash.jpg");
// With the mouse, as a person does: a page may not copy anything on its own.
const [x, y] = await inPage(() => {
  const button = [...document.querySelectorAll(".crash button")].find((b) => b.textContent === "Copy crash details");
  button.scrollIntoView({ block: "center" });
  const { left, top, width, height } = button.getBoundingClientRect();
  return [left + width / 2, top + height / 2];
});
for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
await until("that it was copied", () => document.querySelector(".crash").textContent.includes("Copied."));
await until("the new version in the details, and that it is here", () => {
  const card = document.querySelector(".new-version");
  card?.scrollIntoView();
  return !!card?.textContent.includes("It is on your PC already.");
});
await sleep(500);
await picture("new-version.jpg");
await until("what Steam's store says about the game, and with how many one can play it", () => {
  const about = document.querySelector(".about-game");
  about?.scrollIntoView();
  return !!about?.textContent.includes("Its description says “up to 4 players”");
});
await sleep(500);
await picture("about.jpg");
await until("the achievements in the details", () => {
  const list = document.querySelector(".achievements");
  list?.scrollIntoView();
  return !!list;
});
await sleep(500);
await picture("details.jpg");

// 2. The hours.
await press("General Playtime Tracker");
const hours = await until("the table with the hours", () => {
  const rows = document.querySelectorAll(".content table tbody tr").length;
  return rows > 0 && `${rows} games with hours`;
});
await sleep(500);
await picture("hours.jpg");
await until("the year, with a picture or a letter for each game", () => {
  const year = document.querySelector("[aria-label='Your year']");
  year?.scrollIntoView();
  const covers = [...(year?.querySelectorAll(".cover") ?? [])];
  return covers.length > 0 && covers.every((c) => c.textContent !== "" || c.querySelector("img")?.complete);
});
await picture("year.jpg");

// 3. How long an answer takes.
const asks = [["app_info", {}, 200], ["list_games", {}, 60], ["hours_view", { utcOffsetMinutes: 0 }, 30], ["achievements_view", {}, 30], ["achievements_of", { gameId: "steam-9000001" }, 60], ["newest_version", { gameId: "steam-9000001" }, 60], ["store_page", { gameId: "steam-9000001" }, 60], ["steam_tags", {}, 30], ["fast_drive", { utcOffsetMinutes: 0 }, 30], ["crashes_view", {}, 30], ["game_cover", { gameId: "steam-9000001" }, 60]];
const time = () => inPage(async (asks) => {
  const lines = [];
  for (const [name, args, times] of asks) {
    const took = [];
    let answer;
    for (let i = 0; i < times; i++) {
      const start = performance.now();
      answer = await window.__TAURI_INTERNALS__.invoke(name, args);
      took.push(performance.now() - start);
    }
    took.sort((a, b) => a - b);
    const kind = answer instanceof ArrayBuffer ? `a file of ${answer.byteLength} bytes` : `${JSON.stringify(answer).length} characters`;
    lines.push({ name, kind, middle: took[times >> 1], slow: took[Math.floor(times * 0.95)] });
  }
  return lines;
}, asks);
const channel = await time();
await inPage(async () => {
  window.fetch = () => Promise.reject(new TypeError("shut, to compare"));
  await window.__TAURI_INTERNALS__.invoke("app_info", {});
});
const asText = await time();

const ms = (n) => n.toFixed(2);
const table = channel.map((c, i) => `${c.name}: ${ms(c.middle)} ms (slowest ones ${ms(c.slow)}), ${c.kind}; as text ${ms(asText[i].middle)} ms (${ms(asText[i].slow)}), ${asText[i].kind}`);
console.log(`::notice title=SUL's window with made-up games::Pictures drawn: ${drawn.join(", ")}. ${hours}. ${why}%0AOne question to the Rust side and its answer, in the middle:%0A${table.join("%0A")}`);
socket.close();
if (!channel.at(-1).kind.startsWith("a file")) throw new Error("a picture did not arrive as a file: the page cannot use Tauri's channel");
