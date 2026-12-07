//! Numbers and times as people read them.

use dusk_protocol::config::{LocalTime, TimeFormat, full_date};

/// Bytes as a short size, as every client says it.
pub use dusk_protocol::thread::short_size as size;

/// A count with thousands marked, such as `12.3k`, as every client says it.
pub use dusk_protocol::thread::short_count as compact;

/// Seconds since the epoch as a local date and time.
pub fn when(seconds: i64) -> String {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(seconds as f64 * 1000.0));
    date.to_locale_string("en-GB", &js_sys::Object::new())
        .as_string()
        .unwrap_or_default()
}

/// Milliseconds since the epoch as `format` writes them on the local clock, and the whole
/// date for a tooltip when they are written as how long ago: when an answer was received
/// or a message sent.
pub fn clock(at: i64, format: TimeFormat) -> (String, Option<String>) {
    let local = |date: &js_sys::Date| LocalTime {
        year: date.get_full_year() as i32,
        month: date.get_month() + 1,
        day: date.get_date(),
        hour: date.get_hours(),
        minute: date.get_minutes(),
    };
    let time = local(&js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(
        at as f64,
    )));
    let now = js_sys::Date::now() as i64;
    let words = format.write(time, local(&js_sys::Date::new_0()), now - at);
    (
        words,
        (format == TimeFormat::Relative).then(|| full_date(time)),
    )
}
