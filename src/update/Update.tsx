import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";

import { api, errorText, updateBlockText, type UpdateFound, type UpdateScan } from "../lib/api";

/**
 * D-108: cập nhật từ gói tải về. Người dùng tải `Content-Publisher_<bản>_cap-nhat.zip` vào thư mục Tải về;
 * lõi kiểm chữ ký và phiên bản, ở đây chỉ hiển thị và gửi lệnh cài.
 */
function InstallButton({ found, onError }: { found: UpdateFound; onError: (m: string) => void }) {
  const [busy, setBusy] = useState(false);
  const blocked = updateBlockText(found.verdict);
  return (
    <>
      {blocked && <span className="text-sm text-warn">{blocked}</span>}
      <button
        className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-60"
        disabled={!!blocked || busy}
        onClick={() => {
          setBusy(true);
          // Thành công thì phần mềm tự đóng để bộ cài chạy, rồi mở lại.
          api.updateInstall(found.path).catch((e: unknown) => {
            setBusy(false);
            onError(errorText(e));
          });
        }}
      >
        {busy ? "Đang mở bộ cài…" : `Cài bản ${found.version}`}
      </button>
    </>
  );
}

/** Dải báo trên cùng khi thư mục Tải về có gói mới (quét một lần sau khi mở khóa). */
export function UpdateBanner() {
  const [found, setFound] = useState<UpdateFound | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [hidden, setHidden] = useState(false);

  useEffect(() => {
    let alive = true;
    // Lỗi khi tự quét thì im lặng; người dùng vẫn kiểm tay được trong Cài đặt.
    api.updateScan().then((r) => alive && setFound(r.found), () => undefined);
    return () => {
      alive = false;
    };
  }, []);

  if (hidden || !found) return null;
  return (
    <div className="border-b border-line bg-brand-soft">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-3 px-4 py-2 text-sm">
        <span className="mr-auto">
          Có gói cập nhật <strong>{found.version}</strong> trong thư mục Tải về, chữ ký hợp lệ.
          {error && <span className="text-bad"> {error}</span>}
        </span>
        <InstallButton found={found} onError={setError} />
        <button className="min-h-11 px-3 font-semibold text-brand" onClick={() => setHidden(true)}>
          Để sau
        </button>
      </div>
    </div>
  );
}

type Panel = { kind: "loading" } | { kind: "ready"; scan: UpdateScan; picked: UpdateFound | null } | { kind: "error"; message: string };

/** Mục "Cập nhật" trong Cài đặt. */
export function UpdatePanel({ version }: { version: string | null }) {
  const [state, setState] = useState<Panel>({ kind: "loading" });
  const [notice, setNotice] = useState<string | null>(null);

  function rescan() {
    setNotice(null);
    setState({ kind: "loading" });
    return api.updateScan().then(
      (scan) => setState({ kind: "ready", scan, picked: null }),
      (e: unknown) => setState({ kind: "error", message: errorText(e) }),
    );
  }

  useEffect(() => {
    let alive = true;
    api.updateScan().then(
      (scan) => alive && setState({ kind: "ready", scan, picked: null }),
      (e: unknown) => alive && setState({ kind: "error", message: errorText(e) }),
    );
    return () => {
      alive = false;
    };
  }, []);

  async function pickFile(scan: UpdateScan) {
    setNotice(null);
    const path = await open({ multiple: false, directory: false, title: "Chọn gói cập nhật", filters: [{ name: "Gói cập nhật", extensions: ["zip"] }] });
    if (typeof path !== "string") return;
    try {
      setState({ kind: "ready", scan, picked: await api.updateCheckFile(path) });
    } catch (e) {
      setNotice(errorText(e));
    }
  }

  const current = state.kind === "ready" ? (state.picked ?? state.scan.found) : null;

  return (
    <div className="mt-4 rounded-card border border-line bg-surface p-5">
      <h2 className="text-lg font-semibold">Cập nhật</h2>
      <p className="mt-1 text-sm text-mute">
        Đang dùng bản {version ?? "…"}. Bấm <b>Mở trang tải bản mới</b>, tải gói <code>Content-Publisher_…_cap-nhat.zip</code> về thư mục Tải về rồi bấm Tìm lại. Phần mềm chỉ cài gói có chữ ký số của nhóm phát hành.
      </p>
      <button
        className="mt-3 min-h-11 rounded-lg bg-brand px-4 font-semibold text-white"
        onClick={() => void api.openReleasePage().catch((e: unknown) => setNotice(errorText(e)))}
      >
        Mở trang tải bản mới
      </button>
      {notice && (
        <p role="alert" className="mt-3 rounded-lg bg-bad-soft p-3 text-sm text-bad">
          {notice}
        </p>
      )}
      {state.kind === "loading" && <p className="mt-3 text-sm text-mute">Đang tìm gói cập nhật…</p>}
      {state.kind === "error" && (
        <div role="alert" className="mt-3 rounded-lg bg-bad-soft p-3 text-sm text-bad">
          {state.message}
          <button className="ml-3 font-semibold underline" onClick={() => void rescan()}>
            Thử lại
          </button>
        </div>
      )}
      {state.kind === "ready" && !state.scan.enabled && <p className="mt-3 text-sm text-warn">Bản thử này không tự cập nhật được. Cài bản phát hành chính thức để dùng tính năng này.</p>}
      {state.kind === "ready" && state.scan.enabled && (
        <>
          {current ? (
            <div className="mt-3 flex flex-wrap items-center gap-3 rounded-lg bg-brand-soft p-3">
              <span className="mr-auto">
                Gói <strong>{current.file_name}</strong> (bản {current.version}), chữ ký hợp lệ.
              </span>
              <InstallButton found={current} onError={setNotice} />
            </div>
          ) : (
            <p className="mt-3 text-sm text-ok">Không có gói mới trong {state.scan.folder ?? "thư mục Tải về"}. Bạn đang dùng bản mới nhất bạn đã tải.</p>
          )}
          {state.scan.rejected > 0 && (
            <p className="mt-2 text-sm text-warn">Bỏ qua {state.scan.rejected} gói sai chữ ký hoặc bị hỏng. Chỉ tải gói từ trang phát hành chính thức.</p>
          )}
          <div className="mt-3 flex flex-wrap gap-2">
            <button className="min-h-11 rounded-lg border border-line px-4 font-semibold" onClick={() => void rescan()}>
              Tìm lại
            </button>
            <button className="min-h-11 rounded-lg border border-line px-4 font-semibold" onClick={() => void pickFile(state.scan)}>
              Chọn file gói khác…
            </button>
          </div>
        </>
      )}
    </div>
  );
}
