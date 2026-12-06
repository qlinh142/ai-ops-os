import type { MetadataRoute } from "next";

/** Cho phép cài app như phần mềm desktop từ Chrome/Edge (ADR-V1-14). */
export default function manifest(): MetadataRoute.Manifest {
  return {
    name: "AI Ops OS · Content Publisher",
    short_name: "Publisher",
    description: "Đăng video lên Facebook, Instagram, Threads, YouTube từ một nơi.",
    start_url: "/library",
    scope: "/",
    display: "standalone",
    background_color: "#faf8f4",
    theme_color: "#2f7d6d",
    icons: [{ src: "/icon.svg", sizes: "any", type: "image/svg+xml", purpose: "any" }],
  };
}
