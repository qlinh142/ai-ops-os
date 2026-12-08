import { useState } from "react";

import { ComposeScreen } from "../compose/ComposeScreen";
import { LibraryScreen } from "../library/LibraryScreen";

type Tab = "drafts" | "videos";

/**
 * Màn Nội dung (gộp Soạn bài và Kho video, 08/12): tab Bài nháp là nơi nhập caption từ Excel/Drive và sửa bài;
 * tab Thư mục video để thêm thư mục trên máy và kiểm từng file đăng được lên nền tảng nào.
 */
export function ContentScreen({ onSchedule }: { onSchedule: (postIds: string[]) => void }) {
  const [tab, setTab] = useState<Tab>("drafts");
  const tabs: { id: Tab; label: string }[] = [
    { id: "drafts", label: "Bài nháp" },
    { id: "videos", label: "Thư mục video" },
  ];
  return (
    <section>
      <h1 className="text-2xl font-bold">Nội dung</h1>
      <p className="mt-1 text-sm text-mute">Nguồn nội dung, bài nháp và video trên máy. Chuẩn bị xong thì bấm Tự xếp lịch để đưa sang Lịch đăng.</p>
      <div className="mt-3 flex gap-1 border-b border-line" role="tablist" aria-label="Nội dung">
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
        {tab === "drafts" ? <ComposeScreen onOpenLibrary={() => setTab("videos")} onSchedule={onSchedule} /> : <LibraryScreen />}
      </div>
    </section>
  );
}
