//! Complete Adobe Premiere Command Catalog + Live `QE DOM` Host Effects/Plugins/Transitions Inventory
//! + Built-in Adobe Dictionary + Dynamic `.prfpset` Presets + User Macros.

use crate::macro_engine::UserMacro;
use crate::premiere_presets::CompiledPremierePreset;
use crate::search::{CommandCategory, CommandEntry};
use crate::settings::user_config_dir;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

/// Live inventory reported directly by Adobe Premiere (`qe.project.get*List()`) and cached to disk
/// so ALL native Adobe effects/transitions AND all third-party plugins (`.aex`/`.prm`/VST) appear immediately!
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PremiereHostInventory {
    #[serde(default)]
    pub pref_path: String,
    #[serde(default)]
    pub app_path: String,
    #[serde(default)]
    pub video_effects: Vec<String>,
    #[serde(default)]
    pub audio_effects: Vec<String>,
    #[serde(default)]
    pub video_transitions: Vec<String>,
    #[serde(default)]
    pub audio_transitions: Vec<String>,
}

pub fn host_inventory_cache_path() -> PathBuf {
    user_config_dir().join("host_inventory.json")
}

pub fn load_cached_host_inventory() -> PremiereHostInventory {
    fs::read_to_string(host_inventory_cache_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_cached_host_inventory(inv: &PremiereHostInventory) {
    if let Ok(json) = serde_json::to_string_pretty(inv) {
        let _ = fs::write(host_inventory_cache_path(), json);
    }
}

#[derive(Debug, Clone)]
pub enum CommandPayload {
    ChangeOpenShortcut,
    UserMacro(UserMacro),
    ClipProperty {
        component: &'static str,
        param: &'static str,
        dual_axis: bool,
    },
    PremiereEffect {
        display_name: String,
        is_video: bool,
    },
    PremiereTransition {
        display_name: String,
        is_video: bool,
    },
    UserPreset(Arc<CompiledPremierePreset>),
    TrimToPlayhead {
        trim_in: bool,
    },
    MoveClipToPlayhead {
        align_start: bool,
    },
    NestClips,
    AddSequenceMarker,
    AddClipMarker,
    MovePlayhead,
    SelectRelativeToPlayhead {
        after: bool,
    },
    ToggleMuteAllTracks {
        is_video: bool,
    },
    MenuBarClick(Vec<String>),
}

#[derive(Debug, Clone)]
pub struct ActionItem {
    pub entry: CommandEntry,
    pub payload: CommandPayload,
}

const DEFAULT_VIDEO_EFFECTS: &[&str] = &[
    // Transform, Distort & Perspective
    "Transform", "Crop", "Warp Stabilizer", "Corner Pin", "Lens Distortion", "Mirror",
    "Offset", "Magnify", "Spherize", "Turbulent Displace", "Twirl", "Wave Warp",
    "Basic 3D", "Drop Shadow", "Bevel Alpha", "Bevel Edges", "Edge Feather", "Rolling Shutter Repair",
    // Blur & Sharpen
    "Gaussian Blur", "Camera Blur", "Directional Blur", "Channel Blur", "Compound Blur",
    "Fast Blur", "Sharpen", "Unsharp Mask", "Reduce Interlace Flicker",
    // Color Correction & Lumetri
    "Lumetri Color", "ASC CDL", "Brightness & Contrast", "Change Color", "Change to Color",
    "Channel Mixer", "Color Balance", "Color Balance (HLS)", "Leave Color", "Tint",
    "Posterize", "RGB Curves", "Luma Corrector", "Luma Curve", "Three-Way Color Corrector",
    "Video Limiter", "Broadcast Colors", "Black & White", "Invert",
    // Keying & Matte
    "Ultra Key", "Track Matte Key", "Luma Key", "Color Key", "Alpha Adjust",
    "Difference Matte", "Image Matte Key", "Non Red Key", "Remove Matte",
    // Generate & Stylize
    "4-Color Gradient", "Ramp", "Cell Pattern", "Checkerboard", "Circle", "Ellipse",
    "Eyedropper Fill", "Grid", "Lens Flare", "Lightning", "Paint Bucket", "Write-on",
    "Alpha Glow", "Brush Strokes", "Color Emboss", "Emboss", "Find Edges", "Mosaic",
    "Noise", "Posterize Time", "Replicate", "Roughen Edges", "Solarize", "Strobe Light",
    "Texturize", "Threshold",
    // Time, Video, Immersive & Utility
    "Echo", "Timecode", "Clip Name", "Simple Text", "SDR Conform", "Cineon Converter",
    "Tone Mapper", "VR Blur", "VR Chromatic Aberrations", "VR Color Gradients",
    "VR De-Noise", "VR Digital Glitch", "VR Fractal Noise", "VR Glow", "VR Plane to Sphere",
    "VR Projection", "VR Rotate Sphere", "VR Sharpen",
];

const DEFAULT_AUDIO_EFFECTS: &[&str] = &[
    "DeNoise", "DeHummer", "DeEsser", "DeClicker", "DeClipper", "DeReverb",
    "Hard Limiter", "Single-band Compressor", "Multiband Compressor", "Tube-modeled Compressor",
    "Dynamics", "Dynamics Processing", "Parametric Equalizer", "Graphic Equalizer (10 Bands)",
    "Graphic Equalizer (20 Bands)", "Graphic Equalizer (30 Bands)", "Simple Parametric EQ",
    "Studio Reverb", "Convolution Reverb", "Surround Reverb", "Full Reverb",
    "Analog Delay", "Delay", "Multitap Delay", "Chorus/Flanger", "Flanger", "Phaser",
    "Vocal Enhancer", "Mastering", "Loudness Radar", "Stereo Expander", "Channel Mixer",
    "Fill Left with Right", "Fill Right with Left", "Swap Channels", "Highpass", "Lowpass",
    "Notch Filter", "FFT Filter", "Scientific Filter", "Pitch Shifter", "Distortion",
    "GuitarSuite", "Automatic Click Remover", "Invert", "Mute", "Volume", "Channel Volume", "Balance",
];

const DEFAULT_VIDEO_TRANSITIONS: &[&str] = &[
    "Cross Dissolve", "Dip to Black", "Dip to White", "Film Dissolve", "Additive Dissolve",
    "Morph Cut", "Non-Additive Dissolve", "Push", "Slide", "Band Slide", "Center Split",
    "Split", "Whip", "Barn Doors", "Band Wipe", "Checker Wipe", "CheckerBoard", "Clock Wipe",
    "Gradient Wipe", "Inset", "Iris Box", "Iris Cross", "Iris Diamond", "Iris Round",
    "Paint Splatter", "Pinwheel", "Radial Wipe", "Venetian Blinds", "Wipe", "Wedge Wipe",
    "Zig-Zag Blocks", "Random Blocks", "Random Wipe", "Cross Zoom", "Page Peel", "Page Turn",
    "Cube Spin", "Flip Over", "VR Chroma Leaks", "VR Gradient Wipe", "VR Iris Wipe",
    "VR Light Leaks", "VR Light Rays", "VR Mobius Zoom", "VR Random Blocks", "VR Spherical Blur",
];

const DEFAULT_AUDIO_TRANSITIONS: &[&str] = &[
    "Constant Power", "Constant Gain", "Exponential Fade",
];

pub fn build_premiere_catalog(
    user_presets: &[Arc<CompiledPremierePreset>],
    user_macros: &[UserMacro],
    host_inv: &PremiereHostInventory,
) -> Vec<ActionItem> {
    let mut items = Vec::with_capacity(user_presets.len() + 400);
    for m in user_macros {
        items.push(ActionItem {
            entry: CommandEntry::new(
                m.id.clone(),
                m.name.clone(),
                CommandCategory::UserMacro,
                false,
                true,
            ),
            payload: CommandPayload::UserMacro(m.clone()),
        });
    }

    items.extend(vec![
        ActionItem {
            entry: CommandEntry::new("pref.shortcut", "Change Open Shortcut", CommandCategory::Preferences, true, true),
            payload: CommandPayload::ChangeOpenShortcut,
        },
        // --- Clip Transform & Audio Properties (with Inline Relative Calculator + Keyframe) ---
        ActionItem {
            entry: CommandEntry::new("cl.scale", "Scale", CommandCategory::Clip, true, true),
            payload: CommandPayload::ClipProperty { component: "Motion", param: "Scale", dual_axis: false },
        },
        ActionItem {
            entry: CommandEntry::new("cl.position", "Position", CommandCategory::Clip, true, true),
            payload: CommandPayload::ClipProperty { component: "Motion", param: "Position", dual_axis: true },
        },
        ActionItem {
            entry: CommandEntry::new("cl.rotation", "Rotation", CommandCategory::Clip, true, true),
            payload: CommandPayload::ClipProperty { component: "Motion", param: "Rotation", dual_axis: false },
        },
        ActionItem {
            entry: CommandEntry::new("cl.anchor", "Anchor Point", CommandCategory::Clip, true, true),
            payload: CommandPayload::ClipProperty { component: "Motion", param: "Anchor Point", dual_axis: true },
        },
        ActionItem {
            entry: CommandEntry::new("cl.opacity", "Opacity", CommandCategory::Clip, true, true),
            payload: CommandPayload::ClipProperty { component: "Opacity", param: "Opacity", dual_axis: false },
        },
        ActionItem {
            entry: CommandEntry::new("cl.volume", "Volume (Level dB)", CommandCategory::Clip, true, true),
            payload: CommandPayload::ClipProperty { component: "Volume", param: "Level", dual_axis: false },
        },

        // --- Timeline & Clip Editing Operations ---
        ActionItem {
            entry: CommandEntry::new("cl.nest", "Nest Clips", CommandCategory::Clip, true, true),
            payload: CommandPayload::NestClips,
        },
        ActionItem {
            entry: CommandEntry::new("cl.trim_in", "Trim In Point to Playhead", CommandCategory::Clip, false, true),
            payload: CommandPayload::TrimToPlayhead { trim_in: true },
        },
        ActionItem {
            entry: CommandEntry::new("cl.trim_out", "Trim Out Point to Playhead", CommandCategory::Clip, false, true),
            payload: CommandPayload::TrimToPlayhead { trim_in: false },
        },
        ActionItem {
            entry: CommandEntry::new("cl.move_start", "Move Clip Start to Playhead", CommandCategory::Clip, false, true),
            payload: CommandPayload::MoveClipToPlayhead { align_start: true },
        },
        ActionItem {
            entry: CommandEntry::new("cl.move_end", "Move Clip End to Playhead", CommandCategory::Clip, false, true),
            payload: CommandPayload::MoveClipToPlayhead { align_start: false },
        },
        ActionItem {
            entry: CommandEntry::new("sq.marker_seq", "Add Marker to Sequence", CommandCategory::Timeline, true, true),
            payload: CommandPayload::AddSequenceMarker,
        },
        ActionItem {
            entry: CommandEntry::new("sq.marker_clip", "Add Marker to Clip", CommandCategory::Timeline, true, true),
            payload: CommandPayload::AddClipMarker,
        },
        ActionItem {
            entry: CommandEntry::new("sq.move_playhead", "Move Playhead (Frames +/-)", CommandCategory::Timeline, true, true),
            payload: CommandPayload::MovePlayhead,
        },
        ActionItem {
            entry: CommandEntry::new("sl.after", "Select All Clips after Playhead", CommandCategory::Selection, false, true),
            payload: CommandPayload::SelectRelativeToPlayhead { after: true },
        },
        ActionItem {
            entry: CommandEntry::new("sl.before", "Select All Clips before Playhead", CommandCategory::Selection, false, true),
            payload: CommandPayload::SelectRelativeToPlayhead { after: false },
        },
        ActionItem {
            entry: CommandEntry::new("sq.mute_v", "Toggle Mute All Video Tracks", CommandCategory::Timeline, false, true),
            payload: CommandPayload::ToggleMuteAllTracks { is_video: true },
        },
        ActionItem {
            entry: CommandEntry::new("sq.mute_a", "Toggle Mute All Audio Tracks", CommandCategory::Timeline, false, true),
            payload: CommandPayload::ToggleMuteAllTracks { is_video: false },
        },

        // --- Direct Win32 Menu-Bar Actions ---
        ActionItem {
            entry: CommandEntry::new("mn.scale_frame", "Scale to Frame Size", CommandCategory::Clip, false, true),
            payload: CommandPayload::MenuBarClick(vec!["Clip".into(), "Video Options".into(), "Scale to Frame Size".into()]),
        },
        ActionItem {
            entry: CommandEntry::new("mn.set_frame", "Set to Frame Size", CommandCategory::Clip, false, true),
            payload: CommandPayload::MenuBarClick(vec!["Clip".into(), "Video Options".into(), "Set to Frame Size".into()]),
        },
        ActionItem {
            entry: CommandEntry::new("mn.frame_hold", "Add Frame Hold", CommandCategory::Clip, false, true),
            payload: CommandPayload::MenuBarClick(vec!["Clip".into(), "Video Options".into(), "Add Frame Hold".into()]),
        },
        ActionItem {
            entry: CommandEntry::new("mn.scene_detect", "Scene Edit Detection", CommandCategory::Clip, false, true),
            payload: CommandPayload::MenuBarClick(vec!["Clip".into(), "Scene Edit Detection".into()]),
        },
        ActionItem {
            entry: CommandEntry::new("mn.audio_gain", "Audio Gain", CommandCategory::Clip, false, true),
            payload: CommandPayload::MenuBarClick(vec!["Clip".into(), "Audio Options".into(), "Audio Gain".into()]),
        },
        ActionItem {
            entry: CommandEntry::new("mn.speed_dur", "Speed/Duration", CommandCategory::Clip, false, true),
            payload: CommandPayload::MenuBarClick(vec!["Clip".into(), "Speed/Duration".into()]),
        },
        ActionItem {
            entry: CommandEntry::new("mn.unlink", "Unlink", CommandCategory::Clip, false, true),
            payload: CommandPayload::MenuBarClick(vec!["Clip".into(), "Unlink".into()]),
        },
        ActionItem {
            entry: CommandEntry::new("mn.render_in_out", "Render In to Out", CommandCategory::Timeline, false, true),
            payload: CommandPayload::MenuBarClick(vec!["Sequence".into(), "Render In to Out".into()]),
        },
        ActionItem {
            entry: CommandEntry::new("mn.render_fx", "Render Effects in to Out", CommandCategory::Timeline, false, true),
            payload: CommandPayload::MenuBarClick(vec!["Sequence".into(), "Render Effects in to Out".into()]),
        },
        ActionItem {
            entry: CommandEntry::new("mn.close_gap", "Close Gap", CommandCategory::Timeline, false, true),
            payload: CommandPayload::MenuBarClick(vec!["Sequence".into(), "Close Gap".into()]),
        },
    ]);

    fn push_effects(
        items: &mut Vec<ActionItem>,
        live: &[String],
        defaults: &[&str],
        is_video: bool,
        prefix: &str,
        cat: CommandCategory,
    ) {
        let mut seen = HashSet::new();
        for skip in ["motion", "opacity", "time remapping", "panner", "stereo mixer"] {
            seen.insert(skip.to_string());
        }
        let iter = live
            .iter()
            .map(String::as_str)
            .chain(defaults.iter().copied());
        for raw_name in iter {
            let trimmed = raw_name.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = trimmed.to_lowercase();
            if seen.insert(key.clone()) {
                let id = format!("{prefix}.{}", key.replace(' ', "_"));
                items.push(ActionItem {
                    entry: CommandEntry::new(id, trimmed, cat, false, true),
                    payload: CommandPayload::PremiereEffect {
                        display_name: trimmed.to_string(),
                        is_video,
                    },
                });
            }
        }
    }

    fn push_transitions(
        items: &mut Vec<ActionItem>,
        live: &[String],
        defaults: &[&str],
        is_video: bool,
        prefix: &str,
        cat: CommandCategory,
    ) {
        let mut seen = HashSet::new();
        let iter = live
            .iter()
            .map(String::as_str)
            .chain(defaults.iter().copied());
        for raw_name in iter {
            let trimmed = raw_name.trim();
            if trimmed.is_empty() {
                continue;
            }
            let key = trimmed.to_lowercase();
            if seen.insert(key.clone()) {
                let id = format!("{prefix}.{}", key.replace(' ', "_"));
                items.push(ActionItem {
                    entry: CommandEntry::new(id, trimmed, cat, false, true),
                    payload: CommandPayload::PremiereTransition {
                        display_name: trimmed.to_string(),
                        is_video,
                    },
                });
            }
        }
    }

    push_effects(&mut items, &host_inv.video_effects, DEFAULT_VIDEO_EFFECTS, true, "vf", CommandCategory::VideoEffect);
    push_effects(&mut items, &host_inv.audio_effects, DEFAULT_AUDIO_EFFECTS, false, "af", CommandCategory::AudioEffect);
    push_transitions(&mut items, &host_inv.video_transitions, DEFAULT_VIDEO_TRANSITIONS, true, "vt", CommandCategory::VideoTransition);
    push_transitions(&mut items, &host_inv.audio_transitions, DEFAULT_AUDIO_TRANSITIONS, false, "at", CommandCategory::AudioTransition);

    // Append all compiled user, custom-bin, shortcut, audio, transition, Factory & Lumetri `.prfpset` presets!
    for (idx, preset) in user_presets.iter().enumerate() {
        let cat = if preset.is_transition {
            if preset.is_video {
                CommandCategory::VideoTransition
            } else {
                CommandCategory::AudioTransition
            }
        } else if preset.is_video {
            CommandCategory::VideoPreset
        } else {
            CommandCategory::AudioPreset
        };
        let preview_key = if !preset.primary_match_name().is_empty() {
            preset.primary_match_name().to_string()
        } else {
            preset.primary_display_name().to_string()
        };
        items.push(ActionItem {
            entry: CommandEntry::with_folder_and_match(
                format!("preset.{idx}"),
                preset.preset_name.clone(),
                preset.folder_path.clone(),
                preview_key,
                cat,
                false,
                true,
            ),
            payload: CommandPayload::UserPreset(Arc::clone(preset)),
        });
    }

    items
}
