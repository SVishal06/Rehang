//! Types shared with the interface (see src/shared/types.ts) and saved in library.json.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Collection { Out, Light, Sky, Holding, Still, Words }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit { Fill, Fit, Stretch, Center }

/// What the source says about reuse. Anything without a stated licence stays Unknown: the rights are the artist's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum License { PublicDomain, Cc0, CcBy, CcBySa, Pexels, #[default] #[serde(other)] Unknown }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Git blob SHA-1 of the original file. Identical pictures share an id across repos.
    pub id: String,
    pub title: String,
    pub artist: String,
    pub note: String,
    /// None for pictures the sync found by itself: nobody has sorted them yet.
    pub collection: Option<Collection>,
    pub repo: String,
    pub source_url: String,
    pub file: String,
    pub width: u32,
    pub height: u32,
    /// Average colour in OKLCH, shown while the picture loads.
    pub hue: f64,
    pub chroma: f64,
    pub added_at: u64,
    pub arrival: bool,
    #[serde(default)]
    pub license: License,
    /// The photographer's own page, where one is documented.
    #[serde(default)]
    pub original_url: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub repo: String,
    /// Only files under this folder are considered. Empty means the whole repo.
    pub prefix: String,
    pub enabled: bool,
    pub builtin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    /// SHAs already considered, so each check only looks at what was added since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub interval_hours: u64,
    pub run_in_tray: bool,
    pub start_with_windows: bool,
    pub fit: Fit,
}
impl Default for Settings {
    fn default() -> Self {
        Self { interval_hours: 6, run_in_tray: true, start_with_windows: false, fit: Fit::Fill }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub interval_hours: Option<u64>,
    pub run_in_tray: Option<bool>,
    pub start_with_windows: Option<bool>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase { #[default] Idle, Checking, Downloading }

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncState {
    pub phase: Phase,
    pub done: usize,
    pub total: usize,
    pub last_checked: Option<u64>,
    pub error: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct ScreenSize { pub width: u32, pub height: u32 }

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub items: Vec<Item>,
    pub current_id: Option<String>,
    pub can_undo: bool,
    pub settings: Settings,
    pub sources: Vec<Source>,
    pub sync: SyncState,
    pub screen: ScreenSize,
    pub version: String,
    /// A newer version that is ready to install.
    pub update: Option<String>,
}

/// What every action reports back: `{ ok: true }` or `{ ok: false, error }`.
#[derive(Serialize)]
pub struct Outcome {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
impl From<Result<(), String>> for Outcome {
    fn from(r: Result<(), String>) -> Self {
        Self { ok: r.is_ok(), error: r.err() }
    }
}

/// One hand-picked picture from catalog.json.
#[derive(Clone, Debug, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub note: String,
    pub collection: Collection,
    pub repo: String,
    pub seed: Option<String>,
    pub path: Option<String>,
    pub commit: Option<String>,
    pub trim: Option<f64>,
    /// Where a picture sits in its repo when it should be linked but never downloaded.
    pub page: Option<String>,
    #[serde(default)]
    pub license: License,
    #[serde(default)]
    pub original: String,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
