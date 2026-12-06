import { useEffect, useState } from "react";

import { api, errorText, updateBlockText, type UpdateInfo } from "../lib/api";

type State =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "latest" }
  | { kind: "available"; info: UpdateInfo }
  | { kind: "installing"; info: UpdateInfo }
  | { kind: "error"; message: string };

function useUpdater(auto: boolean) {
  const [state, setState] = useState<State>(auto ? { kind: "checking" } : { kind: "idle" });

  function check() {
    setState({ kind: "checking" });
    return api.updateCheck().then(
      (info) => setState(info ? { kind: "available", info } : { kind: "latest" }),
      (e: unknown) => setState({ kind: "error", message: errorText(e) }),
    );
  }

  function install(info: UpdateInfo) {
    setState({ kind: "installing", info });
    // Thành công thì phần mềm tự khởi động lại nên không quay về đây.
    api.updateInstall().catch((e: unknown) => setState({ kind: "error", message: errorText(e) }));
  }

  useEffect(() => {
    if (!auto) return;
    let alive = true;
    api.updateCheck().then(
      (info) => alive && setState(info ? { kind: "available", info } : { kind: "latest" }),
      // Tự kiểm khi mở app: lỗi mạng thì im lặng, người dùng vẫn kiểm tay được trong Cài đặt.
      () => alive && setState({ kind: "idle" }),
    );
    return () => {
      alive = false;
    };
  }, [auto]);

  return { state, check, install };
}

/** Dải báo trên cùng khi có bản mới (tự kiểm một lần sau khi mở khóa). */
export function UpdateBanner() {
  const { state, install } = useUpdater(true);
  const [hidden, setHidden] = useState(false);
  if (hidden) return null;
  if (state.kind === "available" || state.kind === "installing") {
    const blocked = updateBlockText(state.info.verdict);
    return (
      <div className="border-b border-line bg-brand-soft">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-3 px-4 py-2 text-sm">
          <span className="mr-auto">
            Có bản mới <strong>{state.info.version}</strong>.{blocked && <span className="text-warn"> {blocked}</span>}
          </span>
          <button
            className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-60"
            disabled={!!blocked || state.kind === "installing"}
            onClick={() => install(state.info)}
          >
            {state.kind === "installing" ? "Đang tải và cài…" : "Cập nhật ngay"}
          </button>
          {state.kind === "available" && (
            <button className="min-h-11 px-3 font-semibold text-brand" onClick={() => setHidden(true)}>
              Để sau
            </button>
          )}
        </div>
      </div>
    );
  }
  if (state.kind === "error") {
    return (
      <p role="alert" className="bg-bad-soft px-4 py-2 text-center text-sm text-bad">
        {state.message}
      </p>
    );
  }
  return null;
}

/** Mục "Cập nhật" trong Cài đặt: kiểm tay. */
export function UpdatePanel({ version }: { version: string | null }) {
  const { state, check, install } = useUpdater(false);
  const blocked = state.kind === "available" ? updateBlockText(state.info.verdict) : null;

  return (
    <div className="mt-4 rounded-card border border-line bg-surface p-5">
      <div className="flex flex-wrap items-center gap-3">
        <h2 className="mr-auto text-lg font-semibold">Cập nhật</h2>
        <button className="min-h-11 rounded-lg border border-line px-4 font-semibold disabled:opacity-60" disabled={state.kind === "checking" || state.kind === "installing"} onClick={() => void check()}>
          {state.kind === "checking" ? "Đang kiểm tra…" : "Kiểm tra bản mới"}
        </button>
      </div>
      <p className="mt-1 text-sm text-mute">
        Đang dùng bản {version ?? "…"}. Mỗi lần mở, phần mềm tự kiểm tra bản mới. Bản cập nhật được ký số, phần mềm chỉ cài bản do nhóm phát hành.
      </p>
      {state.kind === "latest" && <p className="mt-3 text-sm text-ok">Bạn đang dùng bản mới nhất.</p>}
      {state.kind === "error" && (
        <p role="alert" className="mt-3 rounded-lg bg-bad-soft p-3 text-sm text-bad">
          {state.message}
        </p>
      )}
      {(state.kind === "available" || state.kind === "installing") && (
        <div className="mt-3 rounded-lg bg-brand-soft p-3">
          <p className="font-semibold">Có bản mới {state.info.version}</p>
          {state.info.notes && <p className="mt-1 whitespace-pre-line text-sm">{state.info.notes}</p>}
          {blocked && <p className="mt-1 text-sm text-warn">{blocked}</p>}
          <button className="mt-3 min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-60" disabled={!!blocked || state.kind === "installing"} onClick={() => install(state.info)}>
            {state.kind === "installing" ? "Đang tải và cài… phần mềm sẽ tự mở lại" : "Cập nhật ngay"}
          </button>
        </div>
      )}
    </div>
  );
}
