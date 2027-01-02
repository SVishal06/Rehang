//! Ported from the first version's test suite. `Fake` stands in for GitHub.
use futures::future::BoxFuture;
use image::{codecs::jpeg::JpegEncoder, ImageFormat, RgbImage};
use std::{collections::{BTreeMap, HashSet}, fs, io::Cursor, sync::{atomic::{AtomicU32, Ordering}, Arc, Mutex}};
use rehang_lib::{github::*, library::*, model::*, picture, sync::{lock, Shared, Sync, MAX_PER_CHECK}};
use tempfile::TempDir;

const REPO: &str = "someone/walls";

/// Noise keeps the file above the minimum size, and each one is different.
fn raw(w: u32, h: u32) -> RgbImage {
    static N: AtomicU32 = AtomicU32::new(1);
    let mut x = N.fetch_add(1, Ordering::SeqCst).wrapping_mul(2_654_435_761) | 1;
    RgbImage::from_fn(w, h, |_, _| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; image::Rgb([20 + (x % 24) as u8, 60 + (x >> 8 & 15) as u8, 140 + (x >> 16 & 31) as u8]) })
}
fn sized(w: u32, h: u32) -> Vec<u8> {
    let mut v = Vec::new();
    JpegEncoder::new_with_quality(&mut v, 40).encode_image(&raw(w, h)).unwrap();
    v
}
fn picture() -> Vec<u8> { sized(1920, 1080) }

#[derive(Default)]
struct World { files: BTreeMap<String, Vec<u8>>, down: bool, limited: bool, corrupt: HashSet<String>, etags: Vec<Option<String>>, downloads: usize, version: u32 }
#[derive(Clone, Default)]
struct Fake(Arc<Mutex<World>>);
impl Fake {
    fn put(&self, p: &str, b: Vec<u8>) { let mut w = lock(&self.0); w.files.insert(p.into(), b); w.version += 1 }
}
impl Http for Fake {
    fn get(&self, url: String, etag: Option<String>) -> BoxFuture<'_, Result<Response, String>> {
        let mut w = lock(&self.0);
        let reply = |status, body| Response { status, etag: None, limit_remaining: None, limit_reset: None, body };
        let r = if w.down { Err("Couldn't reach GitHub.".into()) }
        else if url.starts_with("https://api.github.com") {
            w.etags.push(etag.clone());
            let tag = format!("\"{}\"", w.version);
            if w.limited { Ok(Response { limit_remaining: Some("0".into()), limit_reset: Some(now_ms() / 1000 + 600), ..reply(403, vec![]) }) }
            else if etag.as_ref() == Some(&tag) { Ok(reply(304, vec![])) }
            else {
                let tree: Vec<_> = w.files.iter().map(|(p, b)| serde_json::json!({ "path": p, "type": "blob", "sha": blob_sha(b), "size": b.len() })).collect();
                Ok(Response { etag: Some(tag), ..reply(200, serde_json::to_vec(&serde_json::json!({ "tree": tree })).unwrap()) })
            }
        } else {
            w.downloads += 1;
            let p = url.split("/HEAD/").nth(1).or(url.split("/abc/").nth(1)).unwrap().replace("%20", " ");
            Ok(match w.files.get(&p) {
                None => reply(404, vec![]),
                Some(b) => reply(200, if w.corrupt.contains(&p) { b[..b.len() / 2].to_vec() } else { b.clone() }),
            })
        };
        Box::pin(async move { r })
    }
}

struct Rig { _dir: TempDir, lib: Shared, gh: Fake }
impl Rig {
    fn new(builtin: bool) -> Self {
        let dir = TempDir::new().unwrap();
        let mut l = Library::open(dir.path().into()).unwrap();
        l.db.sources = vec![Source { repo: REPO.into(), enabled: true, builtin, ..Default::default() }];
        Self { _dir: dir, lib: Arc::new(Mutex::new(l)), gh: Fake::default() }
    }
    fn sync(&self, cat: Vec<CatalogEntry>) -> Sync { Sync::new(self.lib.clone(), Box::new(self.gh.clone()), cat, || {}) }
    async fn run(&self) -> usize { self.sync(vec![]).run().await }
    fn count(&self) -> usize { lock(&self.lib).db.items.len() }
    fn files(&self) -> usize { fs::read_dir(lock(&self.lib).images()).unwrap().count() }
}

