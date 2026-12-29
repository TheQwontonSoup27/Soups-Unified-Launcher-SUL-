// The added folders, kept in memory. It is NOT the core: it only keeps the shape of the real answers. The rules (which paths are
// refused, which games belong to a folder) are tested in `crates/sul-launcher` and `src-tauri/src/ipc_tests.rs`.
import type { FolderView, FoldersApi } from "../src/lib/folders";

export const aFolder = (extra: Partial<FolderView> = {}): FolderView => ({ id: "folder-1", path: "E:\\Mine\\Puzzles", kind: "Puzzle games", adult: false, games: 1, ...extra });

export function fakeFolders(folders: FolderView[] = []) {
  const calls: string[] = [];
  let list = folders;
  const api: FoldersApi = {
    async view() {
      calls.push("view");
      return list;
    },
    async add(path, kind, adult) {
      calls.push(`add ${path} | ${kind} | ${adult}`);
      list = [...list.filter((f) => f.path !== path), aFolder({ id: `folder-${path}`, path, kind, adult, games: 0 })];
      return list;
    },
    async remove(id) {
      calls.push(`remove ${id}`);
      list = list.filter((f) => f.id !== id);
      return list;
    },
  };
  return { api, calls };
}
