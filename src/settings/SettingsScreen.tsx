import { useCallback, useEffect, useState } from "react";

import { api, backupLabel, errorText, type BackupFile } from "../lib/api";
import { formatBytes } from "../lib/format";
import { UpdatePanel } from "../update/Update";
import { PinSettings } from "./PinSettings";

type Load = { kind: "loading" } | { kind: "error"; message: string } | { kind: "ready"; backups: BackupFile[]; autostart: boolean };

/** P-064 (mã PIN), D-102 (tự chạy cùng Windows) và D-104 (sao lưu, khôi phục). */
export function SettingsScreen({ version }: { version: string | null }) {
  const [state, setState] = useState<Load>({ kind: "loading" });
  const [notice, setNotice] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);

  const reload = useCallback(
    () =>
      Promise.all([api.backups(), api.autostartStatus()]).then(
        ([backups, autostart]) => setState({ kind: "ready", backups, autostart }),
        (e: unknown) => setState({ kind: "error", message: errorText(e) }),
      ),
    [],
  );

  useEffect(() => {
    void reload();
  }, [reload]);

  async function run(action: () => Promise<string>) {
    setNotice(null);
    try {
      setNotice(await action());
      await reload();
    } catch (e) {
      setNotice(errorText(e));
    }
  }

  if (state.kind === "loading") return <p className="text-mute">Đang tải cài đặt…</p>;
  if (state.kind === "error") {
    return (
      <div role="alert" className="rounded-card bg-bad-soft p-4 text-bad">
        <p className="font-semibold">Không tải được cài đặt.</p>
        <p className="mt-1 text-sm">{state.message}</p>
        <button className="mt-3 min-h-11 rounded-lg border border-bad px-4 font-semibold" onClick={() => void reload()}>
          Thử lại
        </button>
      </div>
    );
  }

  return (
    <section className="max-w-3xl">
      <h1 className="text-2xl font-bold">Cài đặt</h1>
      {notice && <p className="mt-3 text-sm">{notice}</p>}

      <p className="mt-1 text-sm text-mute">Chia theo nhóm: vận hành, bảo mật, dữ liệu, phần mềm. Khung giờ đăng chỉnh ở Lịch đăng → Tự xếp lịch; nguồn Excel/Google Drive chỉnh ở Nội dung → Chi tiết.</p>

      <GroupTitle>Vận hành</GroupTitle>
      <div className="mt-2 rounded-card border border-line bg-surface p-5">
        <h2 className="text-lg font-semibold">Chạy nền</h2>
        <label className="mt-3 flex min-h-11 items-center gap-3">
          <input
            type="checkbox"
            className="size-5 accent-brand"
            checked={state.autostart}
            onChange={(e) =>
              void run(async () => ((await api.setAutostart(e.target.checked)) ? "Đã bật tự chạy cùng Windows." : "Đã tắt tự chạy cùng Windows."))
            }
          />
          <span>Tự chạy cùng Windows (nên bật để bài đặt lịch được đăng đúng giờ)</span>
        </label>
        <p className="mt-1 text-sm text-mute">Đóng cửa sổ chỉ ẩn phần mềm xuống khay. Muốn thoát hẳn, bấm chuột phải vào biểu tượng ở khay.</p>
      </div>

      <GroupTitle>Bảo mật</GroupTitle>
      <PinSettings />

      <GroupTitle>Dữ liệu</GroupTitle>
      <div className="mt-2 rounded-card border border-line bg-surface p-5">
        <div className="flex flex-wrap items-center gap-3">
          <h2 className="mr-auto text-lg font-semibold">Sao lưu dữ liệu</h2>
          <button
            className="min-h-11 rounded-lg border border-line px-4 font-semibold"
            onClick={() => void run(async () => `Đã sao lưu: ${backupLabel(await api.backupNow())}.`)}
          >
            Sao lưu ngay
          </button>
        </div>
        <p className="mt-1 text-sm text-mute">Phần mềm tự sao lưu lúc 23:50 mỗi ngày (máy tắt lúc đó thì lưu ngay khi mở lại) và giữ 7 bản gần nhất trên máy này.</p>
        {state.backups.length === 0 ? (
          <p className="mt-4 text-mute">Chưa có bản sao lưu nào.</p>
        ) : (
          <ul className="mt-4 divide-y divide-line">
            {state.backups.map((b) => (
              <li key={b.name} className="flex min-h-11 flex-wrap items-center gap-3 py-2">
                <span className="mr-auto">
                  {backupLabel(b.name)} <span className="text-sm text-mute">· {formatBytes(b.size_bytes)}</span>
                </span>
                {confirm === b.name ? (
                  <>
                    <span className="text-sm text-bad">Dữ liệu hiện tại sẽ được thay bằng bản này, phần mềm khởi động lại.</span>
                    <button className="min-h-11 rounded-lg bg-bad px-4 font-semibold text-white" onClick={() => void run(async () => (await api.restoreBackup(b.name), "Đang khởi động lại…"))}>
                      Khôi phục
                    </button>
                    <button className="min-h-11 rounded-lg px-4 font-semibold" onClick={() => setConfirm(null)}>
                      Hủy
                    </button>
                  </>
                ) : (
                  <button className="min-h-11 rounded-lg px-4 font-semibold text-brand" onClick={() => setConfirm(b.name)}>
                    Khôi phục bản này
                  </button>
                )}
              </li>
            ))}
          </ul>
        )}
      </div>

      <GroupTitle>Phần mềm</GroupTitle>
      <UpdatePanel version={version} />
    </section>
  );
}

function GroupTitle({ children }: { children: string }) {
  return <h2 className="mt-8 text-xs font-bold uppercase tracking-wide text-mute">{children}</h2>;
}
