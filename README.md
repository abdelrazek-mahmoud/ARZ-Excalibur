# ARZ-Excalibur v1.0.0

**Native Rust Spotlight Command Bar, 60-FPS Effect Video Preview Grid, `.prfpset` XML Compiler & Macro Engine for Adobe Premiere**

Built by **ARZ Studio** with a **True Transparent Glass UI** — combining zero-latency native `Rust` execution (`WH_KEYBOARD_LL` + `egui` GPU rendering + `quick-xml`) with an auto-managed Adobe Premiere lifecycle and official CEP Panel integration.

---

## Key Features

- **Premiere-Bound Auto Lifecycle (Zero 24/7 Background Bloat):** Starts silently (`--managed-by-premiere`) **only** when Adobe Premiere opens, and terminates automatically the instant Adobe Premiere closes.
- **True Transparent Spotlight Command Bar (`Alt + Space`):** Sleek glass search bar that expands into a **3-Column Visual Effect Preview Grid** displaying live Adobe Premiere effect video previews and custom preset bin folders.
- **Streaming `.prfpset` Preset Compiler:** Automatically discovers and parses Adobe Premiere's `Effect Presets and Custom Items.prfpset` plus Factory & Lumetri presets via `quick-xml` with live `notify` hot-reload and low memory usage even on 1 GB+ preset files.
- **Inline Relative Calculator (`+`, `-`, `*`, `/`, `%`) + Keyframes:** Modify `Scale`, `Position`, `Rotation`, `Anchor Point`, `Opacity`, and `Volume` across all selected timeline clips at once, or drop keyframes at the playhead.
- **Direct Win32 Menu-Bar Execution (`WM_COMMAND`):** Triggers top-menu Adobe Premiere commands (`Scale to Frame Size`, `Set to Frame Size`, `Scene Edit Detection`, `Audio Gain`, `Render In to Out`) without moving the cursor.
- **Dockable Adobe Premiere Panel & Visual Macro Builder:** Accessible directly inside Adobe Premiere via **`Window > Extensions > ARZ Excalibur`** to launch the Command Bar in one click, bind direct per-command hotkeys, switch between Grid and Compact List layouts, and build multi-step **User Macros**.

---

## Quick Installation (Windows x64)

### Option A — Signed ZXP Package (Recommended / Adobe Exchange)
1. Install **`ARZ-Excalibur-v1.0.0.zxp`** via **Adobe Creative Cloud** (Adobe Exchange) or any Adobe ZXP installer (such as ZXPInstaller or Anastasiy's Extension Manager).
2. Restart **Adobe Premiere**.
3. Open **`Window > Extensions > ARZ Excalibur`** to access the panel and click **Open Command Bar**, or press **`Alt + Space`** directly inside Adobe Premiere.

### Option B — Windows x64 Portable Bundle (`ARZ-Excalibur-v1.0.0-Windows-x64.zip`)
1. Extract `ARZ-Excalibur-v1.0.0-Windows-x64.zip` and run [`run-arz-excalibur.bat`](./run-arz-excalibur.bat) (or execute `powershell -ExecutionPolicy Bypass -File .\install-premiere-bridge.ps1`).
2. Restart **Adobe Premiere**.
3. Open **`Window > Extensions > ARZ Excalibur`** or press **`Alt + Space`** to summon the Command Bar.

---

## Building from Source

```powershell
cargo test
cargo build --release
```
