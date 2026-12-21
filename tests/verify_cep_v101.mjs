#!/usr/bin/env node
// Permanent Cross-Platform Regression & ZXP Audit Suite for ARZ-Excalibur v1.0.1
// Verifies:
//   1. macOS cep_node.require isolated mode (no window.require, no localhost engine)
//   2. macOS zero-Node localStorage-only & in-memory fallback mode
//   3. ExtendScript host/arz_premiere.jsx smart clip auto-targeting (0 selected clips -> V1 under playhead)
//   4. Real Headless Browser DOM E2E verification on panel_v101.html & commandbar_v101.html
//   5. Signed ZXP (dist/ARZ-Excalibur-v1.0.1.zxp) structural, manifest & string compliance audit

import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import vm from "node:vm";
import http from "node:http";
import zlib from "node:zlib";
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const REPO_ROOT = path.resolve(__dirname, "..");
const BRIDGE_ROOT = path.join(REPO_ROOT, "premiere-bridge", "com.arz.excalibur.bridge");
const CLIENT_DIR = path.join(BRIDGE_ROOT, "client");
const HOST_JSX_PATH = path.join(BRIDGE_ROOT, "host", "arz_premiere.jsx");
const ENGINE_JS_PATH = path.join(CLIENT_DIR, "arz_cep_engine_v101.js");
const ZXP_PATH = path.join(REPO_ROOT, "dist", "ARZ-Excalibur-v1.0.1.zxp");

const nodeRequire = createRequire(import.meta.url);

function logPass(name, detail = "") {
    console.log(`  [PASS] ${name}${detail ? " — " + detail : ""}`);
}

function makeMac11Macro() {
    return {
        id: "macro.mac11",
        name: "mac1.1",
        shortcut_vk: null,
        ctrl: false,
        alt: false,
        shift: false,
        steps: [
            { step_type: "premiere", action: "set_clip_property", component: "Motion", param: "Scale", op: "mul", value: 1.15, axis: null },
            { step_type: "premiere", action: "apply_effect", name: "Gaussian Blur", is_video: true },
            { step_type: "premiere", action: "apply_effect", name: "Lumetri Color", is_video: true }
        ]
    };
}

