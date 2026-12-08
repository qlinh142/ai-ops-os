import { useEffect, useState } from "react";

import { api, type AppInfo, type LockStatus } from "./lib/api";
import { accountProblems } from "./lib/operator";
import { ContentScreen } from "./content/ContentScreen";
import { LockScreen } from "./lock/LockScreen";
import { AccountsScreen } from "./accounts/AccountsScreen";
import { ScheduleScreen } from "./calendar/ScheduleScreen";
import { HistoryScreen } from "./history/HistoryScreen";
import { SettingsScreen } from "./settings/SettingsScreen";
import { UpdateBanner } from "./update/Update";

type Screen = "content" | "calendar" | "queue" | "history" | "accounts" | "settings";

/** UX_GUIDE mục 2–3: bốn màn theo bốn câu hỏi, rồi Tài khoản và Cài đặt. Chỉ một sidebar. */
const NAV: { label: string; screen: Screen; hint: string }[][] = [
  [
    { label: "Nội dung", screen: "content", hint: "Tôi có gì?" },
    { label: "Lịch đăng", screen: "calendar", hint: "Cái gì sẽ xảy ra?" },
    { label: "Hàng đợi", screen: "queue", hint: "Cái gì đang diễn ra?" },
    { label: "Lịch sử", screen: "history", hint: "Cái gì đã xảy ra?" },
  ],
  [
    { label: "Tài khoản", screen: "accounts", hint: "Kết nối Facebook, Instagram, Threads, YouTube" },
    { label: "Cài đặt", screen: "settings", hint: "Vận hành, dữ liệu, phần mềm" },
  ],
];

type Health = { paused: boolean; badAccounts: string[] } | null;

export function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [lock, setLock] = useState<LockStatus | null>(null);
  const [loadError, setLoadError] = useState(false);
  const [screen, setScreen] = useState<Screen>("content");
  // Bài người dùng chọn ở Nội dung rồi bấm "Tự xếp lịch N bài": màn Lịch mở sẵn Tự xếp lịch cho đúng các bài này.
  const [planIds, setPlanIds] = useState<string[] | null>(null);
  const [health, setHealth] = useState<Health>(null);
  const unlocked = lock?.unlocked ?? false;

  useEffect(() => {
    api.appInfo().then(setInfo, () => setInfo(null));
    api.lockStatus().then(setLock, () => setLoadError(true));
  }, []);

  // Trạng thái bộ đăng ở góc phải luôn hiện (UX_GUIDE mục 3). Hỏi lõi mỗi 15 giây.
  useEffect(() => {
    if (!unlocked) return;
    const check = () =>
      Promise.all([api.paused(), api.accounts()]).then(
        ([paused, acc]) => setHealth({ paused, badAccounts: accountProblems(acc.accounts, Date.now()).bad }),
        () => setHealth(null),
      );
    void check();
    const t = setInterval(() => void check(), 15_000);
    return () => clearInterval(t);
  }, [unlocked, screen]);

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

  const go = (s: Screen) => {
    if (s !== "calendar") setPlanIds(null);
    setScreen(s);
  };
  const schedule = (
    <ScheduleScreen
      view={screen === "queue" ? "list" : "week"}
      planIds={planIds}
      onPlanConsumed={() => setPlanIds(null)}
      onOpenContent={() => go("content")}
      onOpenAccounts={() => go("accounts")}
      onOpenHistory={() => go("history")}
    />
  );
  const body = {
    content: (
      <ContentScreen
        onSchedule={(ids) => {
          setPlanIds(ids);
          setScreen("calendar");
        }}
      />
    ),
    calendar: schedule,
    queue: schedule,
    history: (
      <section>
        <h1 className="text-2xl font-bold">Lịch sử</h1>
        <p className="mt-1 text-sm text-mute">Những bài đã đăng: tìm, lọc theo nền tảng, mở link bài.</p>
        <div className="mt-4">
          <HistoryScreen />
        </div>
      </section>
    ),
    accounts: <AccountsScreen />,
    settings: <SettingsScreen version={info?.version ?? null} />,
  }[screen];

  return (
    <div className="flex min-h-screen">
      <aside className="sticky top-0 flex h-screen w-52 flex-none flex-col border-r border-line bg-surface px-3 py-4">
        <div className="px-2">
          <p className="font-bold leading-tight">Content Publisher</p>
        </div>
        <nav className="mt-5 flex flex-col gap-1 text-sm" aria-label="Điều hướng chính">
          {NAV.map((group, gi) => (
            <div key={gi} className={gi > 0 ? "mt-3 flex flex-col gap-1 border-t border-line pt-3" : "flex flex-col gap-1"}>
              {group.map((item) => (
                <button
                  key={item.screen}
                  onClick={() => go(item.screen)}
                  title={item.hint}
                  className={
                    screen === item.screen
                      ? "min-h-11 rounded-lg bg-brand-soft px-3 text-left font-semibold text-brand"
                      : "min-h-11 rounded-lg px-3 text-left font-medium hover:bg-brand-soft"
                  }
                  aria-current={screen === item.screen ? "page" : undefined}
                >
                  {item.label}
                </button>
              ))}
            </div>
          ))}
        </nav>
        <div className="mt-auto grid gap-2 px-2 text-xs text-mute">
          {info && (
            <span title={`Luật nền tảng kiểm ${info.limits_verified_on}`}>
              Phiên bản {info.version}
            </span>
          )}
          <button className="min-h-11 rounded-lg border border-line px-3 text-sm font-semibold text-ink" onClick={lockNow} title="Khóa phần mềm, cần PIN để mở lại">
            Khóa
          </button>
        </div>
      </aside>
      <div className="min-w-0 flex-1">
        <div className="flex justify-end px-6 pt-3">
          <StatusPill health={health} onOpen={() => go(health?.badAccounts.length ? "accounts" : "calendar")} />
        </div>
        <UpdateBanner />
        <main className="mx-auto max-w-6xl px-6 pb-8 pt-1">{body}</main>
      </div>
    </div>
  );
}

/** Trạng thái toàn hệ thống: đang chạy (xanh lá), tạm dừng hoặc tài khoản hết hạn (vàng). */
function StatusPill({ health, onOpen }: { health: Health; onOpen: () => void }) {
  if (!health) return <span className="min-h-8 text-xs text-mute">Đang kiểm tra bộ đăng…</span>;
  const warn = health.paused || health.badAccounts.length > 0;
  const text = health.paused
    ? "⏸ Bộ đăng đang tạm dừng"
    : health.badAccounts.length > 0
      ? `⚠ Cần kết nối lại ${health.badAccounts.join(", ")}`
      : "● Bộ đăng đang hoạt động";
  return (
    <button
      role="status"
      onClick={onOpen}
      className={`min-h-8 rounded-full px-3 text-sm font-semibold ${warn ? "bg-warn-soft text-warn" : "bg-ok-soft text-ok"}`}
    >
      {text}
    </button>
  );
}