#[tokio::test]
async fn built_in_sources_start_from_now() {
    let r = Rig::new(true);
    r.gh.put("old.jpg", picture());
    assert_eq!(r.run().await, 0);
    r.gh.put("dir/second_sun.jpg", picture());
    assert_eq!(r.run().await, 1);
    let l = lock(&r.lib);
    let i = &l.db.items[0];
    assert_eq!((i.title.as_str(), i.arrival, i.collection, i.width), ("Second sun", true, None, 1920));
}
#[tokio::test]
async fn added_repos_bring_their_existing_pictures() {
    let r = Rig::new(false);
    r.gh.put("a b.jpg", picture());
    assert_eq!(r.run().await, 1);
}
#[tokio::test]
async fn unchanged_repos_cost_nothing() {
    let r = Rig::new(true);
    r.gh.put("a.jpg", picture());
    r.run().await; r.run().await;
    let w = lock(&r.gh.0);
    assert_eq!(w.etags, [None, Some("\"1\"".into())]);
    assert_eq!(w.downloads, 0);
}
#[tokio::test]
async fn replaced_and_deleted_files_keep_the_old_picture() {
    let r = Rig::new(false);
    r.gh.put("a.jpg", picture()); r.run().await;
    r.gh.put("a.jpg", picture()); r.run().await;
    assert_eq!(r.count(), 2);
    { let mut w = lock(&r.gh.0); w.files.clear(); w.version += 1 }
    r.run().await;
    assert_eq!((r.count(), r.files()), (2, 2));
}
#[tokio::test]
async fn the_same_picture_is_downloaded_once() {
    let r = Rig::new(false);
    let p = picture();
    r.gh.put("a.jpg", p.clone()); r.gh.put("copy.jpg", p);
    r.run().await;
    assert_eq!((lock(&r.gh.0).downloads, r.count()), (1, 1));
}
#[tokio::test]
async fn removed_pictures_never_come_back() {
    let r = Rig::new(false);
    r.gh.put("a.jpg", picture()); r.run().await;
    { let mut l = lock(&r.lib); let id = l.db.items[0].id.clone(); l.remove(&id); l.db.sources[0].seen = None; l.db.sources[0].etag = None }
    r.run().await;
    assert_eq!(r.count(), 0);
}
#[tokio::test]
async fn small_and_portrait_pictures_are_skipped() {
    let r = Rig::new(false);
    r.gh.put("small.jpg", sized(1280, 720)); r.gh.put("tall.jpg", sized(1920, 2400));
    assert_eq!(r.run().await, 0);
}
#[tokio::test]
async fn big_batches_are_spread_over_checks() {
    let r = Rig::new(false);
    for i in 0..MAX_PER_CHECK + 2 { r.gh.put(&format!("{i}.jpg"), picture()) }
    assert_eq!(r.run().await, MAX_PER_CHECK);
    assert_eq!(r.run().await, 2);
}
#[tokio::test]
async fn being_offline_is_reported_and_not_counted_as_a_check() {
    let r = Rig::new(true);
    lock(&r.gh.0).down = true;
    let s = r.sync(vec![]); s.run().await;
    let st = s.state();
    assert!(st.error.unwrap().contains("reach GitHub"));
    assert_eq!((st.phase, st.last_checked), (Phase::Idle, None));
}
#[tokio::test]
async fn the_rate_limit_message_says_when_it_ends() {
    let r = Rig::new(true);
    lock(&r.gh.0).limited = true;
    let s = r.sync(vec![]); s.run().await;
    assert_eq!(s.state().error.unwrap(), "GitHub's hourly limit is used up. It resets in 10 min.");
}
#[tokio::test]
async fn cut_off_downloads_leave_nothing_and_are_retried() {
    let r = Rig::new(false);
    r.gh.put("a.jpg", picture()); lock(&r.gh.0).corrupt.insert("a.jpg".into());
    assert_eq!((r.run().await, r.files()), (0, 0));
    lock(&r.gh.0).corrupt.clear();
    assert_eq!(r.run().await, 1);
}
#[tokio::test]
async fn files_that_are_not_pictures_are_ignored() {
    let r = Rig::new(false);
    r.gh.put("fake.jpg", vec![b'x'; 20_000]);
    assert_eq!((r.run().await, r.files()), (0, 0));
}
#[tokio::test]
async fn an_interrupted_first_run_resumes() {
    let r = Rig::new(true);
    let (a, b, unlicensed) = (picture(), picture(), picture());
    let cat: Vec<_> = [(&a, License::Cc0), (&b, License::CcBySa), (&unlicensed, License::Unknown)].into_iter().enumerate().map(|(i, (x, license))| CatalogEntry {
        id: blob_sha(x), title: format!("T{i}"), artist: String::new(), note: String::new(), collection: Collection::Still, repo: REPO.into(),
        seed: None, path: Some(format!("{i}.jpg")), commit: Some("abc".into()), trim: None,
        page: None, license, original: String::new() }).collect();
    r.gh.put("0.jpg", a); r.gh.put("1.jpg", b); r.gh.put("2.jpg", unlicensed); lock(&r.gh.0).corrupt.insert("1.jpg".into());
    r.sync(cat.clone()).run().await;
    assert_eq!(r.count(), 1);
    lock(&r.gh.0).corrupt.clear();
    r.sync(cat).run().await;
    // The third has no open licence, so it is never downloaded.
    assert_eq!(r.count(), 2);
}
#[tokio::test]
async fn overlapping_checks_run_once() {
    let r = Rig::new(false);
    r.gh.put("a.jpg", picture());
    let s = r.sync(vec![]);
    let (a, b) = tokio::join!(s.run(), s.run());
    assert_eq!((a + b, lock(&r.gh.0).etags.len()), (1, 1));
}

