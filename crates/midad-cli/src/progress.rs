//! A one-line progress line for work that takes long enough to wonder about.
//!
//! One line on stderr: the phase the command is in and how long it has been in
//! it. Everything about it is written so that nothing else has to know it
//! exists:
//!
//! - It draws only when stdout and stderr are both terminals, `TERM` is not
//!   `dumb`, and neither `CI` nor `MIDAD_NO_PROGRESS` is set. A pipe, a
//!   redirect, a CI runner and a `--json` caller get no escape codes at all.
//! - `NO_COLOR` drops the colour, and with it every escape sequence: the line
//!   still animates and still clears, using spaces instead of an erase.
//! - It is cut to the terminal width, so a narrow window cannot wrap and leave
//!   a trail of half lines.
//! - A signal erases the line before the process dies, so Ctrl-C never leaves a
//!   half-drawn frame sitting above the shell prompt.
//! - Nothing is drawn for the first 200 ms, so a command that finishes quickly
//!   never flickers.

use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Braille dots, in order. They are the spinner every other command line tool
/// uses, and they need a font that has U+2800: the ASCII set below is the
/// fallback for a terminal whose locale is not UTF-8, where they would draw as
/// boxes. The phase text is the part that carries the information either way.
const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const FRAMES_ASCII: [&str; 4] = ["|", "/", "-", "\\"];
const TICK: Duration = Duration::from_millis(90);
const DELAY: Duration = Duration::from_millis(200);
/// Below this many columns there is no room for a phase and a time, so the line
/// is not drawn at all rather than drawn wrong.
const MIN_WIDTH: usize = 24;

/// Columns drawn on the current line, for the signal handler.
static SCREEN: AtomicUsize = AtomicUsize::new(0);
/// Whether a frame is on screen right now.
static LIVE: AtomicBool = AtomicBool::new(false);
/// Spaces to erase with, preallocated because a signal handler cannot allocate.
static SPACES: [u8; 512] = [b' '; 512];
/// The line a running build is drawing, so a library that knows the build moved
/// on can name the new phase without being handed a handle.
static CURRENT: OnceLock<Mutex<Option<Arc<State>>>> = OnceLock::new();

struct State {
    frames: &'static [&'static str],
    phase: Mutex<&'static str>,
    start: Instant,
    stop: AtomicBool,
    drawn: AtomicUsize,
    width: usize,
    /// Colour, and with it every escape sequence: `NO_COLOR` turns this off.
    ansi: bool,
}

impl State {
    /// The frame as it goes to the terminal, and how many columns it covers.
    fn frame_line(&self, frame: usize) -> (String, usize) {
        let phase = *self.phase.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed = elapsed_text(self.start.elapsed());
        let room = self.width.saturating_sub(1); // never fill the last column
        let glyph = self.frames[frame % self.frames.len()];
        let head = format!("{glyph} {phase}");
        let mut visible = head.clone();
        let mut tail = None;
        if head.chars().count() + 2 + elapsed.chars().count() <= room {
            visible.push_str("  ");
            visible.push_str(&elapsed);
            tail = Some(elapsed);
        } else if visible.chars().count() > room {
            visible = visible.chars().take(room).collect();
        }
        let width = visible.chars().count();
        if !self.ansi {
            return (visible, width);
        }
        // Colour after the cut, so escapes never count toward the width.
        let frame_text = format!("\u{1b}[32m{glyph}\u{1b}[0m");
        let rest = visible.strip_prefix(glyph).unwrap_or(&visible);
        let mut out = String::with_capacity(visible.len() + 12);
        out.push_str(&frame_text);
        match tail {
            Some(e) if rest.ends_with(&e) && rest.len() > e.len() => {
                let body = &rest[..rest.len() - e.len()];
                out.push_str(body);
                out.push_str("\u{1b}[2m");
                out.push_str(&e);
                out.push_str("\u{1b}[0m");
            }
            _ => out.push_str(rest),
        }
        (out, width)
    }
}

