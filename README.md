# logf

[![Crates.io](https://img.shields.io/crates/v/logf.svg)](https://crates.io/crates/logf)
[![Docs.rs](https://docs.rs/logf/badge.svg)](https://docs.rs/logf)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)

Structured logfmt logging for Rust. Zero required dependencies. Faithful port of [`zerodha/logf`](https://github.com/zerodha/logf).

## Overview

`logf` emits one logfmt line per call — `key=value` pairs that are readable by humans and trivially parsed by machines. Values are written directly into a thread-local byte buffer, so there is no intermediate allocation after the first call per thread.

```rust
use logf::{info, error, Logger, Level, Options};

let logger = Logger::new(Options {
    level: Level::Debug,
    ..Default::default()
});

info!(logger, "starting app");
info!(logger, "logging with some extra metadata",
    "component" => "api",
    "user" => "karan",
);
error!(logger, "error fetching details",
    "error" => "this is a dummy error",
);
```

Output:

```
timestamp=2022-07-07T12:09:10.221Z level=info message="starting app"
timestamp=2022-07-07T12:09:10.221Z level=info message="logging with some extra metadata" component=api user=karan
timestamp=2022-07-07T12:09:10.221Z level=error message="error fetching details" error="this is a dummy error"
```

## Install

```toml
[dependencies]
logf = "0.1"
```

No required dependencies. `criterion` is a dev-dependency used only for benchmarks.

## API

### Logger

Cheap to clone (`Arc` inside), `Send + Sync`, and safe to share across threads. Every method takes `&self`.

| Method | Description |
|---|---|
| `Logger::new(opts)` | Build from an `Options` value |
| `debug(msg, fields)` | Emit at `Debug` |
| `info(msg, fields)` | Emit at `Info` |
| `warn(msg, fields)` | Emit at `Warn` |
| `error(msg, fields)` | Emit at `Error` |
| `fatal(msg, fields)` | Emit at `Fatal`, then exit |
| `log(level, msg, fields)` | Emit at an arbitrary `Level` |
| `level()` | Configured minimum level |
| `is_enabled(level)` | Whether a call at `level` passes the filter |

`fields` is `&[(&str, &dyn Value)]`. All emit methods are `#[track_caller]`.

### Macros

```rust
debug!(logger, "msg" $(, "key" => value)* $(,)?)
info!(logger,  "msg" $(, "key" => value)* $(,)?)
warn!(logger,  "msg" $(, "key" => value)* $(,)?)
error!(logger, "msg" $(, "key" => value)* $(,)?)
fatal!(logger, "msg" $(, "key" => value)* $(,)?)
```

Expands to `logger.<level>(msg, &[("key", &value), ...])`. The helper `log_fields!` builds the slice directly.

### Options

| Field | Type | Default | Description |
|---|---|---|---|
| `writer` | `Box<dyn Write + Send + Sync>` | `stderr` | Output sink |
| `level` | `Level` | `Info` | Minimum level to emit |
| `timestamp_format` | `TimestampFormat` | `Rfc3339Nano` | Timestamp rendering |
| `enable_color` | `bool` | `false` | ANSI color per level |
| `enable_caller` | `bool` | `false` | Emit `caller=file:line` |
| `caller_skip_frame_count` | `usize` | `3` | Accepted for parity; no-op in Rust |
| `default_fields` | `Vec<(String, Box<dyn Value + Send + Sync>)>` | empty | Emitted on every log line |

### Level

```rust
pub enum Level { Debug, Info, Warn, Error, Fatal }
```

Ordered by severity. `Display` / `FromStr` use `"debug"` / `"info"` / `"warn"` / `"error"` / `"fatal"`.

### TimestampFormat

```rust
pub enum TimestampFormat {
    Rfc3339Nano,   // 2022-07-07T12:09:10.221Z  (default)
    Rfc3339,       // 2022-07-07T12:09:10Z
    Unix,          // seconds since epoch
    UnixMillis,    // milliseconds since epoch
    UnixNanos,     // nanoseconds since epoch
    Custom(fn(&mut Vec<u8>)),
    None,          // omit timestamp field
}
```

All built-in variants emit UTC. Use `Custom` for local time or non-RFC formats.

### Value

Field values implement:

```rust
pub trait Value {
    fn write(&self, buf: &mut Vec<u8>);
}
```

Built-in impls: `str`, `String`, all integer types, `f32` / `f64`, `bool`, `[u8]`, `dyn Error`, `Option<T>`, and the escape hatches `Null`, `Debug(x)`, `Display(x)`.

## Output format

One line per call:

```
[timestamp=<ts> ]level=<lvl> message=<msg> [caller=<file>:<line> ]<default fields><user fields>\n
```

Every `key=value` pair is followed by a single space. Default fields appear before user fields, in the order provided.

### Escaping

A string is quoted if it contains `=`, space, `"`, or U+FFFD, or is exactly `"null"`. Inside quotes: `\\`, `\"`, `\n`, `\r`, `\t`, and `\u00XX` for other control bytes. Invalid UTF-8 is replaced with U+FFFD. Rules match `go-logfmt/logfmt`.

### Colors

With `enable_color = true`, each key is wrapped in an ANSI sequence for its level: purple (`Debug`), cyan (`Info`), yellow (`Warn`), red (`Error` / `Fatal`). Values are not colored.

## Behavior

**Concurrency.** `Logger` is `Send + Sync` and cheaply clonable. Formatting happens outside the lock; only the final write is serialized on an internal `Mutex`.

**Allocation.** After the first call per thread, no intermediate allocations — output is formatted into a pooled thread-local `Vec<u8>` and reused.

**Write errors.** An `Err` from the writer prints `error logging: <err>` to stderr and returns. It never panics or propagates.

**Level filtering.** A call below the configured `Level` returns immediately — no timestamp is computed, no buffer is touched.

**Fatal.** Emits the log line, then calls the exit hook (or `std::process::exit(1)` if none is installed).

**Caller.** `#[track_caller]` always reports the immediate call site. `caller_skip_frame_count` is accepted for API parity and has no effect.

**Timestamp.** Computed at emit time from `SystemTime::now()`, formatted in UTC. Hand-rolled; no `chrono` / `time` dependency.

## Examples

```bash
cargo run --example basic
```

Demonstrates colored output, caller tracking, default fields, and per-call fields.

## Benchmarks

```bash
cargo bench
```

Covers no-field, three-field, and error-field cases. Results written to `target/criterion/report/index.html`.

## Crate layout

```
logf/
├── src/
│   ├── lib.rs        # Logger, Options, Level, TimestampFormat, macros
│   ├── buffer.rs     # thread-local buffer pool
│   ├── format.rs     # logfmt escaping + timestamp formatting
│   └── value.rs      # Value trait + impls
├── examples/
│   └── basic.rs
└── benches/
    └── log_bench.rs
```

## Differences from `zerodha/logf`

| Go | Rust |
|---|---|
| `Opts.TimestampFormat string` | `TimestampFormat` enum; `Custom(fn)` for anything else |
| `runtime.Caller(skip)` | `#[track_caller]` — always the immediate caller |
| `[]interface{}` | `&[(&str, &dyn Value)]` |
| `fmt.Stringer` / `error` | `Display(x)` / `dyn Error` impl |
| `sync.Pool` of buffers | thread-local `Vec<Vec<u8>>` |
| `os.Exit` (global) | `std::process::exit` + `set_exit_hook` |
| `fmt.Sprintf("%v", v)` fallback | `Debug(x)` / `Display(x)` wrappers |
| Go `'f'` float format | Rust `{}` — differs on very small/large magnitudes |

For tested cases the byte stream is identical to `zerodha/logf`.

## Minimum supported Rust version

Rust 1.70.

## Credits

Port of [`zerodha/logf`](https://github.com/zerodha/logf) by Zerodha. Escaping rules mirror [`go-logfmt/logfmt`](https://github.com/go-logfmt/logfmt).

## License

MIT.