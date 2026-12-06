import { videoDeps } from "@/server/deps";
import { listVideos } from "@/server/domain/videos/service";

import { type CloudCopy, LocalLibrary } from "./local-library";

export const dynamic = "force-dynamic";

export default async function LibraryPage() {
  let cloudCopies: CloudCopy[] = [];
  let loadError = false;
  try {
    cloudCopies = (await listVideos(videoDeps())).map((v) => ({
      sourcePath: v.sourcePath,
      sizeBytes: v.sizeBytes,
      sourceModifiedAt: v.sourceModifiedAt,
    }));
  } catch (error) {
    console.error("[library] không tải được danh sách bản cloud", error instanceof Error ? error.message : error);
    loadError = true;
  }

  return (
    <div>
      <h1 className="text-2xl font-bold">Kho video</h1>
      <p className="mt-1 text-sm text-mute">
        Video nằm trong thư mục trên máy anh. Chỉ video được chọn để đăng mới được đưa lên cloud, và bản cloud tự xóa sau khi đăng
        xong theo hạn trong Cài đặt.
      </p>
      {loadError && (
        <p className="mt-4 rounded-card bg-warn-soft p-3 text-sm text-warn" role="alert">
          Chưa tải được trạng thái các video đã lên cloud. Danh sách trên máy vẫn dùng được; tải lại trang sau ít phút.
        </p>
      )}
      <LocalLibrary cloudCopies={cloudCopies} />
    </div>
  );
}
