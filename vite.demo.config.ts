import { fileURLToPath } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Bản demo trên trình duyệt: thay lõi Rust bằng dữ liệu mẫu (demo/). Không dùng cho bộ cài.
export default defineConfig({
  plugins: [react(), tailwindcss()],
  base: "./",
  resolve: {
    alias: {
      "@tauri-apps/api/core": fileURLToPath(new URL("./demo/mock-core.ts", import.meta.url)),
      "@tauri-apps/plugin-dialog": fileURLToPath(new URL("./demo/mock-dialog.ts", import.meta.url)),
    },
  },
  build: { outDir: "dist-demo", target: "es2022", assetsInlineLimit: 100000000, cssCodeSplit: false },
});
