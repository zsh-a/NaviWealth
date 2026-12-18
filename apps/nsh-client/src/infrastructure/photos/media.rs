//! Native display resources. Originals are durable photos; the cache owns
//! only display-sized pixel buffers, not Base64 or model inputs.
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    rc::Rc,
    sync::Arc,
};

use nsh_core::{element::ImageSrc, prelude::*};

const CACHE_BYTES: usize = 24 * 1024 * 1024;
const DECODERS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaSize {
    Thumbnail,
    Card,
    Detail,
    Original,
}

impl MediaSize {
    fn limits(self) -> (u32, u32) {
        match self {
            Self::Thumbnail => (256, 256 * 256),
            Self::Card => (768, 768 * 768),
            Self::Detail => (1280, 1280 * 1280),
            Self::Original => (super::codec::CAPTURE_EDGE, super::codec::CAPTURE_PIXELS),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    name: String,
    size: MediaSize,
}

struct Entry {
    source: ImageSrc,
    bytes: usize,
    used: u64,
}

struct Cache {
    entries: HashMap<Key, Entry>,
    bytes: usize,
    limit: usize,
    clock: u64,
}

impl Cache {
    fn new(limit: usize) -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            limit,
            clock: 0,
        }
    }

    fn get(&mut self, key: &Key) -> Option<ImageSrc> {
        let entry = self.entries.get_mut(key)?;
        self.clock += 1;
        entry.used = self.clock;
        Some(entry.source.clone())
    }

    fn insert(&mut self, key: Key, source: ImageSrc, bytes: usize) {
        self.remove(&key);
        // Full-screen originals belong to the lightbox, not the warm cache.
        if key.size == MediaSize::Original || bytes > self.limit {
            return;
        }
        while self.bytes + bytes > self.limit {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.used)
                .map(|(key, _)| key.clone());
            let Some(oldest) = oldest else { break };
            self.remove(&oldest);
        }
        self.clock += 1;
        self.entries.insert(
            key,
            Entry {
                source,
                bytes,
                used: self.clock,
            },
        );
        self.bytes += bytes;
    }

    fn remove(&mut self, key: &Key) {
        if let Some(entry) = self.entries.remove(key) {
            self.bytes -= entry.bytes;
        }
    }

    fn invalidate(&mut self, name: &str) {
        self.entries.retain(|key, entry| {
            if key.name == name {
                self.bytes -= entry.bytes;
                false
            } else {
                true
            }
        });
    }
}

#[derive(Clone, Default)]
struct Runtime(Rc<RefCell<State>>);

impl PartialEq for Runtime {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

struct State {
    cache: Cache,
    background: bool,
    // Only a headless platform without a data directory keeps originals
    // here. They are its durable in-memory photo store, not display cache.
    originals: HashMap<String, Arc<[u8]>>,
    listeners: HashMap<Key, Vec<Signal<Option<ImageSrc>>>>,
    pending: HashMap<Key, u64>,
    queue: VecDeque<(Key, u64)>,
    running: usize,
    sequence: u64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            cache: Cache::new(CACHE_BYTES),
            background: false,
            originals: HashMap::new(),
            listeners: HashMap::new(),
            pending: HashMap::new(),
            queue: VecDeque::new(),
            running: 0,
            sequence: 0,
        }
    }
}

impl State {
    fn enqueue(&mut self, key: Key) {
        if self.pending.contains_key(&key) {
            return;
        }
        self.sequence = self.sequence.wrapping_add(1);
        self.pending.insert(key.clone(), self.sequence);
        self.queue.push_back((key, self.sequence));
    }

    fn next(&mut self) -> Option<(Key, u64)> {
        if self.background || self.running >= DECODERS {
            return None;
        }
        while let Some((key, generation)) = self.queue.pop_front() {
            if self.pending.get(&key) != Some(&generation) {
                continue;
            }
            if !self.listeners.contains_key(&key) {
                self.pending.remove(&key);
                continue;
            }
            self.running += 1;
            return Some((key, generation));
        }
        None
    }

