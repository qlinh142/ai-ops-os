import { NextResponse } from "next/server";
import { z } from "zod";

import { requireUser } from "@/server/auth/session";
import { videoDeps } from "@/server/deps";
import { updateVideoInput } from "@/server/domain/videos/schema";
import { updateVideo } from "@/server/domain/videos/service";
import { jsonError } from "@/server/http";

export async function PATCH(request: Request, { params }: { params: Promise<{ id: string }> }) {
  try {
    const user = await requireUser();
    const id = z.uuid().parse((await params).id);
    const patch = updateVideoInput.parse(await request.json());
    return NextResponse.json({ video: await updateVideo(videoDeps(), user.id, id, patch) });
  } catch (error) {
    return jsonError(error);
  }
}
