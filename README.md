# Content Publisher (v0.0, phần mềm PC)

Phần mềm cài trên Windows: chọn video trong thư mục trên máy, soạn metadata, đăng lên Facebook, Instagram, Threads, YouTube ngay hoặc theo lịch, theo dõi trạng thái từng nền tảng. Dữ liệu và token nằm trên máy người dùng.

- Tài liệu: `docs/` (bắt đầu từ `docs/PRODUCT_SPEC.md` và `docs/ARCHITECTURE.md`).
- Luật cho AI agent và lệnh chạy: `CLAUDE.md`.
- Code nháp của mô hình server trước đây: tag `nhap-server-a`.

## Chạy thử
```bash
npm install
npm run tauri dev        # Windows cần WebView2; Linux cần libwebkit2gtk-4.1-dev
cargo test --workspace   # lõi Rust
npm test                 # giao diện
```

## Cấu trúc
- `core/`: lõi nghiệp vụ Rust (SQLite, state machine, kho video, giới hạn nền tảng), không phụ thuộc Tauri.
- `src-tauri/`: vỏ Tauri (cửa sổ, lệnh, plugin, quyền).
- `src/`: giao diện React + TypeScript + Tailwind.
- `shared/platform-limits.json`: giới hạn nền tảng có nguồn và ngày kiểm.
