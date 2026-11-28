//! Fast, minimal, logfmt logger for Rust. Zero required dependencies.
//!
//! Faithful port of `github.com/zerodha/logf`.

mod buffer;
mod format;
mod value;

pub use value::{Debug, Display, Null, Value};

use std::io::Write;
use std::sync::{Arc, Mutex};

// ── Level ────────────────────────────────────────────────────────────────

/// Log severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
    Fatal = 5,
}

impl Level {
    pub const fn as_str(self) -> &'static str {
        match self {
            Level::Debug => "debug",
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
            Level::Fatal => "fatal",
        }
    }

    pub(crate) const fn color_code(self) -> &'static str {
        match self {
            Level::Debug => "\x1b[35m",
            Level::Info => "\x1b[36m",
            Level::Warn => "\x1b[33m",
            Level::Error => "\x1b[31m",
            Level::Fatal => "\x1b[31m",
        }
    }
}

impl std::fmt::Display for Level {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Level {
    type Err = ParseLevelError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "debug" => Ok(Level::Debug),
            "info" => Ok(Level::Info),
            "warn" => Ok(Level::Warn),
            "error" => Ok(Level::Error),
            "fatal" => Ok(Level::Fatal),
            _ => Err(ParseLevelError),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseLevelError;
impl std::fmt::Display for ParseLevelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid level")
    }
}
impl std::error::Error for ParseLevelError {}

// ── Timestamp ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Default)]
pub enum TimestampFormat {
    /// `2022-07-07T12:09:10.221Z` — UTC, fraction trimmed (default).
    #[default]
    Rfc3339Nano,
    /// `2022-07-07T12:09:10Z` — UTC, whole seconds.
    Rfc3339,
    /// Seconds since Unix epoch.
    Unix,
    /// Milliseconds since Unix epoch.
    UnixMillis,
    /// Nanoseconds since Unix epoch.
    UnixNanos,
    /// User-provided formatter.
    Custom(fn(&mut Vec<u8>)),
    /// Omit timestamp entirely.
    None,
}

// ── Options ──────────────────────────────────────────────────────────────

/// A default field. Built with `Options::default_fields.push(...)`.
pub type DefaultField = (String, Box<dyn Value + Send + Sync>);

pub struct Options {
    pub writer: Box<dyn Write + Send + Sync>,
    pub level: Level,
    pub timestamp_format: TimestampFormat,
    pub enable_color: bool,
    pub enable_caller: bool,
    /// Kept for API compatibility with zerodha/logf. Ignored — Rust's
    /// `#[track_caller]` always reports the immediate caller.
    pub caller_skip_frame_count: usize,
    pub default_fields: Vec<DefaultField>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            writer: Box::new(std::io::stderr()),
            level: Level::Info,
            timestamp_format: TimestampFormat::Rfc3339Nano,
            enable_color: false,
            enable_caller: false,
            caller_skip_frame_count: 3,
            default_fields: Vec::new(),
        }
    }
}

// ── Logger ───────────────────────────────────────────────────────────────

/// `Logger` is cheaply clonable (`Arc` inside) and `Send + Sync`.
pub struct Logger {
    inner: Arc<Inner>,
}

struct Inner {
    out: Mutex<Box<dyn Write + Send + Sync>>,
    level: Level,
    timestamp_format: TimestampFormat,
    enable_color: bool,
    enable_caller: bool,
    default_fields: Vec<DefaultField>,
}

