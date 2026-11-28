use logf::{error, info, Level, Logger, Options, TimestampFormat};

fn main() {
    let logger = Logger::new(Options {
        enable_color: true,
        level: Level::Debug,
        enable_caller: true,
        timestamp_format: TimestampFormat::Rfc3339Nano,
        default_fields: vec![("scope".to_string(), Box::new("example"))],
        ..Default::default()
    });

    info!(logger, "starting app");
    logger.debug("meant for debugging app", &[]);
    info!(logger, "logging with some extra metadata",
        "component" => "api",
        "user" => "karan",
    );
    error!(logger, "error fetching details",
        "error" => "this is a dummy error",
    );
    // fatal!(logger, "goodbye world");
}