function extractDispatchedCmd(evalScriptStr) {
    const m = evalScriptStr.match(/dispatch\('((?:\\'|[^'])*)'\)/);
    if (!m) return null;
    const unescaped = m[1].replace(/\\'/g, "'").replace(/\\\\/g, "\\");
    return JSON.parse(unescaped);
}

// ---------------------------------------------------------------------------
// Static ES2017 / CSXS 8 Syntax Safety Check on all CEP client files
// ---------------------------------------------------------------------------
function testNoEs2020Syntax() {
    console.log("\n[0/5] Static CSXS 8 / ES2017 Syntax Safety Check");
    const files = ["arz_cep_engine_v101.js", "bridge.js", "panel_v101.html", "commandbar_v101.html"];
    for (const f of files) {
        const text = fs.readFileSync(path.join(CLIENT_DIR, f), "utf8");
        assert.ok(!/\bglobalThis\b/.test(text), `${f} must not use globalThis`);
        assert.ok(!/\?\./.test(text), `${f} must not use optional chaining (?.)`);
        assert.ok(!/\?\?/.test(text), `${f} must not use nullish coalescing (??)`);
        assert.ok(!/\bcatch\s*\{/.test(text), `${f} must not use optional catch binding`);
    }
    logPass("Zero ES2020+ syntax across all CEP JS/HTML files", files.join(", "));
}

// ---------------------------------------------------------------------------
// Test 1: macOS cep_node.require isolated mode
// ---------------------------------------------------------------------------
async function testMacCepNodeIsolated() {
    console.log("\n[1/5] macOS cep_node.require Isolated Mode");
    const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "arz-mac-cepnode-"));
    try {
        const dispatched = [];
        const rawScripts = [];
        let fetchCalls = 0;

        const engineSrc = fs.readFileSync(ENGINE_JS_PATH, "utf8");
        const sandbox = {
            console,
            setTimeout,
            clearTimeout,
            URL,
            Promise,
            Set,
            Array,
            Object,
            JSON,
            Date,
            Math,
            Number,
            String,
            Boolean,
            RegExp,
            parseFloat,
            parseInt,
            isNaN,
            decodeURIComponent,
            encodeURIComponent,
            require: undefined,
            process: undefined,
            navigator: {
                platform: "MacIntel",
                userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36"
            },
            location: {
                pathname: "/Library/Application%20Support/Adobe/CEP/extensions/com.arz.excalibur.bridge/client/panel_v101.html"
            },
            cep_node: {
                require: nodeRequire,
                process: {
                    platform: "darwin",
                    env: { ARZ_EXCALIBUR_CONFIG_DIR: tmpDir }
                }
            },
            __adobe_cep__: {
                getSystemPath(kind) {
                    assert.equal(kind, "extension");
                    return "/Library/Application Support/Adobe/CEP/extensions/com.arz.excalibur.bridge";
                },
                evalScript(script, cb) {
                    rawScripts.push(script);
                    const cmd = extractDispatchedCmd(script);
                    assert.ok(cmd, "evalScript must dispatch JSON payload");
                    dispatched.push(cmd);
                    if (cmd.action === "get_host_inventory") {
                        cb(JSON.stringify({ ok: false, error: "offline test" }));
                    } else {
                        cb(JSON.stringify({ ok: true, applied: 1 }));
                    }
                }
            },
            fetch() {
                fetchCalls++;
                throw new Error("macOS mode must NEVER call fetch(127.0.0.1:49872)");
            }
        };
        sandbox.window = sandbox;
        sandbox.self = sandbox;

        const ctx = vm.createContext(sandbox);
        vm.runInContext(engineSrc, ctx, { filename: "arz_cep_engine_v101.js" });

        const Engine = sandbox.ArzCepEngine;
        assert.ok(Engine, "ArzCepEngine must attach to window");
        assert.equal(Engine.VERSION, "1.0.1");
        assert.equal(Engine.isWindows, false, "isWindows must be false on darwin");
        assert.equal(Engine.detectIsWindows(), false);

        const catalog = await Engine.loadFullCatalog();
        assert.ok(catalog.length >= 100, `Expected >= 100 catalog items, got ${catalog.length}`);

        // Verify $.evalFile(new File('...')) with macOS space path
        assert.ok(
            rawScripts.some(s => s.includes("$.evalFile(new File('/Library/Application Support/Adobe/CEP/extensions/com.arz.excalibur.bridge/host/arz_premiere.jsx'))")),
            "evalInPremiere must use $.evalFile(new File('...')) for macOS paths with spaces"
        );

        // Save macro mac1.1 to disk via cep_node.require('fs')
        const macro = makeMac11Macro();
        const saveMacRes = await Engine.saveMacros([macro]);
        assert.equal(saveMacRes.ok, true);
        assert.equal(saveMacRes.storage, "file");
        assert.ok(fs.existsSync(path.join(tmpDir, "macros.json")), "macros.json must be written to config dir");

        // Read back from disk
        const loadedMacros = Engine.loadMacros();
        assert.equal(loadedMacros.length, 1);
        assert.equal(loadedMacros[0].name, "mac1.1");
        assert.equal(loadedMacros[0].steps.length, 3);

        // Run mac1.1 and verify all 3 steps dispatch cleanly
        dispatched.length = 0;
        const runRes = await Engine.executeMacro(loadedMacros[0]);
        assert.equal(runRes.ok, true);
        assert.equal(runRes.completed, 3);
        assert.equal(runRes.total, 3);
        assert.deepEqual(
            dispatched.map(c => c.action + ":" + (c.name || c.param)),
            ["set_clip_property:Scale", "apply_effect:Gaussian Blur", "apply_effect:Lumetri Color"]
        );

        // Save settings cleanly
        const saveSetRes = await Engine.saveSettings({ toggle_shortcut: "Ctrl+Shift+Space", grid_mode: false });
        assert.equal(saveSetRes.ok, true);
        assert.equal(saveSetRes.storage, "file");
        assert.ok(fs.existsSync(path.join(tmpDir, "settings.json")));
        const reloadedSet = Engine.loadSettings();
        assert.equal(reloadedSet.toggle_shortcut, "Ctrl+Shift+Space");
        assert.equal(reloadedSet.grid_mode, false);
        assert.equal(fetchCalls, 0, "Zero localhost fetch attempts on macOS");

        logPass("macOS cep_node.require isolated mode", `catalog=${catalog.length}, 3/3 macro steps dispatched, 0 localhost fetches`);
    } finally {
        fs.rmSync(tmpDir, { recursive: true, force: true });
    }
}

// ---------------------------------------------------------------------------
// Test 2: macOS zero-Node localStorage-only mode (+ in-memory fallback)
// ---------------------------------------------------------------------------
async function testMacZeroNodeLocalStorage() {
    console.log("\n[2/5] macOS Zero-Node localStorage-Only Mode");
    const lsBacking = new Map();
    const dispatched = [];
    let fetchCalls = 0;

    const engineSrc = fs.readFileSync(ENGINE_JS_PATH, "utf8");
    const sandbox = {
        console,
        setTimeout,
        clearTimeout,
        Promise,
        Set,
        Array,
        Object,
        JSON,
        Date,
        Math,
        Number,
        String,
        Boolean,
        RegExp,
        parseFloat,
        parseInt,
        isNaN,
        decodeURIComponent,
        encodeURIComponent,
        require: undefined,
        process: undefined,
        cep_node: undefined,
        navigator: {
            platform: "MacIntel",
            userAgent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5)"
        },
        location: {
            pathname: "/Library/Application%20Support/Adobe/CEP/extensions/com.arz.excalibur.bridge/client/panel_v101.html"
        },
        localStorage: {
            getItem(k) { return lsBacking.has(k) ? lsBacking.get(k) : null; },
            setItem(k, v) { lsBacking.set(k, String(v)); },
            removeItem(k) { lsBacking.delete(k); }
        },
        __adobe_cep__: {
            evalScript(script, cb) {
                const cmd = extractDispatchedCmd(script);
                dispatched.push(cmd);
                if (cmd.action === "get_host_inventory") {
                    cb(JSON.stringify({ ok: false, error: "no host" }));
                } else {
                    cb(JSON.stringify({ ok: true, applied: 1 }));
                }
            }
        },
        fetch() {
            fetchCalls++;
            throw new Error("Zero-Node macOS must NEVER call fetch()");
        }
    };
    sandbox.window = sandbox;
    sandbox.self = sandbox;

    const ctx = vm.createContext(sandbox);
    vm.runInContext(engineSrc, ctx, { filename: "arz_cep_engine_v101.js" });

    const Engine = sandbox.ArzCepEngine;
    assert.equal(Engine.isWindows, false, "isWindows must be false in zero-Node macOS context");

    const catalog = await Engine.loadFullCatalog();
    assert.ok(catalog.length >= 100, `Expected >= 100 items, got ${catalog.length}`);

    const macro = makeMac11Macro();
    const saveMac = await Engine.saveMacros([macro]);
    assert.equal(saveMac.ok, true);
    assert.equal(saveMac.storage, "localStorage");
    assert.ok(lsBacking.has("arz_excalibur_macros"));

    const loaded = Engine.loadMacros();
    assert.equal(loaded.length, 1);
    assert.equal(loaded[0].name, "mac1.1");

    dispatched.length = 0;
    const runRes = await Engine.executeMacro(loaded[0]);
    assert.equal(runRes.ok, true);
    assert.equal(runRes.completed, 3);
    assert.equal(runRes.total, 3);
    assert.equal(dispatched.length, 3);

    const saveSet = await Engine.saveSettings({ toggle_shortcut: "Alt+K", grid_mode: true });
    assert.equal(saveSet.ok, true);
    assert.equal(saveSet.storage, "localStorage");
    assert.equal(Engine.loadSettings().toggle_shortcut, "Alt+K");
    assert.equal(fetchCalls, 0);

    // Also verify throwing localStorage falls back cleanly to in-memory store with zero exceptions
    sandbox.localStorage = {
        getItem() { throw new Error("SecurityError"); },
        setItem() { throw new Error("QuotaExceededError"); }
    };
    const memRes = await Engine.saveMacros([macro]);
    assert.equal(memRes.ok, true);
    assert.equal(memRes.storage, "memory");
    assert.equal(Engine.loadMacros().length, 1);

    logPass("macOS zero-Node localStorage + memory fallback", `catalog=${catalog.length}, 3/3 macro steps, zero exceptions`);
}

