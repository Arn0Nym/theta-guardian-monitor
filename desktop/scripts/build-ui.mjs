// Builds desktop/src/index.html from the shared template ../guardian-monitor.html.
// The template stays the single source of the UI (it is also the Claude Artifact version).
// Only the Claude-specific parts are swapped for Tauri calls. Every swap must match exactly once,
// otherwise the build stops, so a template change can never silently break the desktop app.
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const templatePath = resolve(here, "../../guardian-monitor.html");
const outPath = resolve(here, "../src/index.html");
let html = readFileSync(templatePath, "utf8").replace(/\r\n/g, "\n");

function swap(label, from, to) {
  const count = html.split(from).length - 1;
  if (count !== 1) throw new Error(`build-ui: "${label}" matched ${count} times in guardian-monitor.html (expected 1). Update scripts/build-ui.mjs.`);
  html = html.replace(from, () => to);
}

// 1. The Claude app manifest has no meaning outside Claude.
swap("artifact manifest",
  `<script type="application/json" id="claude-artifacts-manifest">{"permissions": ["full-access"]}</script>\n`, "");

// 2. Title of the standalone app.
swap("title", "<title>Guardian Node Monitor</title>", "<title>Theta Guardian Monitor</title>");

// 3. Run the check through the Rust backend: SSH target as separate fields, script over stdin, no shell.
swap("ssh call",
  `    const r = await desktop.childProcess.exec(sshCommand(n), { input: remoteScript(n), timeout: 50000 });`,
  `    const r = await window.__TAURI__.core.invoke("run_check", { target: { host: n.host, port: n.port, key: n.key, jump: n.jump }, script: remoteScript(n), timeoutMs: 50000 }).catch((e) => { throw new Error(String(e)); });`);

// 4. Local process list (tasklist / ps) through the backend, without a shell.
swap("local process check",
  `  const localP = desktop.childProcess.exec(localCmd, { timeout: 15000 }).catch((e) => ({ stdout: "", err: e.message }));`,
  `  const localP = window.__TAURI__.core.invoke("local_processes").then((stdout) => ({ stdout })).catch((e) => ({ stdout: "", err: String(e) }));`);

// 5. Start-up: Tauri instead of claude.use("desktop"). The rest of the UI only checks desktop?.childProcess.
const startFrom = `(async () => {\n  desktop = (await window.claude?.use?.("desktop")`;
const startAt = html.indexOf(startFrom);
const endMark = "\n})();\n</script>";
const endAt = html.indexOf(endMark, startAt);
if (startAt < 0 || endAt < 0 || html.indexOf(startFrom, startAt + 1) >= 0) throw new Error("build-ui: start-up block not found exactly once.");
html = html.slice(0, startAt) + `(async () => {
  const T = window.__TAURI__?.core;
  if (!T) {
    for (const b of ["refresh", "cRefresh", "auto", "mRefresh", "mAuto"]) $(b).disabled = true;
    $("gate").hidden = false; $("gateTitle").textContent = "Desktop runtime not found.";
    $("gateText").textContent = "This file is the UI of the Theta Guardian Monitor desktop app and needs the app around it. Download the installer from the project's Releases page.";
    return;
  }
  desktop = { childProcess: true }; // live checks available; the actual calls go through T.invoke
  platform = await T.invoke("platform").catch(() => "win32");
  home = await T.invoke("home_dir").catch(() => "");
  renderChrome();
  settingsFile = { // same file as the Claude edition: ~/.theta-guardian-monitor/settings.json
    load: () => T.invoke("load_settings").catch((e) => { throw new Error(String(e)); }),
    save: (s) => T.invoke("save_settings", { content: s }).catch((e) => { throw new Error(String(e)); }),
  };
  await loadSettingsFile();
  if (nodes.length) { check(); schedule(); }
  else openSettings("");
  $("refresh").onclick = $("cRefresh").onclick = $("mRefresh").onclick = async () => { await check(); schedule(); };
})();
</script>` + html.slice(endAt + endMark.length);

// 6. A full document with the small reset the Claude viewer used to add around the page.
html = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<style>
:root { color-scheme: light; padding-top: env(safe-area-inset-top, 0px); padding-bottom: env(safe-area-inset-bottom, 0px); }
body { margin: 0; font: 14px system-ui, -apple-system, "Segoe UI", sans-serif; }
img { max-width: 100%; }
[hidden] { display: none !important; }
</style>
</head>
<body>
${html.trim()}
</body>
</html>
`;

mkdirSync(dirname(outPath), { recursive: true });
writeFileSync(outPath, html);
console.log("build-ui: wrote", outPath);
