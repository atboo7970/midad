//! The clock and the system's random source.
//!
//! Three things in the runtime ask the host for a fact the program does not
//! contain: the step budget compares against a monotonic deadline, `time.now`
//! reads the wall clock, and `random.hex` reads the system's generator. On a
//! platform with an operating system those come from it. In a browser there is
//! no operating system to ask, so the same three questions are answered by
//! imports the page provides, and every caller is written once.
//!
//! `Instant` is `std::time::Instant` everywhere except wasm32, where that type
//! exists but panics the first time it is read. A millisecond counter backed by
//! `performance.now` stands in for it, with the two operations the runtime
//! uses: `now()`, and `saturating_duration_since`.

/// A monotonic clock. On a platform with an operating system, this is std's.
#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;

/// A monotonic clock, in milliseconds since the page loaded.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Instant(u64);

#[cfg(target_arch = "wasm32")]
impl Instant {
    pub fn now() -> Instant {
        Instant(host::mono_ms())
    }

    /// How long has passed since `earlier`, or zero when `earlier` is ahead.
    pub fn saturating_duration_since(self, earlier: Instant) -> std::time::Duration {
        std::time::Duration::from_millis(self.0.saturating_sub(earlier.0))
    }
}

#[cfg(target_arch = "wasm32")]
impl std::ops::Add<std::time::Duration> for Instant {
    type Output = Instant;

    fn add(self, d: std::time::Duration) -> Instant {
        Instant(self.0.saturating_add(u64::try_from(d.as_millis()).unwrap_or(u64::MAX)))
    }
}

/// Milliseconds since the Unix epoch.
#[cfg(not(target_arch = "wasm32"))]
pub fn wall_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
pub fn wall_ms() -> i64 {
    host::wall_ms()
}

/// Fill `buf` from the system's generator.
#[cfg(not(target_arch = "wasm32"))]
pub fn fill_random(buf: &mut [u8]) -> Result<(), String> {
    use std::io::Read;
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(buf)).map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn fill_random(buf: &mut [u8]) -> Result<(), String> {
    host::random(buf);
    Ok(())
}

/// The three imports the page provides, named once.
///
/// A page that does not define them fails to instantiate the module, which is
/// the loudest failure available and the right one: a clock that silently
/// answers zero would make every deadline expire at once.
#[cfg(target_arch = "wasm32")]
mod host {
    #[link(wasm_import_module = "env")]
    extern "C" {
        fn midad_mono_ms() -> f64;
        fn midad_wall_ms() -> f64;
        fn midad_random(ptr: *mut u8, len: usize);
    }

    pub fn mono_ms() -> u64 {
        // SAFETY: `buf` below is the only pointer passed in, and it comes from a
        // live slice of the length given with it.
        unsafe { midad_mono_ms() as u64 }
    }

    pub fn wall_ms() -> i64 {
        unsafe { midad_wall_ms() as i64 }
    }

    pub fn random(buf: &mut [u8]) {
        unsafe { midad_random(buf.as_mut_ptr(), buf.len()) }
    }
}
