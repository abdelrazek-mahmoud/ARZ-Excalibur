// Cross-platform Adobe Premiere CEP Bridge:
// - Windows (win32): Auto-spawns bin/ARZ-Excalibur.exe while Adobe Premiere is open and syncs loopback bridge.
// - macOS (darwin / non-Windows): Never spawns .exe or polls 127.0.0.1:49872; caches host inventory once to user config dir.
(function () {
    var isWindows = (typeof process !== "undefined" && process.platform === "win32");
    var BRIDGE_URL = "http://127.0.0.1:49872";
    var cep = window.__adobe_cep__;
    var hostEnv = { appVersion: "unknown" };
    try {
        if (cep && typeof cep.getHostEnvironment === "function") {
            hostEnv = JSON.parse(cep.getHostEnvironment());
        }
    } catch (_e) {}
    var childProc = null;

    function getMacConfigDir() {
        try {
            if (typeof require !== "function") return null;
            var os = require("os");
            var path = require("path");
            var fs = require("fs");
            var dir = path.join(os.homedir(), "Library", "Application Support", "ARZ-Excalibur");
            fs.mkdirSync(dir, { recursive: true });
            return dir;
        } catch (_e) {
            return null;
        }
    }

    function launchRustEngineIfNeeded() {
        if (!isWindows) return;
        try {
            if (typeof require !== "function") return;
            var path = require("path");
            var cp = require("child_process");
            var htmlFile = decodeURIComponent(window.location.pathname).replace(/^\/([A-Za-z]:)/, "$1");
            var binDir = path.resolve(path.dirname(htmlFile), "..", "bin");
            var exePath = path.join(binDir, "ARZ-Excalibur.exe");

            childProc = cp.spawn(exePath, ["--managed-by-premiere"], {
                cwd: binDir,
                windowsHide: true,
                stdio: "ignore"
            });
            childProc.on("error", function () { childProc = null; });
            childProc.on("exit", function () { childProc = null; });
        } catch (_e) {}
    }

    if (isWindows) {
        window.addEventListener("beforeunload", function () {
            try {
                fetch(BRIDGE_URL + "/shutdown", { method: "POST", keepalive: true });
            } catch (_e) {}
            if (childProc) {
                try { childProc.kill(); } catch (_e) {}
            }
        });
    }

    function evalInPremiere(cmdObj) {
        return new Promise(function (resolve) {
            if (!cep) {
                resolve(JSON.stringify({ ok: false, error: "CEP unavailable" }));
                return;
            }
            var payload = JSON.stringify(cmdObj).replace(/\\/g, "\\\\").replace(/'/g, "\\'");
            cep.evalScript("$.arzExcalibur.dispatch('" + payload + "')", function (res) {
                resolve(res || "{}");
            });
        });
    }

    // macOS / non-Windows path: sync host inventory once to ~/Library/Application Support/ARZ-Excalibur/host_inventory.json
    if (!isWindows) {
        async function syncMacHostInventoryOnce() {
            try {
                var invJson = await evalInPremiere({ action: "get_host_inventory" });
                if (invJson && invJson.indexOf('"ok":true') !== -1 && typeof require === "function") {
                    var dir = getMacConfigDir();
                    if (dir) {
                        var path = require("path");
                        var fs = require("fs");
                        fs.writeFileSync(path.join(dir, "host_inventory.json"), invJson, "utf8");
                    }
                }
            } catch (_e) {}
        }
        setTimeout(syncMacHostInventoryOnce, 400);
        return;
    }

    // Windows path: maintain full Rust engine loopback bridge
    var failedPings = 0;
    var syncedInventory = false;

    async function syncHostInventoryOnce() {
        if (syncedInventory) return;
        syncedInventory = true;
        try {
            var invJson = await evalInPremiere({ action: "get_host_inventory" });
            if (invJson && invJson.indexOf('"ok":true') !== -1) {
                await fetch(BRIDGE_URL + "/host_inventory", {
                    method: "POST",
                    headers: { "Content-Type": "application/json" },
                    body: invJson
                });
            } else {
                syncedInventory = false;
            }
        } catch (_e) {
            syncedInventory = false;
        }
    }

    async function pollLoop() {
        try {
            var resp = await fetch(BRIDGE_URL + "/poll?ver=" + encodeURIComponent(hostEnv.appVersion));
            if (resp.ok) {
                failedPings = 0;
                if (!syncedInventory) {
                    syncHostInventoryOnce();
                }
                var commands = await resp.json();
                for (var i = 0; i < commands.length; i++) {
                    var result = await evalInPremiere(commands[i]);
                    await fetch(BRIDGE_URL + "/result", {
                        method: "POST",
                        body: result
                    });
                }
            }
        } catch (_err) {
            failedPings++;
            syncedInventory = false;
            if (failedPings === 1 || failedPings % 25 === 0) {
                launchRustEngineIfNeeded();
            }
        }
        setTimeout(pollLoop, 120);
    }

    launchRustEngineIfNeeded();
    setTimeout(pollLoop, 300);
})();
