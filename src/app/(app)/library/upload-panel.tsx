"use client";

import { useRouter } from "next/navigation";
import { useRef, useState } from "react";

type Phase = { kind: "idle" } | { kind: "busy"; label: string; percent: number | null } | { kind: "error"; message: string };

type Meta = { durationMs: number | null; width: number | null; height: number | null; thumbnail: Blob | null };

/** Đọc thời lượng, kích thước và chụp một khung hình làm ảnh thu nhỏ, ngay trong trình duyệt. */
function readVideoMeta(file: File): Promise<Meta> {
  return new Promise((resolve) => {
    const url = URL.createObjectURL(file);
    const video = document.createElement("video");
    video.preload = "metadata";
    video.muted = true;
    video.src = url;
    const done = (meta: Meta) => {
      URL.revokeObjectURL(url);
      resolve(meta);
    };
    video.onerror = () => done({ durationMs: null, width: null, height: null, thumbnail: null });
    video.onloadedmetadata = () => {
      const durationMs = Number.isFinite(video.duration) ? Math.round(video.duration * 1000) : null;
      const width = video.videoWidth || null;
      const height = video.videoHeight || null;
      video.onseeked = () => {
        const canvas = document.createElement("canvas");
        const scale = Math.min(1, 640 / Math.max(width ?? 1, height ?? 1));
        canvas.width = Math.round((width ?? 640) * scale);
        canvas.height = Math.round((height ?? 360) * scale);
        canvas.getContext("2d")?.drawImage(video, 0, 0, canvas.width, canvas.height);
        canvas.toBlob((blob) => done({ durationMs, width, height, thumbnail: blob }), "image/jpeg", 0.8);
      };
      video.currentTime = Math.min(1, (video.duration || 2) / 2);
    };
  });
}

function putWithProgress(url: string, body: Blob, contentType: string, onProgress: (p: number) => void): Promise<void> {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open("PUT", url);
    xhr.setRequestHeader("Content-Type", contentType);
    xhr.upload.onprogress = (e) => e.lengthComputable && onProgress(Math.round((e.loaded / e.total) * 100));
    xhr.onload = () => (xhr.status >= 200 && xhr.status < 300 ? resolve() : reject(new Error(`HTTP ${xhr.status}`)));
    xhr.onerror = () => reject(new Error("Mất kết nối khi upload"));
    xhr.send(body);
  });
}

async function api<T>(url: string, body: unknown): Promise<T> {
  const res = await fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
  const data = await res.json().catch(() => null);
  if (!res.ok) throw new Error(data?.error?.message ?? `Lỗi ${res.status}`);
  return data as T;
}

export function UploadPanel() {
  const router = useRouter();
  const input = useRef<HTMLInputElement>(null);
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });

  async function upload(file: File) {
    if (file.type !== "video/mp4" && !file.name.toLowerCase().endsWith(".mp4")) {
      setPhase({ kind: "error", message: "V1 chỉ nhận video MP4." });
      return;
    }
    try {
      setPhase({ kind: "busy", label: "Đang đọc thông tin video…", percent: null });
      const meta = await readVideoMeta(file);
      const created = await api<{ videoId: string; uploadUrl: string; thumbnailUploadUrl: string | null }>("/api/videos", {
        fileName: file.name,
        sizeBytes: file.size,
        mimeType: "video/mp4",
        durationMs: meta.durationMs,
        width: meta.width,
        height: meta.height,
        withThumbnail: meta.thumbnail !== null,
      });
      await putWithProgress(created.uploadUrl, file, "video/mp4", (p) =>
        setPhase({ kind: "busy", label: "Đang tải video lên kho…", percent: p }),
      );
      let thumbnailUploaded = false;
      if (created.thumbnailUploadUrl && meta.thumbnail) {
        thumbnailUploaded = await putWithProgress(created.thumbnailUploadUrl, meta.thumbnail, "image/jpeg", () => {})
          .then(() => true)
          .catch(() => false); // ảnh thu nhỏ không bắt buộc
      }
      setPhase({ kind: "busy", label: "Đang kiểm tra file trên kho…", percent: null });
      await api(`/api/videos/${created.videoId}/complete`, { thumbnailUploaded });
      setPhase({ kind: "idle" });
      router.refresh();
    } catch (error) {
      setPhase({ kind: "error", message: error instanceof Error ? error.message : "Upload không thành công." });
    } finally {
      if (input.current) input.current.value = "";
    }
  }

  const busy = phase.kind === "busy";
  return (
    <div className="flex flex-col items-end gap-2">
      <input
        ref={input}
        type="file"
        accept="video/mp4"
        className="hidden"
        onChange={(e) => {
          const file = e.target.files?.[0];
          if (file) void upload(file);
        }}
      />
      <button
        type="button"
        disabled={busy}
        onClick={() => input.current?.click()}
        className="h-11 rounded-lg bg-brand px-5 font-semibold text-white disabled:opacity-60"
      >
        {busy ? "Đang tải lên…" : "Tải video lên"}
      </button>
      {phase.kind === "busy" && (
        <p className="text-sm text-mute" role="status" aria-live="polite">
          {phase.label}
          {phase.percent !== null && ` ${phase.percent}%`}
        </p>
      )}
      {phase.kind === "error" && (
        <p className="max-w-xs text-right text-sm text-bad" role="alert">
          {phase.message}
        </p>
      )}
    </div>
  );
}
