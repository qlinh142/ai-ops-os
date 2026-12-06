import { NextResponse } from "next/server";

import { requireUser } from "@/server/auth/session";
import { videoDeps } from "@/server/deps";
import { createUploadInput } from "@/server/domain/videos/schema";
import { createUpload, listVideos } from "@/server/domain/videos/service";
import { jsonError } from "@/server/http";

export async function GET(request: Request) {
  try {
    await requireUser();
    const includeArchived = new URL(request.url).searchParams.get("archived") === "1";
    return NextResponse.json({ videos: await listVideos(videoDeps(), { includeArchived }) });
  } catch (error) {
    return jsonError(error);
  }
}

export async function POST(request: Request) {
  try {
    const user = await requireUser();
    const input = createUploadInput.parse(await request.json());
    return NextResponse.json(await createUpload(videoDeps(), user.id, input), { status: 201 });
  } catch (error) {
    return jsonError(error);
  }
}
