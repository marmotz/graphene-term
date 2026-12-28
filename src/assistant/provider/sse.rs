//! Server-sent events: the `data` of each event of a stream received in pieces of any
//! size. Pure.

/// Longest line or event kept: a server that sends more is not streaming.
const LIMIT: usize = 1 << 20;

/// The stream holds a line or an event longer than [`LIMIT`].
#[derive(Debug, PartialEq, Eq)]
pub struct TooLong;

/// Cuts a stream into events. The `event`, `id` and `retry` fields are dropped: the
/// data of both APIs names its own type.
#[derive(Debug, Default)]
pub struct Parser {
    line: Vec<u8>,
    data: String,
    /// Whether the event being read has a `data` field.
    has_data: bool,
    /// Whether the last byte was a `\r`, whose `\n` then ends no other line.
    after_return: bool,
}

impl Parser {
    /// The data of the events `bytes` completes.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<String>, TooLong> {
        let mut events = Vec::new();
        for &byte in bytes {
            let after_return = std::mem::replace(&mut self.after_return, byte == b'\r');
            match byte {
                b'\n' if after_return => {}
                b'\n' | b'\r' => self.end_line(&mut events),
                _ => self.line.push(byte),
            }
            if self.line.len() > LIMIT || self.data.len() > LIMIT {
                return Err(TooLong);
            }
        }
        Ok(events)
    }

    fn end_line(&mut self, events: &mut Vec<String>) {
        if self.line.is_empty() {
            let data = std::mem::take(&mut self.data);
            if std::mem::take(&mut self.has_data) {
                events.push(data);
            }
            return;
        }
        // A whole line holds whole characters, however the stream was cut.
        let line = String::from_utf8_lossy(&self.line);
        let (field, value) = line.split_once(':').unwrap_or((&line, ""));
        if field == "data" {
            if std::mem::replace(&mut self.has_data, true) {
                self.data.push('\n');
            }
            self.data.push_str(value.strip_prefix(' ').unwrap_or(value));
        }
        self.line.clear();
    }
}

#[cfg(test)]
mod tests;
