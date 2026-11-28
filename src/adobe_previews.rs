//! Adobe Premiere Pro 2027 Official `Effects Preview` Loader (`.jpg`/`.png` Thumbnails + Live `.mp4` Hover Video).
//! Discovers `C:\Program Files\Adobe\Adobe Premiere Pro 202*\Effects Preview`, maps every Effect, Transition,
//! and Preset (`MatchName` or `DisplayName`) to its official visual card artwork, loads `.jpg` stills off-thread,
//! and decodes `.mp4` hover animations off-thread via `ffmpeg` (`CREATE_NO_WINDOW`) for zero-lag 60-FPS playback!

use crate::search::CommandCategory;
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const THUMB_W: u32 = 320;
const THUMB_H: u32 = 180;
const VIDEO_FPS: f64 = 24.0;
const MAX_VIDEO_FRAMES: usize = 60;
const VIDEO_LRU_CAP: usize = 10;

#[derive(Clone)]
struct PreviewAssetPaths {
    stem: String,
    image_path: PathBuf,
    video_path: Option<PathBuf>,
}

pub struct DecodedVideoClip {
    pub stem: String,
    pub frames: Vec<ColorImage>,
}

pub struct AdobePreviewManager {
    by_norm_key: HashMap<String, PreviewAssetPaths>,
    by_stem: HashMap<String, PreviewAssetPaths>,
    fallback_paths: HashMap<String, PathBuf>,
    textures: HashMap<String, TextureHandle>,
    requested_thumbs: HashSet<String>,
    thumb_req_tx: Sender<(String, PathBuf)>,
    thumb_ready_rx: Receiver<(String, ColorImage)>,

    video_req_tx: Sender<(String, PathBuf)>,
    video_ready_rx: Receiver<DecodedVideoClip>,
    requested_video_stem: Option<String>,
    hover_settle_target: Option<(String, Instant)>,
    video_lru: VecDeque<DecodedVideoClip>,
    active_video_tex: Option<TextureHandle>,
    active_video_frame_key: (String, usize),
}

fn normalize_lookup(s: &str) -> String {
    let mut clean = s.trim().to_lowercase();
    if let Some(stripped) = clean.strip_suffix("(legacy)") {
        clean = stripped.trim().to_string();
    }
    clean
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn discover_effects_preview_dir(app_install_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = app_install_dir {
        let p = dir.join("Effects Preview");
        if p.is_dir() {
            return Some(p);
        }
    }
    let adobe_root = Path::new(r"C:\Program Files\Adobe");
    let mut candidates: Vec<PathBuf> = fs::read_dir(adobe_root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .map(|n| {
                        n.to_string_lossy()
                            .to_lowercase()
                            .starts_with("adobe premiere pro")
                    })
                    .unwrap_or(false)
                && p.join("Effects Preview").is_dir()
        })
        .collect();
    candidates.sort_by(|a, b| b.cmp(a));
    candidates.into_iter().next().map(|p| p.join("Effects Preview"))
}

