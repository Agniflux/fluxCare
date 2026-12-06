// "npm run build" for the frontend. There is no bundler: the files in src/ ship as-is.
// This script fails if the frontend breaks a project rule or references a missing file.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, extname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const src = join(root, "src");
const problems = [];

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    return statSync(full).isDirectory() ? walk(full) : [full];
  });
}

const rel = (file) => relative(root, file).replaceAll("\\", "/");
const files = walk(src);

// 1. Entry point and CSP.
const indexPath = join(src, "index.html");
if (!existsSync(indexPath)) problems.push("src/index.html is missing");
else {
  const html = readFileSync(indexPath, "utf8");
  if (!/http-equiv="Content-Security-Policy"/.test(html)) problems.push("index.html has no Content-Security-Policy meta tag");
  if (/unsafe-eval/.test(html)) problems.push("index.html CSP must not allow unsafe-eval");
}

// 2. Forbidden frameworks and remote resources in source files.
const FRAMEWORKS = /from\s+["'](react|react-dom|vue|@angular\/[^"']+|svelte|solid-js|next)(\/[^"']*)?["']/;
const REMOTE = /(?:src|href|url\(|import\s.*from\s*)\s*=?\s*["']?https?:\/\//;
for (const file of files.filter((f) => [".js", ".css", ".html"].includes(extname(f)))) {
  const text = readFileSync(file, "utf8");
  if (FRAMEWORKS.test(text)) problems.push(`${rel(file)} imports a forbidden frontend framework`);
  if (REMOTE.test(text)) problems.push(`${rel(file)} references a remote http(s) resource`);
  if (/\.innerHTML\s*=|insertAdjacentHTML|document\.write/.test(text)) {
    problems.push(`${rel(file)} writes raw HTML; use textContent / DOM builders`);
  }
}

// 3. Responsive classes are mobile first: base classes are for the smallest
//    window and min-[...] variants add wider layouts. max-[...] variants are not used.
for (const file of files.filter((f) => [".js", ".html"].includes(extname(f)))) {
  const text = readFileSync(file, "utf8");
  for (const match of text.matchAll(/\bmax-(?:sm|md|lg|xl|2xl|\[[^\]]+\]):[\w[\]\-/.%()]+/g)) {
    problems.push(`${rel(file)} uses desktop-first class ${match[0]}; write the narrow style as the base and add min-[...]: for wider windows`);
  }
}

// 4. Relative ES module imports must resolve.
for (const file of files.filter((f) => extname(f) === ".js")) {
  const text = readFileSync(file, "utf8");
  for (const match of text.matchAll(/(?:from|import)\s*["'](\.{1,2}\/[^"']+)["']/g)) {
    if (!existsSync(resolve(dirname(file), match[1]))) problems.push(`${rel(file)} imports missing file ${match[1]}`);
  }
}

// 5. Files referenced from index.html must exist.
if (existsSync(indexPath)) {
  const html = readFileSync(indexPath, "utf8");
  for (const match of html.matchAll(/(?:src|href)="((?!#|https?:)[^"]+)"/g)) {
    if (!existsSync(join(src, match[1]))) problems.push(`index.html references missing file ${match[1]}`);
  }
}

if (problems.length > 0) {
  console.error("Frontend check failed:\n- " + problems.join("\n- "));
  process.exit(1);
}
console.log(`Frontend check passed (${files.length} files in src/).`);
