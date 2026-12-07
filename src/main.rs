#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! ARZ-Excalibur — True Transparent Glass Overlay (`Version A`), 3-Column Premiere 2027 Live Video Boxes,
//! Streaming `.prfpset` + Custom-Bin Compiler, and Zero-Lag Adobe Premiere Bridge.

mod adobe_previews;
mod bridge;
mod catalog;
mod macro_engine;
mod math_expr;
mod premiere_presets;
mod preview_renderer;
mod search;
mod settings;
mod win32_input;

use adobe_previews::AdobePreviewManager;
use bridge::{
    notify_running_instance_to_open, try_start_loopback_bridge_server, PremiereCommand,
    SharedBridgeState,
};
use catalog::{
    build_premiere_catalog, load_cached_host_inventory, ActionItem, CommandPayload,
    PremiereHostInventory,
};
use eframe::egui::{self, Color32, Pos2, Rect, Rounding, Stroke, TextureHandle, Vec2};
use macro_engine::{execute_user_macro_async, load_user_macros, UserMacro};
use math_expr::ValueExpr;
use notify::{RecursiveMode, Watcher};
use premiere_presets::{
    discover_latest_user_prfpset_file, load_all_presets_cached, CompiledPremierePreset,
};
use preview_renderer::{draw_effect_preview, PreviewFrameBank};
use search::CommandCategory;
use settings::{format_shortcut, load_settings, parse_shortcut_str, save_settings, AppSettings};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{
    mpsc::{self, Receiver, Sender},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use win32_input::{
    detect_foreground_host, focus_premiere_window, hide_arz_window, is_palette_visible_flag,
    last_premiere_hwnd, set_allow_any_foreground_for_test, set_palette_visible_flag,
    set_shortcut_recording_mode, set_toggle_shortcut_binding, show_and_center_arz_window,
    start_hotkey_listener, trigger_premiere_menu, ActiveHostApp, HotkeyEvent,
};

const GRID_COLS: usize = 3;
const OVERLAY_W: f32 = 636.0;
const OVERLAY_H: f32 = 576.0;
const SEARCH_INPUT_ID: &str = "arz_spotlight_query_input";

// Version A: True Transparent Palette Accents (matches user mockup)
fn glass_card_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(36, 36, 39, 224)
}
fn glass_card_border() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 34)
}
const ACCENT_ORANGE: Color32 = Color32::from_rgb(245, 128, 34);
const ACCENT_ORANGE_BRIGHT: Color32 = Color32::from_rgb(255, 148, 54);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(245, 245, 247);
const TEXT_MUTED: Color32 = Color32::from_rgb(162, 162, 168);

struct ArzExcaliburApp {
    query: String,
    input_primary: String,
    input_secondary: String,
    selected_idx: usize,
    submenu_mode_idx: usize,
    active_submenu: Option<ActionItem>,
    actions: Vec<ActionItem>,
    loaded_presets: Vec<Arc<CompiledPremierePreset>>,
    host_inventory: PremiereHostInventory,
    user_macros: Vec<UserMacro>,
    app_settings: AppSettings,
    catalog_gen: u64,
    cached_query: String,
    cached_catalog_gen: u64,
    cached_matches: Vec<usize>,
    bridge: SharedBridgeState,
    hotkey_rx: Receiver<HotkeyEvent>,
    preset_req_tx: Sender<(Option<PathBuf>, Option<PathBuf>)>,
    preset_loaded_rx: Receiver<Vec<Arc<CompiledPremierePreset>>>,
    _preset_watcher: Option<notify::RecommendedWatcher>,
    watermark_tex: Option<TextureHandle>,
    adobe_previews: AdobePreviewManager,
    preview_bank: PreviewFrameBank,
    custom_previews: HashMap<String, TextureHandle>,
    visible: bool,
    pending_center_on_frame: bool,
    frames_since_show: u8,
    had_focus_since_show: bool,
    status_line: String,
}

fn load_embedded_watermark(ctx: &egui::Context) -> Option<TextureHandle> {
    if let Some(disk_tex) =
        try_load_png_texture(ctx, "arz_watermark", Path::new("assets/watermark.png"))
    {
        return Some(disk_tex);
    }
    let bytes = include_bytes!("../assets/watermark.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(
        "arz_watermark_embedded",
        color_img,
        egui::TextureOptions::LINEAR,
    ))
}

fn try_load_png_texture(ctx: &egui::Context, name: &str, path: &Path) -> Option<TextureHandle> {
    let img = image::open(path).ok()?.into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(name.to_string(), color_img, egui::TextureOptions::LINEAR))
}

fn draw_search_magnifier(painter: &egui::Painter, center: Pos2, color: Color32) {
    let ring_center = center + Vec2::new(-2.0, -2.0);
    painter.circle_stroke(ring_center, 6.2, Stroke::new(1.7_f32, color));
    painter.line_segment(
        [
            ring_center + Vec2::new(4.5, 4.5),
            ring_center + Vec2::new(8.8, 8.8),
        ],
        Stroke::new(1.9_f32, color),
    );
}

fn draw_keycap(ui: &mut egui::Ui, label: &str) {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::FontId::proportional(11.0),
        Color32::from_rgb(225, 225, 230),
    );
    let pad = Vec2::new(12.0, 5.0);
    let (rect, _) = ui.allocate_exact_size(galley.size() + pad, egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        Rounding::same(5.0),
        Color32::from_rgba_unmultiplied(58, 58, 64, 210),
    );
    ui.painter().rect_stroke(
        rect,
        Rounding::same(5.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
    );
    ui.painter().galley(
        rect.center() - galley.size() * 0.5,
        galley,
        Color32::from_rgb(225, 225, 230),
    );
}

