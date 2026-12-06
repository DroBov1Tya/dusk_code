//! Numbers and times as people read them.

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

/// Milliseconds since the epoch as the local time of day, with the date when that was
/// another day: when an answer was received or a message sent.
pub fn clock(at: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let time = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(at as f64));
    let now = js_sys::Date::new_0();
    let day = |date: &js_sys::Date| (date.get_full_year(), date.get_month(), date.get_date());
    let of_day = format!("{:02}:{:02}", time.get_hours(), time.get_minutes());
    if day(&time) == day(&now) {
        return of_day;
    }
    let month = MONTHS
        .get(time.get_month() as usize)
        .copied()
        .unwrap_or_default();
    format!("{month} {}, {of_day}", time.get_date())
}
