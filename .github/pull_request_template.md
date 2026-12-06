## Thay đổi gì

## Tính năng (FEATURES.md)
Mã: P-___

## Hành vi bị thay đổi hoặc bỏ đi
(Ghi "Không có" nếu không có.)

## Kết quả chạy thật
```
pnpm lint && pnpm typecheck && pnpm test
```

## Checklist (playbook mục V)
- [ ] Đúng tiêu chí nghiệm thu, không thêm ngoài phạm vi V1
- [ ] Không phá ranh giới module, không thêm phụ thuộc thừa
- [ ] Đầu vào được kiểm (zod), xử lý trùng và lỗi ghi
- [ ] Kiểm phiên đăng nhập; không lộ token hay secret
- [ ] State machine và validator có test
- [ ] Timeout, retry trước mốc đăng, không retry sau mốc
- [ ] UI đủ 4 trạng thái, dùng được trên màn hình nhỏ, khớp docs/style.md
- [ ] Log phù hợp, không log dữ liệu nhạy cảm, có cách rollback
- [ ] Cập nhật tài liệu bị ảnh hưởng, ghi hạn chế còn lại