fn add(l: &mut Library, bytes: Vec<u8>, trim: Option<f64>) -> String {
    let p = picture::prepare(bytes, trim, false).unwrap();
    let id = p.id.clone();
    assert!(l.add(p, Meta::default()).unwrap());
    id
}
fn dims(l: &Library, id: &str) -> (u32, u32) { image::image_dimensions(l.path_of(l.get(id).unwrap())).unwrap() }

#[test]
fn a_damaged_library_file_is_set_aside_with_its_pictures() {
    let d = TempDir::new().unwrap();
    let mut l = Library::open(d.path().into()).unwrap();
    add(&mut l, picture(), None);
    fs::write(d.path().join("library.json"), "{ nope").unwrap();
    let l = Library::open(d.path().into()).unwrap();
    assert!(l.db.items.is_empty());
    assert_eq!(fs::read_dir(l.images()).unwrap().count(), 1);
    assert!(fs::read_dir(d.path()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("damaged")));
}
#[test]
fn webp_is_converted_and_scan_edges_are_trimmed() {
    let d = TempDir::new().unwrap();
    let mut l = Library::open(d.path().into()).unwrap();
    let mut webp = Cursor::new(Vec::new());
    raw(1920, 1080).write_to(&mut webp, ImageFormat::WebP).unwrap();
    let a = add(&mut l, webp.into_inner(), None);
    assert!(l.get(&a).unwrap().file.ends_with(".jpg"));
    assert_eq!(dims(&l, &a), (1920, 1080));
    let b = add(&mut l, sized(2000, 1500), Some(0.01));
    let i = l.get(&b).unwrap();
    assert_eq!((i.width, i.height), (1960, 1460));
    assert_eq!(dims(&l, &b), (1960, 1460));
    assert_eq!(image::image_dimensions(l.thumb(&b)).unwrap(), (1120, 630));
}
#[test]
fn removal_can_be_undone_in_place_until_restart() {
    let d = TempDir::new().unwrap();
    let mut l = Library::open(d.path().into()).unwrap();
    let ids: Vec<_> = (0..3).map(|_| add(&mut l, picture(), None)).collect();
    l.remove(&ids[1]);
    assert!(l.restore(&ids[1]));
    assert_eq!(l.db.items.iter().map(|i| i.id.clone()).collect::<Vec<_>>(), ids);
    l.remove(&ids[1]); l.remove(&ids[2]);
    l.db.current_id = Some(ids[2].clone()); // still on the desktop, so its file must survive
    l.save().unwrap();
    let mut l = Library::open(d.path().into()).unwrap();
    assert!(!l.restore(&ids[1]));
    assert_eq!((l.db.items.len(), fs::read_dir(l.images()).unwrap().count()), (1, 2));
}
#[test]
fn a_library_from_the_first_version_opens() {
    let d = TempDir::new().unwrap();
    fs::create_dir_all(d.path().join("images")).unwrap();
    fs::write(d.path().join("images/abc.jpg"), picture()).unwrap();
    fs::write(d.path().join("library.json"), r#"{"version":1,"items":[{"title":"Koi","artist":"","note":"n","collection":null,"repo":"","sourceUrl":"","arrival":true,"id":"abc","file":"abc.jpg","width":1920,"height":1080,"hue":250,"chroma":0.05,"addedAt":1798549381709}],"dismissed":["z"],"currentId":null,"lastChecked":1798549381709,"settings":{"intervalHours":24,"runInTray":true,"startWithWindows":false,"fit":"center"},"sources":[{"repo":"a/b","prefix":"","enabled":true,"builtin":false,"seen":["q"],"etag":"\"1\""}]}"#).unwrap();
    let l = Library::open(d.path().into()).unwrap();
    assert_eq!((l.db.items[0].title.as_str(), l.db.settings.interval_hours, l.db.settings.fit), ("Koi", 24, Fit::Center));
    let (image, thumb) = (l.path_of(&l.db.items[0]), l.thumb("abc"));
    fs::write(thumb.with_extension("webp"), "old").unwrap();
    let made = read_thumb(&image, &thumb).unwrap();
    assert_eq!(image::load_from_memory(&made).unwrap().width(), 1120);
    assert!(thumb.exists() && !thumb.with_extension("webp").exists());
}

/// An older library.json has no licence or original page; opening it must fill them in and change nothing else.
#[test]
fn credits_reach_an_existing_library() {
    let d = TempDir::new().unwrap();
    let mut l = Library::open(d.path().into()).unwrap();
    let id = add(&mut l, picture(), None);
    let other = add(&mut l, picture(), None);
    l.keep(&id, Collection::Sky);
    let (before, untouched) = (l.get(&id).unwrap().clone(), l.get(&other).unwrap().clone());
    assert_eq!(before.license, License::Unknown);
    let entry: CatalogEntry = serde_json::from_value(serde_json::json!({
        "id": id, "title": "New", "artist": "SpaceX", "note": "n", "collection": "still", "repo": "a/b",
        "page": "pics/Photo by SpaceX.jpg", "license": "cc0", "original": "https://unsplash.com/photos/x" })).unwrap();
    l.refresh_credits(&[entry]);
    let now = l.get(&id).unwrap();
    assert_eq!((now.artist.as_str(), now.license, now.original_url.as_str()), ("SpaceX", License::Cc0, "https://unsplash.com/photos/x"));
    assert_eq!(now.source_url, "https://github.com/a/b/blob/HEAD/pics/Photo%20by%20SpaceX.jpg");
    assert_eq!((&now.title, now.collection, now.added_at), (&before.title, before.collection, before.added_at));
    assert_eq!(l.get(&other).unwrap(), &untouched);
}
/// Every hand-picked picture with a repo links to its exact file, so credit can always be checked.
#[test]
fn the_catalog_links_every_picture_back() {
    let cat: Vec<CatalogEntry> = serde_json::from_str(include_str!("../src/catalog.json")).unwrap();
    for c in &cat {
        let m = Meta::from(c);
        assert_eq!(m.source_url.contains("/blob/"), !c.repo.is_empty(), "{}", c.title);
        // CC BY and CC BY-SA are only kept to if the maker is named.
        assert!(!matches!(c.license, License::CcBy | License::CcBySa) || !c.artist.is_empty(), "{}", c.title);
    }
}

#[test]
fn repository_addresses() {
    let ok = |s: &str| parse_repo(s).map(|(a, b)| format!("{a}|{b}"));
    for s in ["https://github.com/dharmx/walls/", "github.com/dharmx/walls", "dharmx/walls.git", "http://www.GitHub.com/dharmx/walls?tab=x", " dharmx/walls "] {
        assert_eq!(ok(s).as_deref(), Some("dharmx/walls|"), "{s}");
    }
    assert_eq!(ok("https://github.com/a/b/tree/main/my%20art/x").as_deref(), Some("a/b|my art/x/"));
    for s in ["", "nope", "github.com/onlyowner", "https://evil.com/a/b", "a/..", "../b", "a/b/c", "a b/c", "é/b"] { assert_eq!(ok(s), None, "{s}") }
}
#[test]
fn titles_from_filenames() {
    let t = |p, r| describe(p, r);
    assert_eq!(t("images/alena_aenami-aurora_camping.jpg", "DenverCoder1/minimalistic-wallpaper-collection"), ("Aurora camping".into(), "Alena Aenami".into()));
    assert_eq!(t("mountain/01-a_lone-peak.png", "x/y").0, "A lone peak");
    assert_eq!(t("6.png", "x/y").0, "6");
    assert_eq!(t("été_doux.png", "x/y").0, "Été doux");
}
#[test]
fn size_shape_and_colour() {
    assert!(suits_desktop(3840, 2160) && !suits_desktop(1080, 1920));
    let (h, c) = picture::average_tint(&RgbImage::from_pixel(8, 8, image::Rgb([0, 0, 255])));
    assert!((h - 264.0).abs() < 1.5 && (c - 0.313).abs() < 0.005, "{h} {c}");
    assert!(picture::average_tint(&RgbImage::from_pixel(8, 8, image::Rgb([90, 90, 90]))).1 < 0.002);
}
