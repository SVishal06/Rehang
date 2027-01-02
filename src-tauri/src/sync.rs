//! Keeps the library up to date: the hand-picked set first, then whatever the sources have added.
use crate::{github::*, library::{Library, Meta}, model::*, picture};
use futures::{stream, StreamExt};
use std::{collections::HashSet, sync::{Arc, Mutex, MutexGuard}};

/// A few at a time, so one big upload to a repo can't flood the library.
pub const MAX_PER_CHECK: usize = 12;
const AT_ONCE: usize = 4;

pub type Shared = Arc<Mutex<Library>>;
/// A panic elsewhere shouldn't take the library down with it; every change to it is complete on its own.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

pub struct Sync {
    lib: Shared,
    http: Box<dyn Http>,
    catalog: Vec<CatalogEntry>,
    state: Mutex<SyncState>,
    changed: Box<dyn Fn() + Send + std::marker::Sync>,
    running: tokio::sync::Mutex<()>,
}

enum Fetched { Added, Skipped, Failed(String) }

impl Sync {
    pub fn new(lib: Shared, http: Box<dyn Http>, catalog: Vec<CatalogEntry>, changed: impl Fn() + Send + std::marker::Sync + 'static) -> Self {
        let state = SyncState { last_checked: lock(&lib).db.last_checked, ..Default::default() };
        Self { lib, http, catalog, state: Mutex::new(state), changed: Box::new(changed), running: Default::default() }
    }

    pub fn state(&self) -> SyncState { lock(&self.state).clone() }
    pub fn http(&self) -> &dyn Http { &*self.http }

    fn set(&self, f: impl FnOnce(&mut SyncState)) {
        f(&mut lock(&self.state));
        (self.changed)();
    }
    fn start_batch(&self, total: usize) {
        self.set(|s| { s.phase = Phase::Downloading; s.done = 0; s.total = total });
    }

    /// Returns the number of new arrivals. If a check is already running, waits for it instead.
    pub async fn run(&self) -> usize {
        let Ok(_guard) = self.running.try_lock() else {
            drop(self.running.lock().await);
            return 0;
        };
        self.set(|s| *s = SyncState { phase: Phase::Checking, last_checked: s.last_checked, ..Default::default() });
        let mut errors = Vec::new();
        self.fill_catalog(&mut errors).await;
        let added = self.find_arrivals(&mut errors).await;
        let last_checked = {
            let mut lib = lock(&self.lib);
            if errors.is_empty() { lib.db.last_checked = Some(now_ms()) }
            if let Err(e) = lib.save() { errors.push(e) }
            lib.db.last_checked
        };
        let error = errors.into_iter().next();
        self.set(|s| *s = SyncState { error, last_checked, ..Default::default() });
        added
    }

    async fn fetch(&self, url: String, sha: &str, meta: Meta, trim: Option<f64>, strict: bool) -> Fetched {
        let bytes = match download(self.http(), url, sha).await {
            Ok(b) => b,
            Err(e) => return Fetched::Failed(e),
        };
        let ready = tokio::task::spawn_blocking(move || picture::prepare(bytes, trim, strict)).await.ok().flatten();
        let Some(ready) = ready else { return Fetched::Skipped };
        match lock(&self.lib).add(ready, meta) {
            Ok(true) => Fetched::Added,
            Ok(false) => Fetched::Skipped,
            Err(_) => Fetched::Failed("Couldn't save a picture. Is the disk full?".into()),
        }
    }

    /// Hand-picked pictures that aren't on this machine yet: the first run, or an interrupted one.
    /// Only those with an open licence are ever downloaded. The others are listed so libraries that have them keep their credits.
    async fn fill_catalog(&self, errors: &mut Vec<String>) {
        let owned = lock(&self.lib).owned();
        let missing: Vec<_> = self.catalog.iter().filter(|c| c.license != License::Unknown && !owned.contains(&c.id))
            .filter_map(|c| Some((c.clone(), c.path.clone()?, c.commit.clone()?))).collect();
        if missing.is_empty() { return }
        self.start_batch(missing.len());
        let mut jobs = stream::iter(missing).map(|(c, path, commit)| {
            let meta = Meta::from(&c);
            async move { self.fetch(raw_url(&c.repo, &commit, &path), &c.id, meta, c.trim, false).await }
        }).buffer_unordered(AT_ONCE);
        while let Some(r) = jobs.next().await {
            if let Fetched::Failed(e) = r { errors.push(e) }
            if let Err(e) = lock(&self.lib).save() { errors.push(e) }
            self.set(|s| s.done += 1);
        }
        self.set(|s| s.phase = Phase::Checking);
    }

    async fn find_arrivals(&self, errors: &mut Vec<String>) -> usize {
        let mut added = 0;
        let sources: Vec<Source> = lock(&self.lib).db.sources.iter().filter(|s| s.enabled).cloned().collect();
        for mut src in sources {
            match self.check_source(&mut src, MAX_PER_CHECK - added, errors).await {
                Ok(n) => { added += n; src.last_error = None }
                Err(e) => { errors.push(e.clone()); src.last_error = Some(e) }
            }
            // The user may have switched off or removed this source while it was being checked.
            if let Some(s) = lock(&self.lib).db.sources.iter_mut().find(|s| s.repo == src.repo) {
                (s.seen, s.etag, s.last_error) = (src.seen, src.etag, src.last_error);
            }
        }
        added
    }

    async fn check_source(&self, src: &mut Source, room: usize, errors: &mut Vec<String>) -> Result<usize, String> {
        let Tree::Files { etag, files } = fetch_tree(self.http(), src).await? else { return Ok(0) };
        let all: Vec<String> = files.iter().map(|f| f.sha.clone()).collect();
        if src.builtin && src.seen.is_none() {
            // These repos were already gone through by hand. Only what they add from now on is news.
            (src.seen, src.etag) = (Some(all), etag);
            return Ok(0);
        }
        let seen: HashSet<String> = src.seen.iter().flatten().cloned().collect();
        let mut fresh = pick_new(&files, &seen, &lock(&self.lib).owned());
        let mut unfinished: HashSet<String> = fresh.split_off(room.min(fresh.len())).into_iter().map(|f| f.sha).collect();
        let mut added = 0;
        if !fresh.is_empty() { self.start_batch(fresh.len()) }
        let repo = src.repo.as_str();
        let mut jobs = stream::iter(fresh).map(|f| async move {
            let (title, artist) = describe(&f.path, repo);
            let meta = Meta { title, artist, repo: repo.into(), source_url: page_url(repo, "HEAD", &f.path), arrival: true, ..Default::default() };
            let r = self.fetch(raw_url(repo, "HEAD", &f.path), &f.sha, meta, None, true).await;
            (f.sha, r)
        }).buffer_unordered(AT_ONCE);
        while let Some((sha, r)) = jobs.next().await {
            match r {
                Fetched::Added => added += 1,
                Fetched::Skipped => {}
                Fetched::Failed(e) => { errors.push(e); unfinished.insert(sha); }
            }
            self.set(|s| s.done += 1);
        }
        drop(jobs);
        // Forget the etag while work is left over, or GitHub would answer "unchanged" next time.
        src.etag = if unfinished.is_empty() { etag } else { None };
        src.seen = Some(all.into_iter().filter(|s| !unfinished.contains(s)).collect());
        self.set(|s| s.phase = Phase::Checking);
        Ok(added)
    }
}
