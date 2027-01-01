use super::wire::{
    FIXED32, FIXED64, GROUP_END, GROUP_START, LENGTH_DELIMITED, VARINT, VARINT_PAYLOAD_BITS,
    VARINT_PAYLOAD_MASK, WIRE_TYPE_BITS,
};

#[derive(Debug, Clone, PartialEq)]
pub enum WireContent {
    Varint(u64),
    Fixed64([u8; 8]),
    Delimited(Vec<u8>),
    Fixed32([u8; 4]),
}

#[derive(Default)]
pub struct WireWriter {
    bytes: Vec<u8>,
}

impl WireWriter {
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub fn record(&mut self, number: u32, content: &WireContent) {
        self.tag(number, content.wire_type());
        self.content(content);
    }

    pub fn group(&mut self, number: u32, content: &[u8]) {
        self.tag(number, GROUP_START);
        self.bytes.extend_from_slice(content);
        self.tag(number, GROUP_END);
    }

    pub fn content(&mut self, content: &WireContent) {
        match content {
            WireContent::Varint(value) => self.varint(*value),
            WireContent::Fixed64(bytes) => self.bytes.extend_from_slice(bytes),
            WireContent::Fixed32(bytes) => self.bytes.extend_from_slice(bytes),
            WireContent::Delimited(bytes) => {
                self.varint(bytes.len() as u64);
                self.bytes.extend_from_slice(bytes);
            }
        }
    }

    fn tag(&mut self, number: u32, wire_type: u32) {
        self.varint(u64::from(number) << WIRE_TYPE_BITS | u64::from(wire_type));
    }

    fn varint(&mut self, mut value: u64) {
        while value > u64::from(VARINT_PAYLOAD_MASK) {
            self.bytes.push(value as u8 | !VARINT_PAYLOAD_MASK);
            value >>= VARINT_PAYLOAD_BITS;
        }
        self.bytes.push(value as u8);
    }
}

impl WireContent {
    fn wire_type(&self) -> u32 {
        match self {
            WireContent::Varint(_) => VARINT,
            WireContent::Fixed64(_) => FIXED64,
            WireContent::Delimited(_) => LENGTH_DELIMITED,
            WireContent::Fixed32(_) => FIXED32,
        }
    }
}
