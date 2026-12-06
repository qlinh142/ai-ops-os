import Link from "next/link";
import { redirect } from "next/navigation";

import { currentUser } from "@/server/auth/session";

const NAV = [
  { href: "/library", label: "Kho video", ready: true },
  { href: "#", label: "Soạn bài", ready: false },
  { href: "#", label: "Hàng đợi", ready: false },
  { href: "#", label: "Tài khoản", ready: false },
  { href: "#", label: "Cài đặt", ready: false },
];

export default async function AppLayout({ children }: { children: React.ReactNode }) {
  const user = await currentUser();
  if (!user) redirect("/login");
  return (
    <div className="min-h-screen">
      <header className="border-b border-line bg-surface">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center gap-x-6 gap-y-2 px-4 py-3">
          <span className="font-bold">Content Publisher</span>
          <nav className="flex flex-wrap gap-1 text-sm" aria-label="Điều hướng chính">
            {NAV.map((item) =>
              item.ready ? (
                <Link key={item.label} href={item.href} className="rounded-lg px-3 py-2 font-medium hover:bg-brand-soft">
                  {item.label}
                </Link>
              ) : (
                <span key={item.label} className="cursor-not-allowed rounded-lg px-3 py-2 text-mute" title="Sắp có">
                  {item.label}
                </span>
              ),
            )}
          </nav>
          <span className="ml-auto text-sm text-mute">{user.email}</span>
        </div>
      </header>
      <main className="mx-auto max-w-6xl px-4 py-6">{children}</main>
    </div>
  );
}
