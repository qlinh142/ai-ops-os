import type { Compat } from "@/shared/platforms/compat";

const NAME: Record<Compat["platform"], string> = {
  facebook: "Facebook",
  instagram: "Instagram",
  threads: "Threads",
  youtube: "YouTube",
};

const FORMAT: Record<Compat["format"], string> = { reel: "Reels", video: "Video" };

const STYLE: Record<Compat["status"], string> = {
  ok: "bg-ok-soft text-ok",
  warning: "bg-warn-soft text-warn",
  blocked: "bg-bad-soft text-bad",
};

const ICON: Record<Compat["status"], string> = { ok: "✓", warning: "!", blocked: "✕" };

export function CompatBadges({ compat }: { compat: Compat[] }) {
  return (
    <ul className="mt-3 flex flex-wrap gap-2" aria-label="Tương thích nền tảng">
      {compat.map((c) => (
        <li
          key={c.platform}
          className={`rounded-full px-2.5 py-1 text-xs font-semibold ${STYLE[c.status]}`}
          title={c.reasons.join(" ") || `Đăng được dạng ${FORMAT[c.format]}`}
        >
          <span aria-hidden>{ICON[c.status]} </span>
          {NAME[c.platform]} · {FORMAT[c.format]}
        </li>
      ))}
    </ul>
  );
}
