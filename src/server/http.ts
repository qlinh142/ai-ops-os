import { NextResponse } from "next/server";
import { ZodError } from "zod";

/** Lỗi có chủ đích, trả về client với thông báo tiếng Việt. */
export class HttpError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
  ) {
    super(message);
  }
}

export function jsonError(error: unknown): NextResponse {
  if (error instanceof HttpError) {
    return NextResponse.json({ error: { code: error.code, message: error.message } }, { status: error.status });
  }
  if (error instanceof ZodError) {
    return NextResponse.json(
      {
        error: {
          code: "invalid_input",
          message: "Dữ liệu gửi lên không hợp lệ.",
          issues: error.issues.map((i) => ({ path: i.path.join("."), message: i.message })),
        },
      },
      { status: 400 },
    );
  }
  console.error("[api] lỗi không mong đợi", error instanceof Error ? error.message : error);
  return NextResponse.json(
    { error: { code: "internal", message: "Có lỗi phía máy chủ. Thử lại sau ít phút." } },
    { status: 500 },
  );
}
