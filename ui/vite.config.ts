import { readdirSync } from "node:fs";
import { join } from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

/** The gallery's pictures. The page is told at build time which there are, so it has not to try each of them at every start. */
const pictures = readdirSync(join(import.meta.dirname, "public", "wallpapers"), { recursive: true, encoding: "utf8" }).map((name) => `wallpapers/${name.replaceAll("\\", "/")}`);

// Port must match `devUrl` in src-tauri/tauri.conf.json.
export default defineConfig({
  plugins: [react()],
  define: { PICTURES: JSON.stringify(pictures) },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
});