impl ArzExcaliburApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        bridge: SharedBridgeState,
        start_hidden: bool,
    ) -> Self {
        // Enable Windows UI Automation (`AccessKit`) from frame 0 so Wispr Flow detects our editable textbox!
        cc.egui_ctx.enable_accesskit();

        if let Ok(font_bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "segoe_ui".into(),
                egui::FontData::from_owned(font_bytes).into(),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "segoe_ui".into());
            cc.egui_ctx.set_fonts(fonts);
        }

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.window_fill = Color32::TRANSPARENT;
        visuals.extreme_bg_color = Color32::from_rgba_unmultiplied(20, 20, 22, 210);
        visuals.override_text_color = Some(TEXT_PRIMARY);
        visuals.selection.bg_fill = ACCENT_ORANGE;
        visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(20, 12, 5));
        visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 28));
        cc.egui_ctx.set_visuals(visuals);

        let app_settings = load_settings();
        set_palette_visible_flag(!start_hidden);
        set_toggle_shortcut_binding(
            app_settings.vk,
            app_settings.ctrl,
            app_settings.alt,
            app_settings.shift,
        );
        let hotkey_rx =
            start_hotkey_listener(cc.egui_ctx.clone(), OVERLAY_W as i32, OVERLAY_H as i32);

        let host_inventory = load_cached_host_inventory();
        let initial_pref = if !host_inventory.pref_path.is_empty() {
            Some(PathBuf::from(&host_inventory.pref_path))
        } else {
            None
        };
        let initial_app = if !host_inventory.app_path.is_empty() {
            Some(PathBuf::from(&host_inventory.app_path))
        } else {
            None
        };

        // Background `.prfpset` worker (uses normalized cache paths + `Arc<CompiledPremierePreset>`)
        let (preset_req_tx, preset_req_rx) =
            mpsc::channel::<(Option<PathBuf>, Option<PathBuf>)>();
        let (preset_done_tx, preset_loaded_rx) =
            mpsc::channel::<Vec<Arc<CompiledPremierePreset>>>();
        {
            let egui_presets = cc.egui_ctx.clone();
            let bridge_presets = Arc::clone(&bridge);
            std::thread::spawn(move || {
                while let Ok((mut pref_opt, mut app_opt)) = preset_req_rx.recv() {
                    while let Ok((p2, a2)) = preset_req_rx.try_recv() {
                        if p2.is_some() {
                            pref_opt = p2;
                        }
                        if a2.is_some() {
                            app_opt = a2;
                        }
                    }
                    let list = load_all_presets_cached(pref_opt.as_deref(), app_opt.as_deref());
                    let (macs, inv, hidden) = if let Ok(guard) = bridge_presets.lock() {
                        (
                            guard.macros_snapshot.clone(),
                            guard
                                .latest_host_inventory
                                .clone()
                                .unwrap_or_else(load_cached_host_inventory),
                            load_settings().hidden_ids,
                        )
                    } else {
                        (Vec::new(), load_cached_host_inventory(), Vec::new())
                    };
                    let mut full_actions = build_premiere_catalog(&list, &macs, &inv);
                    for act in &mut full_actions {
                        act.entry.enabled = !hidden.contains(&act.entry.id);
                    }
                    let snap: Vec<_> = full_actions.into_iter().map(|a| a.entry).collect();
                    if let Ok(mut guard) = bridge_presets.lock() {
                        guard.catalog_snapshot = snap;
                    }
                    let _ = preset_done_tx.send(list);
                    egui_presets.request_repaint();
                }
            });
        }
        let _ = preset_req_tx.send((initial_pref, initial_app));

        // Debounced (2.5s quiet window) watcher on user `.prfpset`
        let mut preset_watcher = None;
        if let Some(user_prfp) = discover_latest_user_prfpset_file() {
            let dirty_ts: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));
            let dirty_writer = Arc::clone(&dirty_ts);
            let req_watch = preset_req_tx.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(500));
                let should_fire = if let Ok(mut g) = dirty_ts.lock() {
                    if let Some(t) = *g {
                        if t.elapsed() >= Duration::from_millis(2500) {
                            *g = None;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                };
                if should_fire {
                    let _ = req_watch.send((None, None));
                }
            });

            if let Ok(mut w) = notify::recommended_watcher(move |res: Result<notify::Event, _>| {
                if res.is_ok() {
                    if let Ok(mut g) = dirty_writer.lock() {
                        *g = Some(Instant::now());
                    }
                }
            }) {
                let _ = w.watch(&user_prfp, RecursiveMode::NonRecursive);
                preset_watcher = Some(w);
            }
        }

        let watermark_tex = load_embedded_watermark(&cc.egui_ctx);
        let app_dir_init = if !host_inventory.app_path.is_empty() {
            Some(PathBuf::from(&host_inventory.app_path))
        } else {
            None
        };
        let adobe_previews =
            AdobePreviewManager::new(cc.egui_ctx.clone(), app_dir_init.as_deref());
        let preview_bank = PreviewFrameBank::fallback(&cc.egui_ctx);

        let mut custom_previews = HashMap::new();
        if let Ok(entries) = std::fs::read_dir("previews") {
            for ent in entries.flatten() {
                let p = ent.path();
                if let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().to_lowercase()) {
                    if let Some(tex) = try_load_png_texture(&cc.egui_ctx, &stem, &p) {
                        custom_previews.insert(stem, tex);
                    }
                }
            }
        }

        let (_, fg_title) = detect_foreground_host();
        let user_macros = load_user_macros(Path::new("macros.json"));
        let mut actions = build_premiere_catalog(&[], &user_macros, &host_inventory);
        for act in &mut actions {
            act.entry.enabled = !app_settings.hidden_ids.contains(&act.entry.id);
        }
        let init_snap: Vec<_> = actions.iter().map(|a| a.entry.clone()).collect();
        if let Ok(mut guard) = bridge.lock() {
            guard.catalog_snapshot = init_snap;
            guard.macros_snapshot = user_macros.clone();
            guard.latest_host_inventory = Some(host_inventory.clone());
            guard.preset_refresh_tx = Some(preset_req_tx.clone());
        }

        Self {
            query: String::new(),
            input_primary: String::new(),
            input_secondary: String::new(),
            selected_idx: 0,
            submenu_mode_idx: 0,
            active_submenu: None,
            actions,
            loaded_presets: Vec::new(),
            host_inventory,
            user_macros,
            app_settings: app_settings.clone(),
            catalog_gen: 1,
            cached_query: "\u{0}".into(),
            cached_catalog_gen: 0,
            cached_matches: Vec::new(),
            bridge,
            hotkey_rx,
            preset_req_tx,
            preset_loaded_rx,
            _preset_watcher: preset_watcher,
            watermark_tex,
            adobe_previews,
            preview_bank,
            custom_previews,
            visible: !start_hidden,
            pending_center_on_frame: !start_hidden,
            frames_since_show: 0,
            had_focus_since_show: false,
            status_line: format!(
                "ARZ-Excalibur ({}) | Ready | {fg_title}",
                app_settings.toggle_shortcut
            ),
        }
    }

    fn rebuild_catalog_in_memory(&mut self) {
        let mut next = build_premiere_catalog(
            &self.loaded_presets,
            &self.user_macros,
            &self.host_inventory,
        );
        for act in &mut next {
            act.entry.enabled = !self.app_settings.hidden_ids.contains(&act.entry.id);
        }
        let snap: Vec<_> = next.iter().map(|a| a.entry.clone()).collect();
        self.actions = next;
        self.catalog_gen = self.catalog_gen.wrapping_add(1);
        if let Ok(mut guard) = self.bridge.lock() {
            guard.catalog_snapshot = snap;
        }
    }

    fn refresh_search_cache_if_needed(&mut self) {
        if self.cached_catalog_gen == self.catalog_gen && self.cached_query == self.query {
            return;
        }
        self.cached_query = self.query.clone();
        self.cached_catalog_gen = self.catalog_gen;

        let q_lower = self.query.trim().to_lowercase();
        if q_lower.is_empty() {
            // When search box is empty, surface Premiere Video Effects, Transitions & Macros first so
            // the 3-Column Boxes immediately display rich official Premiere 2027 video previews!
            let mut ordered: Vec<(u32, usize)> = Vec::with_capacity(self.actions.len());
            for (i, act) in self.actions.iter().enumerate() {
                if !act.entry.enabled {
                    continue;
                }
                let prio = match act.entry.category {
                    CommandCategory::UserMacro => 95,
                    CommandCategory::VideoEffect => 90,
                    CommandCategory::VideoTransition => 85,
                    CommandCategory::VideoPreset => 75,
                    CommandCategory::AudioEffect | CommandCategory::AudioPreset => 65,
                    CommandCategory::Clip | CommandCategory::Timeline => 60,
                    _ => 50,
                };
                ordered.push((prio, i));
            }
            ordered.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            self.cached_matches = ordered.into_iter().map(|(_, idx)| idx).collect();
            if self.selected_idx >= self.cached_matches.len() {
                self.selected_idx = 0;
            }
            return;
        }

        let q_tokens: Vec<&str> = q_lower.split_whitespace().collect();
        let mut scored: Vec<(u32, usize)> = Vec::with_capacity(256);
        for (i, act) in self.actions.iter().enumerate() {
            if let Some(sc) = act.entry.match_score_prepared(&q_lower, &q_tokens) {
                scored.push((sc, i));
            }
        }
        scored.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| self.actions[a.1].entry.name.cmp(&self.actions[b.1].entry.name))
        });
        self.cached_matches = scored.into_iter().map(|(_, idx)| idx).collect();
        if self.selected_idx >= self.cached_matches.len() {
            self.selected_idx = 0;
        }
    }

    fn enqueue_premiere(&mut self, cmd: PremiereCommand, summary: &str) {
        if let Ok(mut guard) = self.bridge.lock() {
            guard.pending_commands.push_back(cmd);
        }
        self.status_line = format!("Applied: {summary}");
    }

    fn reset_and_hide(&mut self, _ctx: &egui::Context, refocus_premiere: bool) {
        set_shortcut_recording_mode(false);
        self.active_submenu = None;
        self.query.clear();
        self.input_primary.clear();
        self.input_secondary.clear();
        self.selected_idx = 0;
        self.visible = false;
        self.pending_center_on_frame = false;
        self.had_focus_since_show = false;
        hide_arz_window();
        if refocus_premiere {
            let _ = focus_premiere_window();
        }
    }

    fn hide_and_refocus_premiere(&mut self, ctx: &egui::Context) {
        self.reset_and_hide(ctx, true);
    }

    fn execute_direct_item(&mut self, item: &ActionItem, ctx: &egui::Context) {
        match &item.payload {
            CommandPayload::UserMacro(m) => {
                execute_user_macro_async(m.clone(), Arc::clone(&self.bridge));
                self.status_line = format!("Macro: {}", m.name);
            }
            CommandPayload::PremiereEffect {
                display_name,
                is_video,
            } => {
                self.enqueue_premiere(
                    PremiereCommand::ApplyEffect {
                        name: display_name.clone(),
                        is_video: *is_video,
                    },
                    display_name,
                );
            }
            CommandPayload::PremiereTransition {
                display_name,
                is_video,
            } => {
                self.enqueue_premiere(
                    PremiereCommand::ApplyTransition {
                        name: display_name.clone(),
                        is_video: *is_video,
                    },
                    display_name,
                );
            }
            CommandPayload::UserPreset(preset) => {
                self.enqueue_premiere(
                    PremiereCommand::ApplyCompiledPreset {
                        preset: (**preset).clone(),
                    },
                    &preset.preset_name,
                );
            }
            CommandPayload::TrimToPlayhead { trim_in } => {
                self.enqueue_premiere(
                    PremiereCommand::TrimToPlayhead { trim_in: *trim_in },
                    &item.entry.name,
                );
            }
            CommandPayload::MoveClipToPlayhead { align_start } => {
                self.enqueue_premiere(
                    PremiereCommand::MoveClipToPlayhead {
                        align_start: *align_start,
                    },
                    &item.entry.name,
                );
            }
            CommandPayload::SelectRelativeToPlayhead { after } => {
                self.enqueue_premiere(
                    PremiereCommand::SelectClipsRelativeToPlayhead { after: *after },
                    &item.entry.name,
                );
            }
            CommandPayload::ToggleMuteAllTracks { is_video } => {
                self.enqueue_premiere(
                    PremiereCommand::SetTracksState {
                        track_kind: if *is_video {
                            "video".into()
                        } else {
                            "audio".into()
                        },
                        field: "mute".into(),
                        toggle: true,
                    },
                    &item.entry.name,
                );
            }
            CommandPayload::MenuBarClick(path) => match trigger_premiere_menu(path) {
                Ok(()) => self.status_line = format!("Menu: {}", path.join(" > ")),
                Err(e) => self.status_line = e,
            },
            _ => {}
        }
        self.hide_and_refocus_premiere(ctx);
    }

    fn execute_submenu(&mut self, item: &ActionItem, ctx: &egui::Context) {
        match &item.payload {
            CommandPayload::ClipProperty {
                component,
                param,
                dual_axis,
            } => {
                if self.submenu_mode_idx == 1 {
                    self.enqueue_premiere(
                        PremiereCommand::SetClipProperty {
                            component: (*component).into(),
                            param: (*param).into(),
                            op: "toggle_keyframe".into(),
                            value: 0.0,
                            axis: None,
                        },
                        &format!("{param} [Add Keyframe]"),
                    );
                } else {
                    let send_expr = |slf: &mut Self, raw: &str, axis: Option<usize>| {
                        if let Some(expr) = ValueExpr::parse(raw) {
                            let (op, val) = match expr {
                                ValueExpr::Set(v) => ("set", v),
                                ValueExpr::Add(v) => ("add", v),
                                ValueExpr::Sub(v) => ("sub", v),
                                ValueExpr::Mul(v) => ("mul", v),
                                ValueExpr::Div(v) => ("div", v),
                                ValueExpr::Percent(v) => ("percent", v),
                            };
                            slf.enqueue_premiere(
                                PremiereCommand::SetClipProperty {
                                    component: (*component).into(),
                                    param: (*param).into(),
                                    op: op.into(),
                                    value: val,
                                    axis,
                                },
                                &format!("{param} ({op} {val})"),
                            );
                        }
                    };
                    if *dual_axis {
                        send_expr(self, &self.input_primary.clone(), Some(0));
                        send_expr(self, &self.input_secondary.clone(), Some(1));
                    } else {
                        send_expr(self, &self.input_primary.clone(), None);
                    }
                }
            }
            CommandPayload::NestClips => {
                let seq_name = if self.input_primary.trim().is_empty() {
                    "Nested Sequence".into()
                } else {
                    self.input_primary.trim().to_string()
                };
                self.enqueue_premiere(
                    PremiereCommand::NestClips {
                        sequence_name: seq_name.clone(),
                        individual: false,
                    },
                    &format!("Nest -> {seq_name}"),
                );
            }
            CommandPayload::AddSequenceMarker | CommandPayload::AddClipMarker => {
                let on_clip = matches!(item.payload, CommandPayload::AddClipMarker);
                self.enqueue_premiere(
                    PremiereCommand::AddMarker {
                        name: self.input_primary.trim().to_string(),
                        color_index: 0,
                        on_clip,
                    },
                    &item.entry.name,
                );
            }
            CommandPayload::MovePlayhead => {
                if let Ok(delta) = self.input_primary.trim().replace('+', "").parse::<i64>() {
                    self.enqueue_premiere(
                        PremiereCommand::MovePlayhead {
                            delta_frames: delta,
                        },
                        &format!("Move Playhead ({delta} frames)"),
                    );
                }
            }
            _ => {}
        }
        self.hide_and_refocus_premiere(ctx);
    }
}

