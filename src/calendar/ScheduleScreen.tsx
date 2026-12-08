import { useState } from "react";

import { HistoryScreen } from "../history/HistoryScreen";
import { QueueScreen } from "../queue/QueueScreen";
import { CalendarScreen, EditPostById } from "./CalendarScreen";
import { OperatorPanel } from "./OperatorPanel";

type Tab = "week" | "list" | "history";

/**
 * Màn Lịch (gộp Lịch và Hàng đợi, 08/12). Đầu màn là khối điều hành (P-067): tình trạng, Cần xử lý, Hôm nay.
 * Dưới là tab Lịch tuần để xem, xếp và kéo đổi giờ; tab Danh sách gồm mọi bài
 * đã lên lịch, bài cần xử lý (lỡ giờ khi máy tắt, lỗi, cần kiểm tra) và nút Tạm dừng; tab Lịch sử đăng tra mọi bài đã đăng.
 */
export function ScheduleScreen({
  onOpenContent,
  onOpenAccounts,
}: {
  onOpenContent: () => void;
  onOpenAccounts: () => void;
}) {
  const [tab, setTab] = useState<Tab>("week");
  // Đổi sau mỗi thao tác ở khối điều hành để tab bên dưới tải lại.
  const [nonce, setNonce] = useState(0);
  // Bài đang mở để sửa (từ Cần xử lý hoặc Danh sách).
  const [editing, setEditing] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);
  // Tải lại khối điều hành sau khi đóng màn sửa (không đổi khi khối tự thao tác, để giữ thông báo của nó).
  const [opKey, setOpKey] = useState(0);

  const tabs: { id: Tab; label: string }[] = [
    { id: "week", label: "Lịch tuần" },
    { id: "list", label: "Danh sách" },
    { id: "history", label: "Lịch sử đăng" },
  ];
  return (
    <section>
      <h1 className="text-2xl font-bold">Lịch đăng bài</h1>
      {editing ? (
        <div className="mt-4">
          <EditPostById
            postId={editing}
            onClose={(text) => {
              setEditing(null);
              setDone(text ?? null);
              setNonce((n) => n + 1);
              setOpKey((n) => n + 1);
            }}
          />
        </div>
      ) : (
        <>
          {done && (
            <p
              role="status"
              className="mt-3 rounded-lg bg-ok-soft p-3 text-sm text-ok"
            >
              {done}
            </p>
          )}
          <OperatorPanel
            key={opKey}
            onOpenAccounts={onOpenAccounts}
            onChanged={() => setNonce((n) => n + 1)}
            onEdit={(id) => {
              setDone(null);
              setEditing(id);
            }}
          />
          <div
            className="mt-3 flex gap-1 border-b border-line"
            role="tablist"
            aria-label="Lịch đăng bài"
          >
            {tabs.map((t) => (
              <button
                key={t.id}
                role="tab"
                aria-selected={tab === t.id}
                className={`-mb-px min-h-11 border-b-2 px-4 font-semibold ${tab === t.id ? "border-brand text-brand" : "border-transparent text-mute hover:text-ink"}`}
                onClick={() => setTab(t.id)}
              >
                {t.label}
              </button>
            ))}
          </div>
          <div className="mt-4" role="tabpanel">
            {tab === "week" && (
              <CalendarScreen key={nonce} onOpenCompose={onOpenContent} />
            )}
            {tab === "list" && (
              <QueueScreen
                key={nonce}
                onOpenCompose={onOpenContent}
                onEdit={(id) => {
                  setDone(null);
                  setEditing(id);
                }}
              />
            )}
            {tab === "history" && <HistoryScreen />}
          </div>
        </>
      )}
    </section>
  );
}