fn find_ffmpeg_binary() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from(r"C:\Program Files\FFmpeg\ffmpeg.exe"),
        PathBuf::from(r"C:\Program Files\FFmpeg\bin\ffmpeg.exe"),
        PathBuf::from("ffmpeg.exe"),
    ];
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    // Check PATH via `Command` only if direct path wasn't found
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let p = dir.join("ffmpeg.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn decode_still_image(path: &Path) -> Option<ColorImage> {
    let img = image::open(path).ok()?;
    let resized = img.resize_to_fill(THUMB_W, THUMB_H, image::imageops::FilterType::Triangle);
    let rgba = resized.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

fn decode_mp4_frames(ffmpeg_bin: &Path, mp4_path: &Path) -> Option<Vec<ColorImage>> {
    let mut cmd = Command::new(ffmpeg_bin);
    cmd.args([
        "-hide_banner",
        "-loglevel",
        "error",
        "-i",
    ])
    .arg(mp4_path)
    .args([
        "-vf",
        "scale=320:180:force_original_aspect_ratio=increase,crop=320:180,fps=24",
        "-frames:v",
        &MAX_VIDEO_FRAMES.to_string(),
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let frame_bytes = (THUMB_W as usize) * (THUMB_H as usize) * 4;
    let mut frames = Vec::with_capacity(36);

    loop {
        let mut buf = vec![0u8; frame_bytes];
        let mut read_total = 0usize;
        while read_total < frame_bytes {
            match stdout.read(&mut buf[read_total..]) {
                Ok(0) => break,
                Ok(n) => read_total += n,
                Err(_) => break,
            }
        }
        if read_total < frame_bytes {
            break;
        }
        frames.push(ColorImage::from_rgba_unmultiplied(
            [THUMB_W as usize, THUMB_H as usize],
            &buf,
        ));
        if frames.len() >= MAX_VIDEO_FRAMES {
            break;
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    if frames.is_empty() {
        None
    } else {
        Some(frames)
    }
}

/// Official Adobe internal stem -> human DisplayName alias table for irregular effect/transition names
const EXPLICIT_STEM_ALIASES: &[(&str, &[&str])] = &[
    ("AE.ADBE Geometry2", &["Transform", "Scale", "Position", "Rotation", "Anchor Point"]),
    ("AE.ADBE SubspaceStabilizer", &["Warp Stabilizer"]),
    ("AE.ADBE Lumetri", &["Lumetri Color", "Lumetri"]),
    ("AE.ADBE AEASCCDL", &["ASC CDL"]),
    ("AE.ADBE AEFilterAutoFramer", &["Auto Reframe"]),
    ("AE.ADBE 4ColorGradient", &["4-Color Gradient"]),
    ("AE.ADBE Brightness & Contrast 2", &["Brightness & Contrast"]),
    ("AE.ADBE Unsharp Mask2", &["Unsharp Mask"]),
    ("AE.ADBE DigitalVideoLimiter", &["Video Limiter"]),
    ("AE.ADBE LightingEffect", &["Lighting Effects"]),
    ("AE.ADBE Strobe", &["Strobe Light"]),
    ("AE.ADBE PPro Metadata", &["Metadata & Timecode Burn-in", "Timecode", "Clip Name"]),
    ("AE.ADBE PPro SimpleText", &["Simple Text", "Text"]),
    ("AE.ADBE Legacy Key Luma", &["Luma Key"]),
    ("AE.ADBE Legacy Key Track Matte", &["Track Matte Key"]),
    ("AE.ADBE MorphCut", &["Morph Cut"]),
    ("AE.ADBE_Noise_FX", &["Noise"]),
    ("AE.Impact_Blur_FX", &["Gaussian Blur", "Fast Blur", "Camera Blur"]),
    ("AE.Impact_Channel_Mix_FX", &["Color Mixer", "Channel Mixer"]),
    ("AE.Impact_Clone_FX", &["Motion Tile", "Replicate"]),
    ("AE.Impact_Crop_FX", &["Rounded Crop", "Crop"]),
    ("AE.Impact_Emboss_FX", &["Bevel & Emboss", "Emboss", "Color Emboss"]),
    ("AE.Impact_Hue_Saturation_FX", &["Hue/Saturation"]),
    ("AE.Impact_Magnifier_FX", &["Magnify"]),
    ("AE.Impact_Rotate_FX", &["3D Rotate"]),
    ("AE.AE_Custom_Impact_Fall", &["Tumble Away"]),
    ("AE.AE_Custom_Impact_Spinback_3D", &["3D Spinback"]),
    ("AE.AE_Impact_3D_Block", &["Block Motion"]),
    ("AE.AE_Impact_3D_Flip", &["Flip Motion"]),
    ("AE.AE_Impact_Animate", &["Motion Tween"]),
    ("AE.AE_Impact_Blur_To_Color", &["Dip to Color"]),
    ("AE.AE_Impact_Burn_White", &["Burn Chroma"]),
    ("AE.AE_Impact_C-Push", &["Travel Motion"]),
    ("AE.AE_Impact_Chroma_Leaks", &["Chroma Leak"]),
    ("AE.AE_Impact_Dip_To_Black", &["Dip to Black"]),
    ("AE.AE_Impact_Dip_To_White", &["Dip to White"]),
    ("AE.AE_Impact_Dissolve", &["Cross Dissolve"]),
    ("AE.AE_Impact_Fold", &["Fold Motion"]),
    ("AE.AE_Impact_Kaleido", &["Kaleidoscope"]),
    ("AE.AE_Impact_Light_Leaks", &["Light Leak"]),
    ("AE.AE_Impact_PanelWipe", &["Panel Wipe"]),
    ("AE.AE_Impact_Phosphore", &["Phosphor"]),
    ("AE.AE_Impact_Pop", &["Pop Motion"]),
    ("AE.AE_Impact_Pull", &["Pull Motion"]),
    ("AE.AE_Impact_Rays", &["Ray"]),
    ("AE.AE_Impact_Spring", &["Spring Motion"]),
    ("AE.AE_Impact_Stripes", &["Stripe"]),
    ("AE.AE_Impact_Warp", &["Liquid Distortion"]),
    ("AE.AE_Impact_Wipe", &["Soft Wipe", "Wipe"]),
    ("AE.Mettle SkyBox Denoise", &["VR De-Noise"]),
    ("AE.Mettle SkyBox Project 2D", &["VR Plane to Sphere"]),
    ("AE.Mettle SkyBox Rays", &["VR Light Rays"]),
];

impl AdobePreviewManager {
    pub fn new(egui_ctx: egui::Context, app_install_dir: Option<&Path>) -> Self {
        let mut by_norm_key: HashMap<String, PreviewAssetPaths> = HashMap::new();
        let mut by_stem: HashMap<String, PreviewAssetPaths> = HashMap::new();
        let mut fallback_paths: HashMap<String, PathBuf> = HashMap::new();

        if let Some(preview_dir) = discover_effects_preview_dir(app_install_dir) {
            if let Ok(entries) = fs::read_dir(&preview_dir) {
                for ent in entries.flatten() {
                    let path = ent.path();
                    let ext = path
                        .extension()
                        .map(|e| e.to_string_lossy().to_lowercase())
                        .unwrap_or_default();
                    let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().to_string())
                    else {
                        continue;
                    };

                    if ext == "png" && stem.ends_with("_Fallback") {
                        fallback_paths.insert(stem, path);
                        continue;
                    }
                    if ext != "jpg" && ext != "png" {
                        continue;
                    }

                    let mp4_candidate = preview_dir.join(format!("{stem}.mp4"));
                    let video_path = if mp4_candidate.is_file() {
                        Some(mp4_candidate)
                    } else {
                        None
                    };
                    let asset = PreviewAssetPaths {
                        stem: stem.clone(),
                        image_path: path,
                        video_path,
                    };
                    by_stem.insert(stem.clone(), asset.clone());

                    // Index 1: exact normalized stem & ADBE match_name without `AE.` / `PR.` prefix
                    by_norm_key.insert(normalize_lookup(&stem), asset.clone());
                    for pfx in ["AE.", "PR."] {
                        if let Some(rest) = stem.strip_prefix(pfx) {
                            by_norm_key.insert(normalize_lookup(rest), asset.clone());
                        }
                    }

                    // Index 2: auto-derived human DisplayName from `AE.ADBE X`, `AE.Impact_X_FX`, `AE.AE_Impact_X`, `AE.Mettle SkyBox X`, `PR.ADBE X`
                    let mut derived = stem.as_str();
                    for pfx in [
                        "AE.AE_Custom_Impact_",
                        "AE.AE_Impact_",
                        "AE.Impact_",
                        "AE.ADBE ",
                        "AE.ADBE_",
                        "PR.ADBE ",
                    ] {
                        if let Some(r) = derived.strip_prefix(pfx) {
                            derived = r;
                            break;
                        }
                    }
                    if let Some(r) = derived.strip_suffix("_FX") {
                        derived = r;
                    }
                    if let Some(vr_rest) = stem.strip_prefix("AE.Mettle SkyBox ") {
                        let vr_name = format!("VR {vr_rest}");
                        by_norm_key.insert(normalize_lookup(&vr_name), asset.clone());
                    }
                    let human_derived = derived.replace('_', " ");
                    by_norm_key
                        .entry(normalize_lookup(&human_derived))
                        .or_insert_with(|| asset.clone());
                }
            }

            // Index 3: explicit Adobe irregular stem aliases
            for &(stem, aliases) in EXPLICIT_STEM_ALIASES {
                if let Some(asset) = by_stem.get(stem).cloned() {
                    for &alias in aliases {
                        by_norm_key.insert(normalize_lookup(alias), asset.clone());
                    }
                }
            }
        }

        // Background Thread A: Instant non-blocking `.jpg`/`.png` thumbnail decoder
        let (thumb_req_tx, thumb_req_rx) = mpsc::channel::<(String, PathBuf)>();
        let (thumb_done_tx, thumb_ready_rx) = mpsc::channel::<(String, ColorImage)>();
        {
            let ctx_t = egui_ctx.clone();
            thread::spawn(move || {
                while let Ok((key, path)) = thumb_req_rx.recv() {
                    if let Some(ci) = decode_still_image(&path) {
                        let _ = thumb_done_tx.send((key, ci));
                        ctx_t.request_repaint();
                    }
                }
            });
        }

        // Background Thread B: Non-blocking `ffmpeg` `.mp4` video clip decoder for selected card!
        let (video_req_tx, video_req_rx) = mpsc::channel::<(String, PathBuf)>();
        let (video_done_tx, video_ready_rx) = mpsc::channel::<DecodedVideoClip>();
        {
            let ctx_v = egui_ctx;
            let ffmpeg_opt = find_ffmpeg_binary();
            thread::spawn(move || {
                let Some(ffmpeg_bin) = ffmpeg_opt else {
                    return;
                };
                while let Ok((mut stem, mut mp4_path)) = video_req_rx.recv() {
                    // Always skip stale requests if user moved selection rapidly with arrow keys!
                    while let Ok((newer_stem, newer_path)) = video_req_rx.try_recv() {
                        stem = newer_stem;
                        mp4_path = newer_path;
                    }
                    if let Some(frames) = decode_mp4_frames(&ffmpeg_bin, &mp4_path) {
                        let _ = video_done_tx.send(DecodedVideoClip { stem, frames });
                        ctx_v.request_repaint();
                    }
                }
            });
        }

        let mut mgr = Self {
            by_norm_key,
            by_stem,
            fallback_paths,
            textures: HashMap::new(),
            requested_thumbs: HashSet::new(),
            thumb_req_tx,
            thumb_ready_rx,
            video_req_tx,
            video_ready_rx,
            requested_video_stem: None,
            hover_settle_target: None,
            video_lru: VecDeque::new(),
            active_video_tex: None,
            active_video_frame_key: (String::new(), usize::MAX),
        };

        // Pre-request the 4 lightweight category fallback PNGs immediately
        for (fb_stem, fb_path) in mgr.fallback_paths.clone() {
            mgr.requested_thumbs.insert(fb_stem.clone());
            let _ = mgr.thumb_req_tx.send((fb_stem, fb_path));
        }
        mgr
    }

    /// Drains newly decoded thumbnails & `.mp4` video frames onto the GPU (`< 0.05ms`).
    pub fn poll_ready(&mut self, ctx: &egui::Context) {
        while let Ok((key, ci)) = self.thumb_ready_rx.try_recv() {
            let tex = ctx.load_texture(format!("adobe_prev_{key}"), ci, TextureOptions::LINEAR);
            self.textures.insert(key, tex);
        }
        while let Ok(clip) = self.video_ready_rx.try_recv() {
            self.video_lru.retain(|c| c.stem != clip.stem);
            if self.video_lru.len() >= VIDEO_LRU_CAP {
                self.video_lru.pop_back();
            }
            self.video_lru.push_front(clip);
        }
    }

    fn resolve_asset(&self, display_name: &str, match_name: &str) -> Option<&PreviewAssetPaths> {
        if !match_name.is_empty() {
            if let Some(exact) = self.by_stem.get(match_name) {
                return Some(exact);
            }
            let mk = normalize_lookup(match_name);
            if let Some(hit) = self.by_norm_key.get(&mk) {
                return Some(hit);
            }
        }
        let dk = normalize_lookup(display_name);
        self.by_norm_key.get(&dk)
    }

    #[cfg(test)]
    pub fn debug_check_asset(
        &self,
        display_name: &str,
        match_name: &str,
    ) -> Option<(PathBuf, Option<PathBuf>)> {
        self.resolve_asset(display_name, match_name)
            .map(|a| (a.image_path.clone(), a.video_path.clone()))
    }

    #[cfg(test)]
    pub fn debug_test_mp4_decode(mp4_path: &Path) -> Option<usize> {
        let ff = find_ffmpeg_binary()?;
        decode_mp4_frames(&ff, mp4_path).map(|f| f.len())
    }

    /// Returns the official Premiere Pro 2027 texture for this card (animated `.mp4` frame when `is_selected`
    /// and available, otherwise crisp `.jpg` still, or official category fallback PNG if requested).
    pub fn texture_for_item(
        &mut self,
        ctx: &egui::Context,
        display_name: &str,
        match_name: &str,
        category: CommandCategory,
        is_selected: bool,
        time: f64,
    ) -> Option<egui::TextureId> {
        if let Some(asset) = self.resolve_asset(display_name, match_name).cloned() {
            // 1. If selected & has official `.mp4`, play animated video at 24 FPS!
            if is_selected {
                if let Some(mp4_path) = &asset.video_path {
                    if let Some(clip) = self.video_lru.iter().find(|c| c.stem == asset.stem) {
                        if !clip.frames.is_empty() {
                            let frame_idx = ((time * VIDEO_FPS) as usize) % clip.frames.len();
                            if self.active_video_frame_key != (asset.stem.clone(), frame_idx) {
                                let frame_ci = clip.frames[frame_idx].clone();
                                if let Some(tex) = &mut self.active_video_tex {
                                    tex.set(frame_ci, TextureOptions::LINEAR);
                                } else {
                                    self.active_video_tex = Some(ctx.load_texture(
                                        "adobe_active_mp4_video",
                                        frame_ci,
                                        TextureOptions::LINEAR,
                                    ));
                                }
                                self.active_video_frame_key = (asset.stem.clone(), frame_idx);
                            }
                            if let Some(tex) = &self.active_video_tex {
                                return Some(tex.id());
                            }
                        }
                    } else if self.requested_video_stem.as_deref() != Some(asset.stem.as_str()) {
                        let settled = match &self.hover_settle_target {
                            Some((st, since)) if st == &asset.stem => {
                                since.elapsed() >= Duration::from_millis(85)
                            }
                            _ => {
                                self.hover_settle_target = Some((asset.stem.clone(), Instant::now()));
                                false
                            }
                        };
                        if settled {
                            self.requested_video_stem = Some(asset.stem.clone());
                            let _ = self
                                .video_req_tx
                                .send((asset.stem.clone(), mp4_path.clone()));
                        }
                    }
                }
            }

            // 2. Crisp `.jpg` official thumbnail (lazy-decoded off-thread on first view)
            if let Some(tex) = self.textures.get(&asset.stem) {
                return Some(tex.id());
            }
            if self.requested_thumbs.insert(asset.stem.clone()) {
                let _ = self
                    .thumb_req_tx
                    .send((asset.stem.clone(), asset.image_path.clone()));
            }
        }

        // 3. Official Premiere Pro 2027 Fallback PNG for 3rd-party plugins without custom preview
        let fb_key = match category {
            CommandCategory::VideoEffect => Some("Video_Effects_Fallback"),
            CommandCategory::AudioEffect | CommandCategory::AudioPreset => {
                Some("Audio_Effects_Fallback")
            }
            CommandCategory::VideoTransition => Some("Video_Transitions_Fallback"),
            CommandCategory::AudioTransition => Some("Audio_Transitions_Fallback"),
            _ => None,
        };
        if let Some(k) = fb_key {
            if let Some(tex) = self.textures.get(k) {
                return Some(tex.id());
            }
        }
        None
    }
}
