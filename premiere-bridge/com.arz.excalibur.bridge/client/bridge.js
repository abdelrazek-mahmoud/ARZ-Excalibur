// Cross-platform Adobe Premiere CEP Bridge (v1.0.1):
// - Windows (win32): Auto-spawns bin/ARZ-Excalibur.exe while Adobe Premiere is open and syncs loopback bridge.
// - macOS (darwin / non-Windows): Never spawns .exe or polls 127.0.0.1:49872; caches host inventory once to user config dir.
(function () {
    "use strict";

    function getNodeRequire() {
        if (typeof window !== "undefined" && typeof window.require === "function") return window.require;
        if (typeof window !== "undefined" && window.cep_node && typeof window.cep_node.require === "function") return window.cep_node.require;
        if (typeof require === "function") return require;
        return null;
    }

    function getNodeProcess() {
        if (typeof window !== "undefined" && window.process && typeof window.process === "object") return window.process;
        if (typeof window !== "undefined" && window.cep_node && window.cep_node.process && typeof window.cep_node.process === "object") return window.cep_node.process;
        if (typeof process !== "undefined" && process && typeof process === "object") return process;
        return null;
    }

    function detectIsWindows() {
        var proc = getNodeProcess();
        if (proc && typeof proc.platform === "string" && proc.platform.length > 0) {
            return proc.platform === "win32";
        }
        var nav = (typeof window !== "undefined" && window.navigator) ? window.navigator : (typeof navigator !== "undefined" ? navigator : null);
        if (nav) {
            var plat = String(nav.platform || "");
            var ua = String(nav.userAgent || "");
            if (/Mac/i.test(plat) || /Macintosh|Mac OS X/i.test(ua)) return false;
            if (/Win/i.test(plat) || /Windows/i.test(ua)) return true;
        }
        return false;
    }

    var isWindows = detectIsWindows();
    var BRIDGE_URL = "http://127.0.0.1:49872";
    var cep = window.__adobe_cep__;
    var hostEnv = { appVersion: "unknown" };
    try {
        if (cep && typeof cep.getHostEnvironment === "function") {
            hostEnv = JSON.parse(cep.getHostEnvironment());
        }
    } catch (_e) {}
    var childProc = null;

    function mkdirpSync(fsMod, pathMod, targetDir) {
        if (!targetDir) return false;
        try {
            if (fsMod.existsSync(targetDir)) return true;
            fsMod.mkdirSync(targetDir, { recursive: true });
            return true;
        } catch (_e) {
            try {
                var parent = pathMod.dirname(targetDir);
                if (parent && parent !== targetDir && !fsMod.existsSync(parent)) {
                    mkdirpSync(fsMod, pathMod, parent);
                }
                if (!fsMod.existsSync(targetDir)) {
                    fsMod.mkdirSync(targetDir);
                }
                return true;
            } catch (_e2) {
                return false;
            }
        }
    }

    function getMacConfigDir() {
        try {
            var req = getNodeRequire();
            if (typeof req !== "function") return null;
            var os = req("os");
            var path = req("path");
            var fs = req("fs");
            var dir = path.join(os.homedir(), "Library", "Application Support", "ARZ-Excalibur");
            if (!mkdirpSync(fs, path, dir)) return null;
            return dir;
        } catch (_e) {
            return null;
        }
    }

    function resolveHostJsxPath() {
        if (cep && typeof cep.getSystemPath === "function") {
            try {
                var extRoot = cep.getSystemPath("extension");
                if (extRoot) {
                    return String(extRoot).replace(/\\/g, "/").replace(/\/+$/, "") + "/host/arz_premiere.jsx";
                }
            } catch (_e0) {}
        }
        try {
            var req = getNodeRequire();
            if (window.location && window.location.pathname) {
                var htmlFile = decodeURIComponent(window.location.pathname).replace(/^\/([A-Za-z]:)/, "$1");
                if (typeof req === "function") {
                    var path = req("path");
                    return path.resolve(path.dirname(htmlFile), "..", "host", "arz_premiere.jsx").replace(/\\/g, "/");
                }
                var norm = htmlFile.replace(/\\/g, "/");
                var idx = norm.lastIndexOf("/client/");
                if (idx !== -1) return norm.slice(0, idx) + "/host/arz_premiere.jsx";
            }
        } catch (_e1) {}
        return null;
    }

    function launchRustEngineIfNeeded() {
        if (!isWindows) return;
        try {
            var req = getNodeRequire();
            if (typeof req !== "function") return;
            var path = req("path");
            var cp = req("child_process");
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
            if (!cep || typeof cep.evalScript !== "function") {
                resolve(JSON.stringify({ ok: false, error: "CEP unavailable" }));
                return;
            }
            var payload = JSON.stringify(cmdObj).replace(/\\/g, "\\\\").replace(/'/g, "\\'");
            var jsxPath = resolveHostJsxPath();
            var escapedJsxPath = jsxPath ? jsxPath.replace(/\\/g, "/").replace(/'/g, "\\'") : "";
            var script =
                "(function(){" +
                "if(typeof $==='undefined'||!$.arzExcalibur){" +
                (escapedJsxPath ? "try{$.evalFile(new File('" + escapedJsxPath + "'));}catch(_e){}" : "") +
                "}" +
                "if(typeof $!=='undefined'&&$.arzExcalibur&&$.arzExcalibur.dispatch){" +
                "return $.arzExcalibur.dispatch('" + payload + "');" +
                "}" +
                "return JSON.stringify({ok:false,error:'ExtendScript host not loaded'});" +
                "})()";
            cep.evalScript(script, function (res) {
                resolve(res || "{}");
            });
        });
    }

    // macOS / non-Windows path: sync host inventory once to ~/Library/Application Support/ARZ-Excalibur/host_inventory.json
    if (!isWindows) {
        async function syncMacHostInventoryOnce() {
            try {
                var invJson = await evalInPremiere({ action: "get_host_inventory" });
                var req = getNodeRequire();
                if (invJson && invJson.indexOf('"ok":true') !== -1 && typeof req === "function") {
                    var dir = getMacConfigDir();
                    if (dir) {
                        var path = req("path");
                        var fs = req("fs");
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
