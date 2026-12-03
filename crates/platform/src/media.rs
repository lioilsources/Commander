//! Video and sound through libmpv (plan 8.5, 12.7), loaded at run time: without libmpv the app
//! still runs and hands videos to the system. Each player renders with mpv's software renderer
//! on its own thread into an RGBA frame the UI uploads as a texture, so it works in any window.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

const FORMAT_FLAG: c_int = 3;
const FORMAT_INT64: c_int = 4;
const FORMAT_DOUBLE: c_int = 5;
const RENDER_PARAM_INVALID: c_int = 0;
const RENDER_PARAM_API_TYPE: c_int = 1;
const RENDER_PARAM_SW_SIZE: c_int = 17;
const RENDER_PARAM_SW_FORMAT: c_int = 18;
const RENDER_PARAM_SW_STRIDE: c_int = 19;
const RENDER_PARAM_SW_POINTER: c_int = 20;
const RENDER_UPDATE_FRAME: u64 = 1;
const EVENT_NONE: c_int = 0;
const EVENT_END_FILE: c_int = 7;
const END_FILE_REASON_ERROR: c_int = 4;
/// Frames are rendered no larger than this (a preview window, not a cinema).
const MAX_W: i64 = 1920;
const MAX_H: i64 = 1080;

#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct Event {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct EventEndFile {
    reason: c_int,
    error: c_int,
}

type Handle = *mut c_void;
type RenderCtx = *mut c_void;
type UpdateFn = unsafe extern "C" fn(*mut c_void);

/// The few libmpv functions Commander uses.
struct Api {
    _lib: libloading::Library,
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    set_property_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    get_property: unsafe extern "C" fn(Handle, *const c_char, c_int, *mut c_void) -> c_int,
    command: unsafe extern "C" fn(Handle, *mut *const c_char) -> c_int,
    wait_event: unsafe extern "C" fn(Handle, f64) -> *mut Event,
    terminate_destroy: unsafe extern "C" fn(Handle),
    render_create: unsafe extern "C" fn(*mut RenderCtx, Handle, *mut RenderParam) -> c_int,
    render_set_update: unsafe extern "C" fn(RenderCtx, Option<UpdateFn>, *mut c_void),
    render_update: unsafe extern "C" fn(RenderCtx) -> u64,
    render_render: unsafe extern "C" fn(RenderCtx, *mut RenderParam) -> c_int,
    render_free: unsafe extern "C" fn(RenderCtx),
}

fn candidates() -> Vec<String> {
    let mut v = vec![];
    if let Ok(p) = std::env::var("COMMANDER_LIBMPV") {
        v.push(p);
    }
    // Bundled next to the program (packages, plan F8).
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for n in ["libmpv.2.dylib", "../Frameworks/libmpv.2.dylib", "libmpv-2.dll", "mpv-2.dll", "libmpv.so.2", "../lib/libmpv.so.2"] {
            v.push(dir.join(n).to_string_lossy().into_owned());
        }
    }
    if cfg!(target_os = "macos") {
        v.extend(["/opt/homebrew/lib/libmpv.2.dylib", "/usr/local/lib/libmpv.2.dylib", "libmpv.2.dylib"].map(String::from));
    } else if cfg!(windows) {
        v.extend(["libmpv-2.dll", "mpv-2.dll"].map(String::from));
    } else {
        v.extend(["libmpv.so.2", "libmpv.so"].map(String::from));
    }
    v
}

/// What loading tried and why each candidate failed (`commander --media-check`).
static TRIED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The candidates tried and their errors, for diagnosing a package.
pub fn tried() -> Vec<String> {
    let _ = api();
    TRIED.lock().map(|t| t.clone()).unwrap_or_default()
}