impl eframe::App for ArzExcaliburApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // 100% Per-Pixel Transparent Framebuffer (zero solid black corners or unpainted bars!)
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 1. Drain global Win32 hotkey & wakeup events FIRST on the main UI thread!
        while let Ok(evt) = self.hotkey_rx.try_recv() {
            match evt {
                HotkeyEvent::ShowPalette {
                    premiere_hwnd,
                    window_title,
                } => {
                    self.visible = true;
                    self.pending_center_on_frame = true;
                    self.frames_since_show = 0;
                    self.had_focus_since_show = false;
                    ctx.memory_mut(|m| m.request_focus(egui::Id::new(SEARCH_INPUT_ID)));
                    if !window_title.is_empty() {
                        self.status_line = format!("Target [0x{premiere_hwnd:x}]: {window_title}");
                    }
                }
                HotkeyEvent::HidePalette => {
                    self.hide_and_refocus_premiere(ctx);
                }
                HotkeyEvent::PasteText(raw_txt) => {
                    let clean = raw_txt.replace(['\r', '\n'], " ");
                    let trimmed = clean.trim();
                    if !trimmed.is_empty() {
                        if self.active_submenu.is_some() {
                            if !self.input_primary.is_empty() && !self.input_primary.ends_with(' ')
                            {
                                self.input_primary.push(' ');
                            }
                            self.input_primary.push_str(trimmed);
                        } else {
                            if !self.query.is_empty() && !self.query.ends_with(' ') {
                                self.query.push(' ');
                            }
                            self.query.push_str(trimmed);
                            self.selected_idx = 0;
                            let sid = egui::Id::new(SEARCH_INPUT_ID);
                            if let Some(mut st) = egui::TextEdit::load_state(ctx, sid) {
                                let ccursor = egui::text::CCursor::new(self.query.chars().count());
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                                    ccursor,
                                )));
                                st.store(ctx, sid);
                            }
                            ctx.memory_mut(|m| m.request_focus(sid));
                        }
                        self.pending_center_on_frame = true;
                        self.frames_since_show = 0;
                    }
                }
                HotkeyEvent::DirectShortcut {
                    key_code,
                    ctrl,
                    alt,
                    shift,
                    premiere_hwnd,
                } => {
                    if premiere_hwnd != 0 {
                        let mut matched_cmd: Option<ActionItem> = None;
                        for (cmd_id, sc_str) in &self.app_settings.command_shortcuts {
                            if let Some((vk, sc_c, sc_a, sc_s)) = parse_shortcut_str(sc_str) {
                                if vk == key_code && sc_c == ctrl && sc_a == alt && sc_s == shift
                                {
                                    matched_cmd = self
                                        .actions
                                        .iter()
                                        .find(|a| &a.entry.id == cmd_id)
                                        .cloned();
                                    break;
                                }
                            }
                        }
                        if let Some(chosen) = matched_cmd {
                            if chosen.entry.has_submenu {
                                self.visible = true;
                                self.pending_center_on_frame = true;
                                self.frames_since_show = 0;
                                self.had_focus_since_show = false;
                                self.active_submenu = Some(chosen);
                            } else {
                                self.execute_direct_item(&chosen, ctx);
                            }
                        } else {
                            for m in &self.user_macros {
                                if m.shortcut_vk == Some(key_code)
                                    && m.ctrl == ctrl
                                    && m.alt == alt
                                    && m.shift == shift
                                {
                                    execute_user_macro_async(m.clone(), Arc::clone(&self.bridge));
                                    self.status_line = format!(
                                        "Macro: {} (0x{:x})",
                                        m.name,
                                        last_premiere_hwnd()
                                    );
                                    break;
                                }
                            }
                        }
                    }
                }
                HotkeyEvent::RecordedToggleShortcut {
                    key_code,
                    ctrl,
                    alt,
                    shift,
                } => {
                    let label = format_shortcut(key_code, ctrl, alt, shift);
                    self.app_settings.toggle_shortcut = label.clone();
                    self.app_settings.vk = key_code;
                    self.app_settings.ctrl = ctrl;
                    self.app_settings.alt = alt;
                    self.app_settings.shift = shift;
                    let _ = save_settings(&self.app_settings);
                    self.active_submenu = None;
                    self.status_line = format!("Shortcut saved: {label}");
                }
            }
        }

        // 2. Receive background-compiled `.prfpset` presets (`O(1)` Arc pointers!)
        let mut latest_presets: Option<Vec<Arc<CompiledPremierePreset>>> = None;
        while let Ok(list) = self.preset_loaded_rx.try_recv() {
            latest_presets = Some(list);
        }
        if let Some(list) = latest_presets {
            let count = list.len();
            self.loaded_presets = list;
            self.rebuild_catalog_in_memory();
            self.status_line = format!("Presets loaded: {count}");
        }

        // 3. Drain official Premiere 2027 `.jpg` stills & `.mp4` video clips
        self.adobe_previews.poll_ready(ctx);

        // 4. Reload settings, macros, or live Premiere `QE DOM` host inventory
        let (reload_cfg, reload_macs, new_inv) = if let Ok(mut guard) = self.bridge.lock() {
            let rc = guard.reload_settings_flag;
            let rm = guard.reload_macros_flag;
            let ri = guard.reload_inventory_flag;
            guard.reload_settings_flag = false;
            guard.reload_macros_flag = false;
            guard.reload_inventory_flag = false;
            let inv_opt = if ri {
                guard.latest_host_inventory.clone()
            } else {
                None
            };
            (rc, rm, inv_opt)
        } else {
            (false, false, None)
        };

        if reload_cfg {
            self.app_settings = load_settings();
            for act in &mut self.actions {
                act.entry.enabled = !self.app_settings.hidden_ids.contains(&act.entry.id);
            }
            self.catalog_gen = self.catalog_gen.wrapping_add(1);
        }
        if reload_macs {
            self.user_macros = load_user_macros(Path::new("macros.json"));
            self.rebuild_catalog_in_memory();
        }
        if let Some(inv) = new_inv {
            let pref_changed =
                !inv.pref_path.is_empty() && inv.pref_path != self.host_inventory.pref_path;
            let app_changed =
                !inv.app_path.is_empty() && inv.app_path != self.host_inventory.app_path;
            let p_opt = if !inv.pref_path.is_empty() {
                Some(PathBuf::from(&inv.pref_path))
            } else {
                None
            };
            let a_opt = if !inv.app_path.is_empty() {
                Some(PathBuf::from(&inv.app_path))
            } else {
                None
            };
            self.host_inventory = inv;
            self.rebuild_catalog_in_memory();
            if pref_changed || app_changed {
                let _ = self.preset_req_tx.send((p_opt, a_opt));
            }
        }

        if !is_palette_visible_flag() {
            if self.visible {
                hide_arz_window();
            }
            self.visible = false;
        }
        if !self.visible {
            hide_arz_window();
            return;
        }

        // Auto-dismiss cleanly if user clicked outside onto Premiere Timeline (ignoring Wispr Flow overlay!)
        let (fg_host, _) = detect_foreground_host();
        if fg_host == ActiveHostApp::ArzPalette {
            self.had_focus_since_show = true;
        } else if self.had_focus_since_show && fg_host != ActiveHostApp::TransientOverlay {
            self.reset_and_hide(ctx, false);
            return;
        }

        // Render full True Transparent Glass Overlay Card (`Version A`) BEFORE moving window on-screen!
        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin::same(8.0)))
            .show(ctx, |ui| {
                let outer_rect = ui.max_rect();
                // Translucent glass background + subtle outer white glass rim
                ui.painter()
                    .rect_filled(outer_rect, Rounding::same(18.0), glass_card_bg());
                ui.painter().rect_stroke(
                    outer_rect,
                    Rounding::same(18.0),
                    Stroke::new(1.0_f32, glass_card_border()),
                );

                let content_rect = outer_rect.shrink2(Vec2::new(20.0, 14.0));
                let mut child_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(content_rect)
                        .layout(egui::Layout::top_down(egui::Align::Center)),
                );

                // --- 1. TOP HEADER: Prominent ARZ Excalibur Gauntlet-Sword Logo ---
                if let Some(tex) = &self.watermark_tex {
                    let aspect = tex.size_vec2().x / tex.size_vec2().y.max(1.0);
                    let logo_h = 56.0_f32;
                    let logo_w = logo_h * aspect;
                    let (logo_rect, _) =
                        child_ui.allocate_exact_size(Vec2::new(logo_w, logo_h), egui::Sense::hover());
                    child_ui.painter().image(
                        tex.id(),
                        logo_rect,
                        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                        Color32::from_rgba_unmultiplied(248, 248, 250, 246),
                    );
                }
                child_ui.add_space(8.0);

                // --- 2. SUBMENU VIEW (Scale / Position / Rotation / Shortcut Recorder) ---
                if let Some(sub_item) = self.active_submenu.clone() {
                    child_ui.horizontal(|ui| {
                        ui.heading(&sub_item.entry.name);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("← Back (Esc)").clicked()
                                || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                            {
                                set_shortcut_recording_mode(false);
                                self.active_submenu = None;
                                self.input_primary.clear();
                                self.input_secondary.clear();
                                self.submenu_mode_idx = 0;
                            }
                        });
                    });
                    child_ui.separator();
                    child_ui.add_space(12.0);

                    match &sub_item.payload {
                        CommandPayload::ChangeOpenShortcut => {
                            ctx.request_repaint_after(Duration::from_millis(50));
                            set_shortcut_recording_mode(true);
                            child_ui.vertical_centered(|ui| {
                                ui.add_space(16.0);
                                ui.label(format!(
                                    "Current Shortcut: {}",
                                    self.app_settings.toggle_shortcut
                                ));
                                ui.add_space(8.0);
                                ui.colored_label(
                                    ACCENT_ORANGE_BRIGHT,
                                    "Press any new key combination now (e.g. Ctrl+Space, Alt+Space, Alt+Q)...",
                                );
                                ui.small("Saves automatically (Esc to cancel)");
                            });
                        }
                        CommandPayload::ClipProperty { dual_axis, .. } => {
                            let r1 = child_ui.add(
                                egui::TextEdit::singleline(&mut self.input_primary)
                                    .hint_text(if *dual_axis {
                                        "X value (e.g. 960, +50, -20, *1.5, /2)"
                                    } else {
                                        "Value or math (+20, -10, *1.5, /2, %50)"
                                    })
                                    .desired_width(f32::INFINITY),
                            );
                            if self.input_secondary.is_empty() && !r1.has_focus() {
                                r1.request_focus();
                            }
                            if *dual_axis {
                                child_ui.add_space(6.0);
                                child_ui.add(
                                    egui::TextEdit::singleline(&mut self.input_secondary)
                                        .hint_text("Y value (e.g. 540, +50, -20)")
                                        .desired_width(f32::INFINITY),
                                );
                            }
                            if let Some(expr) = ValueExpr::parse(&self.input_primary) {
                                let kind = if expr.is_relative_only() {
                                    "Relative"
                                } else {
                                    "Direct"
                                };
                                child_ui.small(format!(
                                    "{kind} calculator preview (from 100.0) → {:.2}",
                                    expr.apply(100.0)
                                ));
                            }
                            child_ui.add_space(10.0);
                            let modes = ["Apply Value / Math", "Add Keyframe at Playhead"];
                            for (idx, m) in modes.iter().enumerate() {
                                if child_ui
                                    .selectable_label(self.submenu_mode_idx == idx, *m)
                                    .clicked()
                                {
                                    self.submenu_mode_idx = idx;
                                    self.execute_submenu(&sub_item, ctx);
                                }
                            }
                            if ctx.input(|i| {
                                i.key_pressed(egui::Key::ArrowDown)
                                    || i.key_pressed(egui::Key::ArrowUp)
                            }) {
                                self.submenu_mode_idx = 1 - self.submenu_mode_idx;
                            }
                            if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                                self.execute_submenu(&sub_item, ctx);
                            }
                        }
                        _ => {
                            let r = child_ui.add(
                                egui::TextEdit::singleline(&mut self.input_primary)
                                    .hint_text("Enter name or frame offset (+15, -15) and press Enter...")
                                    .desired_width(f32::INFINITY),
                            );
                            r.request_focus();
                            if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                                self.execute_submenu(&sub_item, ctx);
                            }
                        }
                    }
                    return;
                }

                // --- 3. MAIN VIEW: Escape Handling + Glowing Orange Pill Search Input ---
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.hide_and_refocus_premiere(ctx);
                    return;
                }

                let pill_w = content_rect.width();
                let pill_h = 42.0_f32;
                let (pill_rect, _) =
                    child_ui.allocate_exact_size(Vec2::new(pill_w, pill_h), egui::Sense::hover());

                // Layered glowing orange pill border (Version A signature glow)
                child_ui.painter().rect_filled(
                    pill_rect,
                    Rounding::same(21.0),
                    Color32::from_rgba_unmultiplied(24, 22, 24, 215),
                );
                child_ui.painter().rect_stroke(
                    pill_rect.expand(2.5),
                    Rounding::same(23.5),
                    Stroke::new(3.5_f32, Color32::from_rgba_unmultiplied(245, 128, 34, 24)),
                );
                child_ui.painter().rect_stroke(
                    pill_rect.expand(1.0),
                    Rounding::same(22.0),
                    Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(245, 128, 34, 52)),
                );
                child_ui.painter().rect_stroke(
                    pill_rect,
                    Rounding::same(21.0),
                    Stroke::new(1.5_f32, ACCENT_ORANGE),
                );

                draw_search_magnifier(
                    child_ui.painter(),
                    Pos2::new(pill_rect.left() + 22.0, pill_rect.center().y),
                    ACCENT_ORANGE,
                );

                let text_edit_rect = Rect::from_min_max(
                    Pos2::new(pill_rect.left() + 40.0, pill_rect.top() + 8.0),
                    Pos2::new(pill_rect.right() - 16.0, pill_rect.bottom() - 8.0),
                );
                let hint = format!(
                    "Search commands, effects, tools... ({})",
                    self.app_settings.toggle_shortcut
                );
                let search_resp = child_ui.put(
                    text_edit_rect,
                    egui::TextEdit::singleline(&mut self.query)
                        .id(egui::Id::new(SEARCH_INPUT_ID))
                        .frame(false)
                        .font(egui::FontId::proportional(16.5))
                        .hint_text(egui::RichText::new(hint).color(TEXT_MUTED).size(15.5))
                        .text_color(TEXT_PRIMARY)
                        .lock_focus(true)
                        .desired_width(f32::INFINITY),
                );
                if !search_resp.has_focus() {
                    search_resp.request_focus();
                }

                child_ui.add_space(12.0);

                // Smooth 60-FPS animation for active/hovered Premiere `.mp4` video preview
                ctx.request_repaint_after(Duration::from_millis(16));

                self.refresh_search_cache_if_needed();
                let count = self.cached_matches.len();

                let cols = if self.app_settings.grid_mode {
                    GRID_COLS
                } else {
                    1
                };
                let mut key_nav_moved = false;
                if count > 0 {
                    if self.app_settings.grid_mode
                        && ctx.input(|i| i.key_pressed(egui::Key::ArrowRight))
                    {
                        self.selected_idx = (self.selected_idx + 1) % count;
                        key_nav_moved = true;
                    }
                    if self.app_settings.grid_mode
                        && ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft))
                    {
                        self.selected_idx = self.selected_idx.checked_sub(1).unwrap_or(count - 1);
                        key_nav_moved = true;
                    }
                    if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                        self.selected_idx = (self.selected_idx + cols).min(count - 1);
                        key_nav_moved = true;
                    }
                    if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        self.selected_idx = self.selected_idx.saturating_sub(cols);
                        key_nav_moved = true;
                    }
                    if ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let chosen = self.actions[self.cached_matches[self.selected_idx]].clone();
                        if chosen.entry.has_submenu {
                            self.active_submenu = Some(chosen);
                            return;
                        } else {
                            self.execute_direct_item(&chosen, ctx);
                            return;
                        }
                    }
                }

                let pointer_moved = ctx.input(|i| i.pointer.delta().length_sq() > 0.5);
                let mut clicked_action: Option<ActionItem> = None;
                let scroll_max_h = 382.0_f32;

                if !self.app_settings.grid_mode {
                    let row_h = 30.0_f32;
                    egui::ScrollArea::vertical()
                        .id_salt("arz_compact_list_scroll")
                        .max_height(scroll_max_h)
                        .show_rows(&mut child_ui, row_h, count, |ui, row_range| {
                            for vis_idx in row_range {
                                let act_idx = self.cached_matches[vis_idx];
                                let act = &self.actions[act_idx];
                                let is_sel = vis_idx == self.selected_idx;
                                let resp = ui.selectable_label(is_sel, &act.entry.name);
                                if is_sel && key_nav_moved {
                                    resp.scroll_to_me(Some(egui::Align::Center));
                                }
                                if pointer_moved && resp.hovered() {
                                    self.selected_idx = vis_idx;
                                }
                                if resp.clicked() {
                                    clicked_action = Some(act.clone());
                                }
                            }
                        });
                } else {
                    // --- 4. 3-COLUMN VIRTUALIZED PREMIERE VIDEO BOXES (`show_rows`) ---
                    let total_rows = count.div_ceil(GRID_COLS);
                    let now = ctx.input(|i| i.time);
                    let card_w = 184.0_f32;
                    let card_h = 132.0_f32;

                    if total_rows == 0 {
                        child_ui.allocate_ui_with_layout(
                            Vec2::new(pill_w, scroll_max_h),
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| {
                                ui.add_space(120.0);
                                ui.colored_label(
                                    TEXT_MUTED,
                                    "No matching commands, effects, or presets",
                                );
                            },
                        );
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("arz_virtual_grid_scroll")
                            .max_height(scroll_max_h)
                            .auto_shrink([false, false])
                            .show_rows(&mut child_ui, card_h + 8.0, total_rows, |ui, row_range| {
                                for row_idx in row_range {
                                    let start_vis = row_idx * GRID_COLS;
                                    let end_vis = (start_vis + GRID_COLS).min(count);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(12.0, 8.0);
                                        for vis_idx in start_vis..end_vis {
                                            let act_idx = self.cached_matches[vis_idx];
                                            let act = &self.actions[act_idx];
                                            let is_sel = vis_idx == self.selected_idx;

                                            let (card_rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(card_w, card_h),
                                                egui::Sense::click(),
                                            );

                                            if is_sel && key_nav_moved {
                                                resp.scroll_to_me(Some(egui::Align::Center));
                                            }

                                            // Selected box gets Version A's signature glowing orange highlight!
                                            if is_sel {
                                                ui.painter().rect_stroke(
                                                    card_rect.expand(2.0),
                                                    Rounding::same(11.0),
                                                    Stroke::new(
                                                        3.0_f32,
                                                        Color32::from_rgba_unmultiplied(
                                                            245, 128, 34, 48,
                                                        ),
                                                    ),
                                                );
                                            }

                                            let bg_col = if is_sel {
                                                Color32::from_rgba_unmultiplied(54, 42, 34, 238)
                                            } else {
                                                Color32::from_rgba_unmultiplied(24, 24, 27, 212)
                                            };
                                            let border = if is_sel {
                                                Stroke::new(2.0_f32, ACCENT_ORANGE_BRIGHT)
                                            } else {
                                                Stroke::new(
                                                    1.0_f32,
                                                    Color32::from_rgba_unmultiplied(
                                                        255, 255, 255, 24,
                                                    ),
                                                )
                                            };

                                            ui.painter().rect_filled(
                                                card_rect,
                                                Rounding::same(9.0),
                                                bg_col,
                                            );

                                            let preview_rect = Rect::from_min_max(
                                                card_rect.min + Vec2::new(5.0, 5.0),
                                                Pos2::new(
                                                    card_rect.max.x - 5.0,
                                                    card_rect.min.y + 89.0,
                                                ),
                                            );

                                            let key_low = act.entry.name_lower();
                                            if let Some(custom_tex) =
                                                self.custom_previews.get(key_low)
                                            {
                                                ui.painter().image(
                                                    custom_tex.id(),
                                                    preview_rect,
                                                    Rect::from_min_max(
                                                        Pos2::new(0.0, 0.0),
                                                        Pos2::new(1.0, 1.0),
                                                    ),
                                                    Color32::WHITE,
                                                );
                                            } else if let Some(adobe_tex_id) =
                                                self.adobe_previews.texture_for_item(
                                                    ctx,
                                                    &act.entry.name,
                                                    &act.entry.preview_match_name,
                                                    act.entry.category,
                                                    is_sel,
                                                    now,
                                                )
                                            {
                                                ui.painter().image(
                                                    adobe_tex_id,
                                                    preview_rect,
                                                    Rect::from_min_max(
                                                        Pos2::new(0.0, 0.0),
                                                        Pos2::new(1.0, 1.0),
                                                    ),
                                                    Color32::WHITE,
                                                );
                                            } else {
                                                draw_effect_preview(
                                                    ui.painter(),
                                                    preview_rect,
                                                    act,
                                                    &self.preview_bank,
                                                    is_sel,
                                                    now,
                                                );
                                            }

                                            let display_title: std::borrow::Cow<'_, str> =
                                                if act.entry.name.chars().count() > 23 {
                                                    let short: String =
                                                        act.entry.name.chars().take(21).collect();
                                                    format!("{short}…").into()
                                                } else {
                                                    (&act.entry.name).into()
                                                };
                                            let sub_raw = act.entry.badge_or_folder();
                                            let sub_label: std::borrow::Cow<'_, str> =
                                                if sub_raw.chars().count() > 26 {
                                                    let short: String =
                                                        sub_raw.chars().take(24).collect();
                                                    format!("{short}…").into()
                                                } else {
                                                    sub_raw.into()
                                                };

                                            ui.painter().text(
                                                Pos2::new(
                                                    card_rect.center().x,
                                                    card_rect.min.y + 101.0,
                                                ),
                                                egui::Align2::CENTER_CENTER,
                                                display_title,
                                                egui::FontId::proportional(13.0),
                                                if is_sel {
                                                    Color32::WHITE
                                                } else {
                                                    Color32::from_rgb(218, 218, 222)
                                                },
                                            );
                                            ui.painter().text(
                                                Pos2::new(
                                                    card_rect.center().x,
                                                    card_rect.min.y + 118.0,
                                                ),
                                                egui::Align2::CENTER_CENTER,
                                                sub_label,
                                                egui::FontId::proportional(10.0),
                                                if is_sel {
                                                    ACCENT_ORANGE_BRIGHT
                                                } else {
                                                    Color32::from_rgb(142, 142, 148)
                                                },
                                            );

                                            ui.painter().rect_stroke(
                                                card_rect,
                                                Rounding::same(9.0),
                                                border,
                                            );

                                            if pointer_moved && resp.hovered() {
                                                self.selected_idx = vis_idx;
                                            }
                                            if resp.clicked() {
                                                clicked_action = Some(act.clone());
                                            }
                                        }
                                    });
                                    ui.add_space(8.0);
                                }
                            });
                    }
                }

                // --- 5. BOTTOM KEYCAP FOOTER BAR (`Navigate: ↑ ↓ • Execute: Enter ↵ • Close: Esc`) ---
                let footer_y = outer_rect.bottom() - 36.0;
                child_ui.painter().line_segment(
                    [
                        Pos2::new(outer_rect.left() + 14.0, footer_y),
                        Pos2::new(outer_rect.right() - 14.0, footer_y),
                    ],
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 18)),
                );
                let footer_rect = Rect::from_min_max(
                    Pos2::new(content_rect.left(), footer_y + 6.0),
                    Pos2::new(content_rect.right(), outer_rect.bottom() - 6.0),
                );
                let mut f_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(footer_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                f_ui.add_space(76.0);
                f_ui.spacing_mut().item_spacing = Vec2::new(5.0, 0.0);
                f_ui.colored_label(TEXT_MUTED, "Navigate:");
                draw_keycap(&mut f_ui, "↑");
                draw_keycap(&mut f_ui, "↓");
                draw_keycap(&mut f_ui, "←");
                draw_keycap(&mut f_ui, "→");
                f_ui.colored_label(TEXT_MUTED, "  •  Execute:");
                draw_keycap(&mut f_ui, "Enter ↵");
                f_ui.colored_label(TEXT_MUTED, "  •  Close:");
                draw_keycap(&mut f_ui, "Esc");

                if let Some(chosen) = clicked_action {
                    if chosen.entry.has_submenu {
                        self.active_submenu = Some(chosen);
                    } else {
                        self.execute_direct_item(&chosen, ctx);
                    }
                }
            });

        // Move & focus the ALREADY-PAINTED transparent overlay on the owning UI thread!
        if self.pending_center_on_frame {
            self.pending_center_on_frame = false;
            show_and_center_arz_window(OVERLAY_W as i32, OVERLAY_H as i32);
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if self.frames_since_show < 3 {
            self.frames_since_show += 1;
            ctx.request_repaint();
        }
    }
}

