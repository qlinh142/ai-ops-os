import type { Db } from "@/server/db/pool";

export type AuditEntry = {
  actor: "user" | "system";
  actorId: string | null;
  action: string;
  entityType: string;
  entityId: string | null;
  before?: unknown;
  after?: unknown;
  reason?: string;
};

/** Ghi một dòng audit. Bảng audit_log chỉ cho ghi thêm (trigger chặn sửa/xóa). */
export async function writeAudit(db: Db, e: AuditEntry): Promise<void> {
  await db.query(
    `insert into audit_log (actor, actor_id, action, entity_type, entity_id, before, after, reason)
     values ($1, $2, $3, $4, $5, $6, $7, $8)`,
    [
      e.actor,
      e.actorId,
      e.action,
      e.entityType,
      e.entityId,
      e.before === undefined ? null : JSON.stringify(e.before),
      e.after === undefined ? null : JSON.stringify(e.after),
      e.reason ?? null,
    ],
  );
}
