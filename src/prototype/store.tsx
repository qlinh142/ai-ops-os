import { createContext, useContext, useMemo, useState, type ReactNode } from "react";

import type { Account, Platform, PostingSettings, Status, Target } from "./data";

type Mode = "manual" | "auto";
type Run = "running" | "paused" | "stopped";

type Store = {
  targets: Target[];
  accounts: Account[];
  settings: PostingSettings;
  mode: Mode;
  run: Run;
  setMode: (m: Mode) => void;
  setRun: (r: Run) => void;
  setSettings: (s: PostingSettings) => void;
  addTargets: (video: string, platforms: Platform[], at: string) => void;
  setStatus: (id: number, status: Status, patch?: Partial<Target>) => void;
  setTime: (id: number, at: string) => void;
  resolveMissed: (how: "manual" | "shift") => void;
  connect: (p: Platform) => void;
  disconnect: (p: Platform) => void;
};

const Ctx = createContext<Store | null>(null);

const INITIAL: Target[] = [
  { id: 1, video: "Review son môi tháng 12.mp4", platform: "facebook", at: "2026-12-06T08:00", status: "published", url: "https://facebook.com/..." },
  { id: 2, video: "Review son môi tháng 12.mp4", platform: "instagram", at: "2026-12-06T08:00", status: "published", url: "https://instagram.com/reel/..." },
  { id: 3, video: "Review son môi tháng 12.mp4", platform: "threads", at: "2026-12-06T08:00", status: "needs_review", error: "Mất mạng ngay sau khi gửi lệnh đăng. Hãy mở Threads xem bài đã lên chưa." },
  { id: 4, video: "Review son môi tháng 12.mp4", platform: "youtube", at: "2026-12-06T08:00", status: "failed", error: "Token YouTube hết hạn. Vào Tài khoản, kết nối lại YouTube rồi bấm Thử lại." },
  { id: 5, video: "Unbox quà Noel.mp4", platform: "instagram", at: "2026-12-06T02:30", status: "scheduled", missed: true },
  { id: 6, video: "Unbox quà Noel.mp4", platform: "threads", at: "2026-12-06T02:30", status: "scheduled", missed: true },
  { id: 7, video: "Khuyến mãi cuối tuần.mp4", platform: "facebook", at: "2026-12-06T20:00", status: "publishing" },
  { id: 8, video: "Khuyến mãi cuối tuần.mp4", platform: "instagram", at: "2026-12-07T09:00", status: "scheduled" },
  { id: 9, video: "Hậu trường quay quảng cáo.mp4", platform: "youtube", at: "2026-12-07T12:00", status: "scheduled" },
  { id: 10, video: "Hậu trường quay quảng cáo.mp4", platform: "facebook", at: "2026-12-07T15:00", status: "scheduled" },
];

const NEXT_SLOTS = ["2026-12-06T21:00", "2026-12-07T00:00", "2026-12-07T06:00"];

export function PrototypeProvider({ children }: { children: ReactNode }) {
  const [targets, setTargets] = useState<Target[]>(INITIAL);
  const [accounts, setAccounts] = useState<Account[]>([
    { platform: "facebook", name: "Mỹ phẩm Hoa Mai (Page)", expires: "03/02/2027" },
    { platform: "instagram", name: "@hoamai.beauty", expires: "03/02/2027" },
    { platform: "threads", name: "@hoamai.beauty", expires: "20/12/2026" },
    { platform: "youtube", name: null, expires: null },
  ]);
  const [settings, setSettings] = useState<PostingSettings>({
    perDay: { facebook: 3, instagram: 2, threads: 3, youtube: 1 },
    gapHours: 3,
    from: "08:00",
    to: "22:00",
    missed: "manual",
  });
  const [mode, setMode] = useState<Mode>("auto");
  const [run, setRun] = useState<Run>("running");

  const value = useMemo<Store>(
    () => ({
      targets,
      accounts,
      settings,
      mode,
      run,
      setMode,
      setRun,
      setSettings,
      addTargets: (video, platforms, at) =>
        setTargets((t) => {
          const start = Math.max(0, ...t.map((x) => x.id)) + 1;
          return [...t, ...platforms.map((platform, i) => ({ id: start + i, video, platform, at, status: "scheduled" as Status }))];
        }),
      setStatus: (id, status, patch) => setTargets((t) => t.map((x) => (x.id === id ? { ...x, ...patch, status } : x))),
      setTime: (id, at) => setTargets((t) => t.map((x) => (x.id === id ? { ...x, at } : x))),
      resolveMissed: (how) =>
        setTargets((t) => {
          let slot = 0;
          return t.map((x) => {
            if (!x.missed) return x;
            if (how === "manual") return { ...x, missed: false, status: "draft" as Status };
            return { ...x, missed: false, at: NEXT_SLOTS[slot++ % NEXT_SLOTS.length] ?? x.at };
          });
        }),
      connect: (p) => setAccounts((a) => a.map((x) => (x.platform === p ? { ...x, name: p === "youtube" ? "Hoa Mai Beauty (kênh)" : x.name ?? "Tài khoản mẫu", expires: "04/02/2027" } : x))),
      disconnect: (p) => setAccounts((a) => a.map((x) => (x.platform === p ? { ...x, name: null, expires: null } : x))),
    }),
    [targets, accounts, settings, mode, run],
  );
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useProto(): Store {
  const s = useContext(Ctx);
  if (!s) throw new Error("Thiếu PrototypeProvider");
  return s;
}
