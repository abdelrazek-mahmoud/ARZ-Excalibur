# ARZ-Excalibur v1.0.1

**Cross-Platform Spotlight Command Bar, 60-FPS Effect Video Preview Grid, `.prfpset` XML Compiler & Macro Engine for Adobe Premiere (macOS & Windows)**

Built by **ARZ Studio** with a **True Transparent Glass UI** — combining a cross-platform Adobe Premiere CEP Panel & Spotlight Command Bar (with instant local persistence and smart clip auto-targeting on both macOS and Windows) with a zero-latency native `Rust` Windows overlay (`WH_KEYBOARD_LL` + `egui` GPU rendering + `quick-xml`).

---

## Key Features

- **Cross-Platform macOS & Windows Support:** Works out of the box inside **Adobe Premiere** on both macOS and Windows with instant local configuration persistence (`~/Library/Application Support/ARZ-Excalibur` on macOS, `%APPDATA%\ARZ-Excalibur` on Windows, plus `localStorage` fallback), zero license checks, and zero external telemetry.
- **Premiere-Bound Auto Lifecycle (Zero 24/7 Background Bloat):** On Windows x64, starts silently (`--managed-by-premiere`) **only** when Adobe Premiere opens, and terminates automatically the instant Adobe Premiere closes.
- **Spotlight Command Bar (`Alt + Space`):** Sleek glass search bar with 3-Column Grid or Compact List view, live effect video previews on Windows, and floating CEP Spotlight modal across platforms.
- **Smart Clip Auto-Targeting:** Applying effects, transitions, properties, or multi-step User Macros targets your selected clip(s) — and automatically targets the clip under the playhead when no clip is explicitly highlighted.
- **Streaming `.prfpset` Preset Compiler:** Automatically discovers and parses Adobe Premiere's `Effect Presets and Custom Items.prfpset` plus Factory & Lumetri presets via `quick-xml` with live `notify` hot-reload.
- **Inline Relative Calculator (`+`, `-`, `*`, `/`, `%`) + Keyframes:** Modify `Scale`, `Position`, `Rotation`, `Anchor Point`, `Opacity`, and `Volume` across timeline clips at once, or drop keyframes at the playhead.
- **Dockable Adobe Premiere Panel & Visual Macro Builder:** Accessible directly inside Adobe Premiere via **`Window > Extensions > ARZ Excalibur`** to launch the Command Bar in one click, bind direct per-command hotkeys, switch between Grid and Compact List layouts, and build multi-step **User Macros**.

---

## Quick Installation (macOS & Windows)

### Option A — Signed ZXP Package (Recommended / Adobe Exchange — macOS & Windows)
1. Install **`ARZ-Excalibur-v1.0.1.zxp`** via **Adobe Creative Cloud** (Adobe Exchange) or any Adobe ZXP installer (such as ZXPInstaller or Anastasiy's Extension Manager).
2. Restart **Adobe Premiere**.
3. Open **`Window > Extensions > ARZ Excalibur`** to access the `v1.0.1` panel and click **Open Command Bar**, or press **`Alt + Space`** directly inside Adobe Premiere.

### Option B — Windows x64 Portable Bundle (`ARZ-Excalibur-v1.0.1-Windows-x64.zip`)
1. Extract `ARZ-Excalibur-v1.0.1-Windows-x64.zip` and run [`run-arz-excalibur.bat`](./run-arz-excalibur.bat) (or execute `powershell -ExecutionPolicy Bypass -File .\install-premiere-bridge.ps1`).
2. Restart **Adobe Premiere**.
3. Open **`Window > Extensions > ARZ Excalibur`** or press **`Alt + Space`** to summon the Command Bar.

---

## Building & Testing from Source

```powershell
cargo test
cargo build --release
node tests/verify_cep_v101.mjs
```
