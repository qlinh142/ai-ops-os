import "server-only";

import { pool } from "@/server/db/pool";
import type { VideoDeps } from "@/server/domain/videos/service";
import { serverEnv } from "@/server/env";
import { videoStorage } from "@/server/storage/s3";

export function videoDeps(): VideoDeps {
  const env = serverEnv();
  return {
    db: pool(),
    storage: videoStorage(),
    maxVideoBytes: env.MAX_VIDEO_BYTES,
    signedUrlTtlSeconds: env.STORAGE_SIGNED_URL_TTL_SECONDS,
  };
}
