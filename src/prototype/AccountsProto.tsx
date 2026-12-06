import { useState } from "react";

import { NAME, PLATFORMS, type Platform } from "./data";
import { useProto } from "./store";

/** Bản mẫu màn Tài khoản (D5–D7): đăng nhập trên trang chính chủ, token cất trong máy, nhắc gia hạn. */
export function AccountsProto() {
  const p = useProto();
  const [pending, setPending] = useState<Platform | null>(null);

  function connect(pl: Platform) {
    setPending(pl);
    setTimeout(() => {
      p.connect(pl);
      setPending(null);
    }, 1200);
  }

  return (
    <section className="max-w-3xl">
      <h1 className="text-2xl font-bold">Tài khoản</h1>
      <p className="mt-1 text-sm text-mute">
        Bấm Kết nối sẽ mở trang đăng nhập chính chủ của Facebook hoặc Google trong trình duyệt. Mật khẩu và mã 2 lớp chỉ gõ ở đó, phần mềm không bao giờ thấy.
      </p>
      <ul className="mt-5 grid gap-3">
        {PLATFORMS.map((pl) => {
          const a = p.accounts.find((x) => x.platform === pl);
          const soon = a?.expires === "20/12/2026";
          return (
            <li key={pl} className="flex flex-wrap items-center gap-3 rounded-card border border-line bg-surface p-4">
              <span className="w-28 font-semibold">{NAME[pl]}</span>
              {a?.name ? (
                <span className="mr-auto text-sm">
                  {a.name}
                  <span className={`ml-2 rounded-full px-2 py-0.5 text-xs font-semibold ${soon ? "bg-warn-soft text-warn" : "bg-ok-soft text-ok"}`}>
                    {soon ? `Hết hạn ${a.expires}: cần gia hạn` : `Đã kết nối · hạn ${a.expires}`}
                  </span>
                </span>
              ) : (
                <span className="mr-auto text-sm text-mute">{pending === pl ? "Đang chờ bạn đăng nhập trong trình duyệt…" : "Chưa kết nối"}</span>
              )}
              {a?.name ? (
                <>
                  {soon && <button className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white" onClick={() => connect(pl)}>Gia hạn</button>}
                  <button className="min-h-11 rounded-lg px-4 font-semibold text-bad" onClick={() => p.disconnect(pl)}>Ngắt kết nối</button>
                </>
              ) : (
                <button className="min-h-11 rounded-lg bg-brand px-4 font-semibold text-white disabled:opacity-60" disabled={pending !== null} onClick={() => connect(pl)}>
                  Kết nối
                </button>
              )}
            </li>
          );
        })}
      </ul>
      <p className="mt-4 text-sm text-mute">Ngắt kết nối sẽ xóa token khỏi máy này. Muốn chặn hẳn, gỡ quyền app trong cài đặt Facebook hoặc Google.</p>
    </section>
  );
}
