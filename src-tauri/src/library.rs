//! The pictures on disk and library.json, which describes them.
use crate::{github::page_url, model::*, picture::{self, Prepared}};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, fs, io, path::{Path, PathBuf}};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Db {
    pub version: u32,
    pub items: Vec<Item>,
    /// Removed by the user. Never downloaded again.
    pub dismissed: Vec<String>,
    pub settings: Settings,
    pub sources: Vec<Source>,
    pub current_id: Option<String>,
    pub last_checked: Option<u64>,
}
impl Default for Db {
    fn default() -> Self {
        let source = |repo: &str, prefix: &str| Source { repo: repo.into(), prefix: prefix.into(), enabled: true, builtin: true, ..Default::default() };
        Self {
            version: 1, items: vec![], dismissed: vec![], settings: Settings::default(), current_id: None, last_checked: None,
            sources: vec![
                source("xsnj-9527/daily-art-gallery", "assets/gallery/"),
                source("DenverCoder1/minimalistic-wallpaper-collection", "images/"),
                source("dharmx/walls", "mountain/"),
                source("AngelJumbo/gruvbox-wallpapers", "wallpapers/minimalistic/"),
                source("elementary/wallpapers", "backgrounds/"),
            ],
        }
    }
}

/// Everything about a picture that doesn't come from the file itself.
#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub title: String,
    pub artist: String,
    pub note: String,
    pub collection: Option<Collection>,
    pub repo: String,
    pub source_url: String,
    pub arrival: bool,
    pub license: License,
    pub original_url: String,
}
impl From<&CatalogEntry> for Meta {
    fn from(c: &CatalogEntry) -> Self {
        let source_url = match (&c.path, &c.commit, &c.page) {
            (Some(path), Some(commit), _) => page_url(&c.repo, commit, path),
            (_, _, Some(page)) => page_url(&c.repo, "HEAD", page),
            _ => String::new(),
        };
        Self {
            title: c.title.clone(), artist: c.artist.clone(), note: c.note.clone(), collection: Some(c.collection), repo: c.repo.clone(),
            source_url, arrival: false, license: c.license, original_url: c.original.clone(),
        }
    }
}

pub struct Library {
    pub db: Db,
    pub root: PathBuf,
    /// Removed this session, with their old position. Files stay until the next start so Undo works.
    bin: HashMap<String, (usize, Item)>,
}

fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    // Written beside the target and swapped in, so a crash can't leave half a file.
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    fs::write(&part, bytes)?;
    fs::rename(&part, path)
}

impl Library {
    pub fn open(root: PathBuf) -> io::Result<Self> {
        let mut lib = Self { db: Db::default(), root, bin: HashMap::new() };
        fs::create_dir_all(lib.images())?;
        fs::create_dir_all(lib.thumbs())?;
        let path = lib.db_path();
        if path.exists() {
            match serde_json::from_slice(&fs::read(&path)?) {
                Ok(db) => lib.db = db,
                // Keep the damaged file, and every picture, rather than tidying up based on nothing.
                Err(_) => {
                    fs::rename(&path, lib.root.join(format!("library.json.damaged-{}", now_ms())))?;
                    return Ok(lib);
                }
            }
        }
        let images = lib.images();
        lib.db.items.retain(|i| images.join(&i.file).exists());
        let wanted: HashSet<String> = lib.db.items.iter().map(|i| i.file.clone()).chain(lib.current_file()).collect();
        for entry in fs::read_dir(&images)?.flatten() {
            // Unfinished downloads and pictures removed last time.
            if !wanted.contains(entry.file_name().to_string_lossy().as_ref()) && entry.path().is_file() {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(lib)
    }

    pub fn images(&self) -> PathBuf { self.root.join("images") }
    pub fn thumbs(&self) -> PathBuf { self.root.join("thumbs") }
    pub fn thumb(&self, id: &str) -> PathBuf { self.thumbs().join(format!("{id}.jpg")) }
    pub fn path_of(&self, i: &Item) -> PathBuf { self.images().join(&i.file) }
    fn db_path(&self) -> PathBuf { self.root.join("library.json") }
    /// A picture can be removed from the library while it is still on the desktop. Its file must stay.
    fn current_file(&self) -> Vec<String> {
        self.db.current_id.iter().flat_map(|id| [format!("{id}.jpg"), format!("{id}.png")]).collect()
    }

    pub fn save(&self) -> Result<(), String> {
        let json = serde_json::to_vec(&self.db).map_err(|e| e.to_string())?;
        write_whole(&self.db_path(), &json).map_err(|_| "Couldn't save the library. Is the disk full?".into())
    }

    pub fn get(&self, id: &str) -> Option<&Item> { self.db.items.iter().find(|i| i.id == id) }
    pub fn owned(&self) -> HashSet<String> {
        self.db.items.iter().map(|i| &i.id).chain(&self.db.dismissed).cloned().collect()
    }

    /// Returns false when the picture is already here or was removed meanwhile.
    pub fn add(&mut self, p: Prepared, meta: Meta) -> io::Result<bool> {
        if self.get(&p.id).is_some() || self.db.dismissed.contains(&p.id) {
            return Ok(false);
        }
        let file = format!("{}.{}", p.id, p.ext);
        write_whole(&self.thumb(&p.id), &p.thumb)?;
        write_whole(&self.images().join(&file), &p.image)?;
        self.db.items.push(Item {
            id: p.id, file, width: p.width, height: p.height, hue: p.hue, chroma: p.chroma, added_at: now_ms(),
            title: meta.title, artist: meta.artist, note: meta.note, collection: meta.collection,
            repo: meta.repo, source_url: meta.source_url, arrival: meta.arrival,
            license: meta.license, original_url: meta.original_url,
        });
        Ok(true)
    }

    /// Brings credits up to date in libraries made before the catalog knew them.
    pub fn refresh_credits(&mut self, catalog: &[CatalogEntry]) {
        for i in &mut self.db.items {
            let Some(c) = catalog.iter().find(|c| c.id == i.id) else { continue };
            let m = Meta::from(c);
            (i.artist, i.repo, i.source_url, i.license, i.original_url) = (m.artist, m.repo, m.source_url, m.license, m.original_url);
        }
    }

    pub fn keep(&mut self, id: &str, c: Collection) {
        if let Some(i) = self.db.items.iter_mut().find(|i| i.id == id) {
            i.arrival = false;
            i.collection = Some(c);
        }
    }

    pub fn remove(&mut self, id: &str) {
        if let Some(at) = self.db.items.iter().position(|i| i.id == id) {
            let item = self.db.items.remove(at);
            self.db.dismissed.push(item.id.clone());
            self.bin.insert(item.id.clone(), (at, item));
        }
    }

    pub fn restore(&mut self, id: &str) -> bool {
        let Some((at, item)) = self.bin.remove(id) else { return false };
        self.db.dismissed.retain(|x| x != id);
        self.db.items.insert(at.min(self.db.items.len()), item);
        true
    }
}

/// Reads a thumbnail, making it first if needed: the first version of the app stored them as WebP.
/// The bytes are returned even if saving them fails, so the picture still shows.
pub fn read_thumb(image: &Path, thumb: &Path) -> Option<Vec<u8>> {
    if let Ok(bytes) = fs::read(thumb) { return Some(bytes) }
    let bytes = picture::thumbnail(&fs::read(image).ok()?)?;
    if write_whole(thumb, &bytes).is_ok() { let _ = fs::remove_file(thumb.with_extension("webp")); }
    Some(bytes)
}
