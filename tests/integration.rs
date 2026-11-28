use logf::{set_exit_hook, Level, Logger, Null, Options, TimestampFormat};
use std::io::Write;
use std::sync::{Arc, Mutex};

struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn make(opts: Options) -> (Logger, Arc<Mutex<Vec<u8>>>) {
    let buf = Arc::new(Mutex::new(Vec::new()));
    let mut o = opts;
    o.writer = Box::new(Capture(Arc::clone(&buf)));
    o.timestamp_format = TimestampFormat::None;
    (Logger::new(o), buf)
}

fn out(buf: &Arc<Mutex<Vec<u8>>>) -> String {
    String::from_utf8(buf.lock().unwrap().clone()).unwrap()
}

#[test]
fn log_format() {
    let (l, buf) = make(Options {
        level: Level::Debug,
        ..Default::default()
    });
    l.debug("debug log", &[]);
    assert!(out(&buf).contains(r#"level=debug message="debug log""#));

    let (l, buf) = make(Options::default());
    l.debug("debug log", &[]);
    assert!(out(&buf).is_empty());

    l.info("hello world", &[]);
    assert!(out(&buf).contains(r#"level=info message="hello world""#));
    buf.lock().unwrap().clear();

    l.warn("testing fields", &[("stack", &"testing")]);
    assert!(out(&buf).contains(r#"level=warn message="testing fields" stack=testing"#));
    buf.lock().unwrap().clear();

    l.error("testing error", &[("error", &"this is a fake error")]);
    assert!(
        out(&buf).contains(r#"level=error message="testing error" error="this is a fake error""#)
    );
}

#[test]
fn level_parsing() {
    for (s, l) in [
        ("debug", Level::Debug),
        ("info", Level::Info),
        ("warn", Level::Warn),
        ("error", Level::Error),
        ("fatal", Level::Fatal),
    ] {
        assert_eq!(l.as_str(), s);
        assert_eq!(s.parse::<Level>().unwrap(), l);
    }
    assert!("nope".parse::<Level>().is_err());
}

#[test]
fn default_opts() {
    let l = Logger::new(Options::default());
    assert_eq!(l.level(), Level::Info);
}

#[test]
fn types() {
    let (l, buf) = make(Options {
        level: Level::Debug,
        ..Default::default()
    });
    l.info(
        "hello world",
        &[
            ("string", &"foo"),
            ("int", &1i32),
            ("int64", &1i64),
            ("uint", &1u32),
            ("float", &1.0f64),
            ("bool", &true),
            ("k", &Null), // was ("null", &Null)
        ],
    );
    let s = out(&buf);
    for want in [
        "string=foo",
        "int=1",
        "int64=1",
        "uint=1",
        "float=1",
        "bool=true",
        "k=null", // was "null=null"
    ] {
        assert!(s.contains(want), "missing {want}: {s}");
    }
}

#[test]
fn quoting() {
    let (l, buf) = make(Options::default());
    let cases: &[(&str, &str)] = &[
        ("v", "k=v"),
        ("v v", r#"k="v v""#),
        (" ", r#"k=" ""#),
        (r#"""#, r#"k="\"""#),
        ("=", r#"k="=""#),
        ("\\", "k=\\"),
        ("null", r#"k="null""#),
        ("\u{FFFD}", r#"k="\ufffd""#),
    ];
    for (val, want) in cases {
        l.info("hello world", &[("k", val)]);
        let s = out(&buf);
        assert!(s.contains(want), "want {want}, got {s}");
        buf.lock().unwrap().clear();
    }
}

#[test]
fn default_fields() {
    let (l, buf) = make(Options {
        default_fields: vec![("defaultkey".to_string(), Box::new("defaultvalue"))],
        ..Default::default()
    });
    l.info("hello world", &[]);
    assert!(out(&buf).contains(r#"level=info message="hello world" defaultkey=defaultvalue"#));
    buf.lock().unwrap().clear();
    l.info("hello world", &[("component", &"logf")]);
    assert!(out(&buf)
        .contains(r#"level=info message="hello world" defaultkey=defaultvalue component=logf"#));
}

#[test]
fn io_error_does_not_panic() {
    struct ErrW;
    impl Write for ErrW {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "dummy error",
            ))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let l = Logger::new(Options {
        writer: Box::new(ErrW),
        ..Default::default()
    });
    l.info("hello world", &[]); // must not panic
}

#[test]
fn fatal_calls_hook() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static CALLED: AtomicBool = AtomicBool::new(false);
    fn hook() {
        CALLED.store(true, Ordering::SeqCst);
    }
    set_exit_hook(Some(hook));
    let (l, buf) = make(Options::default());
    l.fatal("fatal log", &[]);
    set_exit_hook(None);
    assert!(CALLED.load(Ordering::SeqCst));
    assert!(out(&buf).contains(r#"level=fatal message="fatal log""#));
}
