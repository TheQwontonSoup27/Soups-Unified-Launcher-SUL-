import wallpapers from "./wallpapers.json";

export type BgMode = "solid" | "gallery" | "custom";
export interface BgSettings { mode: BgMode; galleryId: string; overlay: number }
export interface Wallpaper { id: string; name: string; file: string; thumb: string; lowRes: boolean }
export interface CustomBg { blob: Blob; type: string; name: string }

const KEY = "sul.bg";
export const DEFAULT_BG: BgSettings = { mode: "solid", galleryId: "", overlay: 0.35 };
export const MAX_CUSTOM_BYTES = 300 * 1024 * 1024;
export const ACCEPTED = "image/png,image/jpeg,image/webp,image/gif,video/mp4,video/webm";

export function loadBg(): BgSettings {
  try {
    const r = JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<BgSettings>;
    const mode: BgMode = r.mode === "gallery" || r.mode === "custom" ? r.mode : "solid";
    const overlay = typeof r.overlay === "number" && r.overlay >= 0 && r.overlay <= 0.9 ? r.overlay : DEFAULT_BG.overlay;
    return { mode, galleryId: typeof r.galleryId === "string" ? r.galleryId : "", overlay };
  } catch { return { ...DEFAULT_BG }; }
}
export function saveBg(s: BgSettings): void {
  try { localStorage.setItem(KEY, JSON.stringify(s)); } catch { /* ignore */ }
}

export function isVideoType(type: string): boolean { return type.startsWith("video/"); }
export function isAcceptedType(type: string): boolean { return ACCEPTED.split(",").includes(type); }

// ---- custom file storage (IndexedDB; localStorage is far too small for video) ----
const DB = "sul", STORE = "files";
function open(): Promise<IDBDatabase> {
  return new Promise((res, rej) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE);
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
}
export async function saveCustomBg(v: CustomBg): Promise<boolean> {
  try {
    const db = await open();
    return await new Promise<boolean>((res) => {
      const tx = db.transaction(STORE, "readwrite");
      tx.objectStore(STORE).put(v, "background");
      tx.oncomplete = () => res(true);
      tx.onerror = () => res(false);
    });
  } catch { return false; }
}
export async function loadCustomBg(): Promise<CustomBg | null> {
  try {
    const db = await open();
    return await new Promise<CustomBg | null>((res) => {
      const rq = db.transaction(STORE).objectStore(STORE).get("background");
      rq.onsuccess = () => res((rq.result as CustomBg | undefined) ?? null);
      rq.onerror = () => res(null);
    });
  } catch { return null; }
}
export async function clearCustomBg(): Promise<void> {
  try {
    const db = await open();
    await new Promise<void>((res) => {
      const tx = db.transaction(STORE, "readwrite");
      tx.objectStore(STORE).delete("background");
      tx.oncomplete = () => res();
      tx.onerror = () => res();
    });
  } catch { /* ignore */ }
}

/** The pictures that are in this build, as `vite.config.ts` found them. The tests are not built, so they have none. */
declare const PICTURES: string[] | undefined;

/** The pictures are git-ignored (licences unconfirmed), so a fresh clone has none of those on the list. */
export function withPictures(list: Wallpaper[], pictures: string[]): Wallpaper[] {
  return list.filter((w) => pictures.includes(w.file) && pictures.includes(w.thumb));
}

export const WALLPAPERS = withPictures(wallpapers, typeof PICTURES === "undefined" ? [] : PICTURES);
