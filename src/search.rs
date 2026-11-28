//! Zero-allocation prefix-token and substring command search engine across all editing categories.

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
    pub category: CommandCategory,
    pub has_submenu: bool,
    pub enabled: bool,
    #[serde(skip)]
    name_lower_cache: String,
}

impl CommandEntry {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        category: CommandCategory,
        has_submenu: bool,
        enabled: bool,
    ) -> Self {
        let name_str = name.into();
        let name_lower_cache = name_str.to_lowercase();
        Self {
            id: id.into(),
            name: name_str,
            category,
            has_submenu,
            enabled,
            name_lower_cache,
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

    /// Zero-allocation scoring using pre-lowercased `q_lower` & `q_tokens` slice!
    pub fn match_score_prepared(&self, q_lower: &str, q_tokens: &[&str]) -> Option<u32> {
        if !self.enabled {
            return None;
        }
        if q_lower.is_empty() {
            return Some(1);
        }

        let candidate_owned;
        let name_lower: &str = if !self.name_lower_cache.is_empty() {
            &self.name_lower_cache
        } else {
            candidate_owned = self.name.to_lowercase();
            &candidate_owned
        };

        if name_lower == q_lower {
            return Some(1000);
        }
        if name_lower.starts_with(q_lower) {
            return Some(800);
        }

        // Fast zero-Vec prefix-token scan across whitespace-delimited words
        if !q_tokens.is_empty() {
            let mut words_iter = name_lower.split_whitespace().enumerate();
            let mut all_matched = true;
            let mut anchored_first = false;
            for (ti, &qt) in q_tokens.iter().enumerate() {
                let mut found = false;
                for (wi, w) in words_iter.by_ref() {
                    if w.starts_with(qt) {
                        if ti == 0 && wi == 0 {
                            anchored_first = true;
                        }
                        found = true;
                        break;
                    }
                }
                if !found {
                    all_matched = false;
                    break;
                }
            }
            if all_matched {
                return Some(if anchored_first { 650 } else { 500 });
            }
        }

        if name_lower.contains(q_lower) {
            return Some(300);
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
