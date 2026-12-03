// Copies third-party frontend assets out of node_modules into src/assets so the
// app is fully offline and never loads fonts or icons from a CDN.
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const nm = join(root, "node_modules");
const assets = join(root, "src", "assets");

// Lucide icons used by the sidebar and UI. Add a name here to vendor another.
const ICONS = [
  "layout-dashboard",
  "sparkles",
  "shield-check",
  "rocket",
  "package-x",
  "hard-drive",
  "activity",
  "wrench",
  "settings",
  "info",
  "check",
  "circle-alert",
  "triangle-alert",
  "x",
];

function copy(from, to) {
  if (!existsSync(from)) {
    throw new Error(`Missing source file: ${from}. Run "npm install" first.`);
  }
  mkdirSync(dirname(to), { recursive: true });
  copyFileSync(from, to);
  console.log(`vendored ${to.replace(root, ".")}`);
}

const inter = join(nm, "@fontsource-variable", "inter");
copy(
  join(inter, "files", "inter-latin-wght-normal.woff2"),
  join(assets, "fonts", "inter-latin-wght-normal.woff2"),
);
copy(join(inter, "LICENSE"), join(assets, "fonts", "LICENSE-Inter-OFL.txt"));

const lucide = join(nm, "lucide-static");
for (const name of ICONS) {
  copy(join(lucide, "icons", `${name}.svg`), join(assets, "icons", `${name}.svg`));
}
copy(join(lucide, "LICENSE"), join(assets, "icons", "LICENSE-Lucide.txt"));
