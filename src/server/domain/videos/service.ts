import { randomUUID } from "node:crypto";

import { writeAudit } from "@/server/audit";
import type { Db } from "@/server/db/pool";
import { HttpError } from "@/server/http";
import { type Compat, compatAll } from "@/shared/platforms/compat";
import type { CreateUploadInput } from "@/server/domain/videos/schema";
import { thumbnailKey, type VideoStorage, videoKey } from "@/server/storage/video-storage";

const MAX_THUMBNAIL_BYTES = 2 * 1024 * 1024;

export type VideoDeps = { db: Db; storage: VideoStorage; maxVideoBytes: number; signedUrlTtlSeconds: number };

type VideoRow = {
  id: string;
  file_name: string;
  storage_path: string;
  thumbnail_path: string | null;
  duration_ms: number | null;
  width: number | null;
  height: number | null;
  size_bytes: string; // bigint về dạng chuỗi từ pg
  status: "uploading" | "ready" | "archived" | "purged";
  note: string | null;
  source_path: string | null;
  source_modified_at: Date | null;
  created_at: Date;
};

export type VideoView = {
  id: string;
  fileName: string;
  durationMs: number | null;
  width: number | null;
  height: number | null;
  sizeBytes: number;
  status: VideoRow["status"];
  note: string | null;
  sourcePath: string | null;
  sourceModifiedAt: string | null;
  createdAt: string;
  thumbnailUrl: string | null;
  compat: Compat[];
};

export type CreateUploadResult =
  | { kind: "existing"; video: VideoView }
  | { kind: "upload"; videoId: string; uploadUrl: string; thumbnailUploadUrl: string | null };

/**
 * Đưa một file từ kho trên máy lên cloud khi người dùng chọn để đăng (ADR-V1-16).
 * Cùng file (đường dẫn + dung lượng + thời điểm sửa) đã có bản cloud thì dùng lại, không upload lần nữa;
 * đang upload dở thì cấp URL mới cho chính bản đó.
 */
export async function createUpload(deps: VideoDeps, userId: string, input: CreateUploadInput): Promise<CreateUploadResult> {
  if (input.sizeBytes > deps.maxVideoBytes) {
    const gb = (deps.maxVideoBytes / 1024 ** 3).toFixed(1);
    throw new HttpError(413, "too_large", `Video vượt giới hạn ${gb} GB.`);
  }
  const existing = await deps.db.query<VideoRow>(
    `select * from videos where source_path = $1 and size_bytes = $2 and source_modified_at = $3
       and status in ('uploading','ready')`,
    [input.sourcePath, input.sizeBytes, input.sourceModifiedAt],
  );
  const found = existing.rows[0];
  if (found?.status === "ready") return { kind: "existing", video: await toView(deps, found) };

  let id: string;
  let key: string;
  if (found) {
    id = found.id;
    key = found.storage_path;
  } else {
    id = randomUUID();
    key = videoKey(id);
    const inserted = await deps.db.query(
      `insert into videos (id, file_name, storage_path, duration_ms, width, height, size_bytes, mime_type, status,
                           source_path, source_modified_at, created_by)
       values ($1, $2, $3, $4, $5, $6, $7, 'video/mp4', 'uploading', $8, $9, $10)
       on conflict do nothing`,
      [id, input.fileName, key, input.durationMs, input.width, input.height, input.sizeBytes, input.sourcePath, input.sourceModifiedAt, userId],
    );
    if (inserted.rowCount !== 1) {
      throw new HttpError(409, "upload_in_progress", "File này đang được đưa lên ở một cửa sổ khác. Thử lại sau ít giây.");
    }
  }
  const uploadUrl = await deps.storage.presignPut(key, "video/mp4", input.sizeBytes);
  const thumbnailUploadUrl = input.withThumbnail ? await deps.storage.presignPut(thumbnailKey(id), "image/jpeg") : null;
  return { kind: "upload", videoId: id, uploadUrl, thumbnailUploadUrl };
}

/**
 * Xác nhận upload: kiểm object có thật trên storage, đúng dung lượng và đúng loại MP4.
 * Gọi lại nhiều lần vẫn an toàn (video đã ready thì trả về luôn).
 */
