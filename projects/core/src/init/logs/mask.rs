//! Keys and tokens kept out of the logs. A user may paste a key into a chat and a tool
//! may print one; an error quoting either would carry it into a file. Every line written
//! goes through `text::mask_keys` first, for good: nobody reveals a key in a log.

use std::{io, io::Write};

use dusk_protocol::text::mask_keys;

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
}
