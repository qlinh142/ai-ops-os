import { useState } from "react";

import { fmtTime, NAME, PLATFORMS, STATUS_LABEL, STATUS_STYLE, type Status } from "./data";
import { useProto } from "./store";

const FILTERS: (Status | "all")[] = ["all", "scheduled", "publishing", "published", "failed", "needs_review", "draft"];

/** Bản mẫu màn Hàng đợi (D4): chế độ Tự động có Chạy / Tạm dừng / Dừng, bài lỡ giờ, xử lý lỗi và cần kiểm. */
export function QueueProto() {
  const p = useProto();
  const [filter, setFilter] = useState<Status | "all">("all");
  const [showSettings, setShowSettings] = useState(false);
  const missed = p.targets.filter((t) => t.missed);
  const rows = p.targets.filter((t) => !t.missed && (filter === "all" || t.status === filter)).sort((a, b) => a.at.localeCompare(b.at));
  const editable = p.mode === "manual" || p.run !== "running";
  const count = (s: Status) => p.targets.filter((t) => t.status === s && !t.missed).length;

  return (
    <section>
      <div className="flex flex-wrap items-center gap-3">
        <h1 className="mr-auto text-2xl font-bold">Hàng đợi</h1>
        <div className="flex rounded-lg border border-line bg-surface p-1" role="radiogroup" aria-label="Chế độ đăng">
          {(["manual", "auto"] as const).map((m) => (
            <button key={m} role="radio" aria-checked={p.mode === m} onClick={() => p.setMode(m)} className={`min-h-10 rounded-md px-4 text-sm font-semibold ${p.mode === m ? "bg-brand text-white" : "text-mute"}`}>
              {m === "manual" ? "Thủ công" : "Tự động"}
            </button>
          ))}
        </div>
      </div>

      {p.mode === "auto" && (
        <div className="mt-4 rounded-card border border-line bg-surface p-4">
          <div className="flex flex-wrap items-center gap-3">
            <span className={`rounded-full px-3 py-1 text-sm font-semibold ${p.run === "running" ? "bg-ok-soft text-ok" : p.run === "paused" ? "bg-warn-soft text-warn" : "bg-[#eee9df] text-[#5c574f]"}`}>
              {p.run === "running" ? "● Đang chạy tự động" : p.run === "paused" ? "❚❚ Đang tạm dừng: sửa được bài" : "■ Đã dừng"}
            </span>
            <span className="mr-auto text-sm text-mute">
              Lấy video có caption từ captions.xlsx · tối đa {p.settings.perDay.facebook} bài/ngày Facebook · cách nhau {p.settings.gapHours} giờ · {p.settings.from}–{p.settings.to}
            </span>
            {p.run === "running" && <button className="min-h-11 rounded-lg border border-line px-4 font-semibold" onClick={() => p.setRun("paused")}>Tạm dừng</button>}
            {p.run !== "running" && <button className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white" onClick={() => p.setRun("running")}>{p.run === "paused" ? "Tiếp tục" : "Chạy"}</button>}
            {p.run !== "stopped" && <button className="min-h-11 rounded-lg px-4 font-semibold text-bad" onClick={() => p.setRun("stopped")}>Dừng</button>}
            <button className="min-h-11 rounded-lg px-3 font-semibold text-brand" onClick={() => setShowSettings((s) => !s)}>Cài đặt đăng</button>
          </div>
          {p.run !== "running" && <p className="mt-2 text-sm text-mute">Bài đang gửi dở (nếu có) vẫn được làm nốt để tránh đăng nửa vời hoặc trùng. {p.run === "stopped" && "Bài chưa đăng giữ nguyên trong danh sách, không mất."}</p>}
          {showSettings && <SettingsPanel />}
        </div>
      )}

      {missed.length > 0 && (
        <div className="mt-4 rounded-card border border-warn bg-warn-soft p-4">
          <p className="font-semibold text-warn">{missed.length} bài lỡ giờ vì máy tắt lúc 02:30</p>
          <ul className="mt-2 text-sm">
            {missed.map((t) => <li key={t.id}>{NAME[t.platform]} · {t.video} · hẹn {fmtTime(t.at)}</li>)}
          </ul>
          <div className="mt-3 flex flex-wrap gap-2">
            <button className="min-h-11 rounded-lg bg-surface px-4 font-semibold" onClick={() => p.resolveMissed("manual")}>Chuyển sang thủ công (tự chọn giờ)</button>
            <button className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white" onClick={() => p.resolveMissed("shift")}>Dồn lịch (đăng lần lượt vào giờ trống tiếp theo)</button>
          </div>
        </div>
      )}

      <div className="mt-4 flex flex-wrap gap-2">
        {FILTERS.map((f) => (
          <button key={f} onClick={() => setFilter(f)} className={`min-h-11 rounded-lg px-3 text-sm font-semibold ${filter === f ? "bg-brand-soft text-brand" : "text-mute"}`}>
            {f === "all" ? "Tất cả" : `${STATUS_LABEL[f]} (${count(f)})`}
          </button>
        ))}
      </div>

      <ul className="mt-3 divide-y divide-line rounded-card border border-line bg-surface">
        {rows.length === 0 && <li className="p-6 text-center text-mute">Không có bài nào ở trạng thái này.</li>}
        {rows.map((t) => (
          <li key={t.id} className="flex flex-wrap items-center gap-3 p-4">
            <span className={`rounded-full px-2.5 py-1 text-xs font-semibold ${STATUS_STYLE[t.status]}`}>{STATUS_LABEL[t.status]}</span>
            <span className="w-24 font-semibold">{NAME[t.platform]}</span>
            <span className="min-w-0 flex-1 truncate">{t.video}</span>
            {(t.status === "scheduled" || t.status === "draft") && editable ? (
              <input type="datetime-local" aria-label="Giờ đăng" className="min-h-11 rounded-lg border border-line px-2 text-sm" value={t.at} onChange={(e) => p.setTime(t.id, e.target.value)} />
            ) : (
              <span className="text-sm text-mute">{fmtTime(t.at)}</span>
            )}
            <Actions id={t.id} status={t.status} url={t.url} />
            {t.error && <p className="basis-full text-sm text-bad">{t.error}</p>}
          </li>
        ))}
      </ul>
      {p.mode === "auto" && p.run === "running" && <p className="mt-2 text-sm text-mute">Muốn sửa giờ hoặc gỡ bài: bấm Tạm dừng trước.</p>}
    </section>
  );
}

function Actions({ id, status, url }: { id: number; status: Status; url?: string }) {
  const p = useProto();
  const btn = "min-h-11 rounded-lg px-3 text-sm font-semibold";
  if (status === "published") return <a className={`${btn} flex items-center text-brand`} href="#" onClick={(e) => e.preventDefault()} title={url}>Mở bài ↗</a>;
  if (status === "failed") return <button className={`${btn} border border-line`} onClick={() => p.setStatus(id, "scheduled", { error: undefined })}>Thử lại</button>;
  if (status === "needs_review")
    return (
      <span className="flex gap-1">
        <button className={`${btn} border border-line`} onClick={() => p.setStatus(id, "published", { error: undefined, url: "https://threads.net/..." })}>Đã đăng rồi</button>
        <button className={`${btn} text-brand`} onClick={() => p.setStatus(id, "scheduled", { error: undefined })}>Chưa đăng, đăng lại</button>
      </span>
    );
  if (status === "draft") return <button className={`${btn} bg-brand text-white`} onClick={() => p.setStatus(id, "scheduled")}>Lên lịch</button>;
  if (status === "scheduled") return <button className={`${btn} text-mute`} onClick={() => p.setStatus(id, "draft")}>Gỡ khỏi lịch</button>;
  return <span className={`${btn} flex items-center text-mute`}>đang gửi…</span>;
}

function SettingsPanel() {
  const p = useProto();
  const s = p.settings;
  const API_MAX = { facebook: 30, instagram: 100, threads: 250, youtube: 100 };
  return (
    <div className="mt-4 grid gap-4 border-t border-line pt-4 md:grid-cols-2">
      <div>
        <p className="text-sm font-semibold">Số bài tối đa mỗi ngày</p>
        {PLATFORMS.map((pl) => (
          <label key={pl} className="mt-2 flex min-h-11 items-center gap-3 text-sm">
            <span className="w-24">{NAME[pl]}</span>
            <input type="number" min={0} max={API_MAX[pl]} className="min-h-11 w-20 rounded-lg border border-line px-2" value={s.perDay[pl]} onChange={(e) => p.setSettings({ ...s, perDay: { ...s.perDay, [pl]: Math.min(API_MAX[pl], Math.max(0, Number(e.target.value))) } })} />
            <span className="text-xs text-mute">trần API {API_MAX[pl]}</span>
          </label>
        ))}
      </div>
      <div className="text-sm">
        <label className="flex min-h-11 items-center gap-3">Cách nhau ít nhất
          <input type="number" min={1} max={24} className="min-h-11 w-16 rounded-lg border border-line px-2" value={s.gapHours} onChange={(e) => p.setSettings({ ...s, gapHours: Number(e.target.value) })} /> giờ
        </label>
        <label className="mt-2 flex min-h-11 items-center gap-2">Khung giờ đăng
          <input type="time" className="min-h-11 rounded-lg border border-line px-2" value={s.from} onChange={(e) => p.setSettings({ ...s, from: e.target.value })} /> đến
          <input type="time" className="min-h-11 rounded-lg border border-line px-2" value={s.to} onChange={(e) => p.setSettings({ ...s, to: e.target.value })} />
        </label>
        <p className="mt-3 font-semibold">Bài lỡ giờ (trễ hơn 15 phút)</p>
        <label className="mt-1 flex min-h-11 items-center gap-2"><input type="radio" className="accent-brand" checked={s.missed === "manual"} onChange={() => p.setSettings({ ...s, missed: "manual" })} /> Chuyển sang thủ công</label>
        <label className="flex min-h-11 items-center gap-2"><input type="radio" className="accent-brand" checked={s.missed === "shift"} onChange={() => p.setSettings({ ...s, missed: "shift" })} /> Dồn lịch</label>
      </div>
    </div>
  );
}
