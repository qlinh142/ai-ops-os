import { useCallback, useEffect, useState } from "react";

import { HistoryScreen } from "../history/HistoryScreen";
import { QueueScreen } from "../queue/QueueScreen";
import { api } from "../lib/api";
import { CalendarScreen } from "./CalendarScreen";

type Tab = "week" | "list" | "history";

/**
 * Màn Lịch (gộp Lịch và Hàng đợi, 08/12): tab Lịch tuần để xem, xếp và kéo đổi giờ; tab Danh sách gồm mọi bài
 * đã lên lịch, bài cần xử lý (lỡ giờ khi máy tắt, lỗi, cần kiểm tra) và nút Tạm dừng; tab Lịch sử đăng tra mọi bài đã đăng.
 */
export function ScheduleScreen({ onOpenContent }: { onOpenContent: () => void }) {
  const [tab, setTab] = useState<Tab>("week");
  const [attention, setAttention] = useState(0);
  const [paused, setPaused] = useState(false);

  const refresh = useCallback(
    () =>
      Promise.all([api.queue(), api.paused()]).then(
        ([items, p]) => {
          setAttention(items.filter((i) => i.status === "needs_review" || i.status === "failed" || i.missed).length);
          setPaused(p);
        },
        () => undefined,
      ),
    [],
  );
  useEffect(() => {
    void refresh();
    const t = setInterval(() => void refresh(), 15_000);
    return () => clearInterval(t);
  }, [refresh, tab]);

  const tabs: { id: Tab; label: string }[] = [
    { id: "week", label: "Lịch tuần" },
    { id: "list", label: attention > 0 ? `Danh sách · ${attention} cần xử lý` : "Danh sách" },
    { id: "history", label: "Lịch sử đăng" },
  ];
  return (
    <section>
      <h1 className="text-2xl font-bold">Lịch đăng bài</h1>
      {attention > 0 && tab === "week" && (
        <p role="alert" className="mt-3 flex flex-wrap items-center gap-3 rounded-lg bg-bad-soft p-3 text-sm text-bad">
          <span>{attention} bài cần bạn xử lý (lỡ giờ vì máy tắt, đăng lỗi hoặc cần kiểm tra).</span>
          <button className="min-h-11 rounded-lg border border-bad px-3 font-semibold" onClick={() => setTab("list")}>
            Xem và xử lý
          </button>
        </p>
      )}
      {paused && tab === "week" && (
        <p role="status" className="mt-3 rounded-lg bg-warn-soft p-3 text-sm text-warn">
          Đang tạm dừng đăng bài. Bấm Tiếp tục đăng ở tab Danh sách.
        </p>
      )}
      <div className="mt-3 flex gap-1 border-b border-line" role="tablist" aria-label="Lịch đăng bài">
        {tabs.map((t) => (
          <button
            key={t.id}
            role="tab"
            aria-selected={tab === t.id}
            className={`-mb-px min-h-11 border-b-2 px-4 font-semibold ${tab === t.id ? "border-brand text-brand" : "border-transparent text-mute hover:text-ink"} ${t.id === "list" && attention > 0 && tab !== t.id ? "text-bad" : ""}`}
            onClick={() => setTab(t.id)}
          >
            {t.label}
          </button>
        ))}
      </div>
      <div className="mt-4" role="tabpanel">
        {tab === "week" && <CalendarScreen onOpenCompose={onOpenContent} />}
        {tab === "list" && <QueueScreen onOpenCompose={onOpenContent} />}
        {tab === "history" && <HistoryScreen />}
      </div>
    </section>
  );
}
