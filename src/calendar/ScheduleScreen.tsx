import { useState } from "react";

import { QueueScreen } from "../queue/QueueScreen";
import { CalendarScreen, EditPostById } from "./CalendarScreen";
import { OperatorPanel } from "./OperatorPanel";

/**
 * Hai màn dùng chung chỗ sửa bài (UX_GUIDE mục 2):
 * - "week" = Lịch đăng: khối điều hành (P-067: tình trạng, Cần xử lý, Hôm nay) rồi lịch tuần.
 * - "list" = Hàng đợi: bài chờ đăng, đang đăng, lỗi, cần kiểm tra, lỡ giờ.
 * `planIds`: bài vừa chọn ở Nội dung, mở sẵn Tự xếp lịch cho đúng các bài đó.
 */
export function ScheduleScreen({
  view,
  planIds,
  onPlanConsumed,
  onOpenContent,
  onOpenAccounts,
  onOpenHistory,
}: {
  view: "week" | "list";
  planIds: string[] | null;
  onPlanConsumed: () => void;
  onOpenContent: () => void;
  onOpenAccounts: () => void;
  onOpenHistory?: () => void;
}) {
  // Đổi sau mỗi thao tác ở khối điều hành để phần bên dưới tải lại.
  const [nonce, setNonce] = useState(0);
  // Bài đang mở để sửa (từ Cần xử lý hoặc Hàng đợi).
  const [editing, setEditing] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);
  // Tải lại khối điều hành sau khi đóng màn sửa (không đổi khi khối tự thao tác, để giữ thông báo của nó).
  const [opKey, setOpKey] = useState(0);
  const edit = (id: string) => {
    setDone(null);
    setEditing(id);
  };

  return (
    <section>
      <h1 className="text-2xl font-bold">{view === "week" ? "Lịch đăng" : "Hàng đợi"}</h1>
      <p className="mt-1 text-sm text-mute">
        {view === "week"
          ? "Tuần này sẽ đăng gì, còn bao nhiêu chỗ, có việc gì cần xử lý."
          : "Bài chưa đăng xong trên mọi nền tảng: chờ đăng, đang đăng, lỗi, cần kiểm tra hoặc lỡ giờ."}
      </p>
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
            <p role="status" className="mt-3 rounded-lg bg-ok-soft p-3 text-sm text-ok">
              {done}
            </p>
          )}
          {view === "week" ? (
            <>
              <OperatorPanel key={opKey} onOpenAccounts={onOpenAccounts} onChanged={() => setNonce((n) => n + 1)} onEdit={edit} />
              <div className="mt-4">
                <CalendarScreen key={nonce} onOpenCompose={onOpenContent} onOpenHistory={onOpenHistory} planIds={planIds} onPlanConsumed={onPlanConsumed} />
              </div>
            </>
          ) : (
            <div className="mt-4">
              <QueueScreen key={nonce} onOpenCompose={onOpenContent} onEdit={edit} onOpenHistory={onOpenHistory} />
            </div>
          )}
        </>
      )}
    </section>
  );
}
