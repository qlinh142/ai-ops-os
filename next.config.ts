import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  // Server-only packages stay out of client bundles.
  serverExternalPackages: ["pg"],
  poweredByHeader: false,
};

export default nextConfig;
