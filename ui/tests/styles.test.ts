// Layout rules that a DOM simulation cannot measure. These only pin the text of the rule; what the rule does
// was measured in a real browser (see PROJECT_STATUS.md in commit 131ca0c): in a 500 px high window the Settings tab strip was
// 2 px high without it and 41 px high with it.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "src", "styles.css"), "utf8");

function rule(selector: string): string {
  const start = css.indexOf(`${selector} {`);
  assert.notEqual(start, -1, `no rule for ${selector}`);
  return css.slice(start, css.indexOf("}", start));
}

test("nothing in the scrolling content column may shrink, or a tall page squeezes the tab strip to nothing", () => {
  // `.content` is a column of fixed height. A block with `overflow` set (the `.seg` tab strip) has a minimum
  // height of zero as a flex item, so without this it is shrunk to a sliver when the page is taller than the window.
  assert.match(rule(".content > :not(.scrim)"), /flex-shrink:\s*0/);
  assert.match(rule(".content"), /flex-direction:\s*column/);
  assert.match(rule(".content"), /overflow-y:\s*auto/);
});

test("the measurement table's cells wrap and the density strip wraps, so neither pushes the page sideways", () => {
  // Measured in a real browser at 320, 360, 420, 520, 700 and 1100 px wide: with these rules the table stays inside
  // its card and the page has no horizontal scroll. Without the cell rule the content column overflowed by 8 px at 420 px.
  assert.match(rule(".telemetry th, .telemetry td"), /overflow-wrap:\s*anywhere/);
  assert.match(rule(".seg.wrap"), /flex-wrap:\s*wrap/);
});


test("a long preview scrolls inside its dialog so the buttons stay on screen, and the muted text stays readable on the pop-up", () => {
  // Measured in a real browser, 1280 x 600 window, a 205-file run preview: without these rules the dialog was 9786 px
  // tall, could not be scrolled, and its Cancel and Build buttons were at y = 9739, out of reach.
  const dialog = rule(".dialog");
  assert.match(dialog, /display:\s*flex/);
  assert.match(dialog, /flex-direction:\s*column/);
  assert.match(dialog, /max-height:\s*calc\(100vh - 72px\)/);
  assert.match(rule(".dialog > h3 + div"), /overflow-y:\s*auto/);
  assert.match(rule(".dialog > h3 + div"), /min-height:\s*0/);
  assert.match(rule(".dialog-actions"), /flex-shrink:\s*0/);
  // The page's muted green (#2c4a27) on the green pop-up (#27b014) is about 3.5:1; the pop-up's own text colour is about 7:1.
  assert.match(rule(".dialog .muted"), /color:\s*var\(--popup-text\)/);
});

test("the steps of a saved recipe are a plain numbered list without the dividers of the list around them", () => {
  assert.match(rule(".trust-list .steps li"), /border-bottom:\s*0/);
});

test("the window, the page before it is made and the opening picture have one colour, so nothing flashes at the start", () => {
  // Seen on film (2026-12-29): without the first two a start went white, green, purple; with them it is purple from the first moment.
  const config = JSON.parse(readFileSync(join(dirname(fileURLToPath(import.meta.url)), "..", "..", "src-tauri", "tauri.conf.json"), "utf8"));
  const colour = config.app.windows[0].backgroundColor;
  assert.match(colour, /^#[0-9a-f]{6}$/);
  assert.ok(rule(".splash").includes(`background:${colour};`));
  assert.ok(rule("body:has(> #root:empty)").includes(`background:${colour};`));
});

test("the picture of a game is a square, and an upright one keeps its top, where the title mostly is", () => {
  // Looked at with real pictures from Steam: cut to their middle, most of them lose a part of their title; cut at the bottom, only a few do.
  assert.match(rule(".cover"), /width:144px; height:144px;/);
  assert.match(rule(".cover img"), /object-fit:cover; object-position:top;/);
});

test("the picture and the buttons of a game are near the edges of its card, so its folder has room between them", () => {
  // Measured in SUL's window: a card has the height it had when the folder was beside the picture, or less.
  assert.match(rule(".game-card"), /padding-block:14px;/);
  assert.match(rule(".game-card-about"), /gap:6px;/);
});

test("a question leaves the title bar free, so SUL can still be moved, minimised and closed", () => {
  // Seen in SUL's window: what darkens the page lay over the buttons as well, and the first press on them only closed the question.
  const bar = /grid-template-rows:\s*(\d+px) /.exec(rule(".shell"))![1];
  assert.match(rule(".scrim"), /position:\s*fixed/);
  assert.match(rule(".scrim"), new RegExp(`inset:\\s*${bar} 0 0`));
});

test("what a game opens is a whole row below its card, and the cards beside it stay where they are", () => {
  // Measured in a real browser at 1280, 1920 and 2560 px wide with 24 made-up games: no card beside or above the opened one moved, and
  // the opened part was as wide as all the cards. Without `dense` the cards behind the opened one leave its row.
  assert.match(rule(".game-entry"), /display:\s*contents/);
  assert.match(rule(".game-open"), /grid-column:\s*1\s*\/\s*-1/);
  assert.match(rule(".game-library-grid"), /grid-auto-flow:\s*dense/);
});

test("what a button in the head of the library opens has a row of its own below the buttons", () => {
  assert.match(rule(".library-head > *"), /flex:\s*0 0 100%/);
  assert.match(rule(".library-head > *"), /order:\s*2/);
  assert.match(rule(".library-head > .btn"), /order:\s*0/);
});

test("the page glides to an opened game only for those who did not ask Windows for less movement", () => {
  const [before, after, ...more] = css.split("scroll-behavior:");
  assert.deepEqual(more, [], "one place");
  assert.match(after!, /^smooth/);
  assert.match(before!.slice(before!.lastIndexOf("@media")), /^@media \(prefers-reduced-motion: no-preference\) \{ \.content \{ $/);
});