    fn detach(&mut self, key: &Key, target: Signal<Option<ImageSrc>>) {
        if let Some(listeners) = self.listeners.get_mut(key) {
            listeners.retain(|listener| *listener != target);
            if listeners.is_empty() {
                self.listeners.remove(key);
                // Cancel work not yet dispatched. In-flight decodes keep
                // their slot until completion and can still serve a remount.
                if self.queue.iter().any(|(queued, _)| queued == key) {
                    self.queue.retain(|(queued, _)| queued != key);
                    self.pending.remove(key);
                }
            }
        }
    }
}

fn runtime() -> Runtime {
    global::<Runtime>().get_untracked()
}

/// Mounted consumers hold their own pixels. Keep leases and the queue so
/// the same screen can resume without blanking or reloading existing images.
pub(crate) fn set_background(background: bool) {
    let runtime = runtime();
    let mut state = runtime.0.borrow_mut();
    state.background = background;
    if background {
        state.cache = Cache::new(CACHE_BYTES);
    } else {
        drop(state);
        pump(&runtime);
    }
}

/// A resource lease owned by the image consumer. Changing its name or
/// leaving the page releases that lease; only listeners of that exact image
/// receive the resulting pixels. Native images share the pixels via Arc.
pub fn resource(
    name: impl Fn() -> Option<String> + 'static,
    size: MediaSize,
) -> Signal<Option<ImageSrc>> {
    let target = signal(None);
    let runtime = runtime();
    let name = computed(name);
    effect(move || {
        let name = name.get();
        let Some(name) =
            name.filter(|name| crate::infrastructure::backup::bundle::is_photo_name(name))
        else {
            target.set(None);
            return;
        };
        let key = Key { name, size };
        let cached = {
            let mut state = runtime.0.borrow_mut();
            let cached = state.cache.get(&key).or_else(|| {
                // A visible resource can outlive its warm-cache entry.
                // Reuse its pixels rather than decoding the same image.
                if state.pending.contains_key(&key) {
                    return None;
                }
                state
                    .listeners
                    .get(&key)?
                    .iter()
                    .find_map(|listener| untracked(|| listener.try_get()).flatten())
            });
            state.listeners.entry(key.clone()).or_default().push(target);
            if cached.is_none() {
                state.enqueue(key.clone());
            }
            cached
        };
        target.set(cached);
        let owner = runtime.clone();
        cleanup(move || owner.0.borrow_mut().detach(&key, target));
        pump(&runtime);
    });
    target
}

pub(super) fn memory_original(name: &str) -> Option<Arc<[u8]>> {
    runtime().0.borrow().originals.get(name).cloned()
}

pub(super) fn publish_stored(name: &str, memory: Option<Arc<[u8]>>) {
    let runtime = runtime();
    if let Some(bytes) = memory {
        runtime.0.borrow_mut().originals.insert(name.into(), bytes);
    }
    invalidate(&runtime, name);
}

pub(crate) fn invalidate_names(names: &[String]) {
    let runtime = runtime();
    for name in names {
        invalidate(&runtime, name);
    }
}

fn invalidate(runtime: &Runtime, name: &str) {
    let targets = {
        let mut state = runtime.0.borrow_mut();
        state.cache.invalidate(name);
        state.pending.retain(|key, _| key.name != name);
        state.queue.retain(|(key, _)| key.name != name);
        let keys: Vec<_> = state
            .listeners
            .keys()
            .filter(|key| key.name == name)
            .cloned()
            .collect();
        for key in &keys {
            state.enqueue(key.clone());
        }
        keys.iter()
            .flat_map(|key| {
                state.listeners[key]
                    .iter()
                    .map(move |target| (key.clone(), *target))
            })
            .collect::<Vec<_>>()
    };
    for (key, target) in targets {
        if runtime
            .0
            .borrow()
            .listeners
            .get(&key)
            .is_some_and(|targets| targets.contains(&target))
        {
            target.try_set(None);
        }
    }
    pump(runtime);
}

