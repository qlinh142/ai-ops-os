import { useEffect, useState } from "react";

import { api, type AppInfo, type LockStatus } from "./lib/api";
import { LibraryScreen } from "./library/LibraryScreen";
import { LockScreen } from "./lock/LockScreen";
import { AccountsProto } from "./prototype/AccountsProto";
import { ComposeProto } from "./prototype/ComposeProto";
import { QueueProto } from "./prototype/QueueProto";
import { PrototypeProvider } from "./prototype/store";
import { SettingsScreen } from "./settings/SettingsScreen";
import { UpdateBanner } from "./update/Update";

/** Bản mẫu 3 màn chưa làm (Soạn bài, Hàng đợi, Tài khoản) chỉ bật trong bản demo trình duyệt. */
const PROTOTYPE = import.meta.env.VITE_PROTOTYPE === "1";

type Screen = "library" | "compose" | "queue" | "accounts" | "settings";
const NAV: { label: string; screen: Screen; ready: boolean }[] = [
  { label: "Kho video", screen: "library", ready: true },
  { label: "Soạn bài", screen: "compose", ready: PROTOTYPE },
  { label: "Hàng đợi", screen: "queue", ready: PROTOTYPE },
  { label: "Tài khoản", screen: "accounts", ready: PROTOTYPE },
  { label: "Cài đặt", screen: "settings", ready: true },
];

export function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [lock, setLock] = useState<LockStatus | null>(null);
  const [loadError, setLoadError] = useState(false);
  const [screen, setScreen] = useState<Screen>("library");

  useEffect(() => {
    api.appInfo().then(setInfo, () => setInfo(null));
    api.lockStatus().then(setLock, () => setLoadError(true));
  }, []);

  function lockNow() {
    void api.lockNow().then(api.lockStatus).then(setLock, () => setLoadError(true));
  }

  if (loadError) {
    return (
      <p role="alert" className="m-6 rounded-card bg-bad-soft p-4 text-bad">
        Không đọc được dữ liệu phần mềm. Thoát hẳn từ biểu tượng ở khay rồi mở lại.
      </p>
    );
  }
  if (lock === null) return <p className="m-6 text-mute">Đang mở…</p>;
  if (!lock.unlocked) return <LockScreen status={lock} onUnlocked={() => setLock({ ...lock, unlocked: true, pin_set: true })} />;

  const body = {
    library: <LibraryScreen />,
    compose: <ComposeProto onDone={() => setScreen("queue")} />,
    queue: <QueueProto />,
    accounts: <AccountsProto />,
    settings: <SettingsScreen version={info?.version ?? null} />,
  }[screen];

  return (
    <PrototypeProvider>
      <div className="min-h-screen">
        <header className="border-b border-line bg-surface">
          <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-x-6 gap-y-2 px-4 py-3">
            <span className="font-bold">Content Publisher</span>
            <nav className="flex flex-wrap gap-1 text-sm" aria-label="Điều hướng chính">
              {NAV.map((item) =>
                item.ready ? (
                  <button
                    key={item.label}
                    onClick={() => setScreen(item.screen)}
                    className={
                      screen === item.screen
                        ? "min-h-11 rounded-lg bg-brand-soft px-3 font-semibold text-brand"
                        : "min-h-11 rounded-lg px-3 font-medium hover:bg-brand-soft"
                    }
                    aria-current={screen === item.screen ? "page" : undefined}
                  >
                    {item.label}
                  </button>
                ) : (
                  <span key={item.label} className="flex min-h-11 cursor-not-allowed items-center rounded-lg px-3 text-mute" title="Sắp có">
                    {item.label}
                  </span>
                ),
              )}
            </nav>
            {info && <span className="ml-auto hidden text-xs text-mute lg:inline">v{info.version} · luật nền tảng kiểm {info.limits_verified_on}</span>}
            <button className="ml-auto min-h-11 rounded-lg border border-line px-3 text-sm font-semibold lg:ml-0" onClick={lockNow} title="Khóa phần mềm, cần PIN để mở lại">
              Khóa
            </button>
          </div>
        </header>
        <UpdateBanner />
        <main className="mx-auto max-w-6xl px-4 py-6">{body}</main>
      </div>
    </PrototypeProvider>
  );
}
