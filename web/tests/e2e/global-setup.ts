import { execFileSync } from "node:child_process";

export default function globalSetup() {
  execFileSync("cargo", ["run", "-q", "--manifest-path", "../backend/Cargo.toml", "--bin", "seed_e2e"], {
    env: { ...process.env, DATABASE_URL: "postgres://worklog@127.0.0.1:5433/worklog_e2e" },
    stdio: "inherit",
  });
}
