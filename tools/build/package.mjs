// Builds the installers of this system from a clean checkout: node tools/build/package.mjs [tauri options]
import { execFileSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const win = process.platform === "win32";
const run = (cmd, args, cwd = root) => {
  console.log(`> ${cmd} ${args.join(" ")}`);
  execFileSync(cmd, args, { cwd, stdio: "inherit", shell: win });
};
if (win) process.env.CL = `/FI"${join(root, "tools", "build", "msvc.h")}" ${process.env.CL ?? ""}`;
run("npm", ["ci", "--no-audit", "--no-fund"], join(root, "desktop/ui"));
run("cargo", ["build", "--release", "--locked", "-p", "zse-worker"]);
run("node", ["tools/build/fetch.mjs"]);
run(join(root, "desktop/ui/node_modules/.bin/tauri"), ["build", ...process.argv.slice(2)], join(root, "desktop"));
