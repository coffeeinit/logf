//! logfmt string escaping + timestamp formatting.
//! Escape logic mirrors zerodha/logf (which mirrors go-logfmt/logfmt).

use crate::{write_uint, TimestampFormat};

/// Write a string in logfmt. Quote if it contains `=`, space, `"`, U+FFFD,
/// or equals `"null"`.
pub fn write_string(buf: &mut Vec<u8>, s: &str) {
    if !needs_quote(s) && s != "null" {
        buf.extend_from_slice(s.as_bytes());
    } else {
        write_quoted(buf, s);
    }
}

#[inline]
fn needs_quote(s: &str) -> bool {
    s.chars()
        .any(|c| c == '=' || c == ' ' || c == '"' || c == '\u{FFFD}')
}

fn write_quoted(buf: &mut Vec<u8>, s: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    buf.push(b'"');
    for c in s.chars() {
        match c {
            '\u{FFFD}' => buf.extend_from_slice(b"\\ufffd"),
            '\\' => buf.extend_from_slice(b"\\\\"),
            '"' => buf.extend_from_slice(b"\\\""),
            '\n' => buf.extend_from_slice(b"\\n"),
            '\r' => buf.extend_from_slice(b"\\r"),
            '\t' => buf.extend_from_slice(b"\\t"),
            c if (c as u32) < 0x20 => {
                let n = c as u32;
                buf.extend_from_slice(b"\\u00");
                buf.push(HEX[((n >> 4) & 0xF) as usize]);
                buf.push(HEX[(n & 0xF) as usize]);
            }
            c => {
                let mut tmp = [0u8; 4];
                buf.extend_from_slice(c.encode_utf8(&mut tmp).as_bytes());
            }
        }
    }
    buf.push(b'"');
}

// ── Timestamp ────────────────────────────────────────────────────────────

pub fn write_timestamp(buf: &mut Vec<u8>, fmt: TimestampFormat) {
    let dur = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = dur.as_secs() as i64;
    let nanos = dur.subsec_nanos();

    match fmt {
        TimestampFormat::Rfc3339Nano => write_rfc3339(buf, secs, nanos, true),
        TimestampFormat::Rfc3339 => write_rfc3339(buf, secs, nanos, false),
        TimestampFormat::Unix => write_uint(buf, secs.max(0) as u64),
        TimestampFormat::UnixMillis => {
            write_uint(buf, (secs as u64) * 1000 + (nanos / 1_000_000) as u64)
        }
        TimestampFormat::UnixNanos => write_uint(buf, (secs as u64) * 1_000_000_000 + nanos as u64),
        TimestampFormat::Custom(f) => f(buf),
        TimestampFormat::None => {}
    }
}

#[inline]
fn write_2digit(buf: &mut Vec<u8>, n: u32) {
    buf.push(b'0' + (n / 10) as u8);
    buf.push(b'0' + (n % 10) as u8);
}

#[inline]
fn write_4digit(buf: &mut Vec<u8>, n: i32) {
    let n = n.unsigned_abs();
    buf.push(b'0' + ((n / 1000) % 10) as u8);
    buf.push(b'0' + ((n / 100) % 10) as u8);
    buf.push(b'0' + ((n / 10) % 10) as u8);
    buf.push(b'0' + (n % 10) as u8);
}

fn write_rfc3339(buf: &mut Vec<u8>, secs: i64, nanos: u32, with_frac: bool) {
    let days = secs.div_euclid(86400);
    let sod = secs.rem_euclid(86400) as u32;
    let (y, mo, d) = civil_from_days(days);
    write_4digit(buf, y);
    buf.push(b'-');
    write_2digit(buf, mo);
    buf.push(b'-');
    write_2digit(buf, d);
    buf.push(b'T');
    write_2digit(buf, sod / 3600);
    buf.push(b':');
    write_2digit(buf, (sod % 3600) / 60);
    buf.push(b':');
    write_2digit(buf, sod % 60);

    if with_frac && nanos > 0 {
        buf.push(b'.');
        let mut frac = [0u8; 9];
        let mut n = nanos;
        for i in (0..9).rev() {
            frac[i] = b'0' + (n % 10) as u8;
            n /= 10;
        }
        let mut end = 9;
        while end > 0 && frac[end - 1] == b'0' {
            end -= 1;
        }
        buf.extend_from_slice(&frac[..end]);
    }
    buf.push(b'Z');
}

/// Howard Hinnant's `civil_from_days` (UTC).
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m, d)
}

