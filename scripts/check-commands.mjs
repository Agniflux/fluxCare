// Release gate: every IPC command must appear in all three places (build.rs,
// lib.rs generate_handler!, capabilities/default.json), and the capability may
// grant nothing else. Also checks that the JS side only calls listed commands.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const read = (p) => readFileSync(join(root, p), "utf8");

const build = read("src-tauri/build.rs");
const inBuild = new Set([...build.slice(build.indexOf("COMMANDS"), build.indexOf("];")).matchAll(/"([a-z_]+)"/g)].map((m) => m[1]));

const lib = read("src-tauri/src/lib.rs");
const handler = lib.slice(lib.indexOf("generate_handler!["), lib.indexOf("])", lib.indexOf("generate_handler![")));
const inLib = new Set([...handler.matchAll(/::([a-z_]+),/g)].map((m) => m[1]));

const caps = JSON.parse(read("src-tauri/capabilities/default.json"));
const extra = caps.permissions.filter((p) => p !== "core:default" && !p.startsWith("allow-"));
const inCaps = new Set(caps.permissions.filter((p) => p.startsWith("allow-")).map((p) => p.slice(6).replaceAll("-", "_")));

const problems = [];
const same = (name, a, b) => {
  for (const c of a) if (!b.has(c)) problems.push(`${c} is in ${name[0]} but not in ${name[1]}`);
};
same(["build.rs", "lib.rs"], inBuild, inLib);
same(["lib.rs", "build.rs"], inLib, inBuild);
same(["build.rs", "capabilities"], inBuild, inCaps);
same(["capabilities", "build.rs"], inCaps, inBuild);
if (extra.length) problems.push(`capabilities grant more than commands: ${extra.join(", ")}`);

// Every command the JS calls must exist.
const used = new Set();
const ipc = read("src/scripts/ipc.js");
for (const m of ipc.matchAll(/call\("([a-z_]+)"/g)) used.add(m[1]);
for (const c of used) if (!inBuild.has(c)) problems.push(`ipc.js calls ${c}, which is not a command`);

if (problems.length) {
  console.error(`Command check failed:\n- ${problems.join("\n- ")}`);
  process.exit(1);
}
console.log(`Command check passed (${inBuild.size} commands, all three lists agree).`);
