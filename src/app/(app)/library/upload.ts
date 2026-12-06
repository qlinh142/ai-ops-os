"use client";

/** Đọc metadata video và đưa một file từ máy lên cloud (chỉ khi người dùng chọn để đăng). */

export type LocalMeta = { durationMs: number | null; width: number | null; height: number | null };

/** Đọc thời lượng và kích thước khung hình ngay trong trình duyệt, không tải file đi đâu. */
export function readVideoMeta(file: File): Promise<LocalMeta> {
  return new Promise((resolve) => {
    const url = URL.createObjectURL(file);
    const video = document.createElement("video");
    video.preload = "metadata";
    video.muted = true;
    const finish = (meta: LocalMeta) => {
      URL.revokeObjectURL(url);
      video.removeAttribute("src");
      resolve(meta);
    };
    const timer = setTimeout(() => finish({ durationMs: null, width: null, height: null }), 15_000);
    video.onerror = () => {
      clearTimeout(timer);
      finish({ durationMs: null, width: null, height: null });
    };
    video.onloadedmetadata = () => {
      clearTimeout(timer);
      finish({
        durationMs: Number.isFinite(video.duration) ? Math.round(video.duration * 1000) : null,
        width: video.videoWidth || null,
        height: video.videoHeight || null,
      });
    };
    video.src = url;
  });
}

/** Chụp một khung hình làm ảnh thu nhỏ JPEG (tối đa 640 px). */
function captureThumbnail(file: File): Promise<Blob | null> {
  return new Promise((resolve) => {
    const url = URL.createObjectURL(file);
    const video = document.createElement("video");
    video.preload = "auto";
    video.muted = true;
    const finish = (blob: Blob | null) => {
      URL.revokeObjectURL(url);
      resolve(blob);
    };
    video.onerror = () => finish(null);
    video.onloadedmetadata = () => {
      video.onseeked = () => {
        const w = video.videoWidth || 640;
        const h = video.videoHeight || 360;
        const scale = Math.min(1, 640 / Math.max(w, h));
        const canvas = document.createElement("canvas");
        canvas.width = Math.round(w * scale);
        canvas.height = Math.round(h * scale);
        canvas.getContext("2d")?.drawImage(video, 0, 0, canvas.width, canvas.height);
        canvas.toBlob((b) => finish(b), "image/jpeg", 0.8);
      };
      video.currentTime = Math.min(1, (video.duration || 2) / 2);
    };
    video.src = url;
  });
}

function put(url: string, body: Blob, contentType: string, onProgress?: (p: number) => void): Promise<void> {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open("PUT", url);
    xhr.setRequestHeader("Content-Type", contentType);
    if (onProgress) xhr.upload.onprogress = (e) => e.lengthComputable && onProgress(Math.round((e.loaded / e.total) * 100));
    xhr.onload = () => (xhr.status >= 200 && xhr.status < 300 ? resolve() : reject(new Error(`Kho cloud trả lỗi ${xhr.status}`)));
    xhr.onerror = () => reject(new Error("Mất kết nối khi đưa video lên cloud."));
    xhr.send(body);
  });
}

async function postJson<T>(url: string, body: unknown): Promise<T> {
  const res = await fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  const data = await res.json().catch(() => null);
  if (!res.ok) throw new Error(data?.error?.message ?? `Lỗi ${res.status}`);
  return data as T;
}

type CreateResult =
  | { kind: "existing" }
  | { kind: "upload"; videoId: string; uploadUrl: string; thumbnailUploadUrl: string | null };

export async function uploadLocalFile(
  file: File,
  sourcePath: string,
  meta: LocalMeta,
  onProgress: (label: string, percent: number | null) => void,
): Promise<void> {
  if (file.type && file.type !== "video/mp4") throw new Error("V1 chỉ nhận video MP4.");
  onProgress("Đang chuẩn bị…", null);
  const created = await postJson<CreateResult>("/api/videos", {
    fileName: file.name,
    sizeBytes: file.size,
    mimeType: "video/mp4",
    durationMs: meta.durationMs,
    width: meta.width,
    height: meta.height,
    withThumbnail: true,
    sourcePath,
    sourceModifiedAt: new Date(file.lastModified).toISOString(),
  });
  if (created.kind === "existing") return; // đã có bản cloud của đúng file này
  await put(created.uploadUrl, file, "video/mp4", (p) => onProgress("Đang đưa lên cloud…", p));
  let thumbnailUploaded = false;
  const thumb = created.thumbnailUploadUrl ? await captureThumbnail(file) : null;
  if (created.thumbnailUploadUrl && thumb) {
    thumbnailUploaded = await put(created.thumbnailUploadUrl, thumb, "image/jpeg")
      .then(() => true)
      .catch(() => false); // ảnh thu nhỏ không bắt buộc
  }
  onProgress("Đang kiểm tra file trên cloud…", null);
  await postJson(`/api/videos/${created.videoId}/complete`, { thumbnailUploaded });
}
