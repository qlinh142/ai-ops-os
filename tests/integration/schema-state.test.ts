import type pg from "pg";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

import { writeAudit } from "@/server/audit";
import { TransitionError, transitionTarget } from "@/server/domain/targets/state";

import { freshDb, seedTarget, TEST_DB_URL, USER_ID } from "./db";

describe.skipIf(!TEST_DB_URL)("schema + state machine trên Postgres thật", () => {
  let p: pg.Pool;
  beforeAll(async () => {
    p = await freshDb();
  });
  afterAll(async () => {
    await p?.end();
  });

  it("không tạo được hai target cùng tài khoản cho một bài (P-030)", async () => {
    const s = await seedTarget(p);
    await expect(
      p.query(`insert into post_targets (post_id, platform_account_id, platform, format) values ($1, $2, 'facebook', 'video')`, [
        s.postId,
        s.accountId,
      ]),
    ).rejects.toThrow(/duplicate key/);
  });

  it("platform của target phải khớp tài khoản", async () => {
    const s = await seedTarget(p, "instagram");
    const other = await seedTarget(p, "threads");
    await expect(
      // tài khoản Threads nhưng ghi platform là instagram
      p.query(`insert into post_targets (post_id, platform_account_id, platform, format) values ($1, $2, 'instagram', 'video')`, [
        s.postId,
        other.accountId,
      ]),
    ).rejects.toThrow(/không khớp/);
  });

  it("YouTube phải có quyền riêng tư trước khi lên lịch (ADR-V1-12)", async () => {
    const s = await seedTarget(p, "youtube");
    await expect(
      transitionTarget(p, { id: s.targetId, from: "draft", to: "scheduled", by: "user", patch: { scheduled_at: new Date() } }),
    ).rejects.toThrow(/youtube_needs_privacy/);
    await p.query(`update post_targets set privacy_status = 'unlisted' where id = $1`, [s.targetId]);
    await transitionTarget(p, { id: s.targetId, from: "draft", to: "scheduled", by: "user", patch: { scheduled_at: new Date() } });
  });

  it("lên lịch bắt buộc có giờ", async () => {
    const s = await seedTarget(p);
    await expect(transitionTarget(p, { id: s.targetId, from: "draft", to: "scheduled", by: "user" })).rejects.toThrow(
      /scheduled_needs_time/,
    );
  });

  it("published bắt buộc có ID hoặc URL bài", async () => {
    const s = await seedTarget(p);
    await transitionTarget(p, { id: s.targetId, from: "draft", to: "scheduled", by: "user", patch: { scheduled_at: new Date() } });
    await transitionTarget(p, { id: s.targetId, from: "scheduled", to: "publishing", by: "system" });
    await expect(transitionTarget(p, { id: s.targetId, from: "publishing", to: "published", by: "system" })).rejects.toThrow(
      /published_needs_id/,
    );
    await transitionTarget(p, {
      id: s.targetId,
      from: "publishing",
      to: "published",
      by: "system",
      patch: { external_post_id: "123", published_at: new Date() },
    });
  });

  it("hai worker cùng nhận một target: chỉ một bên thắng (không đăng trùng)", async () => {
    const s = await seedTarget(p);
    await transitionTarget(p, { id: s.targetId, from: "draft", to: "scheduled", by: "user", patch: { scheduled_at: new Date() } });
    const results = await Promise.allSettled(
      Array.from({ length: 5 }, () =>
        transitionTarget(p, { id: s.targetId, from: "scheduled", to: "publishing", by: "system", patch: { locked_at: new Date() } }),
      ),
    );
    expect(results.filter((r) => r.status === "fulfilled")).toHaveLength(1);
    const rejected = results.filter((r): r is PromiseRejectedResult => r.status === "rejected");
    expect(rejected).toHaveLength(4);
    for (const r of rejected) expect((r.reason as TransitionError).code).toBe("conflict");
  });

  it("từ chối bước chuyển không có trong bảng, kể cả khi dữ liệu cho phép", async () => {
    const s = await seedTarget(p);
    await expect(
      transitionTarget(p, { id: s.targetId, from: "draft", to: "published", by: "system", patch: { external_post_id: "x" } }),
    ).rejects.toMatchObject({ code: "not_allowed" });
  });

  it("không cập nhật được cột ngoài danh sách cho phép", async () => {
    const s = await seedTarget(p);
    await expect(
      transitionTarget(p, {
        id: s.targetId,
        from: "draft",
        to: "scheduled",
        by: "user",
        patch: { scheduled_at: new Date(), "status = 'published', caption": "x" },
      }),
    ).rejects.toThrow(/không được cập nhật/);
  });

  it("audit_log chỉ ghi thêm: sửa, xóa, truncate đều bị chặn", async () => {
    await writeAudit(p, { actor: "user", actorId: USER_ID, action: "test", entityType: "video", entityId: null });
    await expect(p.query("update audit_log set action = 'x'")).rejects.toThrow(/chỉ được ghi thêm/);
    await expect(p.query("delete from audit_log")).rejects.toThrow(/chỉ được ghi thêm/);
    await expect(p.query("truncate audit_log")).rejects.toThrow(/chỉ được ghi thêm/);
  });

  it("chỉ nhận video MP4", async () => {
    await expect(
      p.query(
        `insert into videos (file_name, storage_path, size_bytes, mime_type, created_by) values ('a.mov', 'x.mov', 1, 'video/quicktime', $1)`,
        [USER_ID],
      ),
    ).rejects.toThrow(/mime_type/);
  });
});