fn load_window_icon() -> egui::IconData {
    let bytes = include_bytes!("../assets/app_icon_64.png");
    if let Ok(im) = image::load_from_memory(bytes) {
        let rgba = im.into_rgba8();
        let (width, height) = rgba.dimensions();
        return egui::IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        };
    }
    egui::IconData::default()
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let managed_by_premiere = args.iter().any(|a| a == "--managed-by-premiere");
    let show_immediately = args.iter().any(|a| a == "--show");
    let force_hidden = args.iter().any(|a| a == "--hidden");
    let test_any_fg = args.iter().any(|a| a == "--test-any-fg");

    if test_any_fg {
        set_allow_any_foreground_for_test(true);
    }

    let Some(bridge) = try_start_loopback_bridge_server(managed_by_premiere) else {
        if !managed_by_premiere {
            notify_running_instance_to_open();
        }
        return Ok(());
    };

    let start_hidden = (managed_by_premiere || force_hidden) && !show_immediately;

    // Keep `.with_visible(true)` + `.with_transparent(true)` at all times so OpenGL swapchain stays warm
    // and never displays a black unpainted window on the first shortcut press!
    let mut vp = egui::ViewportBuilder::default()
        .with_title("ARZ-Excalibur")
        .with_icon(load_window_icon())
        .with_inner_size([OVERLAY_W, OVERLAY_H])
        .with_decorations(false)
        .with_transparent(true)
        .with_taskbar(false)
        .with_visible(true)
        .with_always_on_top();

    if start_hidden {
        vp = vp.with_position([-20000.0, -20000.0]);
    }

    let options = eframe::NativeOptions {
        centered: !start_hidden,
        viewport: vp,
        ..Default::default()
    };
    eframe::run_native(
        "ARZ-Excalibur",
        options,
        Box::new(move |cc| Ok(Box::new(ArzExcaliburApp::new(cc, bridge, start_hidden)))),
    )
}

