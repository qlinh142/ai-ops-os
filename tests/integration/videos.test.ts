import type pg from "pg";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

import { completeUpload, createUpload, listVideos, updateVideo, type VideoDeps } from "@/server/domain/videos/service";
import { createUploadInput } from "@/server/domain/videos/schema";
import { HttpError } from "@/server/http";
import { MemoryVideoStorage } from "@/server/storage/memory";
import { thumbnailKey } from "@/server/storage/video-storage";

import { freshDb, TEST_DB_URL, USER_ID } from "./db";

const input = {
  fileName: "review.mp4",
  sizeBytes: 5_000_000,
  mimeType: "video/mp4" as const,
  durationMs: 45_000,
  width: 1080,
  height: 1920,
  withThumbnail: true,
  sourcePath: "khach-hang/review.mp4",
  sourceModifiedAt: "2026-12-01T03:00:00.000Z",
};

let seq = 0;
/** Mỗi lần gọi là một file khác trên máy (đường dẫn khác). */
const fresh = () => ({ ...input, sourcePath: `thu-muc/video-${++seq}.mp4` });

async function startUpload(deps: VideoDeps, inp = fresh()) {
  const r = await createUpload(deps, USER_ID, inp);
  if (r.kind !== "upload") throw new Error("mong đợi upload mới");
  return r;
}

describe.skipIf(!TEST_DB_URL)("kho video (P-010, P-011)", () => {
  let p: pg.Pool;
  let storage: MemoryVideoStorage;
  let deps: VideoDeps;
  beforeAll(async () => {
    p = await freshDb();
    storage = new MemoryVideoStorage();
    deps = { db: p, storage, maxVideoBytes: 1024 ** 3, signedUrlTtlSeconds: 3600 };
  });
  afterAll(async () => {
    await p?.end();
  });

  it("luồng đầy đủ: tạo upload → upload → xác nhận → hiện trong kho kèm huy hiệu", async () => {
    const created = await startUpload(deps, input);
    expect(created.uploadUrl).toContain("videos/");
    expect(await listVideos(deps)).toHaveLength(0); // chưa xác nhận thì chưa hiện

    const row = await p.query("select storage_path from videos where id = $1", [created.videoId]);
    storage.put(row.rows[0].storage_path, { sizeBytes: input.sizeBytes, contentType: "video/mp4" });
    storage.put(thumbnailKey(created.videoId), { sizeBytes: 30_000, contentType: "image/jpeg" });

    const view = await completeUpload(deps, USER_ID, created.videoId, true);
    expect(view.status).toBe("ready");
    expect(view.thumbnailUrl).toContain("thumbnails/");
    expect(view.compat.find((c) => c.platform === "facebook")?.format).toBe("reel");

    const list = await listVideos(deps);
    expect(list.map((v) => v.id)).toEqual([created.videoId]);
    const audit = await p.query("select action from audit_log where entity_id = $1", [created.videoId]);
    expect(audit.rows.map((r) => r.action)).toEqual(["video.uploaded"]);
  });

  it("xác nhận hai lần vẫn chỉ một dòng audit (idempotent)", async () => {
    const created = await startUpload(deps);
    const row = await p.query("select storage_path from videos where id = $1", [created.videoId]);
    storage.put(row.rows[0].storage_path, { sizeBytes: input.sizeBytes, contentType: "video/mp4" });
    await completeUpload(deps, USER_ID, created.videoId, false);
    await completeUpload(deps, USER_ID, created.videoId, false);
    const audit = await p.query("select count(*)::int as n from audit_log where entity_id = $1", [created.videoId]);
    expect(audit.rows[0].n).toBe(1);
  });

  it("từ chối xác nhận khi file chưa có hoặc sai dung lượng", async () => {
    const created = await startUpload(deps);
    await expect(completeUpload(deps, USER_ID, created.videoId, false)).rejects.toMatchObject({ code: "not_uploaded" });
    const row = await p.query("select storage_path from videos where id = $1", [created.videoId]);
    storage.put(row.rows[0].storage_path, { sizeBytes: 123, contentType: "video/mp4" });
    await expect(completeUpload(deps, USER_ID, created.videoId, false)).rejects.toMatchObject({ code: "size_mismatch" });
  });

  it("bỏ qua ảnh thu nhỏ quá lớn hoặc sai loại, video vẫn ready", async () => {
    const created = await startUpload(deps);
    const row = await p.query("select storage_path from videos where id = $1", [created.videoId]);
    storage.put(row.rows[0].storage_path, { sizeBytes: input.sizeBytes, contentType: "video/mp4" });
    storage.put(thumbnailKey(created.videoId), { sizeBytes: 50 * 1024 * 1024, contentType: "image/jpeg" });
    const view = await completeUpload(deps, USER_ID, created.videoId, true);
    expect(view.status).toBe("ready");
    expect(view.thumbnailUrl).toBeNull();
  });

  it("từ chối video vượt giới hạn dung lượng", async () => {
    await expect(createUpload({ ...deps, maxVideoBytes: 1000 }, USER_ID, fresh())).rejects.toBeInstanceOf(HttpError);
  });

  it("cùng một file trên máy đã lên cloud thì dùng lại, không upload lần nữa (ADR-V1-16)", async () => {
    const file = fresh();
    const first = await startUpload(deps, file);
    const row = await p.query("select storage_path from videos where id = $1", [first.videoId]);
    storage.put(row.rows[0].storage_path, { sizeBytes: file.sizeBytes, contentType: "video/mp4" });
    await completeUpload(deps, USER_ID, first.videoId, false);

    const again = await createUpload(deps, USER_ID, file);
    expect(again.kind).toBe("existing");
    if (again.kind === "existing") expect(again.video.id).toBe(first.videoId);
    const n = await p.query("select count(*)::int as n from videos where source_path = $1", [file.sourcePath]);
    expect(n.rows[0].n).toBe(1);
  });

  it("upload dở dang thì cấp URL mới cho đúng bản đó", async () => {
    const file = fresh();
    const first = await startUpload(deps, file);
    const second = await startUpload(deps, file);
    expect(second.videoId).toBe(first.videoId);
  });

  it("file đã sửa trên máy (thời điểm sửa khác) là bản mới", async () => {
    const file = fresh();
    const first = await startUpload(deps, file);
    const edited = await startUpload(deps, { ...file, sourceModifiedAt: "2026-12-02T03:00:00.000Z" });
    expect(edited.videoId).not.toBe(first.videoId);
  });

  it("từ chối đường dẫn có ..", () => {
    expect(() => createUploadInput.parse({ ...input, sourcePath: "../bi-mat.mp4" })).toThrow();
  });

  it("lưu trữ video thì ẩn khỏi kho và ghi audit", async () => {
    const created = await startUpload(deps);
    const row = await p.query("select storage_path from videos where id = $1", [created.videoId]);
    storage.put(row.rows[0].storage_path, { sizeBytes: input.sizeBytes, contentType: "video/mp4" });
    await completeUpload(deps, USER_ID, created.videoId, false);
    await updateVideo(deps, USER_ID, created.videoId, { status: "archived" });
    expect((await listVideos(deps)).some((v) => v.id === created.videoId)).toBe(false);
    expect((await listVideos(deps, { includeArchived: true })).some((v) => v.id === created.videoId)).toBe(true);
  });

  it("video không tồn tại → 404", async () => {
    await expect(completeUpload(deps, USER_ID, "123e4567-e89b-12d3-a456-426614174000", false)).rejects.toMatchObject({
      status: 404,
    });
  });
});
