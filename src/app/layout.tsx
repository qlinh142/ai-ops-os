import type { Metadata } from "next";

import "./globals.css";

export const metadata: Metadata = {
  title: "AI Ops OS · Content Publisher",
  description: "Đăng video lên Facebook, Instagram, Threads, YouTube từ một nơi.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="vi">
      <body className="min-h-screen font-sans antialiased">{children}</body>
    </html>
  );
}
