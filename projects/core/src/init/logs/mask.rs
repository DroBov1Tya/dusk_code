//! Keys and tokens kept out of the logs and traces. A user may paste a key into a chat
//! and a tool may print one; an error quoting either would carry it into a file or to a
//! collector. Every line written and every span sent goes through `text::mask_keys`
//! first, for good: nobody reveals a key in a log.

use std::{borrow::Cow, io, io::Write, time::Duration};

use dusk_protocol::text::mask_keys;
use opentelemetry::{Array, KeyValue, StringValue, Value};
use opentelemetry_sdk::{
    Resource,
    error::OTelSdkResult,
    trace::{SpanData, SpanExporter},
};

/// A log file whose lines are written with their keys hidden. The fmt layer writes each
/// event whole in one call, so a key is never split between two writes.
pub(super) struct MaskedWriter<W>(pub W);

impl<W: Write> Write for MaskedWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(buf);
        self.0.write_all(mask_keys(&text).as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// The trace exporter, sending spans with the keys in their names, attributes, events
/// and status hidden.
#[derive(Debug)]
pub(super) struct MaskedExporter<E>(pub E);

impl<E: SpanExporter> SpanExporter for MaskedExporter<E> {
    fn export(
        &self,
        mut batch: Vec<SpanData>,
    ) -> impl std::future::Future<Output = OTelSdkResult> + Send {
        batch.iter_mut().for_each(mask_span);
        self.0.export(batch)
    }

    fn shutdown_with_timeout(&self, timeout: Duration) -> OTelSdkResult {
        self.0.shutdown_with_timeout(timeout)
    }

    fn force_flush(&self) -> OTelSdkResult {
        self.0.force_flush()
    }

    fn set_resource(&mut self, resource: &Resource) {
        self.0.set_resource(resource);
    }
}

fn mask_span(span: &mut SpanData) {
    mask_name(&mut span.name);
    mask_values(&mut span.attributes);
    for event in span.events.events.iter_mut() {
        mask_name(&mut event.name);
        mask_values(&mut event.attributes);
    }
    if let opentelemetry::trace::Status::Error { description } = &mut span.status {
        mask_name(description);
    }
}

fn mask_name(name: &mut Cow<'static, str>) {
    if let Cow::Owned(masked) = mask_keys(name) {
        *name = Cow::Owned(masked);
    }
}

fn mask_values(values: &mut [KeyValue]) {
    for pair in values {
        match &mut pair.value {
            Value::String(text) => mask_string(text),
            Value::Array(Array::String(texts)) => texts.iter_mut().for_each(mask_string),
            _ => {}
        }
    }
}

fn mask_string(text: &mut StringValue) {
    if let Cow::Owned(masked) = mask_keys(text.as_str()) {
        *text = masked.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up key in a logged line reaches the file hidden.
    #[test]
    fn a_logged_key_is_written_hidden() {
        let mut file = MaskedWriter(Vec::new());
        let line = "WARN tool failed: export OPENAI_API_KEY=s\x6b-Ab3dEf6hIj9kLm2nOp5qRs8tUv\n";
        file.write_all(line.as_bytes()).unwrap();
        let written = String::from_utf8(file.0).unwrap();
        assert!(!written.contains("Ab3dEf6hIj9k"), "{written}");
        assert!(written.starts_with("WARN tool failed: export OPENAI_API_KEY=sk-Ab3"));
    }

    #[test]
    fn a_key_in_a_span_is_sent_hidden() {
        let mut values = vec![KeyValue::new(
            "error",
            "denied for g\x68p_aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uV3wX4",
        )];
        mask_values(&mut values);
        assert!(!values[0].value.as_str().contains("D4eF5gH6"));
    }
}