export async function completeUpload(deps: VideoDeps, userId: string, id: string, thumbnailUploaded: boolean) {
  const row = await getRow(deps.db, id);
  if (row.status === "ready") return toView(deps, row);
  if (row.status !== "uploading") throw new HttpError(409, "invalid_state", "Video này không còn chờ upload.");

  const info = await deps.storage.head(row.storage_path);
  if (!info) throw new HttpError(409, "not_uploaded", "Chưa thấy file trên kho. Upload lại video.");
  if (info.sizeBytes !== Number(row.size_bytes)) {
    throw new HttpError(409, "size_mismatch", "Dung lượng file trên kho không khớp. Upload lại video.");
  }
  if (info.contentType && info.contentType !== "video/mp4") {
    throw new HttpError(415, "not_mp4", "File trên kho không phải MP4.");
  }
  let thumbPath: string | null = null;
  if (thumbnailUploaded) {
    const thumb = await deps.storage.head(thumbnailKey(id));
    // Ảnh thu nhỏ không bắt buộc; bỏ qua nếu thiếu, sai loại hoặc quá lớn.
    if (thumb && thumb.contentType === "image/jpeg" && thumb.sizeBytes <= MAX_THUMBNAIL_BYTES) thumbPath = thumbnailKey(id);
  }

  const res = await deps.db.query<VideoRow>(
    `update videos set status = 'ready', thumbnail_path = $2 where id = $1 and status = 'uploading' returning *`,
    [id, thumbPath],
  );
  const updated = res.rows[0];
  if (!updated) return toView(deps, await getRow(deps.db, id)); // một request khác vừa hoàn tất
  await writeAudit(deps.db, {
    actor: "user",
    actorId: userId,
    action: "video.uploaded",
    entityType: "video",
    entityId: id,
    after: { fileName: updated.file_name, sizeBytes: Number(updated.size_bytes) },
  });
  return toView(deps, updated);
}

export async function listVideos(deps: VideoDeps, opts: { includeArchived?: boolean } = {}): Promise<VideoView[]> {
  const res = await deps.db.query<VideoRow>(
    `select * from videos where status = 'ready' or ($1 and status = 'archived') order by created_at desc limit 500`,
    [opts.includeArchived ?? false],
  );
  return Promise.all(res.rows.map((r) => toView(deps, r)));
}

export async function updateVideo(
  deps: VideoDeps,
  userId: string,
  id: string,
  patch: { status?: "archived"; note?: string | null },
) {
  const before = await getRow(deps.db, id);
  if (patch.status === "archived" && before.status === "uploading") {
    throw new HttpError(409, "invalid_state", "Video chưa upload xong, không lưu trữ được.");
  }
  const res = await deps.db.query<VideoRow>(
    `update videos set status = coalesce($2, status), note = case when $3 then $4 else note end where id = $1 returning *`,
    [id, patch.status ?? null, patch.note !== undefined, patch.note ?? null],
  );
  const after = res.rows[0]!;
  await writeAudit(deps.db, {
    actor: "user",
    actorId: userId,
    action: patch.status === "archived" ? "video.archived" : "video.updated",
    entityType: "video",
    entityId: id,
    before: { status: before.status, note: before.note },
    after: { status: after.status, note: after.note },
  });
  return toView(deps, after);
}

async function getRow(db: Db, id: string): Promise<VideoRow> {
  const res = await db.query<VideoRow>("select * from videos where id = $1", [id]);
  const row = res.rows[0];
  if (!row) throw new HttpError(404, "not_found", "Không tìm thấy video.");
  return row;
}

async function toView(deps: VideoDeps, r: VideoRow): Promise<VideoView> {
  const sizeBytes = Number(r.size_bytes);
  return {
    id: r.id,
    fileName: r.file_name,
    durationMs: r.duration_ms,
    width: r.width,
    height: r.height,
    sizeBytes,
    status: r.status,
    note: r.note,
    sourcePath: r.source_path,
    sourceModifiedAt: r.source_modified_at ? r.source_modified_at.toISOString() : null,
    createdAt: r.created_at.toISOString(),
    thumbnailUrl: r.thumbnail_path ? await deps.storage.presignGet(r.thumbnail_path, deps.signedUrlTtlSeconds) : null,
    compat: compatAll({ durationMs: r.duration_ms, width: r.width, height: r.height, sizeBytes }),
  };
}
