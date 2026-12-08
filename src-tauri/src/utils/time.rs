use chrono::{Local, SecondsFormat, Utc};

pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn local_stamp() -> String {
    Local::now().format("%Y%m%d_%H%M%S").to_string()
}

pub fn local_display() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn elapsed_ms(started: std::time::Instant) -> i64 {
    i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX)
}
