// ARZ-Excalibur v1.0.1 — Cross-Platform CEP Engine (macOS & Windows)
// Zero licensing, zero external telemetry, instant local Node.js / localStorage / in-memory persistence & ExtendScript dispatch.
(function (global) {
    "use strict";

    var ENGINE_VERSION = "1.0.1";
    var BRIDGE_URL = "http://127.0.0.1:49872";

    var memStore = {
        settings: null,
        macros: null
    };
    var fsWriteFailed = {
        settings: false,
        macros: false
    };

    function getNodeRequire() {
        if (global && typeof global.require === "function") return global.require;
        if (global && global.cep_node && typeof global.cep_node.require === "function") return global.cep_node.require;
        if (typeof require === "function") return require;
        return null;
    }

    function getNodeProcess() {
        if (global && global.process && typeof global.process === "object") return global.process;
        if (global && global.cep_node && global.cep_node.process && typeof global.cep_node.process === "object") return global.cep_node.process;
        if (typeof process !== "undefined" && process && typeof process === "object") return process;
        return null;
    }

    function detectIsWindows() {
        var proc = getNodeProcess();
        if (proc && typeof proc.platform === "string" && proc.platform.length > 0) {
            return proc.platform === "win32";
        }
        var nav = (global && global.navigator) ? global.navigator : (typeof navigator !== "undefined" ? navigator : null);
        if (nav) {
            var plat = String(nav.platform || "");
            var ua = String(nav.userAgent || "");
            if (/Mac/i.test(plat) || /Macintosh|Mac OS X/i.test(ua)) return false;
            if (/Win/i.test(plat) || /Windows/i.test(ua)) return true;
        }
        return false;
    }

    var isWindows = detectIsWindows();

    function getNodeModules() {
        var req = getNodeRequire();
        if (typeof req !== "function") return null;
        try {
            return {
                fs: req("fs"),
                path: req("path"),
                os: req("os"),
                cp: req("child_process")
            };
        } catch (_e) {
            return null;
        }
    }

    function mkdirpSync(fsMod, pathMod, targetDir) {
        if (!targetDir) return false;
        try {
            if (fsMod.existsSync(targetDir)) return true;
            fsMod.mkdirSync(targetDir, { recursive: true });
            return true;
        } catch (_e) {
            // Fallback for older Node.js runtimes inside CSXS 8/9 without { recursive: true }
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

    function getUserConfigDir() {
        var mod = getNodeModules();
        if (!mod) return null;
        try {
            var proc = getNodeProcess();
            var win = detectIsWindows();
            var dir;
            if (proc && proc.env && proc.env.ARZ_EXCALIBUR_CONFIG_DIR) {
                dir = proc.env.ARZ_EXCALIBUR_CONFIG_DIR;
            } else if (win) {
                var appdata = (proc && proc.env && proc.env.APPDATA) || mod.os.homedir();
                dir = mod.path.join(appdata, "ARZ-Excalibur");
            } else {
                dir = mod.path.join(mod.os.homedir(), "Library", "Application Support", "ARZ-Excalibur");
            }
            if (!mkdirpSync(mod.fs, mod.path, dir)) {
                return null;
            }
            return dir;
        } catch (_e) {
            return null;
        }
    }

    function getDefaultSettings() {
        return {
            toggle_shortcut: "Alt+Space",
            vk: 32,
            ctrl: false,
            alt: true,
            shift: false,
            grid_mode: true,
            hidden_ids: [],
            command_shortcuts: {}
        };
    }

    function parseShortcutStr(str) {
        var ctrl = false, alt = false, shift = false, vk = 32;
        if (!str || typeof str !== "string") return { vk: 32, ctrl: false, alt: true, shift: false };
        var tokens = str.split("+");
        for (var i = 0; i < tokens.length; i++) {
            var tok = tokens[i].trim();
            if (!tok) continue;
            var low = tok.toLowerCase();
            if (low === "ctrl" || low === "control") ctrl = true;
            else if (low === "alt" || low === "opt" || low === "option") alt = true;
            else if (low === "shift") shift = true;
            else if (low === "space") vk = 0x20;
            else if (low === "tab") vk = 0x09;
            else if (low === "enter") vk = 0x0D;
            else if (low === "`" || low === "backtick" || low === "tilde") vk = 0xC0;
            else if (low === "-" || low === "minus") vk = 0xBD;
            else if (low === "=" || low === "plus") vk = 0xBB;
            else if (low === "[") vk = 0xDB;
            else if (low === "]") vk = 0xDD;
            else if (low === ";") vk = 0xBA;
            else if (low === "'") vk = 0xDE;
            else if (low === ",") vk = 0xBC;
            else if (low === ".") vk = 0xBE;
            else if (low === "/" || low === "slash") vk = 0xBF;
            else if (/^f([1-9]|1[0-2])$/.test(low)) {
                vk = 0x70 + parseInt(low.slice(1), 10) - 1;
            } else if (tok.length === 1) {
                var ch = tok.toUpperCase().charCodeAt(0);
                if ((ch >= 0x30 && ch <= 0x39) || (ch >= 0x41 && ch <= 0x5A)) {
                    vk = ch;
                }
            }
        }
        return { vk: vk, ctrl: ctrl, alt: alt, shift: shift };
    }

    function normalizeSettings(raw) {
        var def = getDefaultSettings();
        var merged = Object.assign({}, def, raw || {});
        var parsed = parseShortcutStr(merged.toggle_shortcut || "Alt+Space");
        merged.vk = parsed.vk;
        merged.ctrl = parsed.ctrl;
        merged.alt = parsed.alt;
        merged.shift = parsed.shift;
        if (!Array.isArray(merged.hidden_ids)) merged.hidden_ids = [];
        if (!merged.command_shortcuts || typeof merged.command_shortcuts !== "object") {
            merged.command_shortcuts = {};
        }
        merged.grid_mode = merged.grid_mode !== false;
        return merged;
    }

    function cloneJson(val) {
        try {
            return JSON.parse(JSON.stringify(val));
        } catch (_e) {
            return val;
        }
    }

    function getLocalStorageSafe() {
        try {
            if (global && global.localStorage) return global.localStorage;
        } catch (_e) {}
        return null;
    }

    function loadSettings() {
        var mod = getNodeModules();
        var dir = getUserConfigDir();
        if (mod && dir && !fsWriteFailed.settings) {
            var filePath = mod.path.join(dir, "settings.json");
            try {
                if (mod.fs.existsSync(filePath)) {
                    var text = mod.fs.readFileSync(filePath, "utf8");
                    if (text && text.trim()) {
                        var parsed = normalizeSettings(JSON.parse(text));
                        memStore.settings = cloneJson(parsed);
                        return parsed;
                    }
                }
            } catch (_e) {}
        }
        try {
            var lsObj = getLocalStorageSafe();
            if (lsObj) {
                var ls = lsObj.getItem("arz_excalibur_settings");
                if (ls) {
                    var parsedLs = normalizeSettings(JSON.parse(ls));
                    memStore.settings = cloneJson(parsedLs);
                    return parsedLs;
                }
            }
        } catch (_e2) {}
        if (memStore.settings) {
            return normalizeSettings(cloneJson(memStore.settings));
        }
        return getDefaultSettings();
    }

    async function saveSettings(settings) {
        var norm = normalizeSettings(settings);
        var json = JSON.stringify(norm, null, 2);
        memStore.settings = cloneJson(norm);

        var savedPath = null;
        var lsSaved = false;
        var mod = getNodeModules();
        var dir = getUserConfigDir();
        if (mod && dir) {
            try {
                var target = mod.path.join(dir, "settings.json");
                mod.fs.writeFileSync(target, json, "utf8");
                savedPath = target;
                fsWriteFailed.settings = false;
            } catch (_e) {
                savedPath = null;
                fsWriteFailed.settings = true;
            }
        } else if (mod) {
            fsWriteFailed.settings = true;
        }

        try {
            var lsObj = getLocalStorageSafe();
            if (lsObj) {
                lsObj.setItem("arz_excalibur_settings", json);
                lsSaved = true;
            }
        } catch (_e2) {}

        // Only sync to Windows Rust loopback bridge on actual Windows
        if (detectIsWindows() && typeof fetch === "function") {
            try {
                var ctrl = typeof AbortController !== "undefined" ? new AbortController() : null;
                var timer = ctrl ? setTimeout(function () { ctrl.abort(); }, 450) : null;
                await fetch(BRIDGE_URL + "/settings", {
                    method: "POST",
                    headers: { "Content-Type": "application/json" },
                    body: json,
                    signal: ctrl ? ctrl.signal : undefined
                });
                if (timer) clearTimeout(timer);
            } catch (_e3) {}
        }
        return {
            ok: true,
            settings: norm,
            path: savedPath,
            storage: savedPath ? "file" : (lsSaved ? "localStorage" : "memory")
        };
    }

    function loadMacros() {
        var mod = getNodeModules();
        var dir = getUserConfigDir();
        if (mod && dir && !fsWriteFailed.macros) {
            var filePath = mod.path.join(dir, "macros.json");
            try {
                if (mod.fs.existsSync(filePath)) {
                    var text = mod.fs.readFileSync(filePath, "utf8");
                    if (text && text.trim()) {
                        var parsed = JSON.parse(text);
                        if (Array.isArray(parsed)) {
                            memStore.macros = cloneJson(parsed);
                            return parsed;
                        }
                    }
                }
            } catch (_e) {}
        }
        try {
            var lsObj = getLocalStorageSafe();
            if (lsObj) {
                var ls = lsObj.getItem("arz_excalibur_macros");
                if (ls) {
                    var arr = JSON.parse(ls);
                    if (Array.isArray(arr)) {
                        memStore.macros = cloneJson(arr);
                        return arr;
                    }
                }
            }
        } catch (_e2) {}
        if (Array.isArray(memStore.macros)) {
            return cloneJson(memStore.macros);
        }
        return [];
    }

    async function saveMacros(macros) {
        var list = Array.isArray(macros) ? macros : [];
        var json = JSON.stringify(list, null, 2);
        memStore.macros = cloneJson(list);

        var savedPath = null;
        var lsSaved = false;
        var mod = getNodeModules();
        var dir = getUserConfigDir();
        if (mod && dir) {
            try {
                var target = mod.path.join(dir, "macros.json");
                mod.fs.writeFileSync(target, json, "utf8");
                savedPath = target;
                fsWriteFailed.macros = false;
            } catch (_e) {
                savedPath = null;
                fsWriteFailed.macros = true;
            }
        } else if (mod) {
            fsWriteFailed.macros = true;
        }

        try {
            var lsObj = getLocalStorageSafe();
            if (lsObj) {
                lsObj.setItem("arz_excalibur_macros", json);
                lsSaved = true;
            }
        } catch (_e2) {}

        // Only sync to Windows Rust loopback bridge on actual Windows
        if (detectIsWindows() && typeof fetch === "function") {
            try {
                var ctrl = typeof AbortController !== "undefined" ? new AbortController() : null;
                var timer = ctrl ? setTimeout(function () { ctrl.abort(); }, 450) : null;
                await fetch(BRIDGE_URL + "/macros", {
                    method: "POST",
                    headers: { "Content-Type": "application/json" },
                    body: json,
                    signal: ctrl ? ctrl.signal : undefined
                });
                if (timer) clearTimeout(timer);
            } catch (_e3) {}
        }
        return {
            ok: true,
            macros: list,
            path: savedPath,
            storage: savedPath ? "file" : (lsSaved ? "localStorage" : "memory")
        };
    }

    function resolveHostJsxPath() {
        var cep = global && global.__adobe_cep__;
        if (cep && typeof cep.getSystemPath === "function") {
            try {
                var extRoot = cep.getSystemPath("extension");
                if (extRoot) {
                    var cleanRoot = String(extRoot).replace(/\\/g, "/").replace(/\/+$/, "");
                    return cleanRoot + "/host/arz_premiere.jsx";
                }
            } catch (_e0) {}
        }
        var mod = getNodeModules();
        if (global && global.location && global.location.pathname) {
            try {
                var htmlFile = decodeURIComponent(global.location.pathname).replace(/^\/([A-Za-z]:)/, "$1");
                if (mod) {
                    return mod.path.resolve(mod.path.dirname(htmlFile), "..", "host", "arz_premiere.jsx").replace(/\\/g, "/");
                }
                var norm = htmlFile.replace(/\\/g, "/");
                var idx = norm.lastIndexOf("/client/");
                if (idx !== -1) {
                    return norm.slice(0, idx) + "/host/arz_premiere.jsx";
                }
            } catch (_e1) {}
        }
        return null;
    }

    function evalInPremiere(cmdObj) {
        return new Promise(function (resolve) {
            var cep = global && global.__adobe_cep__;
            if (!cep || typeof cep.evalScript !== "function") {
                resolve({ ok: false, error: "CEP host unavailable" });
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
            try {
                cep.evalScript(script, function (res) {
                    if (!res || res === "EvalScript error.") {
                        resolve({ ok: false, error: res || "Empty ExtendScript response" });
                        return;
                    }
                    try {
                        resolve(JSON.parse(res));
                    } catch (_e) {
                        resolve({ ok: false, error: "Invalid JSON from host", raw: res });
                    }
                });
            } catch (err) {
                resolve({ ok: false, error: String(err) });
            }
        });
    }

    var DEFAULT_VIDEO_EFFECTS = [
        "Transform", "Crop", "Warp Stabilizer", "Corner Pin", "Lens Distortion", "Mirror",
        "Offset", "Magnify", "Spherize", "Turbulent Displace", "Twirl", "Wave Warp",
        "Basic 3D", "Drop Shadow", "Bevel Alpha", "Edge Feather", "Gaussian Blur",
        "Camera Blur", "Directional Blur", "Channel Blur", "Fast Blur", "Sharpen",
        "Unsharp Mask", "Lumetri Color", "Brightness & Contrast", "Change to Color",
        "Channel Mixer", "Color Balance", "Color Balance (HLS)", "Leave Color", "Tint",
        "Posterize", "RGB Curves", "Video Limiter", "Black & White", "Invert",
        "Ultra Key", "Track Matte Key", "Luma Key", "Color Key", "Alpha Adjust",
        "4-Color Gradient", "Ramp", "Grid", "Lens Flare", "Alpha Glow", "Find Edges",
        "Mosaic", "Noise", "Posterize Time", "Threshold", "Echo", "Timecode", "VR Glow"
    ];

    var DEFAULT_AUDIO_EFFECTS = [
        "DeNoise", "DeHummer", "DeEsser", "DeClicker", "DeReverb", "Hard Limiter",
        "Single-band Compressor", "Multiband Compressor", "Dynamics", "Parametric Equalizer",
        "Graphic Equalizer (10 Bands)", "Studio Reverb", "Convolution Reverb",
        "Analog Delay", "Delay", "Vocal Enhancer", "Mastering", "Loudness Radar",
        "Stereo Expander", "Fill Left with Right", "Fill Right with Left",
        "Highpass", "Lowpass", "Pitch Shifter", "Volume", "Channel Volume"
    ];

    var DEFAULT_VIDEO_TRANSITIONS = [
        "Cross Dissolve", "Dip to Black", "Dip to White", "Film Dissolve",
        "Additive Dissolve", "Morph Cut", "Push", "Slide", "Split", "Whip",
        "Barn Doors", "Clock Wipe", "Gradient Wipe", "Iris Round", "Radial Wipe",
        "Wipe", "Cross Zoom", "Page Peel", "Cube Spin", "VR Light Leaks"
    ];

    var DEFAULT_AUDIO_TRANSITIONS = [
        "Constant Power", "Constant Gain", "Exponential Fade"
    ];

    function getBuiltinCommands() {
        return [
            { id: "cl.scale", name: "Scale", category: "Clip", has_submenu: true, enabled: true, _exec: { kind: "clip_prop", component: "Motion", param: "Scale", defaultVal: 100 } },
            { id: "cl.position", name: "Position", category: "Clip", has_submenu: true, enabled: true, _exec: { kind: "clip_prop", component: "Motion", param: "Position", axis: 0, defaultVal: 960 } },
            { id: "cl.rotation", name: "Rotation", category: "Clip", has_submenu: true, enabled: true, _exec: { kind: "clip_prop", component: "Motion", param: "Rotation", defaultVal: 0 } },
            { id: "cl.opacity", name: "Opacity", category: "Clip", has_submenu: true, enabled: true, _exec: { kind: "clip_prop", component: "Opacity", param: "Opacity", defaultVal: 100 } },
            { id: "cl.volume", name: "Volume", category: "Clip", has_submenu: true, enabled: true, _exec: { kind: "clip_prop", component: "Volume", param: "Level", defaultVal: 0 } },
            { id: "cl.nest", name: "Nest Selected Clips", category: "Clip", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "nest_clips", sequence_name: "ARZ Nest", individual: false } } },
            { id: "cl.trim_in", name: "Trim In Point to Playhead", category: "Clip", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "trim_to_playhead", trim_in: true } } },
            { id: "cl.trim_out", name: "Trim Out Point to Playhead", category: "Clip", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "trim_to_playhead", trim_in: false } } },
            { id: "cl.move_start", name: "Move Clip Start to Playhead", category: "Clip", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "move_clip_to_playhead", align_start: true } } },
            { id: "cl.move_end", name: "Move Clip End to Playhead", category: "Clip", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "move_clip_to_playhead", align_start: false } } },
            { id: "sq.marker_seq", name: "Add Sequence Marker", category: "Timeline", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "add_marker", name: "ARZ Marker", color_index: 0, on_clip: false } } },
            { id: "sq.marker_clip", name: "Add Clip Marker", category: "Timeline", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "add_marker", name: "ARZ Marker", color_index: 0, on_clip: true } } },
            { id: "sq.step_fwd_1", name: "Step Forward 1 Frame", category: "Timeline", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "move_playhead", delta_frames: 1 } } },
            { id: "sq.step_back_1", name: "Step Backward 1 Frame", category: "Timeline", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "move_playhead", delta_frames: -1 } } },
            { id: "sq.step_fwd_5", name: "Step Forward 5 Frames", category: "Timeline", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "move_playhead", delta_frames: 5 } } },
            { id: "sq.step_back_5", name: "Step Backward 5 Frames", category: "Timeline", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "move_playhead", delta_frames: -5 } } },
            { id: "sl.after", name: "Select All Clips After Playhead", category: "Selection", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "select_clips_relative_to_playhead", after: true } } },
            { id: "sl.before", name: "Select All Clips Before Playhead", category: "Selection", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "select_clips_relative_to_playhead", after: false } } },
            { id: "sq.mute_v", name: "Toggle Mute All Video Tracks", category: "Timeline", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "set_tracks_state", track_kind: "video", field: "mute", toggle: true } } },
            { id: "sq.mute_a", name: "Toggle Mute All Audio Tracks", category: "Timeline", has_submenu: false, enabled: true, _exec: { kind: "premiere", cmd: { action: "set_tracks_state", track_kind: "audio", field: "mute", toggle: true } } }
        ];
    }

    function scanLocalPrfpsetFiles() {
        var mod = getNodeModules();
        if (!mod) return [];
        var results = [];
        var seen = new Set();
        try {
            var docsBase = mod.path.join(mod.os.homedir(), "Documents", "Adobe");
            // Internal filesystem paths only (never displayed in UI)
            var roots = [
                mod.path.join(docsBase, "Premiere Pro"),
                mod.path.join(docsBase, "Premiere")
            ];
            var prfpsetFiles = [];

            function walk(dir, depth) {
                if (depth > 4 || prfpsetFiles.length > 25) return;
                try {
                    var names = mod.fs.readdirSync(dir);
                    for (var i = 0; i < names.length; i++) {
                        var nm = names[i];
                        var full = mod.path.join(dir, nm);
                        try {
                            var st = mod.fs.statSync(full);
                            if (st.isDirectory()) {
                                walk(full, depth + 1);
                            } else if (st.isFile() && nm.toLowerCase().endsWith(".prfpset")) {
                                prfpsetFiles.push(full);
                            }
                        } catch (_es) {}
                    }
                } catch (_e) {}
            }

            for (var r = 0; r < roots.length; r++) {
                if (mod.fs.existsSync(roots[r])) walk(roots[r], 0);
            }

            var nameRe = /<Name>([^<]{1,120})<\/Name>/g;
            for (var f = 0; f < prfpsetFiles.length; f++) {
                try {
                    var stat = mod.fs.statSync(prfpsetFiles[f]);
                    if (stat.size > 8 * 1024 * 1024) continue;
                    var xml = mod.fs.readFileSync(prfpsetFiles[f], "utf8");
                    var folderLabel = mod.path.basename(prfpsetFiles[f], ".prfpset");
                    var m;
                    while ((m = nameRe.exec(xml)) !== null) {
                        var pname = m[1].trim();
                        if (!pname || pname === "Presets" || pname === "Root" || pname.length < 2) continue;
                        var key = folderLabel + "::" + pname;
                        if (seen.has(key)) continue;
                        seen.add(key);
                        results.push({
                            id: "preset.local." + results.length,
                            name: pname,
                            folder_path: folderLabel,
                            category: "UserPreset",
                            has_submenu: false,
                            enabled: true,
                            _exec: { kind: "effect", name: pname, is_video: true }
                        });
                        if (results.length >= 250) break;
                    }
                } catch (_e2) {}
            }
        } catch (_e3) {}
        return results;
    }

    function slug(s) {
        return String(s || "").toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_|_$/g, "");
    }

    async function loadFullCatalog(macrosOpt) {
        var macros = Array.isArray(macrosOpt) ? macrosOpt : loadMacros();
        var items = [];
        var seenIds = new Set();

        // 1. User Macros at top
        for (var mi = 0; mi < macros.length; mi++) {
            var m = macros[mi];
            if (!m || !m.id) continue;
            seenIds.add(m.id);
            items.push({
                id: m.id,
                name: m.name || m.id,
                category: "UserMacro",
                has_submenu: false,
                enabled: true,
                _macro: m
            });
        }

        // 2. Built-in Timeline & Clip Commands
        var builtins = getBuiltinCommands();
        for (var bi = 0; bi < builtins.length; bi++) {
            if (!seenIds.has(builtins[bi].id)) {
                seenIds.add(builtins[bi].id);
                items.push(builtins[bi]);
            }
        }

        // 3. Live Host Inventory from Adobe Premiere (with cached & default fallback)
        var inv = null;
        try {
            var live = await evalInPremiere({ action: "get_host_inventory" });
            if (live && live.ok) inv = live;
        } catch (_e) {}

        if (!inv) {
            var mod = getNodeModules();
            var dir = getUserConfigDir();
            if (mod && dir) {
                try {
                    var cachePath = mod.path.join(dir, "host_inventory.json");
                    if (mod.fs.existsSync(cachePath)) {
                        inv = JSON.parse(mod.fs.readFileSync(cachePath, "utf8"));
                    }
                } catch (_e2) {}
            }
        }

        var vFx = (inv && Array.isArray(inv.video_effects) && inv.video_effects.length) ? inv.video_effects : DEFAULT_VIDEO_EFFECTS;
        var aFx = (inv && Array.isArray(inv.audio_effects) && inv.audio_effects.length) ? inv.audio_effects : DEFAULT_AUDIO_EFFECTS;
        var vTr = (inv && Array.isArray(inv.video_transitions) && inv.video_transitions.length) ? inv.video_transitions : DEFAULT_VIDEO_TRANSITIONS;
        var aTr = (inv && Array.isArray(inv.audio_transitions) && inv.audio_transitions.length) ? inv.audio_transitions : DEFAULT_AUDIO_TRANSITIONS;

        function pushList(arr, prefix, category, kind, isVideo) {
            for (var i = 0; i < arr.length; i++) {
                var nm = arr[i];
                if (!nm) continue;
                var id = prefix + slug(nm);
                if (seenIds.has(id)) continue;
                seenIds.add(id);
                items.push({
                    id: id,
                    name: nm,
                    category: category,
                    has_submenu: false,
                    enabled: true,
                    _exec: { kind: kind, name: nm, is_video: isVideo }
                });
            }
        }

        pushList(vFx, "fx.v.", "VideoEffect", "effect", true);
        pushList(aFx, "fx.a.", "AudioEffect", "effect", false);
        pushList(vTr, "tr.v.", "VideoTransition", "transition", true);
        pushList(aTr, "tr.a.", "AudioTransition", "transition", false);

        // 4. Local .prfpset scanner (macOS & Windows)
        var presets = scanLocalPrfpsetFiles();
        for (var pi = 0; pi < presets.length; pi++) {
            if (!seenIds.has(presets[pi].id)) {
                seenIds.add(presets[pi].id);
                items.push(presets[pi]);
            }
        }

        // 5. On actual Windows only: optionally merge full catalog from running Rust engine (non-blocking)
        if (detectIsWindows() && typeof fetch === "function") {
            try {
                var ctrl = typeof AbortController !== "undefined" ? new AbortController() : null;
                var timer = ctrl ? setTimeout(function () { ctrl.abort(); }, 450) : null;
                var resp = await fetch(BRIDGE_URL + "/state", { signal: ctrl ? ctrl.signal : undefined });
                if (timer) clearTimeout(timer);
                if (resp && resp.ok) {
                    var stateData = await resp.json();
                    if (stateData && Array.isArray(stateData.catalog)) {
                        for (var ci = 0; ci < stateData.catalog.length; ci++) {
                            var cItem = stateData.catalog[ci];
                            if (cItem && cItem.id && !seenIds.has(cItem.id)) {
                                seenIds.add(cItem.id);
                                items.push(cItem);
                            }
                        }
                    }
                }
            } catch (_e3) {}
        }

        return items;
    }

    function parseMathExpr(exprStr, defaultVal) {
        var s = String(exprStr || "").trim();
        if (!s) return { op: "set", value: typeof defaultVal === "number" ? defaultVal : 100 };
        var ch = s[0];
        var rest = parseFloat(s.slice(1).trim());
        if (ch === "+" && !isNaN(rest)) return { op: "add", value: rest };
        if (ch === "-" && !isNaN(rest)) return { op: "sub", value: rest };
        if (ch === "*" && !isNaN(rest)) return { op: "mul", value: rest };
        if (ch === "/" && !isNaN(rest)) return { op: "div", value: rest };
        if (ch === "%" && !isNaN(rest)) return { op: "percent", value: rest };
        var num = parseFloat(s);
        if (!isNaN(num)) return { op: "set", value: num };
        return { op: "set", value: typeof defaultVal === "number" ? defaultVal : 100 };
    }

    function sleep(ms) {
        return new Promise(function (resolve) { setTimeout(resolve, ms); });
    }

    async function executeMacro(macro) {
        if (!macro || !Array.isArray(macro.steps) || !macro.steps.length) {
            return { ok: false, error: "Macro has no steps" };
        }
        var completed = 0;
        var errors = [];
        for (var i = 0; i < macro.steps.length; i++) {
            var step = macro.steps[i];
            if (!step) continue;
            if (step.step_type === "wait_ms") {
                await sleep(Math.min(Number(step.ms) || 100, 10000));
                completed++;
            } else if (step.step_type === "premiere") {
                var cmd = Object.assign({}, step);
                delete cmd.step_type;
                var res = await evalInPremiere(cmd);
                if (res && res.ok) {
                    completed++;
                } else {
                    errors.push((res && res.error) ? res.error : ("Step " + (i + 1) + " failed"));
                }
            }
        }
        return {
            ok: errors.length === 0,
            completed: completed,
            total: macro.steps.length,
            errors: errors,
            error: errors.length ? errors[0] : null
        };
    }

    async function executeCatalogItem(item, mathExpr, allMacros) {
        if (!item) return { ok: false, error: "Invalid item" };
        if (item.category === "UserMacro" || (item.id && item.id.indexOf("macro.") === 0)) {
            var macro = item._macro;
            if (!macro && Array.isArray(allMacros)) {
                macro = allMacros.find(function (m) { return m.id === item.id; });
            }
            if (!macro) {
                macro = loadMacros().find(function (m) { return m.id === item.id; });
            }
            return executeMacro(macro);
        }

        var ex = item._exec;
        if (!ex) {
            if (item.category === "VideoEffect") ex = { kind: "effect", name: item.name, is_video: true };
            else if (item.category === "AudioEffect") ex = { kind: "effect", name: item.name, is_video: false };
            else if (item.category === "VideoTransition") ex = { kind: "transition", name: item.name, is_video: true };
            else if (item.category === "AudioTransition") ex = { kind: "transition", name: item.name, is_video: false };
            else ex = { kind: "effect", name: item.name, is_video: true };
        }

        if (ex.kind === "premiere") {
            return evalInPremiere(ex.cmd);
        }
        if (ex.kind === "effect") {
            return evalInPremiere({ action: "apply_effect", name: ex.name, is_video: ex.is_video !== false });
        }
        if (ex.kind === "transition") {
            return evalInPremiere({ action: "apply_transition", name: ex.name, is_video: ex.is_video !== false });
        }
        if (ex.kind === "clip_prop") {
            var parsed = parseMathExpr(mathExpr, ex.defaultVal);
            return evalInPremiere({
                action: "set_clip_property",
                component: ex.component,
                param: ex.param,
                op: parsed.op,
                value: parsed.value,
                axis: typeof ex.axis === "number" ? ex.axis : null
            });
        }
        return { ok: false, error: "Unsupported command type" };
    }

    var api = {
        VERSION: ENGINE_VERSION,
        BRIDGE_URL: BRIDGE_URL,
        isWindows: isWindows,
        detectIsWindows: detectIsWindows,
        getNodeRequire: getNodeRequire,
        getNodeProcess: getNodeProcess,
        getUserConfigDir: getUserConfigDir,
        getDefaultSettings: getDefaultSettings,
        parseShortcutStr: parseShortcutStr,
        loadSettings: loadSettings,
        saveSettings: saveSettings,
        loadMacros: loadMacros,
        saveMacros: saveMacros,
        resolveHostJsxPath: resolveHostJsxPath,
        evalInPremiere: evalInPremiere,
        loadFullCatalog: loadFullCatalog,
        parseMathExpr: parseMathExpr,
        executeMacro: executeMacro,
        executeCatalogItem: executeCatalogItem
    };

    if (global) {
        global.ArzCepEngine = api;
    }
    if (typeof module !== "undefined" && module.exports) {
        module.exports = api;
    }
})(typeof window !== "undefined" ? window : this);