// ---------------------------------------------------------------------------
// Test 3: ExtendScript host/arz_premiere.jsx Smart Auto-Targeting (Issue.png)
// ---------------------------------------------------------------------------
function testExtendScriptAutoTargeting() {
    console.log("\n[3/5] ExtendScript host/arz_premiere.jsx Smart Clip Auto-Targeting (Issue.png State)");
    const jsxSrc = fs.readFileSync(HOST_JSX_PATH, "utf8");

    function createMockPremiereEnv(includeClip) {
        const appliedVideoEffects = [];
        const markersCreated = [];
        let scaleValue = 100;
        let clipSelected = false;

        const scaleProp = {
            displayName: "Scale",
            getValue() { return scaleValue; },
            setValue(v) { scaleValue = v; },
            isTimeVarying() { return false; },
            setTimeVarying() {},
            addKey() {}
        };
        const motionComp = {
            displayName: "Motion",
            matchName: "AE.ADBE Motion",
            properties: Object.assign([scaleProp], { numItems: 1 })
        };
        const domClip = {
            name: "Original_recording5.mp4",
            start: { ticks: "0", seconds: 0 },
            end: { ticks: "2540160000000", seconds: 10 },
            inPoint: { ticks: "0", seconds: 0 },
            duration: { seconds: 10 },
            components: Object.assign([motionComp], { numItems: 1 }),
            isSelected() { return clipSelected; },
            setSelected(val) { clipSelected = Boolean(val); },
            move(delta) {
                this.start.seconds += delta;
                this.end.seconds += delta;
            },
            projectItem: {
                getMarkers() {
                    return {
                        createMarker(sec) {
                            const m = { sec, name: "", color: 0, setColorByIndex(c) { this.color = c; } };
                            markersCreated.push(m);
                            return m;
                        }
                    };
                }
            }
        };

        const qeClip = {
            type: "Clip",
            name: "Original_recording5.mp4",
            start: { ticks: "0" },
            addVideoEffect(fx) { appliedVideoEffects.push(fx.name); },
            addAudioEffect() {},
            addVideoTransition() {},
            addAudioTransition() {}
        };

        const vClips = includeClip ? [domClip] : [];
        const v1Track = {
            clips: Object.assign(vClips, { numItems: vClips.length }),
            isMuted() { return false; },
            setMute() {}
        };
        const a1Track = {
            clips: Object.assign([], { numItems: 0 }),
            isMuted() { return false; },
            setMute() {}
        };

        const seq = {
            frameSizeHorizontal: 1920,
            frameSizeVertical: 1080,
            timebase: "10584000000",
            getPlayerPosition() { return { ticks: "0", seconds: 0 }; },
            setPlayerPosition() {},
            getSelection() { return includeClip && clipSelected ? [domClip] : []; },
            videoTracks: Object.assign([v1Track], { numTracks: 1 }),
            audioTracks: Object.assign([a1Track], { numTracks: 1 }),
            createSubsequence() { return { name: "" }; },
            markers: { createMarker() { return { name: "", setColorByIndex() {} }; } }
        };

        const qeV1Track = {
            numItems: includeClip ? 1 : 0,
            getItemAt(idx) { return includeClip && idx === 0 ? qeClip : null; }
        };
        const qeA1Track = {
            numItems: 0,
            getItemAt() { return null; }
        };

        const sandbox = {
            JSON,
            Number,
            String,
            Boolean,
            Math,
            Array,
            Object,
            Infinity,
            Time: function Time() { this.seconds = 0; },
            $: { evalFile() {} },
            app: {
                enableQE() {},
                project: { activeSequence: seq }
            },
            qe: {
                project: {
                    getActiveSequence() {
                        return {
                            getVideoTrackAt(i) { return i === 0 ? qeV1Track : null; },
                            getAudioTrackAt(i) { return i === 0 ? qeA1Track : null; }
                        };
                    },
                    getVideoEffectByName(name) { return { name }; },
                    getAudioEffectByName(name) { return { name }; },
                    getVideoTransitionByName(name) { return { name }; },
                    getAudioTransitionByName(name) { return { name }; },
                    getVideoEffectList() { return ["Gaussian Blur", "Lumetri Color", "Transform"]; },
                    getAudioEffectList() { return ["DeNoise"]; },
                    getVideoTransitionList() { return ["Cross Dissolve"]; },
                    getAudioTransitionList() { return ["Constant Power"]; }
                }
            }
        };

        const ctx = vm.createContext(sandbox);
        vm.runInContext(jsxSrc, ctx, { filename: "arz_premiere.jsx" });

        return {
            dispatch(obj) {
                return JSON.parse(sandbox.$.arzExcalibur.dispatch(JSON.stringify(obj)));
            },
            getScale: () => scaleValue,
            isSelected: () => clipSelected,
            setSelected: (v) => { clipSelected = v; },
            appliedVideoEffects,
            markersCreated
        };
    }

    // Scenario A: Reviewer's exact Issue.png state — 0 clips selected, 1 clip on V1 under playhead
    const env = createMockPremiereEnv(true);
    assert.equal(env.isSelected(), false, "Precondition: 0 clips selected");

    const r1 = env.dispatch({ action: "set_clip_property", component: "Motion", param: "Scale", op: "mul", value: 1.15, axis: null });
    assert.equal(r1.ok, true, "Step 1 (Scale *1.15) must succeed");
    assert.equal(env.isSelected(), true, "V1 clip must be auto-selected");
    assert.ok(Math.abs(env.getScale() - 115) < 0.001, `Expected Scale 115, got ${env.getScale()}`);

    const r2 = env.dispatch({ action: "apply_effect", name: "Gaussian Blur", is_video: true });
    assert.equal(r2.ok, true, "Step 2 (Gaussian Blur) must succeed");

    const r3 = env.dispatch({ action: "apply_effect", name: "Lumetri Color", is_video: true });
    assert.equal(r3.ok, true, "Step 3 (Lumetri Color) must succeed");
    assert.deepEqual(env.appliedVideoEffects, ["Gaussian Blur", "Lumetri Color"]);

    // Scenario B: Direct apply_effect starting with 0 clips selected (tests QE auto-target fallback directly)
    const envB = createMockPremiereEnv(true);
    assert.equal(envB.isSelected(), false);
    const rb = envB.dispatch({ action: "apply_effect", name: "Gaussian Blur", is_video: true });
    assert.equal(rb.ok, true, "Direct apply_effect with 0 selected clips must auto-target V1 clip");
    assert.equal(envB.isSelected(), true, "Direct QE fallback must select V1 clip");
    assert.deepEqual(envB.appliedVideoEffects, ["Gaussian Blur"]);

    // Scenario C: Clip marker with 0 clips selected
    const envC = createMockPremiereEnv(true);
    const rc = envC.dispatch({ action: "add_marker", name: "ARZ Test", color_index: 2, on_clip: true });
    assert.equal(rc.ok, true);
    assert.equal(envC.markersCreated.length, 1);

    // Scenario D: Empty sequence (0 clips total) must return friendly drop-a-clip error
    const emptyEnv = createMockPremiereEnv(false);
    const expectedEmptyErr = "No clips found in the active sequence — drop a clip onto the timeline first.";
    for (const cmd of [
        { action: "set_clip_property", component: "Motion", param: "Scale", op: "mul", value: 1.15 },
        { action: "apply_effect", name: "Gaussian Blur", is_video: true },
        { action: "trim_to_playhead", trim_in: true },
        { action: "move_clip_to_playhead", align_start: true },
        { action: "add_marker", name: "M", on_clip: true }
    ]) {
        const res = emptyEnv.dispatch(cmd);
        assert.equal(res.ok, false);
        assert.equal(res.error, expectedEmptyErr, `Empty sequence error mismatch for ${cmd.action}`);
    }

    logPass("ExtendScript smart clip auto-targeting", "3/3 mac1.1 steps succeeded on unselected V1 clip + empty-sequence guard verified");
}