fn load() -> Option<Api> {
    let note = |s: String| {
        if let Ok(mut t) = TRIED.lock() {
            t.push(s);
        }
    };
    for c in candidates() {
        // SAFETY: loading a library runs its initialisers; libmpv's are benign.
        let lib = match unsafe { libloading::Library::new(&c) } {
            Ok(l) => l,
            Err(e) => {
                note(format!("{c}: {e}"));
                continue;
            }
        };
        macro_rules! sym {
            ($name:literal) => {
                // SAFETY: the signatures match libmpv's client.h and render.h (API 2.x).
                match unsafe { lib.get(concat!($name, "\0").as_bytes()) } {
                    Ok(s) => *s,
                    Err(_) => continue,
                }
            };
        }
        let api = Api {
            create: sym!("mpv_create"),
            initialize: sym!("mpv_initialize"),
            set_option_string: sym!("mpv_set_option_string"),
            set_property_string: sym!("mpv_set_property_string"),
            get_property: sym!("mpv_get_property"),
            command: sym!("mpv_command"),
            wait_event: sym!("mpv_wait_event"),
            terminate_destroy: sym!("mpv_terminate_destroy"),
            render_create: sym!("mpv_render_context_create"),
            render_set_update: sym!("mpv_render_context_set_update_callback"),
            render_update: sym!("mpv_render_context_update"),
            render_render: sym!("mpv_render_context_render"),
            render_free: sym!("mpv_render_context_free"),
            _lib: lib,
        };
        return Some(api);
    }
    None
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(load).as_ref()
}

/// Is libmpv on this computer? Without it videos and sound go to the system (plan 8.2).
pub fn available() -> bool {
    api().is_some()
}

/// One decoded video frame, RGBA.
#[derive(Clone)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayState {
    pub time: f64,
    pub duration: f64,
    pub paused: bool,
    pub muted: bool,
    pub volume: f64,
    pub has_video: bool,
    pub ended: bool,
    /// The file could not be played (no decoder, damaged).
    pub failed: bool,
    /// Frames rendered so far (for measuring, plan S3).
    pub frames: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    TogglePause,
    Seek(f64),
    Mute(bool),
    Volume(f64),
}

struct Shared {
    frame: Mutex<Option<Frame>>,
    state: Mutex<PlayState>,
    cmds: Mutex<Vec<Cmd>>,
    signal: (Mutex<bool>, Condvar),
    quit: AtomicBool,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Shared {
    fn poke(&self) {
        let (m, c) = &self.signal;
        if let Ok(mut g) = m.lock() {
            *g = true;
            c.notify_one();
        }
    }
}

/// A playing file. Dropping it stops playback and frees mpv.
pub struct Player {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

unsafe extern "C" fn on_update(ctx: *mut c_void) {
    // SAFETY: ctx is the Shared the player thread keeps alive until the render context is freed.
    let shared = unsafe { &*(ctx as *const Shared) };
    shared.poke();
}

impl Player {
    /// Starts playing `source` (a path, or an mpv URL such as `av://lavfi:testsrc` in tests).
    pub fn open(source: &str, muted: bool, wake: Arc<dyn Fn() + Send + Sync>) -> Result<Player, String> {
        let api = api().ok_or("libmpv not found")?;
        let shared = Arc::new(Shared {
            frame: Mutex::new(None),
            state: Mutex::new(PlayState { muted, volume: 100.0, ..Default::default() }),
            cmds: Mutex::new(vec![]),
            signal: (Mutex::new(false), Condvar::new()),
            quit: AtomicBool::new(false),
            wake,
        });
        let s2 = shared.clone();
        let src = source.to_string();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || run(api, s2, src, muted, ready_tx));
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => Ok(Player { shared, thread: Some(thread) }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("mpv did not start".into()),
        }
    }

    pub fn path(p: &Path) -> String {
        p.to_string_lossy().into_owned()
    }

    /// The newest frame, if a new one arrived since the last call.
    pub fn take_frame(&self) -> Option<Frame> {
        self.shared.frame.lock().ok()?.take()
    }

