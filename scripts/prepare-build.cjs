const { spawnSync } = require("node:child_process");

for (const [command, args] of [
  ["cargo", ["build", "--release", "-p", "promptctl"]],
  [process.platform === "win32" ? "npm.cmd" : "npm", ["--prefix", "ui", "run", "build"]],
]) {
  const result = spawnSync(command, args, { stdio: "inherit", shell: process.platform === "win32" });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}
