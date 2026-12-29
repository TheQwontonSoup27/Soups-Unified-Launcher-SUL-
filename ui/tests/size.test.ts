import assert from "node:assert/strict";
import { test } from "node:test";
import { formatBytes } from "../src/lib/size";

test("a size is written as Windows and Steam write it, and an unknown one is called unknown", () => {
  assert.equal(formatBytes(null), "unknown");
  assert.equal(formatBytes(0), "0 B");
  assert.equal(formatBytes(999), "999 B");
  assert.equal(formatBytes(1024), "1.0 KB");
  assert.equal(formatBytes(1536), "1.5 KB");
  assert.equal(formatBytes(500_000_000_000), "466 GB", "what a drive sold as 500 GB has in the File Explorer");
  // Never four digits: what would print as "1000 KB" is shown as 1.0 MB.
  assert.equal(formatBytes(999 * 1024), "999 KB");
  assert.equal(formatBytes(999.6 * 1024), "1.0 MB");
});
