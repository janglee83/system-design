import react from "@vitejs/plugin-react";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
      // Sub-project 6: `server-only` throws outside a react-server bundle; tests import server modules directly.
      "server-only": fileURLToPath(new URL("./src/test/server-only-stub.ts", import.meta.url)),
    },
  },
  test: {
    environment: "node",
    setupFiles: ["./vitest.setup.ts"],
    testTimeout: 30_000,
    projects: [
      { extends: true, test: { name: "unit", include: ["src/**/*.test.{ts,tsx}", "scripts/**/*.test.ts"], exclude: ["src/**/*.db.test.ts", "**/node_modules/**"] } },
      // Sub-project 6: tests against the compose `db` service; each file gets its own database.
      { extends: true, test: { name: "server-db", include: ["src/**/*.db.test.ts"], hookTimeout: 60_000 } },
    ],
  },
});
