# Content Publisher v0.0 — Kiến trúc phần mềm PC

Phiên bản 2.0 · 06/12/2026 · Mô hình B: phần mềm PC độc lập (PRODUCT_SPEC mục 1b) · Phạm vi: `V1_SCOPE.md` · Bảo mật: `SECURITY.md`
Bản kiến trúc server (mô hình A) lưu ở `future/v1-server/` cho trường hợp cần lại ở v1.0.

**Giả định đang dùng, chờ chủ dự án bấm chọn:** chạy trên Windows 10/11 (câu hỏi 1); khóa bí mật Meta nằm ở hàm đổi mã trên cloud (câu hỏi 8). Đổi giả định nào thì sửa file này và `DECISIONS.md` trong cùng thay đổi.

## 1. Vấn đề

Mỗi nhân viên có kho video trong một thư mục trên máy, muốn đăng một video lên Facebook, Instagram, Threads, YouTube với metadata hợp từng nền tảng, ngay hoặc theo lịch, và biết chắc từng nền tảng đã lên hay chưa. Ưu tiên: **không đăng trùng, không mất bài, không lộ token.** Nhà phát triển không giữ dữ liệu của người dùng.

## 2. Sơ đồ thành phần

```text
┌──────────────────────── Máy nhân viên (Windows) ────────────────────────┐
│  Giao diện React (WebView2)                                             │
│     chỉ hiển thị và gửi lệnh; không giữ token, không tự đổi trạng thái  │
│        │ invoke (lệnh Tauri, có kiểm đầu vào)                            │
│        ▼                                                                │
│  Lõi Rust (crate `core`) ── nguồn quyết định                             │
│     db (SQLite) · targets (state machine) · scheduler · platforms/*     │
│     library (quét thư mục) · validators · ai · audit                    │
│        │                    │                        │                  │
│        ▼                    ▼                        ▼                  │
│  SQLite %APPDATA%      Windows Credential      Thư mục video           │
│  (dữ liệu, lịch,       Manager (token,         (chỉ đọc)               │
│   nhật ký)             key AI, key kho cloud)                          │
│  Vỏ Tauri: khay hệ thống, tự chạy cùng Windows, chặn ngủ khi sắp đăng,  │
│  một phiên duy nhất, cập nhật tự động có chữ ký                         │
└──────┬───────────────────────┬──────────────────────┬───────────────────┘
       │ đăng bài (HTTPS)      │ đổi mã đăng nhập Meta │ video cho Threads
       ▼                       ▼ (60 ngày/lần)         ▼ (và Instagram nếu cần)
 Meta Graph / Threads    Hàm đổi mã trên cloud     Kho cloud S3-compatible
 YouTube Data API        (giữ App Secret,          (link ký ngắn hạn, tự xóa
                          không lưu gì)             sau N ngày)
```

**Ranh giới:**

- Giao diện chỉ gọi lệnh của lõi Rust. Mọi kiểm luật, đổi trạng thái, gọi nền tảng, đọc token đều ở lõi (nguyên tắc 5: lõi là "backend" của phần mềm).
- Token, key AI, key kho cloud nằm trong Windows Credential Manager; SQLite chỉ giữ tên khóa tham chiếu và hạn token. Không bao giờ gửi token lên giao diện hay ghi log.
- Mọi lời gọi nền tảng qua `core/src/platforms/<tên>`; adapter `fake` cho dev, test và E2E.
- Giới hạn nền tảng nằm trong một file `shared/platform-limits.json` (có nguồn, phiên bản API, ngày kiểm theo ADR-V1-08), lõi Rust nhúng lúc build; giao diện hỏi lõi để kiểm, không tự giữ luật riêng.

## 3. Luồng đăng và chống trùng

```text
scheduler (vòng lặp trong lõi, mỗi 30 giây)
  └─ nếu settings.publishing_paused → bỏ qua
  └─ chọn post_targets: status='scheduled' AND scheduled_at <= now
        AND scheduled_at >= now - 15 phút (quá hạn hơn thì KHÔNG tự đăng, hỏi người dùng)
  └─ với mỗi target:
       UPDATE … SET status='publishing' WHERE id=? AND status='scheduled'   (0 dòng → bỏ qua)
       ghi publish_attempts
       validate()                              lỗi → failed
       start / upload / waitReady              lưu step + id trung gian sau mỗi bước; lỗi → failed
       ghi publish_requested_at, COMMIT        ◀── mốc chống trùng
       publish()
            ok                       → lưu external_post_id, lấy URL → published
            nền tảng từ chối rõ ràng → failed
            timeout / mất mạng / 5xx → needs_review
  khi phần mềm mở lại sau khi tắt đột ngột:
       target 'publishing' cũ:  publish_requested_at null → làm tiếp từ step đã lưu
                                có mốc → lookup(); thấy bài → published, không chắc → needs_review
```

- Không retry tự động sau mốc `publish_requested_at` (ADR-V1-05 giữ nguyên).
- Chống hai phiên chạy song song: plugin single-instance + điều kiện `WHERE status=?` trong SQLite (giao dịch `BEGIN IMMEDIATE`).
- **Máy tắt hoặc ngủ:** phần mềm chạy nền ở khay, tự chạy cùng Windows, chặn ngủ khi có bài trong 10 phút tới. Bài quá hạn hơn 15 phút hiện thông báo "Đăng ngay / Đổi giờ / Hủy". Khi đặt lịch ngoài khung giờ máy thường bật, giao diện cảnh báo.
- Lịch phía nền tảng (Facebook, YouTube có hẹn giờ) để dành làm tùy chọn sau (ADR-B-07).

