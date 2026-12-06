import { S3Client } from "@aws-sdk/client-s3";
import { describe, expect, it } from "vitest";

import { S3VideoStorage } from "@/server/storage/s3";

// Ký URL không cần mạng: kiểm định dạng và ràng buộc, không gọi bucket thật.
const storage = new S3VideoStorage(
  new S3Client({
    region: "auto",
    endpoint: "https://example-account.r2.cloudflarestorage.com",
    credentials: { accessKeyId: "AKIA_TEST", secretAccessKey: "secret_test" },
  }),
  "videos",
);

describe("S3VideoStorage presign", () => {
  it("URL PUT ràng buộc Content-Type và độ dài vào chữ ký, hết hạn sau 15 phút", async () => {
    const url = new URL(await storage.presignPut("videos/2026/12/a.mp4", "video/mp4", 1234));
    expect(url.hostname).toContain("r2.cloudflarestorage.com");
    expect(url.searchParams.get("X-Amz-Expires")).toBe("900");
    const signed = url.searchParams.get("X-Amz-SignedHeaders") ?? "";
    expect(signed).toContain("content-length");
    expect(signed).toContain("content-type");
  });
  it("URL GET hết hạn đúng TTL yêu cầu", async () => {
    const url = new URL(await storage.presignGet("videos/2026/12/a.mp4", 3600));
    expect(url.searchParams.get("X-Amz-Expires")).toBe("3600");
    expect(url.pathname).toContain("a.mp4");
  });
});
