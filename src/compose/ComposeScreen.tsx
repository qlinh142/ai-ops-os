import { useCallback, useEffect, useState } from "react";

import { PLATFORM_NAME, api, errorText, shortTime, type Draft, type DraftInput, type Video } from "../lib/api";
import { DrivePanel } from "./DrivePanel";
import { Editor } from "./Editor";
import { ExcelPanel } from "./ExcelPanel";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; drafts: Draft[]; videos: Video[] };

const EMPTY: DraftInput = { video_id: "", caption: "", youtube_title: null, platforms: [], planned_at: null };

/**
 * P-020 Soạn bài: chọn video, viết caption chung, chọn nền tảng, lưu nháp. Mọi luật nền tảng kiểm ở lõi
 * (lệnh compose_check); giao diện chỉ hiển thị bộ đếm và lỗi lõi trả về.
 */
export function ComposeScreen({ onOpenLibrary }: { onOpenLibrary: () => void }) {
  const [load, setLoad] = useState<Load>({ kind: "loading" });
  const [editing, setEditing] = useState<{ id: string | null; input: DraftInput } | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const reload = useCallback(
    () =>
      Promise.all([api.drafts(), api.videos("")]).then(
        ([drafts, videos]) => setLoad({ kind: "ready", drafts, videos }),
        (e: unknown) => setLoad({ kind: "error", message: errorText(e) }),
      ),
    [],
  );

  useEffect(() => {
    void reload();
  }, [reload]);

  // Đồng bộ Drive cũng cập nhật báo cáo của khung Excel (cùng file): báo khung Excel đọc lại.
  const [driveRuns, setDriveRuns] = useState(0);
  const afterDrive = () => {
    setDriveRuns((n) => n + 1);
    void reload();
  };

  if (load.kind === "loading") return <p className="text-mute">Đang tải bài nháp…</p>;
  if (load.kind === "error") {
    return (
      <div role="alert" className="rounded-card bg-bad-soft p-4 text-bad">
        <p className="font-semibold">Không tải được bài nháp.</p>
        <p className="mt-1 text-sm">{load.message}</p>
        <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => void reload()}>
          Thử lại
        </button>
      </div>
    );
  }

  if (load.videos.length === 0) {
    return (
      <section>
        <ExcelPanel onImported={() => void reload()} refresh={driveRuns} />
        <DrivePanel onImported={afterDrive} />
        <div className="mx-auto mt-6 max-w-xl rounded-card border border-line bg-surface p-6 text-center">
          <h2 className="text-xl font-bold">Chưa có bài nháp</h2>
          <p className="mt-2 text-mute">
            Lấy video và caption từ file Excel hoặc Google Drive ở hai khung bên trên. Video đã có sẵn trên máy thì thêm thư mục ở tab Thư mục video.
          </p>
          <button className="mt-5 min-h-11 rounded-lg border border-line px-5 font-semibold" onClick={onOpenLibrary}>
            Mở Thư mục video
          </button>
        </div>
      </section>
    );
  }

  if (editing) {
    return (
      <section className="mx-auto max-w-3xl">
        {notice && (
          <p role="status" className="mb-3 rounded-lg bg-ok-soft p-3 text-sm text-ok">
            {notice}
          </p>
        )}
        <Editor
          key={editing.id ?? "new"}
          id={editing.id}
          initial={editing.input}
          videos={load.videos}
          onSaved={(d, msg) => {
            setNotice(msg);
            setEditing({ id: d.id, input: { video_id: d.video_id, caption: d.caption, youtube_title: d.youtube_title, platforms: d.platforms, planned_at: d.planned_at } });
            void reload();
          }}
          onScheduled={(count) => {
            setNotice(`Đã lên lịch ${count} bài. Xem và theo dõi ở mục Lịch đăng bài.`);
            setEditing(null);
            void reload();
          }}
          onDeleted={() => {
            setNotice("Đã xóa bài nháp.");
            setEditing(null);
            void reload();
          }}
          onClose={() => {
            setNotice(null);
            setEditing(null);
          }}
        />
      </section>
    );
  }

  return (
    <section>
      <ExcelPanel onImported={() => void reload()} refresh={driveRuns} />
      <DrivePanel onImported={afterDrive} />
      <div className="mt-6 flex flex-wrap items-center gap-3">
        <h2 className="mr-auto text-xl font-bold">Bài nháp ({load.drafts.length})</h2>
        <button
          className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white"
          onClick={() => {
            setNotice(null);
            setEditing({ id: null, input: { ...EMPTY, video_id: load.videos[0]?.id ?? "" } });
          }}
        >
          Bài mới
        </button>
      </div>
      {notice && (
        <p role="status" className="mt-3 rounded-lg bg-ok-soft p-3 text-sm text-ok">
          {notice}
        </p>
      )}

      <div className="mt-4">
        <DraftList
          drafts={load.drafts}
          activeId={null}
          onOpen={(d) => {
            setNotice(null);
            setEditing({ id: d.id, input: { video_id: d.video_id, caption: d.caption, youtube_title: d.youtube_title, platforms: d.platforms, planned_at: d.planned_at } });
          }}
        />
      </div>
    </section>
  );
}

function issueSummary(d: Draft) {
  const errors = d.issues.filter((i) => i.level === "error").length;
  const warnings = d.issues.length - errors;
  if (errors) return <span className="rounded-full bg-bad-soft px-2 py-0.5 text-xs font-semibold text-bad">{errors} lỗi</span>;
  if (warnings) return <span className="rounded-full bg-warn-soft px-2 py-0.5 text-xs font-semibold text-warn">{warnings} lưu ý</span>;
  return <span className="rounded-full bg-ok-soft px-2 py-0.5 text-xs font-semibold text-ok">Sẵn sàng</span>;
}

function DraftList({ drafts, activeId, onOpen }: { drafts: Draft[]; activeId: string | null; onOpen: (d: Draft) => void }) {
  if (drafts.length === 0) {
    return (
      <div className="rounded-card border border-line bg-surface p-5 text-mute">
        Chưa có bài nháp. Bấm “Bài mới” hoặc nhập caption từ file Excel.
      </div>
    );
  }
  return (
    <ul className="grid gap-2 md:grid-cols-2" aria-label="Bài nháp">
      {drafts.map((d) => (
        <li key={d.id}>
          <button
            className={`w-full rounded-card border p-3 text-left ${d.id === activeId ? "border-brand bg-brand-soft" : "border-line bg-surface hover:border-brand"}`}
            onClick={() => onOpen(d)}
          >
            <div className="flex items-center gap-2">
              <span className="mr-auto truncate font-semibold">{d.video_file_name || "(không thấy video)"}</span>
              {issueSummary(d)}
            </div>
            <p className="mt-1 line-clamp-2 text-sm text-mute">{d.caption || "(chưa có caption)"}</p>
            <p className="mt-1 text-xs text-mute">
              {d.platforms.map((p) => PLATFORM_NAME[p]).join(", ") || "Chưa chọn nền tảng"}
              {d.source === "excel" && " · từ Excel"}
              {d.planned_at && ` · dự kiến ${shortTime(d.planned_at)}`}
            </p>
          </button>
        </li>
      ))}
    </ul>
  );
}

