//! Zero-allocation prefix-token, substring, AND folder-path (`Favorites`, `Abdelrazek`, `ahmed`, `1edit`) search engine.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CommandCategory {
    UserMacro,
    Clip,
    Timeline,
    Selection,
    VideoPreset,
    AudioPreset,
    VideoEffect,
    AudioEffect,
    VideoTransition,
    AudioTransition,
    Export,
    Project,
    Preferences,
}

impl CommandCategory {
    pub fn badge(self) -> &'static str {
        match self {
            Self::UserMacro => "USER MACRO",
            Self::Clip => "CLIP",
            Self::Timeline => "TIMELINE",
            Self::Selection => "SELECTION",
            Self::VideoPreset => "VIDEO PRESET",
            Self::AudioPreset => "AUDIO PRESET",
            Self::VideoEffect => "VIDEO EFFECT",
            Self::AudioEffect => "AUDIO EFFECT",
            Self::VideoTransition => "VIDEO TRANSITION",
            Self::AudioTransition => "AUDIO TRANSITION",
            Self::Export => "EXPORT",
            Self::Project => "PROJECT",
            Self::Preferences => "SETTINGS",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandEntry {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder_path: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preview_match_name: String,
    pub category: CommandCategory,
    pub has_submenu: bool,
    pub enabled: bool,
    #[serde(skip)]
    name_lower_cache: String,
    #[serde(skip)]
    folder_lower_cache: String,
    #[serde(skip)]
    combined_lower_cache: String,
}

impl CommandEntry {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        category: CommandCategory,
        has_submenu: bool,
        enabled: bool,
    ) -> Self {
        Self::with_folder_and_match(id, name, String::new(), String::new(), category, has_submenu, enabled)
    }

    pub fn with_folder_and_match(
        id: impl Into<String>,
        name: impl Into<String>,
        folder_path: impl Into<String>,
        preview_match_name: impl Into<String>,
        category: CommandCategory,
        has_submenu: bool,
        enabled: bool,
    ) -> Self {
        let name_str = name.into();
        let folder_str = folder_path.into();
        let name_lower_cache = name_str.to_lowercase();
        let folder_lower_cache = folder_str.to_lowercase();
        let combined_lower_cache = if folder_lower_cache.is_empty() {
            name_lower_cache.clone()
        } else {
            format!("{} {}", folder_lower_cache.replace('›', " "), name_lower_cache)
        };
        Self {
            id: id.into(),
            name: name_str,
            folder_path: folder_str,
            preview_match_name: preview_match_name.into(),
            category,
            has_submenu,
            enabled,
            name_lower_cache,
            folder_lower_cache,
            combined_lower_cache,
        }
    }

    #[inline]
    pub fn name_lower(&self) -> &str {
        if !self.name_lower_cache.is_empty() || self.name.is_empty() {
            &self.name_lower_cache
        } else {
            &self.name
        }
    }

    pub fn badge_or_folder(&self) -> &str {
        if !self.folder_path.is_empty() {
            &self.folder_path
        } else {
            self.category.badge()
        }
    }

    /// Zero-allocation scoring across BOTH item `name` AND custom bin `folder_path`!
    pub fn match_score_prepared(&self, q_lower: &str, q_tokens: &[&str]) -> Option<u32> {
        if !self.enabled {
            return None;
        }
        if q_lower.is_empty() {
            return Some(1);
        }

        let name_lower = self.name_lower();
        if name_lower == q_lower {
            return Some(1000);
        }
        // Exact folder match (e.g. typing "abdelrazek", "ahmed", "1edit", "custom bin 01", "favorites")!
        if !self.folder_lower_cache.is_empty()
            && (self.folder_lower_cache == q_lower
                || self
                    .folder_lower_cache
                    .split('›')
                    .any(|seg| seg.trim() == q_lower))
        {
            return Some(900);
        }
        if name_lower.starts_with(q_lower) {
            return Some(820);
        }
        if !self.folder_lower_cache.is_empty() && self.folder_lower_cache.starts_with(q_lower) {
            return Some(760);
        }

        let haystack = if !self.combined_lower_cache.is_empty() {
            self.combined_lower_cache.as_str()
        } else {
            name_lower
        };

        // Multi-token prefix match across combined `folder_path + name` (e.g. "ahmed color" or "1edit 115")!
        if !q_tokens.is_empty() {
            // 1) Order-preserving prefix-token scan on item name first (highest relevance)
            let mut name_words = name_lower.split_whitespace().enumerate();
            let mut name_all = true;
            let mut anchored = false;
            for (ti, &qt) in q_tokens.iter().enumerate() {
                let mut found = false;
                for (wi, w) in name_words.by_ref() {
                    if w.starts_with(qt) {
                        if ti == 0 && wi == 0 {
                            anchored = true;
                        }
                        found = true;
                        break;
                    }
                }
                if !found {
                    name_all = false;
                    break;
                }
            }
            if name_all {
                return Some(if anchored { 680 } else { 540 });
            }

            // 2) Token match across combined folder + item name (any order, prefix or substring per token!)
            if q_tokens.iter().all(|&qt| haystack.contains(qt)) {
                return Some(460);
            }
        }

        if haystack.contains(q_lower) {
            return Some(320);
        }

        None
    }
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn search_commands<'a>(catalog: &'a [CommandEntry], query: &str) -> Vec<&'a CommandEntry> {
    let q_lower = query.trim().to_lowercase();
    let q_tokens: Vec<&str> = q_lower.split_whitespace().collect();
    let mut scored: Vec<(u32, &'a CommandEntry)> = catalog
        .iter()
        .filter_map(|cmd| cmd.match_score_prepared(&q_lower, &q_tokens).map(|score| (score, cmd)))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    scored.into_iter().map(|(_, cmd)| cmd).collect()
}