/// A progress line. Dropping it erases the line; `finish` does the same thing
/// where the erasing needs to happen before something else prints.
pub struct Progress {
    state: Option<Arc<State>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Progress {
    /// Start a line naming `phase`. Safe to call on every command: on a
    /// terminal that cannot take it, it does nothing.
    pub fn start(phase: &'static str) -> Progress {
        let Some((width, ansi)) = drawable() else {
            return Progress { state: None, thread: None };
        };
        install_handlers();
        // A library build reports its own steps through this hook, so the line
        // says "emitting C" and then "compiling with cc" instead of one word
        // for the whole thing.
        midad_native::set_phase_hook(set_phase);
        let state = Arc::new(State {
            frames: if utf8_locale() { &FRAMES } else { &FRAMES_ASCII },
            phase: Mutex::new(phase),
            start: Instant::now(),
            stop: AtomicBool::new(false),
            drawn: AtomicUsize::new(0),
            width,
            ansi,
        });
        if let Some(slot) = CURRENT.get_or_init(|| Mutex::new(None)).lock().ok().as_deref_mut() {
            *slot = Some(Arc::clone(&state));
        }
        let ticking = Arc::clone(&state);
        let thread = std::thread::Builder::new()
            .name("midad-progress".to_string())
            .spawn(move || tick(ticking))
            .ok();
        Progress { state: Some(state), thread }
    }

    /// Erase the line and stop. The work is done, or about to print something.
    pub fn finish(mut self) {
        self.clear();
    }

    fn clear(&mut self) {
        let Some(state) = self.state.take() else { return };
        state.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        if let Some(slot) = CURRENT.get_or_init(|| Mutex::new(None)).lock().ok().as_deref_mut() {
            *slot = None;
        }
        state.erase();
    }
}

impl State {
    /// Take the line off the screen, leaving the cursor at the start of it.
    fn erase(&self) {
        let columns = self.drawn.swap(0, Ordering::SeqCst);
        if columns > 0 {
            let mut out = String::from("\r");
            if self.ansi {
                out.push_str("\u{1b}[K");
            } else {
                out.extend(std::iter::repeat_n(' ', columns));
                out.push('\r');
            }
            let mut err = std::io::stderr().lock();
            let _ = err.write_all(out.as_bytes());
            let _ = err.flush();
        }
        LIVE.store(false, Ordering::SeqCst);
        SCREEN.store(0, Ordering::SeqCst);
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        self.clear();
    }
}

fn tick(state: Arc<State>) {
    std::thread::sleep(DELAY);
    let mut frame = 0;
    while !state.stop.load(Ordering::Relaxed) {
        draw(&state, frame);
        frame += 1;
        // Sleep in slices so `finish` is felt at once rather than after a tick.
        let mut left = TICK;
        while left > Duration::ZERO {
            if state.stop.load(Ordering::Relaxed) {
                return;
            }
            let slice = left.min(Duration::from_millis(10));
            std::thread::sleep(slice);
            left -= slice;
        }
    }
}

fn draw(state: &State, frame: usize) {
    let (text, visible) = state.frame_line(frame);
    let previous = state.drawn.swap(visible, Ordering::SeqCst);
    let pad = previous.saturating_sub(visible);
    let mut out = String::with_capacity(text.len() + pad + 4);
    out.push('\r');
    out.push_str(&text);
    out.extend(std::iter::repeat_n(' ', pad));
    {
        let mut err = std::io::stderr().lock();
        let _ = err.write_all(out.as_bytes());
        let _ = err.flush();
    }
    SCREEN.store(visible.max(previous), Ordering::SeqCst);
    LIVE.store(true, Ordering::SeqCst);
}

/// Take the line down before something else prints on top of it. Cheap and
/// safe to call on every write: with no line up, it does nothing.
pub fn clear_now() {
    let Some(slot) = CURRENT.get() else { return };
    let state = slot.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(state) = state {
        state.stop.store(true, Ordering::SeqCst);
        state.erase();
    }
}

/// Set the phase of the line that is running, if there is one. This is what
/// `midad_native` calls as a build moves between steps.
pub fn set_phase(name: &'static str) {
    let Some(slot) = CURRENT.get() else { return };
    let state = slot.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(state) = state {
        *state.phase.lock().unwrap_or_else(|e| e.into_inner()) = name;
    }
}

/// Whether this process may draw, and at what width.
fn drawable() -> Option<(usize, bool)> {
    if std::env::var_os("MIDAD_NO_PROGRESS").is_some() {
        return None;
    }
    if let Some(ci) = std::env::var_os("CI") {
        let ci = ci.to_string_lossy().to_ascii_lowercase();
        if !ci.is_empty() && ci != "0" && ci != "false" {
            return None;
        }
    }
    if std::env::var("TERM").map(|t| t == "dumb").unwrap_or(false) {
        return None;
    }
    if !std::io::stdout().is_terminal() || !std::io::stderr().is_terminal() {
        return None;
    }
    let width = term_width()?;
    if width < MIN_WIDTH {
        return None;
    }
    Some((width, std::env::var_os("NO_COLOR").is_none()))
}

#[cfg(unix)]
fn term_width() -> Option<usize> {
    // TIOCGWINSZ follows a resized window; `COLUMNS` is the fallback for a
    // terminal that will not answer.
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    let asked = unsafe { libc::ioctl(2, libc::TIOCGWINSZ, &mut ws) };
    if asked == 0 && ws.ws_col > 0 {
        return Some(ws.ws_col as usize);
    }
    // A terminal that will not answer, or answers zero, still gets a line at a
    // width that is safe for the narrowest window anyone uses.
    Some(std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()).unwrap_or(80))
}

#[cfg(not(unix))]
fn term_width() -> Option<usize> {
    Some(std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()).unwrap_or(80))
}

#[cfg(unix)]
fn install_handlers() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| unsafe {
        libc::signal(libc::SIGINT, handle_signal as *const () as libc::sighandler_t);
        libc::signal(libc::SIGTERM, handle_signal as *const () as libc::sighandler_t);
    });
}

#[cfg(not(unix))]
fn install_handlers() {}

/// Erase the line, then die the way the signal asked. Only `write`, `signal`
/// and `raise` here: a signal does not unwind, so no destructor runs.
#[cfg(unix)]
extern "C" fn handle_signal(sig: libc::c_int) {
    unsafe {
        if LIVE.swap(false, Ordering::SeqCst) {
            let columns = SCREEN.swap(0, Ordering::SeqCst).min(SPACES.len());
            let _ = libc::write(2, b"\r".as_ptr().cast(), 1);
            if columns > 0 {
                let _ = libc::write(2, SPACES.as_ptr().cast(), columns);
            }
            let _ = libc::write(2, b"\r".as_ptr().cast(), 1);
        }
        libc::signal(sig, libc::SIG_DFL);
        libc::raise(sig);
    }
}

/// Whether the terminal can be expected to draw a braille glyph. A locale that
/// says UTF-8 can; anything else gets the ASCII spinner.
fn utf8_locale() -> bool {
    ["LC_ALL", "LC_CTYPE", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).any(|v| {
        let v = v.to_ascii_lowercase();
        v.contains("utf-8") || v.contains("utf8")
    })
}

fn elapsed_text(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs_f64();
    if seconds < 10.0 {
        format!("{seconds:.1}s")
    } else if seconds < 60.0 {
        format!("{}s", seconds.round() as u64)
    } else {
        format!("{}m{:02}s", elapsed.as_secs() / 60, elapsed.as_secs() % 60)
    }
}
