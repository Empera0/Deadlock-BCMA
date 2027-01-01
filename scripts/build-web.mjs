// Builds the browser version into dist-web: the app's commands as a program for browsers (web/), then the screens over
// it. Needs Rust with the browser's target: `rustup target add wasm32-unknown-unknown`.
// `npm run build:web`, or with `--screens` to keep the program built before.
import { execFileSync } from "node:child_process";
import { copyFileSync } from "node:fs";
import { join } from "node:path";

const TARGET = "wasm32-unknown-unknown";
const run = (program, ...args) => execFileSync(program, args, { stdio: ["inherit", "pipe", "inherit"], maxBuffer: 1 << 28, encoding: "utf8" });

if (!process.argv.includes("--screens")) {
  run("cargo", "build", "--release", "--target", TARGET, "-p", "web");
  const { target_directory } = JSON.parse(run("cargo", "metadata", "--format-version", "1", "--no-deps"));
  copyFileSync(join(target_directory, TARGET, "release", "web.wasm"), "web/app.wasm");
}
const node = (script, ...args) => execFileSync(process.execPath, [join("node_modules", script), ...args], { stdio: "inherit" });
node("typescript/bin/tsc", "-p", "tsconfig.web.json");
node("vite/bin/vite.js", "build", "--mode", "web");
