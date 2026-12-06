import { videoDeps } from "@/server/deps";
import { listVideos, type VideoView } from "@/server/domain/videos/service";

import { CompatBadges } from "./compat-badges";
import { UploadPanel } from "./upload-panel";

export const dynamic = "force-dynamic";

function fmtDuration(ms: number | null): string {
  if (ms === null) return "—";
  const s = Math.round(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

function fmtSize(bytes: number): string {
  return bytes >= 1024 ** 3 ? `${(bytes / 1024 ** 3).toFixed(2)} GB` : `${(bytes / 1024 ** 2).toFixed(1)} MB`;
}

export default async function LibraryPage() {
  let videos: VideoView[] = [];
  let loadError = false;
  try {
    videos = await listVideos(videoDeps());
  } catch (error) {
    console.error("[library] không tải được kho video", error instanceof Error ? error.message : error);
    loadError = true;
  }

  return (
    <div>
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold">Kho video</h1>
          <p className="mt-1 text-sm text-mute">Video MP4 trên kho cloud. Huy hiệu cho biết mỗi video đăng được ở đâu.</p>
        </div>
        <UploadPanel />
      </div>

      {loadError ? (
        <p className="mt-8 rounded-card bg-bad-soft p-4 text-sm text-bad" role="alert">
          Không tải được kho video. Tải lại trang; nếu vẫn lỗi, kiểm tra kết nối cơ sở dữ liệu.
        </p>
      ) : videos.length === 0 ? (
        <div className="mt-8 rounded-card border border-dashed border-line bg-surface p-10 text-center">
          <p className="font-semibold">Kho chưa có video nào</p>
          <p className="mt-1 text-sm text-mute">Bấm “Tải video lên” để thêm video MP4 đầu tiên.</p>
        </div>
      ) : (
        <ul className="mt-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {videos.map((v) => (
            <li key={v.id} className="overflow-hidden rounded-card border border-line bg-surface">
              <div className="flex aspect-video items-center justify-center bg-[#efebe4]">
                {v.thumbnailUrl ? (
                  // eslint-disable-next-line @next/next/no-img-element -- URL ký tạm từ kho, không qua next/image
                  <img src={v.thumbnailUrl} alt="" className="h-full w-full object-contain" />
                ) : (
                  <span className="text-sm text-mute">Chưa có ảnh thu nhỏ</span>
                )}
              </div>
              <div className="p-4">
                <p className="truncate font-semibold" title={v.fileName}>
                  {v.fileName}
                </p>
                <p className="mt-1 text-sm text-mute">
                  {fmtDuration(v.durationMs)} · {v.width && v.height ? `${v.width}×${v.height}` : "—"} · {fmtSize(v.sizeBytes)}
                </p>
                <CompatBadges compat={v.compat} />
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
