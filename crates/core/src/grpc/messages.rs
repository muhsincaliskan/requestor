use std::fmt;

const OPENING: u8 = b'[';
const SEPARATOR: u8 = b',';
const CLOSING: u8 = b']';

#[derive(Default)]
pub struct MessageList(Vec<u8>);

impl fmt::Debug for MessageList {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "MessageList({} bytes)", self.0.len())
    }
}

impl MessageList {
    pub fn push(&mut self, message: &str) {
        self.0.push(match self.is_empty() {
            true => OPENING,
            false => SEPARATOR,
        });
        self.0.extend_from_slice(message.as_bytes());
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn into_json(mut self) -> Vec<u8> {
        if !self.is_empty() {
            self.0.push(CLOSING);
        }
        self.0
    }
}
