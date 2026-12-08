import { open } from "@tauri-apps/plugin-dialog";
import { useState } from "react";

import { api, displayPath, errorText, type RelinkPlan } from "../lib/api";

type State =
  | { kind: "idle" }
  | { kind: "scanning" }
  | { kind: "error"; message: string }
  | { kind: "preview"; path: string; plan: RelinkPlan }
  | { kind: "applying"; path: string; plan: RelinkPlan }
  | { kind: "done"; n: number };

/**
 * 0.0.19 Chọn lại thư mục video: quét thư mục người dùng chọn, xem trước bài nào sẽ được ghép sang video trùng
 * tên và dung lượng trong đó, bấm Áp dụng mới đổi. Lõi quyết định ghép (`relink_preview`, `relink_apply`).
 */
export function RelinkButton({ onDone, label = "Chọn lại thư mục video…" }: { onDone: () => void; label?: string }) {
  const [state, setState] = useState<State>({ kind: "idle" });

  async function pick() {
    const picked = await open({ directory: true, multiple: false, title: "Chọn thư mục đang chứa video của các bài" });
    if (typeof picked !== "string") return;
    setState({ kind: "scanning" });
    try {
      setState({ kind: "preview", path: picked, plan: await api.relinkPreview(picked) });
    } catch (e) {
      setState({ kind: "error", message: errorText(e) });
    }
  }

  async function apply(path: string, plan: RelinkPlan) {
    setState({ kind: "applying", path, plan });
    try {
      const n = await api.relinkApply(path);
      setState({ kind: "done", n });
      onDone();
    } catch (e) {
      setState({ kind: "error", message: errorText(e) });
    }
  }

  const busy = state.kind === "scanning" || state.kind === "applying";
  return (
    <div className="text-sm">
      <button
        className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50"
        disabled={busy}
        onClick={() => void pick()}
        title="Video đã chuyển sang thư mục khác? Chọn thư mục đó để các bài chưa đăng dùng lại video trong đó."
      >
        {label}
      </button>
      {state.kind === "scanning" && (
        <p role="status" className="mt-2 text-mute">
          Đang quét thư mục…
        </p>
      )}
      {state.kind === "error" && (
        <p role="alert" className="mt-2 text-bad">
          Không ghép lại được: {state.message}
        </p>
      )}
      {state.kind === "done" && (
        <p role="status" className="mt-2 text-ok">
          Đã đổi video cho {state.n} bài.
        </p>
      )}
      {(state.kind === "preview" || state.kind === "applying") && (
        <Preview
          path={state.path}
          plan={state.plan}
          busy={state.kind === "applying"}
          onApply={() => void apply(state.path, state.plan)}
          onCancel={() => setState({ kind: "idle" })}
        />
      )}
    </div>
  );
}

function Preview({ path, plan, busy, onApply, onCancel }: { path: string; plan: RelinkPlan; busy: boolean; onApply: () => void; onCancel: () => void }) {
  const n = plan.matched.length;
  return (
    <div role="dialog" aria-label="Xem trước ghép lại video" className="mt-2 grid gap-2 rounded-lg border border-line bg-surface p-3">
      <p className="break-all">
        Thư mục <b>{displayPath(plan.folder || path)}</b>:
      </p>
      <p>
        {n > 0 ? (
          <>
            <b className="text-ok">{n} bài</b> sẽ dùng video trong thư mục này (trùng tên và dung lượng).
          </>
        ) : (
          "Không có bài nào cần đổi."
        )}
        {plan.already > 0 && <> {plan.already} bài đã dùng video ở đây rồi.</>}
        {plan.unmatched.length > 0 && (
          <>
            {" "}
            <b className="text-warn">{plan.unmatched.length} bài</b> không thấy video trùng, giữ nguyên.
          </>
        )}
      </p>
      {n > 0 && (
        <details>
          <summary className="cursor-pointer text-mute underline">Xem {n} bài sẽ đổi</summary>
          <ul className="mt-1 list-disc pl-5">
            {plan.matched.map((i) => (
              <li key={i.post_id}>
                {i.old_file_name}: {i.caption || "(chưa có caption)"}
              </li>
            ))}
          </ul>
        </details>
      )}
      {plan.unmatched.length > 0 && (
        <details>
          <summary className="cursor-pointer text-mute underline">Xem {plan.unmatched.length} bài không thấy video</summary>
          <p className="mt-1 text-mute">Đổi tên file cho trùng tên cũ, hoặc mở bài và chọn video bằng tay. Video khác dung lượng (bản xuất lại) không được ghép tự động.</p>
          <ul className="mt-1 list-disc pl-5">
            {plan.unmatched.map((i) => (
              <li key={i.post_id}>
                {i.old_file_name}: {i.caption || "(chưa có caption)"}
              </li>
            ))}
          </ul>
        </details>
      )}
      <div className="flex flex-wrap gap-2">
        {n > 0 && (
          <button className="min-h-11 rounded-lg bg-brand px-3 font-semibold text-white disabled:opacity-50" disabled={busy} onClick={onApply}>
            {busy ? "Đang đổi…" : `Áp dụng cho ${n} bài`}
          </button>
        )}
        <button className="min-h-11 rounded-lg border border-line px-3 font-semibold disabled:opacity-50" disabled={busy} onClick={onCancel}>
          {n > 0 ? "Huỷ" : "Đóng"}
        </button>
      </div>
    </div>
  );
}