struct Pixels {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn pump(runtime: &Runtime) {
    loop {
        let Some((key, generation)) = runtime.0.borrow_mut().next() else {
            return;
        };
        let path = super::path_of(&key.name);
        let memory = runtime.0.borrow().originals.get(&key.name).cloned();
        let size = key.size;
        let owner = runtime.clone();
        // The shared decode outlives any individual image consumer. Work is
        // bounded to two decoders; closing one subscriber cannot strand others.
        crate::infrastructure::tasks::spawn_app(async move {
            let decoded = blocking(move || {
                let bytes: Arc<[u8]> = match path {
                    Some(path) => std::fs::read(path).ok()?.into(),
                    None => memory?,
                };
                let (edge, max_pixels) = size.limits();
                let rgba = super::codec::display_pixels(&bytes, edge, max_pixels).ok()?;
                Some(Pixels {
                    width: rgba.width(),
                    height: rgba.height(),
                    rgba: rgba.into_raw(),
                })
            })
            .await
            .ok()
            .flatten();
            finish(&owner, key, generation, decoded);
            pump(&owner);
        });
    }
}

fn finish(runtime: &Runtime, key: Key, generation: u64, decoded: Option<Pixels>) {
    let (source, targets) = {
        let mut state = runtime.0.borrow_mut();
        state.running -= 1;
        if state.pending.get(&key) != Some(&generation) {
            return;
        }
        state.pending.remove(&key);
        let Some(targets) = state.listeners.get(&key).cloned() else {
            return;
        };
        let source = decoded.map(|pixels| {
            let bytes = pixels.rgba.len();
            let source = ImageSrc::rgba(pixels.width, pixels.height, pixels.rgba);
            if !state.background {
                state.cache.insert(key.clone(), source.clone(), bytes);
            }
            source
        });
        (source, targets)
    };
    for target in targets {
        // A previous listener's change can unmount another listener.
        if runtime
            .0
            .borrow()
            .listeners
            .get(&key)
            .is_some_and(|targets| targets.contains(&target))
        {
            target.try_set(source.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;
    use std::{cell::Cell, io::Cursor};

    fn key(name: &str) -> Key {
        Key {
            name: name.into(),
            size: MediaSize::Thumbnail,
        }
    }

    fn source() -> ImageSrc {
        ImageSrc::rgba(1, 1, vec![0_u8; 4])
    }

    #[test]
    fn cache_budget_is_bytes_and_reads_touch_lru() {
        let mut cache = Cache::new(12);
        cache.insert(key("a"), source(), 4);
        cache.insert(key("b"), source(), 4);
        cache.insert(key("c"), source(), 4);
        assert!(cache.get(&key("a")).is_some());
        cache.insert(key("d"), source(), 8);
        assert_eq!(cache.bytes, 12);
        assert!(cache.get(&key("b")).is_none());
        assert!(cache.get(&key("c")).is_none());
        assert!(cache.get(&key("a")).is_some());
        assert!(cache.get(&key("d")).is_some());
        cache.invalidate("a");
        assert_eq!(cache.bytes, 8);
        cache.insert(key("oversized"), source(), 16);
        assert_eq!(cache.bytes, 8);
        cache.insert(
            Key {
                name: "d".into(),
                size: MediaSize::Original,
            },
            source(),
            4,
        );
        assert_eq!(cache.bytes, 8);
    }

    #[test]
    fn identical_requests_coalesce_and_orphaned_queued_work_is_skipped() {
        let mut state = State::default();
        state.enqueue(key("a"));
        state.enqueue(key("a"));
        assert_eq!(state.queue.len(), 1);
        assert!(state.next().is_none());
        assert!(state.pending.is_empty());
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(width, height)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[component]
    fn BackgroundProbe() -> impl IntoElement {
        crate::infrastructure::tasks::mark_root();
        crate::app::watch_display_caches();
        super::super::keep("first.jpg", &png(100, 100)).unwrap();
        super::super::keep("next.jpg", &png(50, 50)).unwrap();
        let first = resource(|| Some("first.jpg".into()), MediaSize::Thumbnail);
        // A pending attachment arrives after the app has been hidden.
        let requested = signal(false);
        effect(move || {
            if lifecycle() == nsh_core::platform::Lifecycle::Background {
                spawn(async move {
                    let state = runtime();
                    let state = state.0.borrow();
                    assert_eq!(state.cache.bytes, 0);
                    assert!(first.get_untracked().is_some());
                    drop(state);
                    requested.set(true);
                });
            }
        });
        let next = resource(
            move || requested.get().then(|| "next.jpg".into()),
            MediaSize::Thumbnail,
        );
        text(move || {
            if first.get().is_none() {
                return "loading";
            }
            if !requested.get() {
                assert!(runtime().0.borrow().cache.bytes > 0);
                return "first ready";
            }
            if next.get().is_none() {
                return "second pending";
            }
            let owner = runtime();
            let state = owner.0.borrow();
            assert_eq!(state.sequence, 2);
            assert!(state.cache.bytes > 0);
            "both ready"
        })
    }

    #[test]
    fn background_keeps_mounted_pixels_and_defers_new_decodes_until_resume() -> Result<(), String> {
        use nsh_core::platform::Lifecycle;
        let mut config = EngineConfig::new(Root::of::<BackgroundProbe>());
        config.clock = nsh_core::time::Clock::manual(std::time::SystemTime::now());
        let mut app = Headless::start(config).unwrap();
        app.wait_for("first ready")?;
        app.set_environment("background", |e| e.lifecycle = Lifecycle::Background)?;
        app.wait_for("second pending")?;
        app.run_for(std::time::Duration::from_millis(100))?;
        assert!(app.shows("second pending"));
        app.set_environment("resume", |e| e.lifecycle = Lifecycle::Active)?;
        app.wait_for("both ready")
    }

    #[component]
    fn Probe() -> impl IntoElement {
        crate::infrastructure::tasks::mark_root();
        let first_bytes = png(400, 200);
        let other_bytes = png(20, 20);
        super::super::keep("shared.jpg", &first_bytes).unwrap();
        super::super::keep("other.jpg", &other_bytes).unwrap();
        let first = resource(|| Some("shared.jpg".into()), MediaSize::Thumbnail);
        let duplicate = resource(|| Some("shared.jpg".into()), MediaSize::Thumbnail);
        let other = resource(|| Some("other.jpg".into()), MediaSize::Thumbnail);
        let observations = Rc::new(Cell::new(0));
        effect({
            let observations = observations.clone();
            move || {
                other.get();
                observations.set(observations.get() + 1);
            }
        });
        let before = stored(None::<(ImageSrc, usize)>);
        let observer_count = observations.clone();
        view()
            .child(text(move || {
                let (Some(a), Some(b), Some(_)) = (first.get(), duplicate.get(), other.get())
                else {
                    return "loading";
                };
                assert_eq!(a, b, "listeners share one native source");
                if let Some((old, previous_runs)) = before.get() {
                    assert_ne!(a, old, "replacement changes the image generation");
                    assert_eq!(
                        observer_count.get(),
                        previous_runs,
                        "replacing a photo must not invalidate an unrelated listener"
                    );
                    "replaced"
                } else {
                    assert_eq!(runtime().0.borrow().sequence, 2);
                    "ready"
                }
            }))
            .child(
                nsh_base::button()
                    .on_press({
                        let observations = observations.clone();
                        move || {
                            before.replace(Some((first.get().unwrap(), observations.get())));
                            let bytes = png(90, 90);
                            super::super::keep("shared.jpg", &bytes).unwrap();
                            assert_eq!(super::super::bytes("shared.jpg").unwrap(), bytes);
                        }
                    })
                    .child(text("Replace photo")),
            )
    }

    #[test]
    fn listeners_share_one_decode_and_only_replacement_listeners_refresh() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("ready").unwrap();
        app.press("Replace photo").unwrap();
        app.wait_for("replaced").unwrap();
    }
}
