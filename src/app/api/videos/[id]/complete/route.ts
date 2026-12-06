import { NextResponse } from "next/server";
import { z } from "zod";

import { requireUser } from "@/server/auth/session";
import { videoDeps } from "@/server/deps";
import { completeUploadInput } from "@/server/domain/videos/schema";
import { completeUpload } from "@/server/domain/videos/service";
import { jsonError } from "@/server/http";

export async function POST(request: Request, { params }: { params: Promise<{ id: string }> }) {
  try {
    const user = await requireUser();
    const id = z.uuid().parse((await params).id);
    const input = completeUploadInput.parse(await request.json().catch(() => ({})));
    return NextResponse.json({ video: await completeUpload(videoDeps(), user.id, id, input.thumbnailUploaded) });
  } catch (error) {
    return jsonError(error);
  }
}
