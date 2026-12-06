# CLAUDE.md — Content Publisher v0.0 (phần mềm PC, mô hình B)

Đọc trước mọi việc (trong `docs/`): `PRODUCT_SPEC.md` (tính năng nào đã chốt), `V1_SCOPE.md`, `ARCHITECTURE.md`, `DATABASE_SCHEMA.md`, `DECISIONS.md` (mục ADR-B trước), `FEATURES.md`, `TEST-PLAN.md`, `SECURITY.md`, `style.md` (khi làm UI). Cơ sở kỹ thuật: AI App Engineering Playbook bản mới nhất. `docs/future/` là thiết kế khác (server, V2/V3): **không triển khai** trừ khi được yêu cầu rõ.

## Luật bắt buộc
1. Chỉ làm phạm vi v0.0: kho video trong thư mục, soạn metadata, đăng Facebook/Instagram/Threads/YouTube, lịch, trạng thái. Không thêm CRM, campaign, analytics, webapp điện thoại.
2. Nghiệp vụ nằm trong crate `core` (Rust). Giao diện React chỉ gọi lệnh Tauri, không tự đổi trạng thái, không giữ luật nền tảng riêng.
3. Mọi lời gọi nền tảng qua `core/src/platforms/<tên>`; AI chỉ qua `core/src/ai`.
4. Không retry tự động khi `publish_requested_at` đã có giá trị. Lỗi không rõ sau mốc này → `needs_review`. Bài trễ hơn 15 phút không tự đăng.
5. Bước chuyển trạng thái chỉ qua `core/src/targets.rs`.
6. Token, key AI, key kho cloud chỉ ở Windows Credential Manager. Không đưa vào DB, không trả qua lệnh Tauri, không log. **App Secret của Meta không bao giờ nằm trong repo hay bộ cài.**
7. Giới hạn nền tảng chỉ ở `shared/platform-limits.json`, mỗi giá trị có nguồn và ngày kiểm (ADR-V1-08).
8. Test không đăng lên tài khoản thật; dùng adapter `fake`.
9. Không xóa hoặc đổi hành vi ngoài phạm vi yêu cầu; PR có mục "Hành vi bị thay đổi hoặc bỏ đi".
10. Dừng và hỏi nếu định: sửa migration đã phát hành, đụng `audit_log`, đổi logic chống trùng, mở thêm quyền trong `src-tauri/capabilities`, đổi khóa ký cập nhật.

## Vùng cần người duyệt
`core/migrations/**`, `core/src/targets.rs`, `core/src/scheduler*`, `core/src/platforms/**`, lưu token, `src-tauri/capabilities/**`, `src-tauri/tauri.conf.json` (CSP, updater).

## Lệnh
```bash
npm install
npm run lint && npm run typecheck && npm test        # giao diện
cargo test -p ai-ops-core && cargo clippy --workspace -- -D warnings
npm run tauri dev                                    # chạy phần mềm (cần WebView2 trên Windows, webkit2gtk trên Linux)
npm run tauri build                                  # bộ cài (CI Windows)
```

## Checklist mỗi PR (playbook mục V)
- [ ] Đúng tiêu chí nghiệm thu, không thêm ngoài phạm vi v0.0
- [ ] Không phá ranh giới module (`core` không phụ thuộc Tauri), không thêm phụ thuộc thừa
- [ ] Đầu vào lệnh Tauri được kiểm, xử lý trùng và lỗi ghi
- [ ] Không lộ token hay secret; capabilities tối thiểu
- [ ] State machine và validator có test
- [ ] Timeout, retry trước mốc đăng, không retry sau mốc
- [ ] Test kèm kết quả chạy thật
- [ ] UI đủ 4 trạng thái (đang tải, trống, lỗi, thành công), khớp `style.md`
- [ ] Log phù hợp, không log dữ liệu nhạy cảm, có cách rollback
- [ ] Cập nhật tài liệu bị ảnh hưởng, ghi hạn chế còn lại
