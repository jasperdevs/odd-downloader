import { readdir, rm } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const docsDir = path.resolve(scriptDir, "../../docs");
// Those two are written for people who read the repository, and not made by the site.
const keepNames = new Set([".nojekyll", "COMMANDS.md", "FEATURES.md"]);

for (const entry of await readdir(docsDir, { withFileTypes: true })) {
  if (entry.isFile() && keepNames.has(entry.name)) {
    continue;
  }

  await rm(path.join(docsDir, entry.name), { recursive: true, force: true });
}
