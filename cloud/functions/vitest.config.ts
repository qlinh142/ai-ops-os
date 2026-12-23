// Cấu hình riêng cho hàm cloud: có file này thì vitest không đi lên thư mục cha và đọc nhầm
// vitest.config.ts của phần mềm chính (nó cần gói không cài ở đây, làm trien-khai.sh dừng ở bước test).
import { defineConfig } from "vitest/config";

export default defineConfig({ test: { include: ["src/**/*.test.ts"] } });
