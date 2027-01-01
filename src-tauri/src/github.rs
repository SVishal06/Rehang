//! Talking to GitHub: listing repositories, choosing files and downloading them safely.
use crate::model::{now_ms, Source};
use futures::{future::BoxFuture, StreamExt};
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde::Deserialize;
use sha1::{Digest, Sha1};
use std::{collections::HashSet, time::Duration};

pub const MAX_BYTES: u64 = 25 * 1024 * 1024;
const MIN_BYTES: u64 = 8 * 1024;
const OFFLINE: &str = "Couldn't reach GitHub. Check your connection; the app will try again later.";
const SAFE: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');

pub struct Response {
    pub status: u16,
    pub etag: Option<String>,
    pub limit_remaining: Option<String>,
    /// Unix seconds.
    pub limit_reset: Option<u64>,
    pub body: Vec<u8>,
}

/// The network, behind a trait so tests can stand in for GitHub.
pub trait Http: Send + Sync {
    fn get(&self, url: String, etag: Option<String>) -> BoxFuture<'_, Result<Response, String>>;
}

pub struct Web(reqwest::Client);
impl Default for Web {
    fn default() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("rehang-desktop")
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(90))
            .build()
            .expect("the HTTP client has a fixed, valid configuration");
        Self(client)
    }
}
impl Http for Web {
    fn get(&self, url: String, etag: Option<String>) -> BoxFuture<'_, Result<Response, String>> {
        Box::pin(async move {
            let offline = |_| OFFLINE.to_string();
            let mut req = self.0.get(url);
            if let Some(tag) = etag {
                req = req.header("If-None-Match", tag);
            }
            let res = req.send().await.map_err(offline)?;
            let header = |name: &str| res.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_owned);
            let mut out = Response {
                status: res.status().as_u16(),
                etag: header("etag"),
                limit_remaining: header("x-ratelimit-remaining"),
                limit_reset: header("x-ratelimit-reset").and_then(|v| v.parse().ok()),
                body: Vec::new(),
            };
            let mut stream = res.bytes_stream();
            while let Some(chunk) = stream.next().await {
                out.body.extend_from_slice(&chunk.map_err(offline)?);
                if out.body.len() as u64 > MAX_BYTES {
                    return Err("That file is too large.".into());
                }
            }
            Ok(out)
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TreeFile { pub path: String, pub sha: String, pub size: u64 }
pub enum Tree { Unchanged, Files { etag: Option<String>, files: Vec<TreeFile> } }

pub fn blob_sha(bytes: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(format!("blob {}\0", bytes.len()));
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn is_image(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".webp"].iter().any(|e| p.ends_with(e))
}

fn encode(path: &str) -> String {
    path.split('/').map(|s| utf8_percent_encode(s, SAFE).to_string()).collect::<Vec<_>>().join("/")
}
pub fn raw_url(repo: &str, rev: &str, path: &str) -> String {
    format!("https://raw.githubusercontent.com/{repo}/{rev}/{}", encode(path))
}
pub fn page_url(repo: &str, rev: &str, path: &str) -> String {
    format!("https://github.com/{repo}/blob/{rev}/{}", encode(path))
}

/// Accepts "owner/name", a repo URL, or a URL to a folder inside a repo. Returns (repo, folder).
pub fn parse_repo(input: &str) -> Option<(String, String)> {
    let mut s = input.trim();
    for lead in ["https://", "http://", "www.", "github.com/"] {
        if s.get(..lead.len()).is_some_and(|h| h.eq_ignore_ascii_case(lead)) {
            s = &s[lead.len()..];
        }
    }
    let s = s.split(['?', '#']).next()?.trim_end_matches('/');
    let mut parts = s.splitn(5, '/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let name = name.strip_suffix(".git").unwrap_or(name);
    let ok = |t: &str, extra: &str| !t.is_empty() && t.len() <= 100 && t.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
    if !ok(owner, "-") || owner.starts_with('-') || !ok(name, "._-") || name == "." || name == ".." {
        return None;
    }
    let folder = match (parts.next(), parts.next(), parts.next()) {
        (None, ..) => String::new(),
        (Some("tree"), Some(_), None) => String::new(),
        (Some("tree"), Some(_), Some(p)) => format!("{}/", percent_decode_str(p).decode_utf8().ok()?),
        _ => return None,
    };
    Some((format!("{owner}/{name}"), folder))
}

fn explain(r: &Response, repo: &str) -> String {
    if matches!(r.status, 403 | 429) && r.limit_remaining.as_deref() == Some("0") {
        let mins = r.limit_reset.map_or(60, |t| t.saturating_sub(now_ms() / 1000).div_ceil(60)).max(1);
        return format!("GitHub's hourly limit is used up. It resets in {mins} min.");
    }
    match r.status {
        404 => format!("{repo} wasn't found. It may be private, renamed or deleted."),
        s => format!("GitHub answered with error {s} for {repo}."),
    }
}

pub async fn fetch_tree(http: &dyn Http, src: &Source) -> Result<Tree, String> {
    #[derive(Deserialize)]
    struct Entry { path: String, #[serde(rename = "type")] kind: String, sha: String, #[serde(default)] size: u64 }
    #[derive(Deserialize)]
    struct Body { tree: Vec<Entry> }

    let url = format!("https://api.github.com/repos/{}/git/trees/HEAD?recursive=1", src.repo);
    let res = http.get(url, src.etag.clone()).await?;
    match res.status {
        304 => return Ok(Tree::Unchanged),
        200 => {}
        _ => return Err(explain(&res, &src.repo)),
    }
    let body: Body = serde_json::from_slice(&res.body).map_err(|_| format!("GitHub sent an unreadable answer for {}.", src.repo))?;
    let files = body.tree.into_iter()
        .filter(|t| t.kind == "blob" && is_image(&t.path) && t.path.starts_with(&src.prefix))
        .map(|t| TreeFile { path: t.path, sha: t.sha, size: t.size })
        .collect();
    Ok(Tree::Files { etag: res.etag, files })
}

/// Files worth downloading: not looked at before, not in the library, sensible size, no repeats.
pub fn pick_new(files: &[TreeFile], seen: &HashSet<String>, owned: &HashSet<String>) -> Vec<TreeFile> {
    let mut taken = HashSet::new();
    files.iter()
        .filter(|f| !seen.contains(&f.sha) && !owned.contains(&f.sha) && (MIN_BYTES..=MAX_BYTES).contains(&f.size) && taken.insert(&f.sha))
        .cloned()
        .collect()
}

/// Big enough for a desktop, and shaped like one.
pub fn suits_desktop(w: u32, h: u32) -> bool {
    let ratio = f64::from(w) / f64::from(h);
    w >= 1920 && h >= 1000 && (1.3..=2.6).contains(&ratio)
}

/// Downloads one file and refuses it unless its hash matches what GitHub listed.
pub async fn download(http: &dyn Http, url: String, sha: &str) -> Result<Vec<u8>, String> {
    let res = http.get(url, None).await?;
    if res.status != 200 {
        return Err(format!("A download failed with error {}.", res.status));
    }
    if blob_sha(&res.body) != sha {
        return Err("A download was cut off. The app will try it again.".into());
    }
    Ok(res.body)
}

/// "images/alena_aenami-aurora_camping.jpg" → title and, where the repo uses artist-title names, artist.
pub fn describe(path: &str, repo: &str) -> (String, String) {
    fn capital(s: &str) -> String {
        let mut c = s.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    }
    fn words(s: &str) -> Vec<&str> { s.split(['-', '_', ' ']).filter(|w| !w.is_empty()).collect() }
    fn nice(s: &str) -> String {
        let all = words(s);
        let numbered = all.len() > 1 && all[0].chars().all(|c| c.is_ascii_digit());
        let t = all[usize::from(numbered)..].join(" ");
        if t.is_empty() { "Untitled".into() } else { capital(&t) }
    }
    let file = path.rsplit('/').next().unwrap_or(path);
    let base = file.rsplit_once('.').map_or(file, |(b, _)| b);
    if repo.eq_ignore_ascii_case("DenverCoder1/minimalistic-wallpaper-collection") {
        if let Some((who, title)) = base.split_once('-').filter(|(w, _)| !w.is_empty()) {
            let who = words(who).into_iter().map(capital).collect::<Vec<_>>().join(" ");
            return (nice(title), if who == "Unknown" { String::new() } else { who });
        }
    }
    (nice(base), String::new())
}
