import { useEffect, useState } from "react";

import { api, type AppInfo } from "./lib/api";
import { LibraryScreen } from "./library/LibraryScreen";

const NAV = [
  { label: "Kho video", ready: true },
  { label: "Soạn bài", ready: false },
  { label: "Hàng đợi", ready: false },
  { label: "Tài khoản", ready: false },
  { label: "Cài đặt", ready: false },
];

export function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    api.appInfo().then(setInfo, () => setInfo(null));
  }, []);

  return (
    <div className="min-h-screen">
      <header className="border-b border-line bg-surface">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-x-6 gap-y-2 px-4 py-3">
          <span className="font-bold">Content Publisher</span>
          <nav className="flex flex-wrap gap-1 text-sm" aria-label="Điều hướng chính">
            {NAV.map((item) => (
              <span
                key={item.label}
                className={item.ready ? "rounded-lg bg-brand-soft px-3 py-2 font-semibold text-brand" : "cursor-not-allowed rounded-lg px-3 py-2 text-mute"}
                title={item.ready ? undefined : "Sắp có"}
                aria-current={item.ready ? "page" : undefined}
              >
                {item.label}
              </span>
            ))}
          </nav>
          {info && <span className="ml-auto text-xs text-mute">v{info.version} · luật nền tảng kiểm {info.limits_verified_on}</span>}
        </div>
      </header>
      <main className="mx-auto max-w-6xl px-4 py-6">
        <LibraryScreen />
      </main>
    </div>
  );
}
