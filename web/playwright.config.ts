import { defineConfig } from "@playwright/test";

const DATABASE_URL = "postgres://worklog@127.0.0.1:5433/worklog_e2e";
const backendEnv = {
  DATABASE_URL,
  APP_ORIGIN: "http://localhost:3000",
  COOKIE_SECURE: "false",
  BIND_ADDR: "127.0.0.1:8080",
};

export default defineConfig({
  testDir: "tests/e2e",
  workers: 1,
  globalSetup: "./tests/e2e/global-setup.ts",
  use: { baseURL: "http://localhost:3000", locale: "th-TH" },
  webServer: [
    {
      command: "cargo run --manifest-path ../backend/Cargo.toml",
      env: backendEnv,
      url: "http://127.0.0.1:8080/api/health",
      reuseExistingServer: true,
      timeout: 300_000,
    },
    {
      command: "npm run dev",
      env: { BACKEND_URL: "http://127.0.0.1:8080", APP_ORIGIN: "http://localhost:3000" },
      url: "http://localhost:3000/login",
      reuseExistingServer: true,
      timeout: 120_000,
    },
  ],
});
