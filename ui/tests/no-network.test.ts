// The Security & Trust page says that one file of SUL's own code talks to the internet, and that the window never does. This
// test keeps that true: it fails if network code appears anywhere else in SUL's own source, and `write_sites.rs` of sul-core
// checks what that one file can reach. It reads source text, so it is a tripwire and not a proof
// (the Tauri framework's own dependencies are outside it, which the page also says). The window's content policy and
// permissions have their own tests in dom-wire.test.tsx.
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { describe, test } from "node:test";
import { fileURLToPath } from "node:url";

const repo = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

function files(dir: string, ext: RegExp): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (name === "node_modules" || name === "target" || name === "dist") return [];
    return statSync(path).isDirectory() ? files(path, ext) : ext.test(name) ? [path] : [];
  });
}
const read = (path: string) => readFileSync(path, "utf8");
const rel = (path: string) => relative(repo, path).replace(/\\/g, "/");

const NETWORK_CRATES = ["reqwest", "hyper", "ureq", "curl", "isahc", "attohttpc", "surf", "tungstenite", "tokio-tungstenite", "websocket", "mio", "socket2", "native-tls", "rustls", "openssl", "h2", "quinn"];

/** The one way to the internet: Windows' own web functions. Its tests answer it from this computer, for which they open a socket. */
const THE_WAY = "crates/sul-net/src/windows_client.rs";

describe("SUL's own Rust code", () => {
  // The tests beside a crate are no part of SUL, and they name what this one looks for.
  const rust = [...files(join(repo, "crates"), /\.rs$/), ...files(join(repo, "src-tauri", "src"), /\.rs$/)].filter((path) => rel(path).includes("/src/"));

  test("the search covers the source it is meant to", () => {
    assert.ok(rust.length >= 15, `found ${rust.length} Rust files`);
    assert.ok(rust.some((p) => rel(p) === "crates/sul-launcher/src/discord.rs"));
    assert.ok(rust.some((p) => rel(p) === "src-tauri/src/lib.rs"));
  });

  test("one file uses Windows' web functions, and none another way to a network", () => {
    const forbidden = /std::net|TcpStream|TcpListener|UdpSocket|ToSocketAddrs|\buse\s+(?:reqwest|hyper|ureq|curl|tokio)\b|\b(?:reqwest|hyper|ureq|curl)::/;
    const shipped = (path: string) => (rel(path) === THE_WAY ? read(path).split("#[cfg(test)]")[0]! : read(path));
    for (const path of rust) assert.doesNotMatch(shipped(path), forbidden, rel(path));
    assert.deepEqual(rust.filter((path) => /WinHttp|InternetOpen|URLDownload|WSAStartup/.test(read(path))).map(rel), [THE_WAY]);
  });

  test("no HTTP or socket crate is declared as a dependency", () => {
    const manifests = ["Cargo.toml", ...["sul-core", "sul-trust", "sul-quarantine", "sul-launcher", "sul-builds", "sul-mod", "sul-app", "sul-net"].map((c) => `crates/${c}/Cargo.toml`), "src-tauri/Cargo.toml"];
    for (const m of manifests) {
      const names = [...read(join(repo, m)).matchAll(/^\s*([A-Za-z0-9_-]+)\s*(?:=|\.)/gm)].map((x) => x[1]!.toLowerCase());
      for (const crate of NETWORK_CRATES) assert.ok(!names.includes(crate), `${m} declares ${crate}`);
    }
  });
});

describe("SUL's own window code", () => {
  const sources = files(join(repo, "ui", "src"), /\.(ts|tsx|css|html)$/);

  test("the search covers the source it is meant to", () => {
    assert.ok(sources.length >= 25, `found ${sources.length} files`);
  });

  test("it asks for nothing: what the app ships is built in (the window's content policy refuses every request)", () => {
    const calls = sources.flatMap((p) => [...read(p).matchAll(/\bfetch\s*\(\s*([^)]*)\)/g)].map((m) => `${rel(p)}: ${m[1]!.trim()}`));
    assert.deepEqual(calls, []);
  });

  // Twitch wants an address of whoever makes a key. This one is the PC itself, and the page only says to type it there.
  const TO_TYPE = "<code>https://localhost</code>";

  test("no other way to reach a network is used, and no address is written into the code", () => {
    for (const path of sources) {
      const text = rel(path) === "ui/src/views/OnlinePanel.tsx" ? read(path).replace(TO_TYPE, "") : read(path);
      assert.doesNotMatch(text, /XMLHttpRequest|new\s+WebSocket|new\s+EventSource|sendBeacon|navigator\.connection|RTCPeerConnection/, rel(path));
      assert.doesNotMatch(text, /\b(?:https?|wss?|ftp):\/\//, `${rel(path)} contains an address`);
    }
    assert.doesNotMatch(read(join(repo, "ui", "index.html")), /\b(?:https?|wss?):\/\/|<link[^>]+href=["'](?!\/?[a-z])/i);
  });
});
