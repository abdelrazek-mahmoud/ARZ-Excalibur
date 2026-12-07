//! Ultra-fast streaming `.prfpset` XML Effect, Transition & Custom-Bin Shortcut Compiler + Disk Cache.
//! Captures the COMPLETE multi-level `<BinTreeItem>` folder hierarchy (`Favorites`, `Abdelrazek`, `ahmed / الوان`,
//! `Custom Bin 01`, `1edit`, `Lumetri Presets`, etc.), plus `<FilterItem>` / `<TransitionItem>` direct shortcuts!

use crate::settings::user_config_dir;
use quick_xml::events::Event;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

const AUDIO_MEDIA_UUID: &str = "80b8e3d5-6dca-4195-aefb-cb5f407ab009";

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero_f64(v: &f64) -> bool {
    v.abs() < f64::EPSILON
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetParamRecipe {
    pub name: String,
    pub current_value: f64,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_time_varying: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetEffectRecipe {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub display_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub match_name: String,
    pub is_video: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_transition: bool,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub transition_duration: f64,
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub anchor_type: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<PresetParamRecipe>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledPremierePreset {
    pub preset_name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder_path: String,
    pub is_video: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_transition: bool,
    pub effects: Vec<PresetEffectRecipe>,
}

impl CompiledPremierePreset {
    pub fn primary_match_name(&self) -> &str {
        for fx in &self.effects {
            if !fx.match_name.is_empty() && fx.match_name != "AE.ADBE Motion" && fx.match_name != "ADBE Motion" {
                return &fx.match_name;
            }
        }
        self.effects
            .first()
            .map(|e| e.match_name.as_str())
            .unwrap_or("")
    }

    pub fn primary_display_name(&self) -> &str {
        for fx in &self.effects {
            if !fx.display_name.is_empty() && fx.display_name != "Motion" {
                return &fx.display_name;
            }
        }
        self.effects
            .first()
            .map(|e| e.display_name.as_str())
            .unwrap_or("")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CachedPresetFile {
    path: String,
    file_len: u64,
    mtime_secs: u64,
    presets: Vec<CompiledPremierePreset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PresetsDiskCache {
    version: u32,
    files: Vec<CachedPresetFile>,
}

fn presets_cache_path() -> PathBuf {
    user_config_dir().join("presets_cache_v4.json")
}

fn file_signature(path: &Path) -> Option<(u64, u64)> {
    let meta = fs::metadata(path).ok()?;
    let mtime_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((meta.len(), mtime_secs))
}

pub fn discover_all_prfpset_files(
    active_pref_dir: Option<&Path>,
    app_install_dir: Option<&Path>,
) -> Vec<PathBuf> {
    let mut result: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    fn push_unique(result: &mut Vec<PathBuf>, seen: &mut HashSet<String>, p: PathBuf) {
        if p.is_file() {
            let key = p.to_string_lossy().to_lowercase();
            if seen.insert(key) {
                result.push(p);
            }
        }
    }

    if let Some(pref_dir) = active_pref_dir {
        push_unique(
            &mut result,
            &mut seen,
            pref_dir.join("Effect Presets and Custom Items.prfpset"),
        );
    }

    if result.is_empty() {
        if let Some(latest_user) = discover_latest_user_prfpset_file() {
            push_unique(&mut result, &mut seen, latest_user);
        }
    }

    let mut install_roots: Vec<PathBuf> = Vec::new();
    if let Some(app_dir) = app_install_dir {
        install_roots.push(app_dir.to_path_buf());
    }
    let adobe_prog = Path::new(r"C:\Program Files\Adobe");
    if let Ok(entries) = fs::read_dir(adobe_prog) {
        let mut ppro_dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .map(|n| {
                            n.to_string_lossy()
                                .to_lowercase()
                                .starts_with("adobe premiere")
                        })
                        .unwrap_or(false)
            })
            .collect();
        ppro_dirs.sort_by(|a, b| b.cmp(a));
        if let Some(newest_ppro) = ppro_dirs.into_iter().next() {
            install_roots.push(newest_ppro);
        }
    }

    for root in install_roots {
        let en_us = root
            .join("LocalizedPresets")
            .join("en_US")
            .join("Effect Presets");
        let direct = root.join("Effect Presets");
        for dir in [en_us, direct] {
            push_unique(&mut result, &mut seen, dir.join("Factory Presets.prfpset"));
            push_unique(&mut result, &mut seen, dir.join("Lumetri Presets.prfpset"));
        }
        if result.len() >= 3 {
            break;
        }
    }

    result
}

pub fn discover_latest_user_prfpset_file() -> Option<PathBuf> {
    let user_profile = std::env::var_os("USERPROFILE")?;
    let adobe_docs = Path::new(&user_profile).join("Documents").join("Adobe");
    let doc_roots: Vec<PathBuf> = ["Premiere Pro", "Premiere"]
        .iter()
        .map(|sub| adobe_docs.join(sub))
        .filter(|p| p.is_dir())
        .collect();
    if doc_roots.is_empty() {
        return None;
    }

    let mut candidates: Vec<((String, std::time::SystemTime), PathBuf)> = Vec::new();
    for adobe_ppro in &doc_roots {
        if let Ok(versions) = fs::read_dir(adobe_ppro) {
            for ver_entry in versions.flatten() {
                let ver_path = ver_entry.path();
                if !ver_path.is_dir() {
                    continue;
                }
                let ver_name = ver_entry.file_name().to_string_lossy().to_string();
                if let Ok(children) = fs::read_dir(&ver_path) {
                    for child in children.flatten() {
                        let cpath = child.path();
                        let cname = child.file_name().to_string_lossy().to_lowercase();
                        if cpath.is_dir() && cname.starts_with("profile-") {
                            let prfpset = cpath.join("Effect Presets and Custom Items.prfpset");
                            if let Ok(meta) = fs::metadata(&prfpset) {
                                let mtime = meta.modified().unwrap_or(UNIX_EPOCH);
                                candidates.push(((ver_name.clone(), mtime), prfpset));
                            }
                        }
                    }
                }
            }
        }
    }

    candidates.sort_by(|a, b| (a.0 .1, &a.0 .0).cmp(&(b.0 .1, &b.0 .0)).reverse());
    candidates.into_iter().map(|(_, p)| p).next()
}

fn normalize_cache_path(s: &str) -> String {
    s.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

pub fn load_all_presets_cached(
    active_pref_dir: Option<&Path>,
    app_install_dir: Option<&Path>,
) -> Vec<Arc<CompiledPremierePreset>> {
    let paths = discover_all_prfpset_files(active_pref_dir, app_install_dir);
    if paths.is_empty() {
        return Vec::new();
    }

    let cache_file = presets_cache_path();
    let existing_cache: PresetsDiskCache = fs::read_to_string(&cache_file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|c: &PresetsDiskCache| c.version == 4)
        .unwrap_or_default();

    let mut cache_changed = false;
    let mut updated_entries: Vec<CachedPresetFile> = Vec::with_capacity(paths.len());

    for path in &paths {
        let Some((file_len, mtime_secs)) = file_signature(path) else {
            continue;
        };
        let path_str = path.to_string_lossy().to_string();
        let norm_target = normalize_cache_path(&path_str);
        if let Some(hit) = existing_cache.files.iter().find(|f| {
            normalize_cache_path(&f.path) == norm_target
                && f.file_len == file_len
                && f.mtime_secs == mtime_secs
        }) {
            updated_entries.push(hit.clone());
        } else if let Ok(parsed) = parse_prfpset_file(path) {
            cache_changed = true;
            updated_entries.push(CachedPresetFile {
                path: path_str,
                file_len,
                mtime_secs,
                presets: parsed,
            });
        }
    }

    if cache_changed {
        let _ = fs::remove_file(user_config_dir().join("presets_cache_v2.json"));
        let _ = fs::remove_file(user_config_dir().join("presets_cache_v3.json"));
        let new_cache = PresetsDiskCache {
            version: 4,
            files: updated_entries.clone(),
        };
        if let Ok(json) = serde_json::to_string(&new_cache) {
            let _ = fs::write(&cache_file, json);
        }
    }

    let total_cap: usize = updated_entries.iter().map(|e| e.presets.len()).sum();
    let mut merged: Vec<Arc<CompiledPremierePreset>> = Vec::with_capacity(total_cap);
    for entry in updated_entries {
        merged.extend(entry.presets.into_iter().map(Arc::new));
    }
    merged
}

pub fn parse_prfpset_file(path: &Path) -> Result<Vec<CompiledPremierePreset>, String> {
    let file = File::open(path).map_err(|e| format!("Failed opening .prfpset: {e}"))?;
    let buf_reader = BufReader::with_capacity(256 * 1024, file);
    let mut xml_reader = Reader::from_reader(buf_reader);
    parse_prfpset_from_reader(&mut xml_reader)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn parse_prfpset_xml(xml: &str) -> Result<Vec<CompiledPremierePreset>, String> {
    let mut reader = Reader::from_str(xml);
    parse_prfpset_from_reader(&mut reader)
}

fn is_needed_text_tag(tag: &str) -> bool {
    matches!(
        tag,
        "Name"
            | "EffectFlavor"
            | "FilterMatchName"
            | "TransitionDuration"
            | "Type"
            | "DisplayName"
            | "MatchName"
            | "MediaType"
            | "CurrentValue"
            | "IsTimeVarying"
    )
}

fn parse_prfpset_from_reader<R: std::io::BufRead>(
    reader: &mut Reader<R>,
) -> Result<Vec<CompiledPremierePreset>, String> {
    #[derive(Default)]
    struct RawTreeItem {
        obj_id: String,
        name: String,
        data_ref: String,
    }
    #[derive(Default)]
    struct RawBin {
        name: String,
        children: Vec<String>,
    }
    #[derive(Default)]
    struct RawPresetItem {
        flavor: Option<i32>,
        preset_refs: Vec<String>,
    }
    #[derive(Default)]
    struct RawDirectShortcut {
        match_name: String,
        media_type: String,
        flavor: Option<i32>,
        is_transition_tag: bool,
    }
    #[derive(Default)]
    struct RawFilterPreset {
        component_ref: String,
        filter_match_name: String,
        transition_duration: f64,
        anchor_type: i32,
    }
    #[derive(Default)]
    struct RawComponent {
        display_name: String,
        match_name: String,
        param_refs: Vec<String>,
    }

    let mut tree_items: Vec<RawTreeItem> = Vec::new();
    let mut bins: HashMap<String, RawBin> = HashMap::new();
    let mut preset_items: HashMap<String, RawPresetItem> = HashMap::new();
    let mut direct_shortcuts: HashMap<String, RawDirectShortcut> = HashMap::new();
    let mut filter_presets: HashMap<String, RawFilterPreset> = HashMap::new();
    let mut video_comps: HashMap<String, RawComponent> = HashMap::new();
    let mut audio_comps: HashMap<String, RawComponent> = HashMap::new();
    let mut params_map: HashMap<String, PresetParamRecipe> = HashMap::new();

    reader.config_mut().trim_text(true);
    reader.config_mut().check_end_names = false;

    let mut event_buf: Vec<u8> = Vec::with_capacity(8192);
    let mut stack: Vec<(String, String)> = Vec::with_capacity(16);
    let mut current_text = String::new();

    let mut cur_tree_name = String::new();
    let mut cur_tree_data = String::new();
    let mut cur_bin = RawBin::default();
    let mut cur_pitem = RawPresetItem::default();
    let mut cur_direct = RawDirectShortcut::default();
    let mut cur_fpreset = RawFilterPreset::default();
    let mut cur_comp = RawComponent::default();
    let mut cur_param = PresetParamRecipe {
        name: String::new(),
        current_value: 0.0,
        is_time_varying: false,
    };

    loop {
        event_buf.clear();
        match reader.read_event_into(&mut event_buf) {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let mut obj_id = String::new();
                let mut obj_ref = String::new();
                for attr in e.attributes().flatten() {
                    let k = attr.key.as_ref();
                    if k == b"ObjectID" {
                        obj_id = String::from_utf8_lossy(&attr.value).into_owned();
                    } else if k == b"ObjectRef" {
                        obj_ref = String::from_utf8_lossy(&attr.value).into_owned();
                    }
                }

                match tag.as_str() {
                    "TreeItem" => {
                        cur_tree_name.clear();
                        cur_tree_data.clear();
                    }
                    "BinTreeItem" => {
                        cur_bin = RawBin::default();
                    }
                    "Item"
                        if !obj_ref.is_empty()
                            && stack.iter().any(|(t, _)| t == "BinTreeItem") =>
                    {
                        cur_bin.children.push(obj_ref.clone());
                    }
                    "FilterPresetItem" => cur_pitem = RawPresetItem::default(),
                    "FilterItem" => {
                        cur_direct = RawDirectShortcut {
                            is_transition_tag: false,
                            ..Default::default()
                        };
                    }
                    "TransitionItem" => {
                        cur_direct = RawDirectShortcut {
                            is_transition_tag: true,
                            ..Default::default()
                        };
                    }
                    "FilterPreset" => {
                        if !obj_ref.is_empty()
                            && stack.iter().any(|(t, _)| t == "FilterPresetItem")
                        {
                            cur_pitem.preset_refs.push(obj_ref.clone());
                        } else {
                            cur_fpreset = RawFilterPreset::default();
                        }
                    }
                    "VideoFilterComponent" | "AudioFilterComponent" => {
                        cur_comp = RawComponent::default();
                    }
                    "Param" => {
                        if !obj_ref.is_empty() {
                            cur_comp.param_refs.push(obj_ref.clone());
                        }
                    }
                    "VideoComponentParam" | "AudioComponentParam" => {
                        cur_param = PresetParamRecipe {
                            name: String::new(),
                            current_value: 0.0,
                            is_time_varying: false,
                        };
                    }
                    _ => {}
                }

                let key_id = if !obj_id.is_empty() { obj_id } else { obj_ref };
                stack.push((tag, key_id));
                current_text.clear();
            }
            Ok(Event::Empty(e)) => {
                let tag_bytes = e.name();
                let tag = tag_bytes.as_ref();
                if matches!(tag, b"FilterPreset" | b"Param" | b"Data" | b"Component" | b"Item") {
                    let mut obj_ref = String::new();
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"ObjectRef" {
                            obj_ref = String::from_utf8_lossy(&attr.value).into_owned();
                        }
                    }
                    if !obj_ref.is_empty() {
                        if tag == b"FilterPreset"
                            && stack.iter().any(|(t, _)| t == "FilterPresetItem")
                        {
                            cur_pitem.preset_refs.push(obj_ref);
                        } else if tag == b"Param" {
                            cur_comp.param_refs.push(obj_ref);
                        } else if tag == b"Data" && stack.iter().any(|(t, _)| t == "TreeItem") {
                            cur_tree_data = obj_ref;
                        } else if tag == b"Component"
                            && stack.iter().any(|(t, _)| t == "FilterPreset")
                        {
                            cur_fpreset.component_ref = obj_ref;
                        } else if tag == b"Item"
                            && stack.iter().any(|(t, _)| t == "BinTreeItem")
                        {
                            cur_bin.children.push(obj_ref);
                        }
                    }
                }
            }
            Ok(Event::Text(t)) => {
                if let Some((active_tag, _)) = stack.last() {
                    if is_needed_text_tag(active_tag) && t.len() <= 4096 {
                        current_text = t.unescape().map(|c| c.into_owned()).unwrap_or_default();
                    }
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let (_, popped_id) = stack.pop().unwrap_or_default();

                match tag.as_str() {
                    "Name" => {
                        if stack.iter().any(|(t, _)| t == "TreeItemBase") {
                            if stack.iter().any(|(t, _)| t == "TreeItem") {
                                cur_tree_name = current_text.clone();
                            } else if stack.iter().any(|(t, _)| t == "BinTreeItem") {
                                cur_bin.name = current_text.clone();
                            }
                        } else if stack
                            .iter()
                            .any(|(t, _)| t == "VideoComponentParam" || t == "AudioComponentParam")
                        {
                            cur_param.name = current_text.clone();
                        }
                    }
                    "Data"
                        if stack.iter().any(|(t, _)| t == "TreeItemBase")
                            && !popped_id.is_empty()
                            && stack.iter().any(|(t, _)| t == "TreeItem") =>
                    {
                        cur_tree_data = popped_id;
                    }
                    "EffectFlavor" => {
                        if let Ok(flv) = current_text.parse::<i32>() {
                            if stack.iter().any(|(t, _)| t == "FilterPresetItem") {
                                cur_pitem.flavor = Some(flv);
                            } else if stack
                                .iter()
                                .any(|(t, _)| t == "FilterItem" || t == "TransitionItem")
                            {
                                cur_direct.flavor = Some(flv);
                            }
                        }
                    }
                    "MediaType"
                        if stack
                            .iter()
                            .any(|(t, _)| t == "FilterItem" || t == "TransitionItem") =>
                    {
                        cur_direct.media_type = current_text.clone();
                    }
                    "Component"
                        if stack.iter().any(|(t, _)| t == "FilterPreset")
                            && !popped_id.is_empty() =>
                    {
                        cur_fpreset.component_ref = popped_id;
                    }
                    "FilterMatchName" => {
                        if stack.iter().any(|(t, _)| t == "FilterPreset") {
                            cur_fpreset.filter_match_name = current_text.clone();
                        } else if stack.iter().any(|(t, _)| t == "AudioFilterComponent") {
                            cur_comp.match_name = current_text.clone();
                        }
                    }
                    "TransitionDuration" if stack.iter().any(|(t, _)| t == "FilterPreset") => {
                        cur_fpreset.transition_duration =
                            current_text.parse::<f64>().unwrap_or(0.0);
                    }
                    "Type" if stack.iter().any(|(t, _)| t == "FilterPreset") => {
                        cur_fpreset.anchor_type = current_text.parse::<i32>().unwrap_or(0);
                    }
                    "DisplayName"
                        if stack
                            .iter()
                            .any(|(t, _)| t == "VideoFilterComponent" || t == "AudioFilterComponent") =>
                    {
                        cur_comp.display_name = current_text.clone();
                    }
                    "MatchName" => {
                        if stack
                            .iter()
                            .any(|(t, _)| t == "VideoFilterComponent" || t == "AudioFilterComponent")
                        {
                            cur_comp.match_name = current_text.clone();
                        } else if stack
                            .iter()
                            .any(|(t, _)| t == "FilterItem" || t == "TransitionItem")
                        {
                            cur_direct.match_name = current_text.clone();
                        }
                    }
                    "CurrentValue"
                        if stack
                            .iter()
                            .any(|(t, _)| t == "VideoComponentParam" || t == "AudioComponentParam") =>
                    {
                        cur_param.current_value = current_text.parse::<f64>().unwrap_or(0.0);
                    }
                    "IsTimeVarying"
                        if stack
                            .iter()
                            .any(|(t, _)| t == "VideoComponentParam" || t == "AudioComponentParam") =>
                    {
                        cur_param.is_time_varying = current_text == "true";
                    }
                    "TreeItem" => {
                        if !cur_tree_name.is_empty() && !cur_tree_data.is_empty() {
                            tree_items.push(RawTreeItem {
                                obj_id: popped_id,
                                name: cur_tree_name.clone(),
                                data_ref: cur_tree_data.clone(),
                            });
                        }
                    }
                    "BinTreeItem" if !popped_id.is_empty() => {
                        bins.insert(popped_id, std::mem::take(&mut cur_bin));
                    }
                    "FilterPresetItem" if !popped_id.is_empty() => {
                        preset_items.insert(popped_id, std::mem::take(&mut cur_pitem));
                    }
                    "FilterItem" | "TransitionItem" if !popped_id.is_empty() => {
                        direct_shortcuts.insert(popped_id, std::mem::take(&mut cur_direct));
                    }
                    "FilterPreset"
                        if !popped_id.is_empty()
                            && !stack.iter().any(|(t, _)| t == "FilterPresetItem") =>
                    {
                        filter_presets.insert(popped_id, std::mem::take(&mut cur_fpreset));
                    }
                    "VideoFilterComponent" if !popped_id.is_empty() => {
                        video_comps.insert(popped_id, std::mem::take(&mut cur_comp));
                    }
                    "AudioFilterComponent" if !popped_id.is_empty() => {
                        audio_comps.insert(popped_id, std::mem::take(&mut cur_comp));
                    }
                    "VideoComponentParam" | "AudioComponentParam" if !popped_id.is_empty() => {
                        if !cur_param.name.is_empty() {
                            params_map.insert(popped_id, cur_param.clone());
                        }
                    }
                    _ => {}
                }
                current_text.clear();
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(format!("XML parse error: {err}")),
            _ => {}
        }
    }

    // Build complete child_id -> parent_bin_id chain so nested folders (`ahmed / الوان`, `Abdelrazek`, `Favorites`, `1edit`) resolve in full!
    let mut parent_bin_of: HashMap<String, String> = HashMap::new();
    for (bin_id, bin) in &bins {
        for child_id in &bin.children {
            parent_bin_of.insert(child_id.clone(), bin_id.clone());
        }
    }

    let resolve_full_folder = |item_obj_id: &str| -> String {
        let mut parts: Vec<&str> = Vec::new();
        let mut cur = parent_bin_of.get(item_obj_id);
        let mut guard_seen = HashSet::new();
        while let Some(bid) = cur {
            if !guard_seen.insert(bid.as_str()) {
                break;
            }
            if let Some(bin) = bins.get(bid) {
                let nm = bin.name.trim();
                if !nm.is_empty() && !nm.eq_ignore_ascii_case("root") {
                    parts.push(nm);
                }
            }
            cur = parent_bin_of.get(bid);
        }
        parts.reverse();
        // Strip leading generic "Presets" only when there's a more specific subfolder inside it
        if parts.len() > 1 && parts[0].eq_ignore_ascii_case("presets") {
            parts.remove(0);
        }
        parts.join(" › ")
    };

    let mut compiled = Vec::with_capacity(tree_items.len());
    for ti in tree_items {
        let folder_path = resolve_full_folder(&ti.obj_id);

        // Case 1: Full `<FilterPresetItem>` recipe
        if let Some(pitem) = preset_items.get(&ti.data_ref) {
            let mut effects = Vec::new();
            let mut preset_is_video = !matches!(pitem.flavor, Some(0 | 1));
            let mut preset_is_transition = false;

            for pref in &pitem.preset_refs {
                let Some(fp) = filter_presets.get(pref) else {
                    continue;
                };
                let is_trans = fp.transition_duration > 0.0;
                if is_trans {
                    preset_is_transition = true;
                }

                let resolved_comp: Option<(&RawComponent, bool)> =
                    if let Some(vc) = video_comps.get(&fp.component_ref) {
                        Some((vc, true))
                    } else if let Some(ac) = audio_comps.get(&fp.component_ref) {
                        Some((ac, false))
                    } else {
                        None
                    };

                if let Some((comp, comp_is_video)) = resolved_comp {
                    preset_is_video = comp_is_video;
                    let params = comp
                        .param_refs
                        .iter()
                        .filter_map(|pr| params_map.get(pr).cloned())
                        .collect();
                    let match_name = if !comp.match_name.is_empty() {
                        comp.match_name.clone()
                    } else {
                        fp.filter_match_name.clone()
                    };
                    effects.push(PresetEffectRecipe {
                        display_name: comp.display_name.clone(),
                        match_name,
                        is_video: comp_is_video,
                        is_transition: is_trans,
                        transition_duration: fp.transition_duration,
                        anchor_type: fp.anchor_type,
                        params,
                    });
                } else if !fp.filter_match_name.is_empty() {
                    effects.push(PresetEffectRecipe {
                        display_name: String::new(),
                        match_name: fp.filter_match_name.clone(),
                        is_video: preset_is_video,
                        is_transition: is_trans,
                        transition_duration: fp.transition_duration,
                        anchor_type: fp.anchor_type,
                        params: Vec::new(),
                    });
                }
            }

            if !effects.is_empty() {
                compiled.push(CompiledPremierePreset {
                    preset_name: ti.name,
                    folder_path,
                    is_video: preset_is_video,
                    is_transition: preset_is_transition,
                    effects,
                });
            }
            continue;
        }

        // Case 2: Direct `<FilterItem>` or `<TransitionItem>` shortcut inside Favorites / Custom Bins (e.g. `Custom Bin 01 › RSMB`)!
        if let Some(ditem) = direct_shortcuts.get(&ti.data_ref) {
            let is_video = !ditem.media_type.eq_ignore_ascii_case(AUDIO_MEDIA_UUID)
                && !matches!(ditem.flavor, Some(0 | 1));
            let is_transition = ditem.is_transition_tag || matches!(ditem.flavor, Some(2 | 6));
            compiled.push(CompiledPremierePreset {
                preset_name: ti.name.clone(),
                folder_path,
                is_video,
                is_transition,
                effects: vec![PresetEffectRecipe {
                    display_name: ti.name,
                    match_name: ditem.match_name.clone(),
                    is_video,
                    is_transition,
                    transition_duration: 0.0,
                    anchor_type: 0,
                    params: Vec::new(),
                }],
            });
        }
    }

    Ok(compiled)
}