// ---------------------------------------------------------------------------
// Test 4: Real Headless Browser DOM Verification (Chrome / Edge via CDP)
// ---------------------------------------------------------------------------
function findHeadlessBrowser() {
    const candidates = [
        "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
        "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
        "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
        "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
        path.join(process.env.LOCALAPPDATA || "", "Google", "Chrome", "Application", "chrome.exe")
    ];
    for (const c of candidates) {
        if (c && fs.existsSync(c)) return c;
    }
    return null;
}

class SimpleCdpClient {
    constructor(wsUrl) {
        this.wsUrl = wsUrl;
        this.nextId = 1;
        this.pending = new Map();
        this.events = [];
        this.ws = null;
    }
    connect() {
        return new Promise((resolve, reject) => {
            const ws = new WebSocket(this.wsUrl);
            this.ws = ws;
            ws.addEventListener("open", () => resolve());
            ws.addEventListener("error", (err) => reject(err));
            ws.addEventListener("message", (ev) => {
                const msg = JSON.parse(String(ev.data));
                if (msg.id && this.pending.has(msg.id)) {
                    const { res, rej } = this.pending.get(msg.id);
                    this.pending.delete(msg.id);
                    if (msg.error) rej(new Error(msg.error.message || JSON.stringify(msg.error)));
                    else res(msg.result);
                } else if (msg.method) {
                    this.events.push(msg);
                }
            });
        });
    }
    send(method, params = {}) {
        const id = this.nextId++;
        return new Promise((res, rej) => {
            this.pending.set(id, { res, rej });
            this.ws.send(JSON.stringify({ id, method, params }));
        });
    }
    async evalJs(expression) {
        const out = await this.send("Runtime.evaluate", {
            expression,
            awaitPromise: true,
            returnByValue: true
        });
        if (out.exceptionDetails) {
            throw new Error("Browser JS exception: " + JSON.stringify(out.exceptionDetails));
        }
        return out.result ? out.result.value : undefined;
    }
    close() {
        try { this.ws.close(); } catch (_e) {}
    }
}

