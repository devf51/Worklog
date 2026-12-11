import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  // same-origin: เบราว์เซอร์เรียก /api/* แล้ว Next ส่งต่อให้ backend Rust
  async rewrites() {
    return [{ source: "/api/:path*", destination: `${process.env.BACKEND_URL ?? "http://127.0.0.1:8080"}/api/:path*` }];
  },
};
export default nextConfig;
