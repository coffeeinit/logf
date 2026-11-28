//! `Value` trait — replaces Go's `interface{}` field values.

use crate::format;

pub trait Value {
    fn write(&self, buf: &mut Vec<u8>);
}

// Blanket impls for smart pointers / references.
impl<T: Value + ?Sized> Value for &T {
    fn write(&self, buf: &mut Vec<u8>) {
        (**self).write(buf)
    }
}
impl<T: Value + ?Sized> Value for Box<T> {
    fn write(&self, buf: &mut Vec<u8>) {
        (**self).write(buf)
    }
}

// Strings.
impl Value for str {
    fn write(&self, buf: &mut Vec<u8>) {
        format::write_string(buf, self)
    }
}
impl Value for String {
    fn write(&self, buf: &mut Vec<u8>) {
        format::write_string(buf, self)
    }
}

// Numbers.
macro_rules! impl_signed {
    ($($t:ty),*) => { $(
        impl Value for $t {
            fn write(&self, buf: &mut Vec<u8>) {
                let n = *self as i64;
                if n < 0 {
                    buf.push(b'-');
                    crate::write_uint(buf, (-(n + 1)) as u64 + 1);
                } else {
                    crate::write_uint(buf, n as u64);
                }
            }
        }
    )* };
}
impl_signed!(i8, i16, i32, i64, isize);

macro_rules! impl_unsigned {
    ($($t:ty),*) => { $(
        impl Value for $t {
            fn write(&self, buf: &mut Vec<u8>) {
                crate::write_uint(buf, *self as u64);
            }
        }
    )* };
}
impl_unsigned!(u8, u16, u32, u64, usize);

// Floats.
impl Value for f64 {
    fn write(&self, buf: &mut Vec<u8>) {
        // NOTE: matches Go's `strconv.AppendFloat(f, 'f', -1, 64)` for
        // ordinary magnitudes. Very small/large values may use exponent
        // notation, unlike Go's 'f' format.
        let s = format!("{}", self);
        buf.extend_from_slice(s.as_bytes());
    }
}
impl Value for f32 {
    fn write(&self, buf: &mut Vec<u8>) {
        (*self as f64).write(buf)
    }
}

// Bool.
impl Value for bool {
    fn write(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(if *self { b"true" } else { b"false" });
    }
}

// Bytes — interpreted as UTF-8 (lossy) and escaped.
impl Value for [u8] {
    fn write(&self, buf: &mut Vec<u8>) {
        let s = String::from_utf8_lossy(self);
        format::write_string(buf, &s);
    }
}

// Errors.
impl Value for dyn std::error::Error {
    fn write(&self, buf: &mut Vec<u8>) {
        format::write_string(buf, &self.to_string());
    }
}
impl Value for dyn std::error::Error + Send + Sync {
    fn write(&self, buf: &mut Vec<u8>) {
        format::write_string(buf, &self.to_string());
    }
}

// Option → `null` when None.
impl<T: Value> Value for Option<T> {
    fn write(&self, buf: &mut Vec<u8>) {
        match self {
            Some(v) => v.write(buf),
            None => buf.extend_from_slice(b"null"),
        }
    }
}

// Explicit `null`.
pub struct Null;
impl Value for Null {
    fn write(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(b"null")
    }
}

// Debug / Display escape hatches (≈ Go's `fmt.Sprintf("%v", val)`).
pub struct Debug<V: std::fmt::Debug>(pub V);
impl<V: std::fmt::Debug> Value for Debug<V> {
    fn write(&self, buf: &mut Vec<u8>) {
        format::write_string(buf, &format!("{:?}", self.0));
    }
}

pub struct Display<V: std::fmt::Display>(pub V);
impl<V: std::fmt::Display> Value for Display<V> {
    fn write(&self, buf: &mut Vec<u8>) {
        format::write_string(buf, &format!("{}", self.0));
    }
}