async function testHeadlessBrowserDom() {
    console.log("\n[4/5] Real Headless Browser DOM Verification (panel_v101.html & commandbar_v101.html)");
    const browserExe = findHeadlessBrowser();
    assert.ok(browserExe, "Expected Chrome or Edge binary installed for headless DOM verification");

    const mimeMap = {
        ".html": "text/html; charset=utf-8",
        ".js": "application/javascript; charset=utf-8",
        ".png": "image/png",
        ".css": "text/css"
    };

    const server = http.createServer((req, res) => {
        const rel = decodeURIComponent((req.url || "/").split("?")[0]).replace(/^\/+/, "");
        const filePath = path.join(CLIENT_DIR, rel);
        if (!filePath.startsWith(CLIENT_DIR) || !fs.existsSync(filePath)) {
            res.writeHead(404);
            res.end("Not found");
            return;
        }
        const ext = path.extname(filePath).toLowerCase();
        res.writeHead(200, { "Content-Type": mimeMap[ext] || "application/octet-stream" });
        fs.createReadStream(filePath).pipe(res);
    });

    await new Promise(r => server.listen(0, "127.0.0.1", r));
    const port = server.address().port;
    const baseUrl = `http://127.0.0.1:${port}`;
    const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "arz-cdp-profile-"));

    const chrome = spawn(browserExe, [
        "--headless=new",
        "--disable-gpu",
        "--no-first-run",
        "--no-default-browser-check",
        "--remote-debugging-port=0",
        `--user-data-dir=${userDataDir}`,
        "about:blank"
    ], { stdio: ["ignore", "pipe", "pipe"] });

    let cdp = null;
    try {
        // Parse DevTools listening URL from stderr
        const debugWsBrowserUrl = await new Promise((resolve, reject) => {
            let buf = "";
            const timer = setTimeout(() => reject(new Error("Timed out waiting for headless browser DevTools URL")), 15000);
            chrome.stderr.on("data", (chunk) => {
                buf += chunk.toString("utf8");
                const m = buf.match(/DevTools listening on (ws:\/\/[^\s]+)/);
                if (m) {
                    clearTimeout(timer);
                    resolve(m[1]);
                }
            });
            chrome.on("exit", (code) => {
                clearTimeout(timer);
                reject(new Error(`Browser exited early (${code}): ${buf}`));
            });
        });

        const debugHttpPort = new URL(debugWsBrowserUrl).port;
        const targetsResp = await fetch(`http://127.0.0.1:${debugHttpPort}/json/list`);
        const targets = await targetsResp.json();
        const pageTarget = targets.find(t => t.type === "page") || targets[0];
        assert.ok(pageTarget && pageTarget.webSocketDebuggerUrl, "No page target found in headless browser");

        cdp = new SimpleCdpClient(pageTarget.webSocketDebuggerUrl);
        await cdp.connect();
        await cdp.send("Page.enable");
        await cdp.send("Runtime.enable");

        // Inject realistic macOS Adobe Premiere CEP shim before page scripts execute
        const cepShim = `
            Object.defineProperty(navigator, "platform", { get: () => "MacIntel", configurable: true });
            Object.defineProperty(navigator, "userAgent", { get: () => "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_5) AppleWebKit/537.36", configurable: true });
            window.__testLog = { dispatched: [], openedExtensions: [], closedCount: 0, errors: [] };
            window.addEventListener("error", (ev) => { window.__testLog.errors.push(String(ev.message || ev.error)); });
            window.addEventListener("unhandledrejection", (ev) => { window.__testLog.errors.push(String(ev.reason)); });
            window.__adobe_cep__ = {
                getSystemPath: function() { return "/Library/Application Support/Adobe/CEP/extensions/com.arz.excalibur.bridge"; },
                requestOpenExtension: function(extId) { window.__testLog.openedExtensions.push(extId); },
                closeExtension: function() { window.__testLog.closedCount++; },
                evalScript: function(script, cb) {
                    var m = script.match(/dispatch\\('((?:\\\\'|[^'])*)'\\)/);
                    var cmd = m ? JSON.parse(m[1].replace(/\\\\'/g, "'").replace(/\\\\\\\\/g, "\\\\")) : null;
                    if (cmd) window.__testLog.dispatched.push(cmd);
                    if (cmd && cmd.action === "get_host_inventory") {
                        cb(JSON.stringify({ ok: false, error: "mock offline" }));
                    } else {
                        cb(JSON.stringify({ ok: true, applied: 1, updated: 1 }));
                    }
                }
            };
        `;
        await cdp.send("Page.addScriptToEvaluateOnNewDocument", { source: cepShim });

        // 4A. Load panel_v101.html and run complete UI workflow
        await cdp.send("Page.navigate", { url: `${baseUrl}/panel_v101.html` });
        await new Promise(r => setTimeout(r, 700));

        const panelResult = await cdp.evalJs(`(async () => {
            const wait = (ms) => new Promise(r => setTimeout(r, ms));
            for (let i = 0; i < 30; i++) {
                const st = document.getElementById("statusMsg").textContent;
                if (st.indexOf("v1.0.1 Ready") === 0) break;
                await wait(50);
            }
            const pill = document.getElementById("versionPill");
            const pillRect = pill ? pill.getBoundingClientRect() : { width: 0, height: 0 };
            const initialStatus = document.getElementById("statusMsg").textContent;
            const isWin = window.ArzCepEngine.isWindows;

            // Open Macro Drawer -> build mac1.1 (3 steps) -> Save Macro
            document.getElementById("toggleMacroBtn").click();
            document.getElementById("macroName").value = "mac1.1";
            const sel = document.getElementById("stepSelect");
            const addBtn = document.getElementById("addStepBtn");
            sel.value = "scale_115"; addBtn.click();
            sel.value = "fx_gblur"; addBtn.click();
            sel.value = "fx_lumetri"; addBtn.click();
            const stepCountText = document.getElementById("macroStepCount").textContent;

            document.getElementById("saveMacroBtn").click();
            await wait(150);
            const saveMacroStatus = document.getElementById("statusMsg").textContent;

            // Click Run on mac1.1 row
            window.__testLog.dispatched = [];
            const firstRow = document.querySelector("#cmdList .cmd-row");
            const firstRowText = firstRow ? firstRow.textContent : "";
            const runBtn = firstRow ? firstRow.querySelector(".btn-run") : null;
            if (runBtn) runBtn.click();
            await wait(200);
            const runMacroStatus = document.getElementById("statusMsg").textContent;
            const dispatchedAfterRun = window.__testLog.dispatched.slice();

            // Click Save Settings
            document.getElementById("saveAllBtn").click();
            await wait(120);
            const saveSettingsStatus = document.getElementById("statusMsg").textContent;

            // Click Open Command Bar
            document.getElementById("launchOverlayHeaderBtn").click();
            await wait(120);
            const openCmdBarStatus = document.getElementById("statusMsg").textContent;

            return {
                pillText: pill ? pill.textContent.trim() : "",
                pillVisible: pillRect.width > 0 && pillRect.height > 0,
                initialStatus,
                isWin,
                stepCountText,
                saveMacroStatus,
                firstRowText,
                runMacroStatus,
                dispatchedAfterRun,
                saveSettingsStatus,
                openCmdBarStatus,
                openedExtensions: window.__testLog.openedExtensions,
                errors: window.__testLog.errors
            };
        })()`);

        assert.deepEqual(panelResult.errors, [], `panel_v101.html had JS errors: ${panelResult.errors}`);
        assert.equal(panelResult.isWin, false, "Browser macOS shim must set isWindows=false");
        assert.equal(panelResult.pillText, "v1.0.1");
        assert.equal(panelResult.pillVisible, true, "v1.0.1 badge must be visibly rendered");
        assert.match(panelResult.initialStatus, /^v1\.0\.1 Ready • \d+ Commands, Effects & Macros Loaded$/);
        assert.equal(panelResult.stepCountText, "3 steps added");
        assert.equal(panelResult.saveMacroStatus, "Saved User Macro: mac1.1 (3 steps)");
        assert.ok(panelResult.firstRowText.includes("mac1.1"), "mac1.1 must appear at top of command list");
        assert.equal(panelResult.runMacroStatus, "Executed macro 'mac1.1' (3/3 steps)");
        assert.equal(panelResult.dispatchedAfterRun.length, 3);
        assert.match(panelResult.saveSettingsStatus, /^Settings saved • Active shortcut:/);
        assert.deepEqual(panelResult.openedExtensions, ["com.arz.excalibur.spotlight"]);

        // 4B. Load commandbar_v101.html (same origin -> shares persisted localStorage mac1.1!)
        await cdp.send("Page.navigate", { url: `${baseUrl}/commandbar_v101.html` });
        await new Promise(r => setTimeout(r, 600));

        const cbResult = await cdp.evalJs(`(async () => {
            const wait = (ms) => new Promise(r => setTimeout(r, ms));
            for (let i = 0; i < 30; i++) {
                const st = document.getElementById("cbStatus").textContent;
                if (st.indexOf("v1.0.1 Ready •") === 0) break;
                await wait(50);
            }
            const initialStatus = document.getElementById("cbStatus").textContent;
            const search = document.getElementById("cbSearch");
            search.value = "mac1.1";
            search.dispatchEvent(new Event("input", { bubbles: true }));
            await wait(80);
            const selectedText = document.querySelector("#cbResults .item-card.selected .item-name")?.textContent || "";

            window.__testLog.dispatched = [];
            window.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
            await wait(200);

            return {
                initialStatus,
                selectedText,
                finalStatus: document.getElementById("cbStatus").textContent,
                dispatched: window.__testLog.dispatched,
                closedCount: window.__testLog.closedCount,
                errors: window.__testLog.errors
            };
        })()`);

        const cdpExceptions = cdp.events.filter(e => e.method === "Runtime.exceptionThrown");
        assert.equal(cdpExceptions.length, 0, `Unhandled CDP exceptions: ${JSON.stringify(cdpExceptions)}`);
        assert.deepEqual(cbResult.errors, [], `commandbar_v101.html had JS errors: ${cbResult.errors}`);
        assert.match(cbResult.initialStatus, /^v1\.0\.1 Ready • \d+ items$/);
        assert.equal(cbResult.selectedText, "mac1.1");
        assert.equal(cbResult.finalStatus, "Applied: mac1.1");
        assert.equal(cbResult.dispatched.length, 3);
        assert.equal(cbResult.closedCount, 1, "Spotlight dialog must close after Enter execution");

        logPass("Headless Browser DOM E2E", `panel_v101 + commandbar_v101 verified in ${path.basename(browserExe)} with 0 errors`);
    } finally {
        if (cdp) cdp.close();
        try { chrome.kill("SIGKILL"); } catch (_e) {}
        server.close();
        try { fs.rmSync(userDataDir, { recursive: true, force: true }); } catch (_e) {}
    }
}

