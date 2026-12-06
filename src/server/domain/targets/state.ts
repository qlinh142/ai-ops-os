import type { Db } from "@/server/db/pool";

/**
 * Vòng đời post_targets (docs/DATABASE_SCHEMA.md). Mọi bước chuyển phải đi qua đây.
 * Quy tắc chống đăng trùng (ADR-V1-05): khi publish_requested_at đã có giá trị,
 * lỗi không rõ dẫn tới needs_review, không bao giờ tự quay lại scheduled.
 */
export const TARGET_STATUSES = ["draft", "scheduled", "publishing", "published", "failed", "needs_review"] as const;
export type TargetStatus = (typeof TARGET_STATUSES)[number];
export type Actor = "user" | "system";

type Rule = { from: TargetStatus; to: TargetStatus; by: Actor };

export const TRANSITIONS: readonly Rule[] = [
  { from: "draft", to: "scheduled", by: "user" },
  { from: "scheduled", to: "draft", by: "user" },
  { from: "scheduled", to: "publishing", by: "system" },
  { from: "publishing", to: "published", by: "system" },
  { from: "publishing", to: "failed", by: "system" },
  { from: "publishing", to: "needs_review", by: "system" },
  { from: "failed", to: "scheduled", by: "user" },
  { from: "needs_review", to: "published", by: "user" },
  { from: "needs_review", to: "scheduled", by: "user" },
];

export function canTransition(from: TargetStatus, to: TargetStatus, by: Actor): boolean {
  return TRANSITIONS.some((r) => r.from === from && r.to === to && r.by === by);
}

/**
 * Lỗi sau mốc publish_requested_at không được dẫn tới failed (vì failed cho phép thử lại),
 * trừ khi nền tảng đã từ chối rõ ràng. Hàm này quyết định kết quả khi adapter báo lỗi.
 */
export function outcomeForError(input: { publishRequested: boolean; definitiveRejection: boolean }): TargetStatus {
  if (!input.publishRequested) return "failed";
  return input.definitiveRejection ? "failed" : "needs_review";
}

export class TransitionError extends Error {
  constructor(
    readonly code: "not_allowed" | "conflict",
    message: string,
  ) {
    super(message);
  }
}

/** Các cột được phép cập nhật cùng bước chuyển. */
const PATCHABLE = new Set([
  "scheduled_at",
  "step",
  "external_upload_id",
  "external_container_id",
  "publish_requested_at",
  "external_post_id",
  "external_url",
  "published_at",
  "last_error_code",
  "last_error_message",
  "locked_at",
  "reviewed_by",
  "review_note",
]);

/**
 * Đổi trạng thái có điều kiện: UPDATE ... WHERE status = from. Đổi 0 dòng nghĩa là
 * trạng thái đã khác (worker khác hoặc người dùng đã thao tác) → TransitionError conflict.
 */
export async function transitionTarget(
  db: Db,
  args: { id: string; from: TargetStatus; to: TargetStatus; by: Actor; patch?: Record<string, unknown> },
): Promise<void> {
  if (!canTransition(args.from, args.to, args.by)) {
    throw new TransitionError("not_allowed", `Không được chuyển ${args.from} → ${args.to} (${args.by}).`);
  }
  const patch = args.patch ?? {};
  const cols = Object.keys(patch);
  for (const c of cols) if (!PATCHABLE.has(c)) throw new Error(`Cột ${c} không được cập nhật qua transitionTarget.`);
  const sets = ["status = $3", ...cols.map((c, i) => `${c} = $${i + 4}`)];
  const res = await db.query(
    `update post_targets set ${sets.join(", ")} where id = $1 and status = $2`,
    [args.id, args.from, args.to, ...cols.map((c) => patch[c])],
  );
  if (res.rowCount !== 1) {
    throw new TransitionError("conflict", "Trạng thái bài đã thay đổi. Tải lại trang để xem trạng thái mới.");
  }
}
