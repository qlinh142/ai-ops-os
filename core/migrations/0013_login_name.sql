-- 0.0.43: tài khoản cá nhân đã dùng để đăng nhập khi kết nối (ví dụ tên Facebook cá nhân sở hữu Page),
-- để người dùng biết kết nối bằng tài khoản nào. Chỉ là tên hiển thị, không phải token.
ALTER TABLE platform_accounts ADD COLUMN login_name TEXT;
