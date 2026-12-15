//! User Macro (Multi-step Command) schema, `macros.json` loader, & sequential background runner.

use crate::bridge::{PremiereCommand, SharedBridgeState};
use crate::win32_input::{send_key_chord, trigger_premiere_menu};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "step_type", rename_all = "snake_case")]
pub enum MacroStep {
    /// Enqueue an Adobe Premiere ExtendScript bridge command
    Premiere(PremiereCommand),
    /// Synthesize a keyboard shortcut directly into Adobe Premiere (`SendInput`)
    KeyShortcut {
        key_code: u16,
        ctrl: bool,
        alt: bool,
        shift: bool,
    },
    /// Click a top-level Adobe Premiere menu path via Win32 `WM_COMMAND`
    MenuClick {
        menu_path: Vec<String>,
    },
    /// Explicit pause in milliseconds between steps
    WaitMs {
        ms: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserMacro {
    pub id: String,
    pub name: String,
    pub shortcut_vk: Option<u16>,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub steps: Vec<MacroStep>,
}

pub fn load_user_macros(path: &Path) -> Vec<UserMacro> {
    let raw = fs::read_to_string(crate::settings::macros_file_path())
        .or_else(|_| fs::read_to_string(path))
        .unwrap_or_default();
    if raw.trim().is_empty() {
        return Vec::new();
    }
    serde_json::from_str::<Vec<UserMacro>>(&raw).unwrap_or_default()
}

pub fn execute_user_macro_async(user_macro: UserMacro, bridge: SharedBridgeState) {
    thread::spawn(move || {
        for step in user_macro.steps {
            match step {
                MacroStep::Premiere(cmd) => {
                    if let Ok(mut guard) = bridge.lock() {
                        guard.pending_commands.push_back(cmd);
                    }
                }
                MacroStep::KeyShortcut { key_code, ctrl, alt, shift } => {
                    send_key_chord(key_code, ctrl, alt, shift);
                }
                MacroStep::MenuClick { menu_path } => {
                    let _ = trigger_premiere_menu(&menu_path);
                }
                MacroStep::WaitMs { ms } => {
                    thread::sleep(Duration::from_millis(ms));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cep_generated_macros_json_deserializes_cleanly() {
        let cep_json = r#"[
            {
                "id": "macro.1765800000000",
                "name": "mac1.1",
                "shortcut_vk": null,
                "ctrl": false,
                "alt": false,
                "shift": false,
                "steps": [
                    {
                        "step_type": "premiere",
                        "action": "set_clip_property",
                        "component": "Motion",
                        "param": "Scale",
                        "op": "mul",
                        "value": 1.15,
                        "axis": null
                    },
                    {
                        "step_type": "premiere",
                        "action": "apply_effect",
                        "name": "Gaussian Blur",
                        "is_video": true
                    },
                    {
                        "step_type": "premiere",
                        "action": "apply_effect",
                        "name": "Lumetri Color",
                        "is_video": true
                    },
                    {
                        "step_type": "wait_ms",
                        "ms": 100
                    }
                ]
            }
        ]"#;

        let parsed: Vec<UserMacro> =
            serde_json::from_str(cep_json).expect("CEP macros.json must deserialize into Vec<UserMacro>");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "mac1.1");
        assert_eq!(parsed[0].steps.len(), 4);
    }
}