impl Clone for Logger {
    fn clone(&self) -> Self {
        Logger {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl Logger {
    pub fn new(opts: Options) -> Self {
        Logger {
            inner: Arc::new(Inner {
                out: Mutex::new(opts.writer),
                level: opts.level,
                timestamp_format: opts.timestamp_format,
                enable_color: opts.enable_color,
                enable_caller: opts.enable_caller,
                // NOTE: Go's []any DefaultFields is a flat alternating
                // key/value slice, so it drops a trailing key on odd length.
                // Here each entry is already a (key, value) pair, so no
                // truncation is needed.
                default_fields: opts.default_fields,
            }),
        }
    }

    pub fn level(&self) -> Level {
        self.inner.level
    }

    pub fn is_enabled(&self, level: Level) -> bool {
        level >= self.inner.level
    }

    #[track_caller]
    pub fn debug(&self, msg: &str, fields: &[(&str, &dyn Value)]) {
        self.log(Level::Debug, msg, fields)
    }

    #[track_caller]
    pub fn info(&self, msg: &str, fields: &[(&str, &dyn Value)]) {
        self.log(Level::Info, msg, fields)
    }

    #[track_caller]
    pub fn warn(&self, msg: &str, fields: &[(&str, &dyn Value)]) {
        self.log(Level::Warn, msg, fields)
    }

    #[track_caller]
    pub fn error(&self, msg: &str, fields: &[(&str, &dyn Value)]) {
        self.log(Level::Error, msg, fields)
    }

    /// Emit a fatal log line then exit the process with code 1.
    /// Overridable in tests via [`set_exit_hook`].
    #[track_caller]
    pub fn fatal(&self, msg: &str, fields: &[(&str, &dyn Value)]) {
        self.log(Level::Fatal, msg, fields);
        do_exit();
    }

    #[track_caller]
    pub fn log(&self, level: Level, msg: &str, fields: &[(&str, &dyn Value)]) {
        if level < self.inner.level {
            return;
        }
        let location = std::panic::Location::caller();

        buffer::with(|buf| {
            let inner = &self.inner;
            let color = inner.enable_color;

            // timestamp=
            if !matches!(inner.timestamp_format, TimestampFormat::None) {
                write_key_raw(buf, "timestamp", level, color);
                buf.push(b'=');
                format::write_timestamp(buf, inner.timestamp_format);
                buf.push(b' ');
            }

            // level=
            write_key_raw(buf, "level", level, color);
            buf.push(b'=');
            buf.extend_from_slice(level.as_str().as_bytes());
            buf.push(b' ');

            // message=
            write_key_raw(buf, "message", level, color);
            buf.push(b'=');
            format::write_string(buf, msg);
            buf.push(b' ');

            // caller=
            if inner.enable_caller {
                write_key_raw(buf, "caller", level, color);
                buf.push(b'=');
                format::write_string(buf, location.file());
                buf.push(b':');
                write_uint(buf, location.line() as u64);
                buf.push(b' ');
            }

            // default fields
            for (k, v) in &inner.default_fields {
                write_kv(buf, k, v.as_ref(), level, color);
            }

            // user fields
            for (k, v) in fields {
                write_kv(buf, k, *v, level, color);
            }

            buf.push(b'\n');

            if let Ok(mut out) = inner.out.lock() {
                if let Err(e) = out.write_all(buf) {
                    eprintln!("error logging: {}", e);
                }
            }
        });
    }
}

// ── Internal helpers ─────────────────────────────────────────────────────

/// Fast path for fixed keys that never need logfmt quoting
/// (`timestamp`, `level`, `message`, `caller`).
#[inline]
fn write_key_raw(buf: &mut Vec<u8>, key: &str, level: Level, color: bool) {
    if color {
        buf.extend_from_slice(level.color_code().as_bytes());
        buf.extend_from_slice(key.as_bytes());
        buf.extend_from_slice(b"\x1b[0m");
    } else {
        buf.extend_from_slice(key.as_bytes());
    }
}

/// Slow path for user-supplied keys — runs the logfmt quote scan.
fn write_key(buf: &mut Vec<u8>, key: &str, level: Level, color: bool) {
    if color {
        buf.extend_from_slice(level.color_code().as_bytes());
        format::write_string(buf, key);
        buf.extend_from_slice(b"\x1b[0m");
    } else {
        format::write_string(buf, key);
    }
}

fn write_kv(buf: &mut Vec<u8>, key: &str, val: &dyn Value, level: Level, color: bool) {
    write_key(buf, key, level, color);
    buf.push(b'=');
    val.write(buf);
    buf.push(b' ');
}

#[inline]
pub(crate) fn write_uint(buf: &mut Vec<u8>, mut n: u64) {
    if n == 0 {
        buf.push(b'0');
        return;
    }
    let mut tmp = [0u8; 20];
    let mut i = 20;
    while n > 0 {
        i -= 1;
        tmp[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    buf.extend_from_slice(&tmp[i..]);
}

// ── Exit hook (for tests) ────────────────────────────────────────────────

static EXIT_HOOK: std::sync::Mutex<Option<fn()>> = std::sync::Mutex::new(None);

/// Install a hook invoked in place of `std::process::exit(1)` by [`Logger::fatal`].
/// Set to `None` to restore default behaviour.
#[doc(hidden)]
pub fn set_exit_hook(f: Option<fn()>) {
    *EXIT_HOOK.lock().unwrap() = f;
}

fn do_exit() {
    let hook = *EXIT_HOOK.lock().unwrap();
    match hook {
        Some(f) => f(),
        None => std::process::exit(1),
    }
}

// ── Macros ───────────────────────────────────────────────────────────────

#[macro_export]
macro_rules! log_fields {
    ($($key:expr => $val:expr),* $(,)?) => {
        &[$( {
            let __v: &dyn $crate::Value = &$val;
            ($key.as_ref(), __v)
        } ),*]
    };
}

#[macro_export]
macro_rules! debug { ($log:expr, $msg:expr $(, $k:expr => $v:expr)* $(,)?) => { $log.debug($msg, $crate::log_fields!($($k => $v),*)) }; }
#[macro_export]
macro_rules! info  { ($log:expr, $msg:expr $(, $k:expr => $v:expr)* $(,)?) => { $log.info($msg,  $crate::log_fields!($($k => $v),*)) }; }
#[macro_export]
macro_rules! warn  { ($log:expr, $msg:expr $(, $k:expr => $v:expr)* $(,)?) => { $log.warn($msg,  $crate::log_fields!($($k => $v),*)) }; }
#[macro_export]
macro_rules! error { ($log:expr, $msg:expr $(, $k:expr => $v:expr)* $(,)?) => { $log.error($msg, $crate::log_fields!($($k => $v),*)) }; }
#[macro_export]
macro_rules! fatal { ($log:expr, $msg:expr $(, $k:expr => $v:expr)* $(,)?) => { $log.fatal($msg, $crate::log_fields!($($k => $v),*)) }; }