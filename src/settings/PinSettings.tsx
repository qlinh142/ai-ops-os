import { useState } from "react";

import { api, attemptText, errorText } from "../lib/api";
import { NewPinForm, PinInput, RecoveryCode } from "../lock/LockScreen";

type Open = null | "change" | "recovery" | { code: string };

/** P-064: đổi mã PIN (cần PIN cũ) và lấy mã khôi phục mới (cần PIN). */
export function PinSettings() {
  const [open, setOpen] = useState<Open>(null);
  const [notice, setNotice] = useState<string | null>(null);

  function show(next: Open) {
    setNotice(null);
    setOpen(next);
  }

  return (
    <div className="mt-4 rounded-card border border-line bg-surface p-5">
      <h2 className="text-lg font-semibold">Mã PIN và mã khôi phục</h2>
      <p className="mt-1 text-sm text-mute">Mở phần mềm bằng mã PIN. Quên PIN thì dùng mã khôi phục đã lưu lúc tạo.</p>
      {notice && <p className="mt-3 text-sm">{notice}</p>}

      {open === null && (
        <div className="mt-3 flex flex-wrap gap-2">
          <button className="min-h-11 rounded-lg border border-line px-4 font-semibold" onClick={() => show("change")}>
            Đổi mã PIN
          </button>
          <button className="min-h-11 rounded-lg border border-line px-4 font-semibold" onClick={() => show("recovery")}>
            Tạo mã khôi phục mới
          </button>
        </div>
      )}

      {open === "change" && <ChangePin onDone={(msg) => (setOpen(null), setNotice(msg))} onCancel={() => setOpen(null)} />}
      {open === "recovery" && <NewRecovery onCode={(code) => setOpen({ code })} onCancel={() => setOpen(null)} />}
      {typeof open === "object" && open !== null && (
        <div className="mt-4 max-w-md">
          <RecoveryCode code={open.code} doneLabel="Xong" onDone={() => (setOpen(null), setNotice("Đã thay mã khôi phục. Mã cũ không dùng được nữa."))} />
        </div>
      )}
    </div>
  );
}

function ChangePin({ onDone, onCancel }: { onDone: (msg: string) => void; onCancel: () => void }) {
  const [current, setCurrent] = useState("");
  return (
    <div className="mt-3 max-w-sm">
      <NewPinForm
        submitLabel="Lưu mã PIN mới"
        onSubmit={async (pin) => {
          const r = await api.changePin(current, pin);
          if (r.kind === "ok") onDone("Đã đổi mã PIN. Lần mở sau dùng mã mới.");
          else throw attemptText(r, "Mã PIN hiện tại");
        }}
      >
        <PinInput label="Mã PIN hiện tại" value={current} onChange={setCurrent} autoFocus />
      </NewPinForm>
      <button className="mt-2 min-h-11 font-semibold text-brand" onClick={onCancel}>
        Hủy
      </button>
    </div>
  );
}

function NewRecovery({ onCode, onCancel }: { onCode: (code: string) => void; onCancel: () => void }) {
  const [pin, setPin] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit() {
    setBusy(true);
    setError(null);
    try {
      const r = await api.regenerateRecovery(pin);
      if (r.kind === "ok") onCode(r.value);
      else setError(attemptText(r, "Mã PIN"));
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="mt-3 max-w-sm" onSubmit={(e) => (e.preventDefault(), void submit())}>
      <p className="text-sm text-mute">Mã khôi phục cũ sẽ hết hiệu lực ngay khi tạo mã mới.</p>
      <PinInput label="Nhập mã PIN để xác nhận" value={pin} onChange={setPin} autoFocus />
      <div className="mt-4 flex gap-2">
        <button className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-60" disabled={busy || pin.length < 6}>
          {busy ? "Đang tạo…" : "Tạo mã mới"}
        </button>
        <button type="button" className="min-h-11 px-4 font-semibold text-brand" onClick={onCancel}>
          Hủy
        </button>
      </div>
      {error && (
        <p role="alert" className="mt-3 rounded-lg bg-bad-soft p-3 text-sm text-bad">
          {error}
        </p>
      )}
    </form>
  );
}
