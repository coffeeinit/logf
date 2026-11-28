use criterion::{criterion_group, criterion_main, Criterion};
use logf::{Logger, Options};
use std::io;

struct Discard;
impl io::Write for Discard {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn logger() -> Logger {
    Logger::new(Options {
        writer: Box::new(Discard),
        ..Default::default()
    })
}

fn bench_no_field(c: &mut Criterion) {
    let l = logger();
    c.bench_function("no_field", |b| b.iter(|| l.info("hello world", &[])));
}

fn bench_three_fields(c: &mut Criterion) {
    let l = logger();
    c.bench_function("three_fields", |b| {
        b.iter(|| {
            l.info(
                "request completed",
                &[
                    ("component", &"api"),
                    ("method", &"GET"),
                    ("bytes", &(1u64 << 18)),
                ],
            );
        })
    });
}

fn bench_error_field(c: &mut Criterion) {
    let l = logger();
    let err = "fake error";
    c.bench_function("error_field", |b| {
        b.iter(|| {
            l.error("request failed", &[("error", &err)]);
        })
    });
}

criterion_group!(
    benches,
    bench_no_field,
    bench_three_fields,
    bench_error_field
);
criterion_main!(benches);
