// Fetches what a build needs and git does not hold: ONNX Runtime. Also places the worker where the installer expects it.
// Usage: node tools/build/fetch.mjs     (repeatable; files with the right checksum are kept)
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const sha = (p) => createHash("sha256").update(readFileSync(p)).digest("hex");

async function get(url, to, want) {
  if (existsSync(to) && sha(to) === want) return;
  mkdirSync(dirname(to), { recursive: true });
  for (let n = 1; ; n++) {
    try {
      // curl is part of Windows 10, Linux and macOS and respects proxies.
      execFileSync("curl", ["-fsSL", "--retry", "3", "-o", `${to}.part`, url], { stdio: "inherit" });
      if (sha(`${to}.part`) !== want) throw new Error(`zła suma kontrolna: ${url}`);
      break;
    } catch (e) {
      rmSync(`${to}.part`, { force: true });
      if (n === 3) throw e;
    }
  }
  renameSync(`${to}.part`, to);
  console.log("pobrano", to.slice(root.length + 1));
}

// Windows: the DirectML build works with every DirectX 12 card (NVIDIA, AMD, Intel) and needs no CUDA.
const ort = {
  win32: {
    url: "https://files.pythonhosted.org/packages/88/ea/33814eb0ec96775eda4c1d30b0d86e91d7d2cd0d84c66d3915aef0e06fa3/onnxruntime_directml-1.24.4-cp312-cp312-win_amd64.whl",
    sha256: "f2ecb68b7b7b259d2ef3112ae760149f9b5a1e7c0fbb73d539da6250a648a614", file: "ort.zip",
    take: { "onnxruntime/capi/onnxruntime.dll": "onnxruntime.dll", "onnxruntime/capi/DirectML.dll": "DirectML.dll" },
  },
  linux: {
    url: "https://github.com/microsoft/onnxruntime/releases/download/v1.31.1/onnxruntime-linux-x64-1.31.1.tgz",
    sha256: "c849e36a1ef3e22d4ff217b9d1ce4a3cf5b9467b975610913ae959ad5b16bdc9", file: "ort.tgz",
    take: { "onnxruntime-linux-x64-1.31.1/lib/libonnxruntime.so.1.31.1": "libonnxruntime.so" },
  },
}[process.platform];
if (!ort) throw new Error(`brak ONNX Runtime dla systemu ${process.platform}`);
const cache = join(root, "target/fetch");
const out = join(root, "target/runtime");
await get(ort.url, join(cache, ort.file), ort.sha256);
if (Object.values(ort.take).some((f) => !existsSync(join(out, f)))) {
  const tmp = join(cache, "x");
  rmSync(tmp, { recursive: true, force: true });
  mkdirSync(tmp, { recursive: true });
  mkdirSync(out, { recursive: true });
  // On Windows this must be the system's bsdtar, which also opens zip files; GNU tar from Git does not.
  const tar = process.platform === "win32" ? join(process.env.SystemRoot, "System32", "tar.exe") : "tar";
  execFileSync(tar, ["-xf", join(cache, ort.file), "-C", tmp], { stdio: "inherit" });
  for (const [from, to] of Object.entries(ort.take)) copyFileSync(join(tmp, from), join(out, to));
  rmSync(tmp, { recursive: true, force: true });
}

// The worker next to the application: `cargo build --release -p zse-worker` must have run before.
const exe = process.platform === "win32" ? ".exe" : "";
const worker = join(root, "target/release", `zse-worker${exe}`);
if (existsSync(worker)) {
  const triple = process.platform === "win32" ? "x86_64-pc-windows-msvc" : "x86_64-unknown-linux-gnu";
  const dir = join(root, "desktop/src-tauri/binaries");
  mkdirSync(dir, { recursive: true });
  copyFileSync(worker, join(dir, `zse-worker-${triple}${exe}`));
}
writeFileSync(join(out, "README.txt"), "ONNX Runtime (MIT), Microsoft. DirectML.dll: Microsoft DirectX Software License.\n");
console.log("gotowe");