    pub fn state(&self) -> PlayState {
        self.shared.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn send(&self, c: Cmd) {
        if let Ok(mut q) = self.shared.cmds.lock() {
            q.push(c);
        }
        self.shared.poke();
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::SeqCst);
        self.shared.poke();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn cstr(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// The player thread: owns the mpv handle and its render context from start to end.
fn run(api: &'static Api, shared: Arc<Shared>, src: String, muted: bool, ready: std::sync::mpsc::Sender<Result<(), String>>) {
    // SAFETY: all calls follow libmpv's documented order: create, options, initialize, render
    // context, commands; the render context is freed before the core, on this same thread.
    unsafe {
        let h = (api.create)();
        if h.is_null() {
            let _ = ready.send(Err("mpv_create failed".into()));
            return;
        }
        let opt = |k: &str, v: &str| (api.set_option_string)(h, cstr(k).as_ptr(), cstr(v).as_ptr());
        opt("vo", "libmpv");
        opt("hwdec", "auto-copy");
        opt("keep-open", "yes");
        opt("osc", "no");
        opt("terminal", "no");
        opt("input-default-bindings", "no");
        opt("audio-display", "no");
        opt("mute", if muted { "yes" } else { "no" });
        if (api.initialize)(h) < 0 {
            (api.terminate_destroy)(h);
            let _ = ready.send(Err("mpv_initialize failed".into()));
            return;
        }
        let sw = cstr("sw");
        let mut create = [
            RenderParam { kind: RENDER_PARAM_API_TYPE, data: sw.as_ptr() as *mut c_void },
            RenderParam { kind: RENDER_PARAM_INVALID, data: std::ptr::null_mut() },
        ];
        let mut rc: RenderCtx = std::ptr::null_mut();
        if (api.render_create)(&mut rc, h, create.as_mut_ptr()) < 0 {
            (api.terminate_destroy)(h);
            let _ = ready.send(Err("mpv_render_context_create failed".into()));
            return;
        }
        (api.render_set_update)(rc, Some(on_update), Arc::as_ptr(&shared) as *mut c_void);
        let args = [cstr("loadfile"), cstr(&src)];
        let mut argv: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).chain(std::iter::once(std::ptr::null())).collect();
        (api.command)(h, argv.as_mut_ptr());
        let _ = ready.send(Ok(()));

        let get_f = |name: &str| {
            let mut v = 0f64;
            ((api.get_property)(h, cstr(name).as_ptr(), FORMAT_DOUBLE, &mut v as *mut f64 as *mut c_void) >= 0).then_some(v)
        };
        let get_i = |name: &str| {
            let mut v = 0i64;
            ((api.get_property)(h, cstr(name).as_ptr(), FORMAT_INT64, &mut v as *mut i64 as *mut c_void) >= 0).then_some(v)
        };
        let get_b = |name: &str| {
            let mut v: c_int = 0;
            ((api.get_property)(h, cstr(name).as_ptr(), FORMAT_FLAG, &mut v as *mut c_int as *mut c_void) >= 0).then_some(v != 0)
        };
        let set = |k: &str, v: &str| (api.set_property_string)(h, cstr(k).as_ptr(), cstr(v).as_ptr());
        let mut buf: Vec<u8> = vec![];
        let mut frames = 0u64;
        let mut last_state = PlayState::default();
        while !shared.quit.load(Ordering::SeqCst) {
            {
                let (m, c) = &shared.signal;
                let g = m.lock().ok();
                if let Some(mut g) = g {
                    if !*g {
                        g = c.wait_timeout(g, Duration::from_millis(100)).map(|(g, _)| g).unwrap_or_else(|e| e.into_inner().0);
                    }
                    *g = false;
                }
            }
            let cmds: Vec<Cmd> = shared.cmds.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
            for c in cmds {
                match c {
                    Cmd::TogglePause => {
                        let p = get_b("pause").unwrap_or(false);
                        set("pause", if p { "no" } else { "yes" });
                    }
                    Cmd::Seek(t) => {
                        let a = [cstr("seek"), cstr(&format!("{t:.3}")), cstr("absolute")];
                        let mut v: Vec<*const c_char> = a.iter().map(|x| x.as_ptr()).chain(std::iter::once(std::ptr::null())).collect();
                        (api.command)(h, v.as_mut_ptr());
                    }
                    Cmd::Mute(m) => {
                        set("mute", if m { "yes" } else { "no" });
                    }
                    Cmd::Volume(v) => {
                        set("volume", &format!("{:.0}", v.clamp(0.0, 100.0)));
                    }
                }
            }
            let mut failed = last_state.failed;
            loop {
                let ev = (api.wait_event)(h, 0.0);
                if ev.is_null() || (*ev).event_id == EVENT_NONE {
                    break;
                }
                if (*ev).event_id == EVENT_END_FILE && !(*ev).data.is_null() {
                    let ef = &*((*ev).data as *const EventEndFile);
                    if ef.reason == END_FILE_REASON_ERROR {
                        failed = true;
                    }
                }
            }
            if (api.render_update)(rc) & RENDER_UPDATE_FRAME != 0 {
                let (vw, vh) = (get_i("dwidth").unwrap_or(0), get_i("dheight").unwrap_or(0));
                if vw > 0 && vh > 0 {
                    let scale = (MAX_W as f64 / vw as f64).min(MAX_H as f64 / vh as f64).min(1.0);
                    let (w, hgt) = (((vw as f64 * scale) as i64).max(1), ((vh as f64 * scale) as i64).max(1));
                    let stride = ((w * 4 + 63) / 64 * 64) as usize;
                    // Room for a 64-byte aligned start (the software renderer asks for it).
                    buf.resize(stride * hgt as usize + 64, 0);
                    let off = buf.as_ptr().align_offset(64);
                    let ptr = buf.as_mut_ptr().add(off);
                    let mut size: [c_int; 2] = [w as c_int, hgt as c_int];
                    let fmt = cstr("rgb0");
                    let mut st: usize = stride;
                    let mut params = [
                        RenderParam { kind: RENDER_PARAM_SW_SIZE, data: size.as_mut_ptr() as *mut c_void },
                        RenderParam { kind: RENDER_PARAM_SW_FORMAT, data: fmt.as_ptr() as *mut c_void },
                        RenderParam { kind: RENDER_PARAM_SW_STRIDE, data: &mut st as *mut usize as *mut c_void },
                        RenderParam { kind: RENDER_PARAM_SW_POINTER, data: ptr as *mut c_void },
                        RenderParam { kind: RENDER_PARAM_INVALID, data: std::ptr::null_mut() },
                    ];
                    if (api.render_render)(rc, params.as_mut_ptr()) >= 0 {
                        frames += 1;
                        let (w, hgt) = (w as usize, hgt as usize);
                        let mut rgba = vec![0u8; w * hgt * 4];
                        for y in 0..hgt {
                            let row = std::slice::from_raw_parts(ptr.add(y * stride), w * 4);
                            let out = &mut rgba[y * w * 4..(y + 1) * w * 4];
                            out.copy_from_slice(row);
                            for px in out.as_chunks_mut::<4>().0 {
                                px[3] = 255;
                            }
                        }
                        if let Ok(mut f) = shared.frame.lock() {
                            *f = Some(Frame { width: w, height: hgt, rgba });
                        }
                        (shared.wake)();
                    }
                }
            }
            let st = PlayState {
                time: get_f("time-pos").unwrap_or(0.0),
                duration: get_f("duration").unwrap_or(0.0),
                paused: get_b("pause").unwrap_or(false),
                muted: get_b("mute").unwrap_or(false),
                volume: get_f("volume").unwrap_or(100.0),
                has_video: get_i("dwidth").unwrap_or(0) > 0,
                ended: get_b("eof-reached").unwrap_or(false),
                failed,
                frames,
            };
            if st != last_state {
                if let Ok(mut s) = shared.state.lock() {
                    *s = st.clone();
                }
                // Time moves on its own: the UI redraws for it, at most ten times a second.
                if (st.time - last_state.time).abs() > 0.1 || st.paused != last_state.paused || st.failed {
                    (shared.wake)();
                }
                last_state = st;
            }
        }
        (api.render_free)(rc);
        (api.terminate_destroy)(h);
    }
}

/// The first frame of a video, for gallery tiles (plan 8.4). Waits at most a few seconds.
pub fn first_frame(path: &Path) -> Result<Frame, String> {
    let p = Player::open(&Player::path(path), true, Arc::new(|| {}))?;
    let t = std::time::Instant::now();
    while t.elapsed() < Duration::from_secs(5) {
        if let Some(f) = p.take_frame() {
            return Ok(f);
        }
        if p.state().failed {
            return Err("cannot play".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("no frame".into())
}

/// libmpv's version string, for the decisions record.
pub fn version() -> Option<String> {
    let api = api()?;
    // SAFETY: a throwaway core asked for one string property.
    unsafe {
        let h = (api.create)();
        if h.is_null() || (api.initialize)(h) < 0 {
            return None;
        }
        let mut p: *mut c_char = std::ptr::null_mut();
        let ok = (api.get_property)(h, cstr("mpv-version").as_ptr(), 1, &mut p as *mut *mut c_char as *mut c_void) >= 0;
        let v = (ok && !p.is_null()).then(|| CStr::from_ptr(p).to_string_lossy().into_owned());
        (api.terminate_destroy)(h);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plan S3 in the finished app: 1080p30 per window, five at once. Needs libmpv; skipped
    /// (with a line) where it is missing, as in CI.
    #[test]
    fn plays_a_test_pattern() {
        if !available() {
            eprintln!("libmpv not found: skipped");
            return;
        }
        let p = Player::open("av://lavfi:testsrc2=size=1920x1080:rate=30", true, Arc::new(|| {})).unwrap();
        let t = std::time::Instant::now();
        while t.elapsed() < Duration::from_secs(3) && p.state().frames < 30 {
            std::thread::sleep(Duration::from_millis(50));
        }
        let f = p.take_frame().expect("a frame");
        assert_eq!((f.width, f.height), (1920, 1080));
        assert!(p.state().has_video);
        p.send(Cmd::TogglePause);
        std::thread::sleep(Duration::from_millis(300));
        assert!(p.state().paused);
    }

    /// A real file: `COMMANDER_TEST_VIDEO=/path/film.mp4 cargo test ... plays_a_file -- --ignored`.
    #[test]
    #[ignore]
    fn plays_a_file() {
        let path = std::env::var("COMMANDER_TEST_VIDEO").expect("COMMANDER_TEST_VIDEO");
        let p = Player::open(&path, true, Arc::new(|| {})).unwrap();
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(100));
            eprintln!("{:?}", p.state());
        }
        assert!(p.state().frames > 0);
    }

    #[test]
    fn a_missing_file_fails_cleanly() {
        if !available() {
            return;
        }
        let p = Player::open("/nonexistent/film.mp4", true, Arc::new(|| {})).unwrap();
        let t = std::time::Instant::now();
        while t.elapsed() < Duration::from_secs(5) && !p.state().failed {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(p.state().failed);
    }

    /// `cargo test -p commander-platform --release --lib media::tests::s3 -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn s3_five_players_at_1080p30() {
        eprintln!("libmpv {:?}", version());
        let players: Vec<Player> = (0..5)
            .map(|i| Player::open(&format!("av://lavfi:testsrc2=size=1920x1080:rate=30,hue=h={}", i * 60), true, Arc::new(|| {})).unwrap())
            .collect();
        std::thread::sleep(Duration::from_secs(2));
        let start: Vec<u64> = players.iter().map(|p| p.state().frames).collect();
        std::thread::sleep(Duration::from_secs(5));
        for (i, p) in players.iter().enumerate() {
            let fps = (p.state().frames - start[i]) as f64 / 5.0;
            eprintln!("player {i}: {fps:.1} fps");
        }
    }
}
