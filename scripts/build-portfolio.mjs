// Generate both representations from the same sibling portfolio working tree.
import { execFileSync } from "node:child_process";
import { readdirSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../../portfolio/", import.meta.url));
execFileSync("npm", ["run", "build"], { cwd: root, stdio: "inherit" });
const require = createRequire(join(root, "package.json"));
const load = require("jiti").createJiti(join(root, "package.json"));
const { projects } = load("./src/data/portfolio.ts");
const { bio, work, socialLinks } = load("./src/data/profile.ts");
const { routePaths } = load("./src/router/paths.ts");
const views = {
  home: { bio, sections: Object.values(routePaths) },
  portfolio: { projects: projects.map(({ name, description, stack, repo, demo }) =>
    ({ name, summary: description, stack, ...(repo && { repo }), ...(demo && { demo }) })) },
  career: { experience: work.map(({ role, company, period }) => ({ role, company, period })) },
  contact: { links: socialLinks.filter(link => ["GitHub", "LinkedIn", "X (Twitter)"].includes(link.label))
    .map(({ label, url }) => ({ label, url })) },
};
for (const [page, data] of Object.entries(views)) {
  writeFileSync(join(process.env.OUT_DIR, page + ".json"), JSON.stringify(data));
}
// Only public build resources have asset routes. HTML always goes through a named page.
function assets(directory, prefix = "") {
  return readdirSync(directory, { withFileTypes: true }).flatMap(entry => {
    const path = prefix + "/" + entry.name;
    if (entry.name.startsWith(".")) return [];
    if (entry.isDirectory()) return assets(join(directory, entry.name), path);
    return entry.isFile() && !entry.name.endsWith(".html") ? [path] : [];
  });
}
writeFileSync(join(process.env.OUT_DIR, "asset-paths.txt"), assets(join(root, "dist")).join("\n"));