// ---------------------------------------------------------------------------
// Test 5: Signed ZXP Audit (pure-JS ZIP reader, zero external deps)
// ---------------------------------------------------------------------------
function readZipEntries(zipBuffer) {
    // Locate End of Central Directory (0x06054b50)
    let eocdOffset = -1;
    for (let i = zipBuffer.length - 22; i >= Math.max(0, zipBuffer.length - 65557); i--) {
        if (zipBuffer.readUInt32LE(i) === 0x06054b50) {
            eocdOffset = i;
            break;
        }
    }
    assert.ok(eocdOffset !== -1, "Invalid ZIP/ZXP: EOCD signature not found");
    const totalEntries = zipBuffer.readUInt16LE(eocdOffset + 10);
    const cdOffset = zipBuffer.readUInt32LE(eocdOffset + 16);

    const entries = new Map();
    let ptr = cdOffset;
    for (let i = 0; i < totalEntries; i++) {
        assert.equal(zipBuffer.readUInt32LE(ptr), 0x02014b50, "Invalid central directory header");
        const compression = zipBuffer.readUInt16LE(ptr + 10);
        const compSize = zipBuffer.readUInt32LE(ptr + 20);
        const nameLen = zipBuffer.readUInt16LE(ptr + 28);
        const extraLen = zipBuffer.readUInt16LE(ptr + 30);
        const commentLen = zipBuffer.readUInt16LE(ptr + 32);
        const localHeaderOffset = zipBuffer.readUInt32LE(ptr + 42);
        const name = zipBuffer.subarray(ptr + 46, ptr + 46 + nameLen).toString("utf8");
        ptr += 46 + nameLen + extraLen + commentLen;

        if (name.endsWith("/")) continue;
        assert.equal(zipBuffer.readUInt32LE(localHeaderOffset), 0x04034b50, "Invalid local file header");
        const lNameLen = zipBuffer.readUInt16LE(localHeaderOffset + 26);
        const lExtraLen = zipBuffer.readUInt16LE(localHeaderOffset + 28);
        const dataStart = localHeaderOffset + 30 + lNameLen + lExtraLen;
        const compData = zipBuffer.subarray(dataStart, dataStart + compSize);
        let data;
        if (compression === 0) {
            data = compData;
        } else if (compression === 8) {
            data = zlib.inflateRawSync(compData);
        } else {
            throw new Error(`Unsupported ZIP compression method ${compression} on ${name}`);
        }
        entries.set(name, data);
    }
    return entries;
}

