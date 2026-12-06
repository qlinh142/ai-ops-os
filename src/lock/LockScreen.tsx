import { useState, type FormEvent, type ReactNode } from "react";

import { api, attemptText, errorText, type HelloResult, type LockStatus } from "../lib/api";

const HELLO_MESSAGE: Record<Exclude<HelloResult, "verified">, string> = {
  canceled: "Chưa mở khóa bằng Windows Hello. Nhập mã PIN của phần mềm hoặc thử lại.",
  not_configured: "Máy này chưa bật Windows Hello. Dùng mã PIN của phần mềm để mở khóa.",
  unsupported: "Máy này không có Windows Hello. Dùng mã PIN của phần mềm để mở khóa.",
  failed: "Windows Hello không phản hồi. Dùng mã PIN của phần mềm để mở khóa.",
};

const PIN_HINT = "6 đến 12 chữ số, không dùng số lặp lại hay dãy liên tiếp như 111111, 123456.";

type Mode = "setup" | "unlock" | "recover" | { code: string; first: boolean };

/**
 * P-064: mở phần mềm bằng mã PIN riêng, quên PIN thì dùng mã khôi phục cấp 2.
 * Windows Hello (P-001) là cách mở thêm. Lõi Rust giữ bản băm, đếm lần sai và chặn lệnh khi chưa mở khóa.
 */
export function LockScreen({ status, onUnlocked }: { status: LockStatus; onUnlocked: () => void }) {
  const [mode, setMode] = useState<Mode>(status.pin_set ? "unlock" : "setup");

  if (typeof mode === "object") {
    return (
      <Card title={mode.first ? "Lưu mã khôi phục" : "Mã khôi phục mới"}>
        <RecoveryCode code={mode.code} onDone={onUnlocked} />
      </Card>
    );
  }
  if (mode === "setup") {
    return (
      <Card title="Tạo mã PIN cho phần mềm" lead="Mỗi lần mở Content Publisher, bạn nhập mã này. Mã chỉ lưu trên máy này.">
        <NewPinForm submitLabel="Tạo mã PIN" onSubmit={async (pin) => setMode({ code: await api.lockSetup(pin), first: true })} />
      </Card>
    );
  }
  if (mode === "recover") {
    return (
      <Card title="Quên mã PIN" lead="Nhập mã khôi phục bạn đã lưu lúc tạo PIN, rồi đặt mã PIN mới.">
        <RecoverForm onDone={(code) => setMode({ code, first: false })} />
        <button className="mt-3 min-h-11 font-semibold text-brand" onClick={() => setMode("unlock")}>
          Quay lại nhập PIN
        </button>
      </Card>
    );
  }
  return (
    <Card title="Content Publisher đang khóa" lead="Nhập mã PIN của phần mềm để mở khóa.">
      <UnlockForm initialBlock={status.blocked_until} onUnlocked={onUnlocked} />
      <div className="mt-4 flex flex-wrap justify-center gap-x-4">
        <HelloButton onUnlocked={onUnlocked} />
        <button className="min-h-11 font-semibold text-brand" onClick={() => setMode("recover")}>
          Quên mã PIN?
        </button>
      </div>
    </Card>
  );
}

function Card({ title, lead, children }: { title: string; lead?: string; children: ReactNode }) {
  return (
    <div className="flex min-h-screen items-center justify-center p-4">
      <section className="w-full max-w-md rounded-card border border-line bg-surface p-6 text-center">
        <h1 className="text-2xl font-bold">{title}</h1>
        {lead && <p className="mt-2 text-mute">{lead}</p>}
        <div className="mt-5">{children}</div>
      </section>
    </div>
  );
}

function Alert({ text, tone = "bad" }: { text: string | null; tone?: "bad" | "warn" }) {
  if (!text) return null;
  const cls = tone === "bad" ? "bg-bad-soft text-bad" : "bg-warn-soft text-warn";
  return (
    <p role="alert" className={`mt-4 rounded-lg p-3 text-sm ${cls}`}>
      {text}
    </p>
  );
}

export function PinInput(props: { label: string; value: string; onChange: (v: string) => void; autoFocus?: boolean }) {
  return (
    <label className="mt-3 block text-left text-sm font-semibold">
      {props.label}
      <input
        type="password"
        inputMode="numeric"
        autoComplete="off"
        maxLength={12}
        autoFocus={props.autoFocus}
        className="mt-1 block min-h-11 w-full rounded-lg border border-line px-3 text-center text-xl tracking-[0.4em]"
        value={props.value}
        onChange={(e) => props.onChange(e.target.value.replace(/\D/g, ""))}
      />
    </label>
  );
}