#[cfg(test)]
mod tests {
    use crate::math_expr::ValueExpr;
    use crate::premiere_presets::parse_prfpset_xml;
    use crate::search::{search_commands, CommandCategory, CommandEntry};

    #[test]
    fn test_inline_math_calculator() {
        assert_eq!(ValueExpr::parse("+25").unwrap().apply(100.0), 125.0);
        assert_eq!(ValueExpr::parse("-15").unwrap().apply(100.0), 85.0);
        assert_eq!(ValueExpr::parse("*1.5").unwrap().apply(100.0), 150.0);
        assert_eq!(ValueExpr::parse("/2").unwrap().apply(50.0 * 2.0), 50.0);
        assert_eq!(ValueExpr::parse("%75").unwrap().apply(200.0), 150.0);
        assert_eq!(ValueExpr::parse("140").unwrap().apply(100.0), 140.0);
    }

    #[test]
    fn test_prefix_token_search() {
        let cat = vec![
            CommandEntry::new(
                "1",
                "Trim In Point to Playhead",
                CommandCategory::Clip,
                false,
                true,
            ),
            CommandEntry::new(
                "2",
                "Cross Dissolve",
                CommandCategory::VideoTransition,
                false,
                true,
            ),
        ];
        let hits = search_commands(&cat, "tr in");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "Trim In Point to Playhead");
    }

    #[test]
    fn test_prfpset_xml_compiler_with_shortcuts_and_transitions() {
        let sample_xml = r#"
        <PremiereData>
          <TreeItem ObjectID="1">
            <TreeItemBase><Name>ARZ Zoom Punch</Name><Data ObjectRef="10"/></TreeItemBase>
          </TreeItem>
          <FilterPresetItem ObjectID="10">
            <EffectItem><EffectFlavor/><EffectIsShorcut>true</EffectIsShorcut></EffectItem>
            <FilterPresets><FilterPreset ObjectRef="20"/></FilterPresets>
          </FilterPresetItem>
          <FilterPreset ObjectID="20">
            <Component ObjectRef="30"/>
            <FilterMatchName>ADBE Geometry2</FilterMatchName>
            <TransitionDuration>0</TransitionDuration>
            <Type>0</Type>
          </FilterPreset>
          <VideoFilterComponent ObjectID="30">
            <MatchName>ADBE Geometry2</FilterMatchName>
            <Component>
              <DisplayName>Transform</DisplayName>
              <Params><Param ObjectRef="40"/></Params>
            </Component>
          </VideoFilterComponent>
          <VideoComponentParam ObjectID="40">
            <Name>Scale</Name>
            <CurrentValue>135.5</CurrentValue>
            <IsTimeVarying>false</IsTimeVarying>
          </VideoComponentParam>
        </PremiereData>"#;

        let presets = parse_prfpset_xml(sample_xml).unwrap();
        assert_eq!(presets.len(), 1);
        assert_eq!(presets[0].preset_name, "ARZ Zoom Punch");
        assert!(presets[0].is_video);
        assert_eq!(presets[0].effects[0].display_name, "Transform");
        assert_eq!(presets[0].effects[0].params[0].current_value, 135.5);
    }

    #[test]
    fn test_custom_bin_folder_search_and_direct_shortcuts() {
        let cat = vec![
            CommandEntry::with_folder_and_match(
                "p1",
                "BG 1",
                "Abdelrazek",
                "",
                CommandCategory::VideoPreset,
                false,
                true,
            ),
            CommandEntry::with_folder_and_match(
                "p2",
                "Instant 4K",
                "ahmed › الوان",
                "",
                CommandCategory::VideoPreset,
                false,
                true,
            ),
            CommandEntry::with_folder_and_match(
                "p3",
                "RSMB",
                "Custom Bin 01",
                "AE.Smart Motion Blur 3.x",
                CommandCategory::VideoPreset,
                false,
                true,
            ),
        ];
        assert_eq!(search_commands(&cat, "abdelrazek").len(), 1);
        assert_eq!(search_commands(&cat, "ahmed").len(), 1);
        assert_eq!(search_commands(&cat, "ahmed 4k").len(), 1);
        assert_eq!(search_commands(&cat, "custom bin rsmb").len(), 1);
    }

    #[test]
    fn test_premiere_2027_official_effects_preview_jpg_and_mp4() {
        let p27 = std::path::Path::new(r"C:\Program Files\Adobe\Adobe Premiere Pro 2027");
        if !p27.is_dir() {
            return;
        }
        let ctx = eframe::egui::Context::default();
        let mgr = crate::adobe_previews::AdobePreviewManager::new(ctx, Some(p27));

        let screenshot_effects = [
            "Bokeh Blur",
            "Channel Blur",
            "Compound Blur",
            "Directional Blur",
            "Focus Blur",
            "Gaussian Blur",
            "Radial Blur",
            "Reduce Interlace Flicker",
            "Sharpen",
            "Unsharp Mask",
            "Zoom Blur",
            "ASC CDL",
            "Alpha Adjust",
            "Black & White",
            "Brightness & Contrast",
            "Color Mixer",
            "Color Pass",
            "Color Replace",
            "Warp Stabilizer",
            "Lumetri Color",
            "Transform",
        ];

        for fx in screenshot_effects {
            let res = mgr.debug_check_asset(fx, "");
            assert!(
                res.is_some(),
                "Missing Premiere 2027 official preview asset for effect: {fx}"
            );
            let (jpg, mp4_opt) = res.unwrap();
            assert!(jpg.is_file(), "JPG missing for {fx}: {jpg:?}");
            assert!(
                mp4_opt.as_ref().is_some_and(|p| p.is_file()),
                "MP4 missing for {fx}: {mp4_opt:?}"
            );
        }

        let (_, bokeh_mp4) = mgr.debug_check_asset("Bokeh Blur", "").unwrap();
        let frames =
            crate::adobe_previews::AdobePreviewManager::debug_test_mp4_decode(&bokeh_mp4.unwrap())
                .expect("ffmpeg failed decoding Bokeh Blur MP4");
        assert!(frames >= 10, "Expected >=10 video frames for Bokeh Blur, got {frames}");
    }
}