function testSignedZxpAudit() {
    console.log("\n[5/5] Signed ZXP Audit (dist/ARZ-Excalibur-v1.0.1.zxp)");
    assert.ok(fs.existsSync(ZXP_PATH), `Signed ZXP missing at ${ZXP_PATH}`);
    const entries = readZipEntries(fs.readFileSync(ZXP_PATH));
    const names = Array.from(entries.keys());

    const required = [
        "mimetype",
        "META-INF/signatures.xml",
        "CSXS/manifest.xml",
        "client/panel_v101.html",
        "client/commandbar_v101.html",
        "client/arz_cep_engine_v101.js",
        "client/bridge.html",
        "client/bridge.js",
        "client/icon.png",
        "client/logo.png",
        "host/arz_premiere.jsx",
        "bin/ARZ-Excalibur.exe",
        "bin/settings.json",
        "bin/macros.json",
        "bin/assets/watermark.png"
    ];
    for (const req of required) {
        assert.ok(entries.has(req), `ZXP missing required entry: ${req}`);
    }

    const forbiddenEntries = [
        "client/settings.html",
        "client/commandbar.html",
        "client/arz_cep_engine.js"
    ];
    for (const bad of forbiddenEntries) {
        assert.ok(!entries.has(bad), `ZXP must NOT contain stale entry: ${bad}`);
    }
    for (const nm of names) {
        assert.ok(!nm.includes(".DS_Store") && !nm.includes("__MACOSX"), `ZXP contains macOS junk: ${nm}`);
    }

    const manifest = entries.get("CSXS/manifest.xml").toString("utf8");
    assert.ok(manifest.includes('ExtensionBundleVersion="1.0.1"'), "manifest must declare ExtensionBundleVersion=1.0.1");
    assert.ok(manifest.includes('Id="com.arz.excalibur.panel"'), "manifest must declare com.arz.excalibur.panel");
    assert.ok(manifest.includes('Id="com.arz.excalibur.spotlight"'), "manifest must declare com.arz.excalibur.spotlight");
    assert.ok(manifest.includes('<Host Name="PPRO" Version="[12.0,27.0]"/>'), "manifest must declare PPRO [12.0,27.0]");
    assert.ok(manifest.includes("<MainPath>./client/panel_v101.html</MainPath>"), "panel MainPath must be ./client/panel_v101.html");
    assert.ok(manifest.includes("<MainPath>./client/commandbar_v101.html</MainPath>"), "spotlight MainPath must be ./client/commandbar_v101.html");
    assert.ok(!manifest.includes("com.arz.excalibur.settings"), "manifest must not contain old com.arz.excalibur.settings");
    assert.ok(!manifest.includes("com.arz.excalibur.commandbar"), "manifest must not contain old com.arz.excalibur.commandbar");

    const forbiddenStrings = [
        "Starting ARZ-Excalibur engine",
        "try Save again",
        "Waiting for ARZ-Excalibur"
    ];

    const textExtensions = new Set([".xml", ".html", ".js", ".jsx", ".json"]);
    for (const [entryName, buf] of entries.entries()) {
        const ext = path.extname(entryName).toLowerCase();
        if (!textExtensions.has(ext) || entryName === "META-INF/signatures.xml") continue;
        const text = buf.toString("utf8");
        for (const badStr of forbiddenStrings) {
            assert.ok(!text.includes(badStr), `${entryName} contains forbidden string: "${badStr}"`);
        }
        // Check visible "Premiere Pro" — strictly zero in XML/HTML/JSX/bridge.js,
        // and in arz_cep_engine_v101.js allowed ONLY on the internal Documents/Adobe filesystem path.
        if (entryName === "client/arz_cep_engine_v101.js") {
            const stripped = text.replace(/mod\.path\.join\(docsBase,\s*"Premiere Pro"\)/g, "");
            assert.ok(!/Premiere Pro/i.test(stripped), `${entryName} contains visible "Premiere Pro" outside internal disk path`);
        } else {
            assert.ok(!/Premiere Pro/i.test(text), `${entryName} must NOT contain "Premiere Pro"`);
        }
    }

    logPass("Signed ZXP Audit", `${entries.size} entries verified, 0 stale files, 0 forbidden strings, PPRO [12.0,27.0] intact`);
}

async function main() {
    console.log("==============================================================");
    console.log("  ARZ-Excalibur v1.0.1 Forensic CEP & ZXP Regression Suite");
    console.log("==============================================================");
    testNoEs2020Syntax();
    await testMacCepNodeIsolated();
    await testMacZeroNodeLocalStorage();
    testExtendScriptAutoTargeting();
    await testHeadlessBrowserDom();
    testSignedZxpAudit();
    console.log("\nALL 5 REGRESSION SUITES PASSED (EXIT 0).");
}

main().catch((err) => {
    console.error("\n[FAIL]", err && err.stack ? err.stack : err);
    process.exit(1);
});