/** Nhập PIN mới hai lần. Luật PIN kiểm ở lõi; ở đây chỉ kiểm hai lần nhập khớp nhau. */
export function NewPinForm({ submitLabel, onSubmit, children }: { submitLabel: string; onSubmit: (pin: string) => Promise<void>; children?: ReactNode }) {
  const [pin, setPin] = useState("");
  const [again, setAgain] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (pin !== again) return setError("Hai lần nhập mã PIN chưa khớp nhau.");
    setBusy(true);
    setError(null);
    try {
      await onSubmit(pin);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form onSubmit={(e) => void submit(e)}>
      {children}
      <PinInput label="Mã PIN mới" value={pin} onChange={setPin} autoFocus={!children} />
      <PinInput label="Nhập lại mã PIN" value={again} onChange={setAgain} />
      <p className="mt-2 text-left text-xs text-mute">{PIN_HINT}</p>
      <button className="mt-5 min-h-11 w-full rounded-lg bg-brand px-5 font-semibold text-white disabled:opacity-60" disabled={busy || pin.length < 6 || again.length < 6}>
        {busy ? "Đang lưu…" : submitLabel}
      </button>
      <Alert text={error} />
    </form>
  );
}

function UnlockForm({ initialBlock, onUnlocked }: { initialBlock: string | null; onUnlocked: () => void }) {
  const [pin, setPin] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(initialBlock ? attemptText({ kind: "blocked", until: initialBlock }, "Mã PIN") : null);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const r = await api.unlockPin(pin);
      if (r.kind === "ok") return onUnlocked();
      setPin("");
      setError(attemptText(r, "Mã PIN"));
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form onSubmit={(e) => void submit(e)}>
      <PinInput label="Mã PIN" value={pin} onChange={setPin} autoFocus />
      <button className="mt-5 min-h-11 w-full rounded-lg bg-brand px-5 font-semibold text-white disabled:opacity-60" disabled={busy || pin.length < 6}>
        {busy ? "Đang kiểm tra…" : "Mở khóa"}
      </button>
      <Alert text={error} />
    </form>
  );
}

function HelloButton({ onUnlocked }: { onUnlocked: () => void }) {
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  async function run() {
    setBusy(true);
    setNote(null);
    try {
      const r = await api.unlockHello();
      if (r === "verified") return onUnlocked();
      setNote(HELLO_MESSAGE[r]);
    } catch (e) {
      setNote(errorText(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <button className="min-h-11 font-semibold text-brand disabled:opacity-60" disabled={busy} onClick={() => void run()}>
        {busy ? "Đang chờ Windows Hello…" : "Dùng Windows Hello"}
      </button>
      {note && <Alert text={note} tone="warn" />}
    </>
  );
}

function RecoverForm({ onDone }: { onDone: (newCode: string) => void }) {
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | null>(null);

  return (
    <>
      <NewPinForm
        submitLabel="Đặt mã PIN mới"
        onSubmit={async (pin) => {
          setError(null);
          const r = await api.unlockRecovery(code, pin);
          if (r.kind === "ok") onDone(r.value);
          else setError(attemptText(r, "Mã khôi phục"));
        }}
      >
        <label className="block text-left text-sm font-semibold">
          Mã khôi phục
          <input
            autoFocus
            autoComplete="off"
            spellCheck={false}
            maxLength={40}
            placeholder="XXXX-XXXX-XXXX-XXXX-XXXX"
            className="mt-1 block min-h-11 w-full rounded-lg border border-line px-3 text-center font-mono uppercase"
            value={code}
            onChange={(e) => setCode(e.target.value)}
          />
        </label>
      </NewPinForm>
      <Alert text={error} />
    </>
  );
}

/** Hiện mã khôi phục đúng một lần; phải xác nhận đã lưu mới đi tiếp. */
export function RecoveryCode({ code, onDone, doneLabel = "Vào phần mềm" }: { code: string; onDone: () => void; doneLabel?: string }) {
  const [saved, setSaved] = useState(false);
  const [copied, setCopied] = useState(false);

  return (
    <div className="text-left">
      <p className="text-mute">
        Đây là <strong className="text-ink">mã khôi phục</strong>, dùng khi quên mã PIN. Mã chỉ hiện <strong className="text-ink">một lần</strong>: chép ra giấy hoặc lưu vào trình quản lý mật khẩu, không lưu cạnh máy tính.
      </p>
      <p className="mt-4 select-all rounded-lg border border-line bg-bg p-4 text-center font-mono text-xl font-bold tracking-wider">{code}</p>
      <button
        className="mt-2 min-h-11 font-semibold text-brand"
        onClick={() => void navigator.clipboard.writeText(code).then(() => setCopied(true), () => setCopied(false))}
      >
        {copied ? "Đã chép" : "Chép mã"}
      </button>
      <label className="mt-3 flex min-h-11 items-center gap-3">
        <input type="checkbox" className="size-5 accent-brand" checked={saved} onChange={(e) => setSaved(e.target.checked)} />
        <span>Tôi đã lưu mã khôi phục ở nơi an toàn</span>
      </label>
      <button className="mt-4 min-h-11 w-full rounded-lg bg-brand px-5 font-semibold text-white disabled:opacity-60" disabled={!saved} onClick={onDone}>
        {doneLabel}
      </button>
    </div>
  );
}
