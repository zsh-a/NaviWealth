import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export const root = fileURLToPath(new URL("../../../", import.meta.url));
const database = "apps/nsh-client/src/infrastructure/database/schema/";
export const schema = [
  database + "system.sql",
  "crates/navi-health/src/schema.sql",
  "crates/navi-finance/src/schema.sql",
  "apps/nsh-client/src/features/assistant/persistence/schema.sql",
  database + "extensions.sql",
]
  .map((path) => readFileSync(root + path, "utf8"))
  .join("\n");
