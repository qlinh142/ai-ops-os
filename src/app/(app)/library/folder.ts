"use client";

/**
 * Kho video là một thư mục trên máy (ADR-V1-16), đọc bằng File System Access API của Chrome/Edge.
 * Handle thư mục được lưu trong IndexedDB để lần sau không phải chọn lại; trình duyệt có thể
 * hỏi lại quyền đọc một lần mỗi phiên.
 */

type PermissionMode = { mode: "read" };
export type DirHandle = FileSystemDirectoryHandle & {
  queryPermission(d: PermissionMode): Promise<PermissionState>;
  requestPermission(d: PermissionMode): Promise<PermissionState>;
  values(): AsyncIterable<FileSystemDirectoryHandle | FileSystemFileHandle>;
};

declare global {
  interface Window {
    showDirectoryPicker?: (opts?: { id?: string; mode?: "read" | "readwrite" }) => Promise<DirHandle>;
  }
}

export type LocalVideo = {
  path: string; // đường dẫn tương đối trong thư mục kho, dùng "/"
  name: string;
  size: number;
  lastModified: number;
  handle: FileSystemFileHandle;
};

export const MAX_DEPTH = 5;
export const MAX_FILES = 3000;

export function folderAccessSupported(): boolean {
  return typeof window !== "undefined" && typeof window.showDirectoryPicker === "function";
}

const DB = "aiops-local";
const STORE = "handles";
const KEY = "video-library";

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(STORE);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

export async function saveFolder(handle: DirHandle): Promise<void> {
  const db = await openDb();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(STORE, "readwrite");
    tx.objectStore(STORE).put(handle, KEY);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
  db.close();
}

export async function loadFolder(): Promise<DirHandle | null> {
  const db = await openDb();
  const handle = await new Promise<DirHandle | null>((resolve, reject) => {
    const req = db.transaction(STORE, "readonly").objectStore(STORE).get(KEY);
    req.onsuccess = () => resolve((req.result as DirHandle | undefined) ?? null);
    req.onerror = () => reject(req.error);
  });
  db.close();
  return handle;
}

export async function forgetFolder(): Promise<void> {
  const db = await openDb();
  await new Promise<void>((resolve) => {
    const tx = db.transaction(STORE, "readwrite");
    tx.objectStore(STORE).delete(KEY);
    tx.oncomplete = () => resolve();
  });
  db.close();
}

export function isMp4Name(name: string): boolean {
  return name.toLowerCase().endsWith(".mp4") && !name.startsWith(".");
}

/** Liệt kê mọi file .mp4 trong thư mục và thư mục con (tối đa MAX_DEPTH cấp, MAX_FILES file). */
export async function scanFolder(root: DirHandle): Promise<{ videos: LocalVideo[]; truncated: boolean }> {
  const videos: LocalVideo[] = [];
  let truncated = false;
  async function walk(dir: DirHandle, prefix: string, depth: number): Promise<void> {
    for await (const entry of dir.values()) {
      if (videos.length >= MAX_FILES) {
        truncated = true;
        return;
      }
      if (entry.kind === "directory") {
        if (depth < MAX_DEPTH && !entry.name.startsWith(".")) await walk(entry as DirHandle, `${prefix}${entry.name}/`, depth + 1);
      } else if (isMp4Name(entry.name)) {
        const file = await (entry as FileSystemFileHandle).getFile();
        videos.push({ path: `${prefix}${entry.name}`, name: entry.name, size: file.size, lastModified: file.lastModified, handle: entry as FileSystemFileHandle });
      }
    }
  }
  await walk(root, "", 0);
  videos.sort((a, b) => b.lastModified - a.lastModified);
  return { videos, truncated };
}

/** Khóa so khớp một file trên máy với bản cloud: đường dẫn + dung lượng + thời điểm sửa. */
export function sourceKey(path: string, size: number, modifiedIso: string): string {
  return `${path}|${size}|${new Date(modifiedIso).toISOString()}`;
}
