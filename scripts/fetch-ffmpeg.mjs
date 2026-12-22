#!/usr/bin/env node
// Downloads static ffmpeg/ffprobe sidecars for the current (or target) Rust triple
// into packages/desktop/binaries/. Binaries are gitignored; run before
// `dx bundle --desktop --package desktop`.
import { spawnSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gunzipSync } from "node:zlib";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const binariesDir = join(root, "packages", "desktop", "binaries");
const force = process.argv.includes("--force");
const requestedTarget = process.argv
  .find((arg) => arg.startsWith("--target="))
  ?.slice(9);

function hostTriple() {
  const rustc = spawnSync("rustc", ["-vV"], { encoding: "utf8" });
  if (rustc.status !== 0)
    throw new Error("rustc is required to detect the target triple");
  return rustc.stdout.match(/^host: (.+)$/m)?.[1]?.trim();
}

const target = requestedTarget || process.env.TAURI_TARGET || hostTriple();
if (!target) throw new Error("Unable to determine Rust target triple");

const exeSuffix = target.includes("windows") ? ".exe" : "";
const outputFfmpeg = join(binariesDir, `ffmpeg-${target}${exeSuffix}`);
const outputFfprobe = join(binariesDir, `ffprobe-${target}${exeSuffix}`);
if (!force && existsSync(outputFfmpeg) && existsSync(outputFfprobe)) {
  console.log(`Sidecars already present for ${target}`);
  process.exit(0);
}

function run(command, args, options = {}) {
  const result = spawnSync(command, args, { stdio: "inherit", ...options });
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(" ")} exited with ${result.status}`);
  }
}

async function download(url, destination) {
  console.log(`Downloading ${url}`);
  const response = await fetch(url, { redirect: "follow" });
  if (!response.ok) {
    throw new Error(`Download failed (${response.status}): ${url}`);
  }
  const data = new Uint8Array(await response.arrayBuffer());
  writeFileSync(destination, data);
}

function findFile(dir, fileName) {
  const stack = [dir];
  while (stack.length) {
    const current = stack.pop();
    let entries;
    try {
      entries = readdirSync(current, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const full = join(current, entry.name);
      if (entry.isDirectory()) stack.push(full);
      else if (entry.isFile() && entry.name === fileName) return full;
    }
  }
  throw new Error(`Could not find ${fileName} in archive`);
}

function extract(archive, dest) {
  run("tar", ["-xf", archive, "-C", dest]);
}

function install(source, destination) {
  mkdirSync(binariesDir, { recursive: true });
  const bytes = statSync(source);
  if (bytes.size < 1024 * 1024) {
    throw new Error(`Downloaded binary looks too small: ${source}`);
  }
  copyFileSync(source, destination);
  if (process.platform !== "win32") {
    chmodSync(destination, 0o755);
  }
  console.log(
    `Installed ${destination} (${Math.round(bytes.size / 1024 / 1024)} MB)`,
  );
}

const workdir = mkdtempSync(join(tmpdir(), "story-creator-ffmpeg-"));

async function fetchBtbN(targetTriple) {
  const base = "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest";
  const isLinux = targetTriple.includes("linux");
  const isWindows = targetTriple.includes("windows");
  const isArm = targetTriple.startsWith("aarch64");
  if (!isLinux && !isWindows) {
    throw new Error(`Unsupported BtbN target: ${targetTriple}`);
  }
  const platform = isLinux ? "linux" : "win";
  const arch = isArm ? "arm64" : "64";
  const ext = isLinux ? "tar.xz" : "zip";
  const asset = `ffmpeg-n9.1-latest-${platform}${arch}-gpl-9.1.${ext}`;
  const archive = join(workdir, asset);
  await download(`${base}/${asset}`, archive);
  const extracted = join(workdir, "extracted");
  mkdirSync(extracted, { recursive: true });
  extract(archive, extracted);
  const binName = exeSuffix;
  install(findFile(extracted, `ffmpeg${binName}`), outputFfmpeg);
  install(findFile(extracted, `ffprobe${binName}`), outputFfprobe);
}

async function fetchAppleStatic(targetTriple) {
  const arch = targetTriple.startsWith("aarch64") ? "arm64" : "x64";
  const base =
    "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1";
  for (const tool of ["ffmpeg", "ffprobe"]) {
    const url = `${base}/${tool}-darwin-${arch}.gz`;
    console.log(`Downloading ${url}`);
    const response = await fetch(url, { redirect: "follow" });
    if (!response.ok) {
      throw new Error(`Download failed (${response.status}): ${url}`);
    }
    const binary = gunzipSync(new Uint8Array(await response.arrayBuffer()));
    const staged = join(workdir, tool);
    writeFileSync(staged, binary);
    install(staged, tool === "ffmpeg" ? outputFfmpeg : outputFfprobe);
  }
}

try {
  if (target.includes("apple-darwin")) {
    await fetchAppleStatic(target);
  } else {
    await fetchBtbN(target);
  }
} finally {
  rmSync(workdir, { recursive: true, force: true });
}