## 4. Video đi lên nền tảng thế nào

| Nền tảng | Cách gửi video | Cần kho cloud? |
| --- | --- | --- |
| Facebook | Tải thẳng từ file trên máy (rupload) | Không |
| YouTube | Resumable upload từ file trên máy | Không |
| Instagram | Resumable upload từ file nếu đăng nhập bằng Facebook Login for Business; nếu không, link công khai | Có thể không, kiểm ở bước Instagram |
| Threads | Chỉ nhận `video_url` công khai | **Có** |

Kho cloud là bucket S3-compatible (đề xuất Cloudflare R2) do công ty tạo; video chỉ đẩy lên khi chọn đăng Threads (hoặc Instagram nếu cần), link ký hết hạn sau 1 giờ, tự xóa sau N ngày (mặc định 7, P-013). Cách chia key kho cho từng máy là câu hỏi mở 9.

## 5. Đăng nhập tài khoản mạng xã hội

- **Meta (Facebook, Instagram, Threads):** theo `SECURITY.md` và sơ đồ `so-do/4-dang-nhap-meta-ham-doi-ma.png`. Phần mềm mở trình duyệt mặc định tới trang đăng nhập Meta với `state` ngẫu nhiên và khóa công khai tạm (X25519) sinh cho lần đăng nhập đó. Meta trả mã về hàm đổi mã (redirect HTTPS cố định). Hàm kiểm `state`, đổi mã lấy token dài hạn bằng App Secret, **mã hóa token bằng khóa công khai tạm** rồi chuyển về phần mềm qua `http://127.0.0.1:<cổng>/cb` (cổng mở tạm trong lúc đăng nhập). Chỉ phần mềm đó giải mã được; hàm không lưu gì. Gia hạn token trước khi hết hạn đi cùng đường này.
- **Google (YouTube):** OAuth cho ứng dụng cài trên máy, PKCE + redirect loopback. Không cần hàm cloud.
- Token lưu vào Windows Credential Manager dưới tên `ai-ops-os/<platform>/<account_id>`.

## 6. AI gợi ý metadata

Giữ nguyên ADR-V1-07 và mức 2 của playbook (AI đề xuất, người dùng xác nhận). Khác biệt: mỗi người nhập key Anthropic của mình, key nằm trong Credential Manager, lõi Rust gọi API. Đầu ra JSON kiểm schema, chạy qua validator nền tảng, URL lạ bị gỡ. Mỗi lần gọi ghi `ai_calls`.

## 7. Bảo mật

Chi tiết và lộ trình theo bậc ở `SECURITY.md`. Phần kiến trúc bắt buộc của v0.0 (Bậc 1–2): token trong Credential Manager; App Secret chỉ ở hàm cloud; cập nhật ký số (minisign của Tauri updater); mở trình duyệt thật để đăng nhập; khóa phần mềm bằng Windows Hello; CSP chặt cho WebView, giao diện không tải script ngoài; lệnh Tauri chỉ mở đúng những gì cần (capabilities); nhật ký thao tác append-only.

## 8. Vận hành

- Dữ liệu: `%APPDATA%\ai-ops-os\data.db` (SQLite, WAL). Sao lưu tự động mỗi ngày vào `backups\` giữ 7 bản; có nút khôi phục, thử khôi phục một lần trước khi dùng thật.
- Cập nhật: Tauri updater đọc file `latest.json` ở nơi phát hành công khai (GitHub Releases của repo phát hành hoặc bucket), kiểm chữ ký trước khi cài. Repo code để private thì cần repo hoặc bucket phát hành riêng (ADR-B-06).
- Ký mã Windows (Authenticode): chưa bắt buộc với v0.0 nội bộ, Windows SmartScreen sẽ cảnh báo lần đầu; làm ở Bậc 4.
- Log lỗi ghi file cục bộ, xoay vòng, không chứa token hay link ký. Chưa gửi log ra ngoài.

## 9. Cấu trúc thư mục

```text
ai-ops-os/
├ CLAUDE.md  README.md  docs/            tài liệu (bản gốc ở thư mục dự án)
├ shared/platform-limits.json            giới hạn nền tảng có nguồn (ADR-V1-08)
├ core/                                  crate Rust thuần, test bằng cargo test, không phụ thuộc Tauri
│   ├ migrations/0001_v0.sql
│   └ src/{db,targets,library,limits,compat,audit}.rs …
├ src-tauri/                             vỏ Tauri: lệnh, khay, updater, autostart, keyring
├ src/                                   giao diện React + Vite + TypeScript strict + Tailwind
└ .github/workflows/                     CI: Linux (lint, test lõi), Windows (build bộ cài)
```

## 10. Dependency

Rust: `tauri` 2.x và plugin `single-instance`, `autostart`, `updater`, `dialog`, `opener`; `rusqlite` (bundled), `serde`, `thiserror`, `time`, `uuid`, `keyring`, `reqwest` (rustls), `tokio`, `walkdir`, `mp4` (đọc thời lượng/kích thước không cần ffmpeg). JS: `react`, `react-dom`, `@tauri-apps/api`, plugin JS tương ứng, `vite`, `typescript`, `tailwindcss`, `vitest`, `eslint`. Phiên bản kiểm ngày 06/12/2026: Tauri 2.13, Vite 8, React 19.
