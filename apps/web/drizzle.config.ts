import { defineConfig } from "drizzle-kit";

// Generates SQL migrations from the schema: pnpm --filter @sd/web db:generate --name <what>.
export default defineConfig({
  dialect: "postgresql",
  schema: "./src/server/db/schema.ts",
  out: "./src/server/db/migrations",
});
