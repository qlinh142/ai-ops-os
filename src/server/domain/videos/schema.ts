import { z } from "zod";

/** Yêu cầu tạo upload. Thời lượng và kích thước do trình duyệt đọc: chỉ dùng làm gợi ý tương thích. */
export const createUploadInput = z.object({
  fileName: z
    .string()
    .trim()
    .min(1)
    .max(255)
    .refine((n) => n.toLowerCase().endsWith(".mp4"), "V1 chỉ nhận file .mp4"),
  sizeBytes: z.number().int().positive(),
  mimeType: z.literal("video/mp4", { message: "V1 chỉ nhận video MP4" }),
  durationMs: z.number().int().positive().max(12 * 3600 * 1000).nullable(),
  width: z.number().int().positive().max(16384).nullable(),
  height: z.number().int().positive().max(16384).nullable(),
  withThumbnail: z.boolean().default(true),
  /** Đường dẫn tương đối trong thư mục kho trên máy và thời điểm sửa file (ADR-V1-16). */
  sourcePath: z.string().trim().min(1).max(1024).refine((p) => !p.split("/").includes(".."), "Đường dẫn không hợp lệ"),
  sourceModifiedAt: z.iso.datetime(),
});
export type CreateUploadInput = z.infer<typeof createUploadInput>;

export const completeUploadInput = z.object({ thumbnailUploaded: z.boolean().default(false) });

export const updateVideoInput = z.object({
  status: z.literal("archived").optional(),
  note: z.string().max(2000).nullable().optional(),
});
