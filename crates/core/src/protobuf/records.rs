use std::collections::HashMap;

use super::error::DecodeError;
use super::wire::{WireReader, WireValue};

pub const MAX_VALUES: usize = 1_000_000;

pub struct Records<'a>(HashMap<u32, Vec<WireValue<'a>>>);

impl<'a> Records<'a> {
    pub fn read(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        let mut reader = WireReader::new(bytes);
        let mut records: HashMap<u32, Vec<WireValue>> = HashMap::new();
        let mut count = 0;
        while !reader.is_finished() {
            count += 1;
            if count > MAX_VALUES {
                return Err(DecodeError::TooManyValues);
            }
            let (number, value) = reader.record()?;
            records.entry(number).or_default().push(value);
        }
        Ok(Records(records))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn of(&self, number: u32) -> &[WireValue<'a>] {
        self.0.get(&number).map_or(&[], Vec::as_slice)
    }

    pub fn last(&self, number: u32) -> Option<WireValue<'a>> {
        self.of(number).last().copied()
    }

    pub fn take(&mut self, number: u32) -> Option<Vec<WireValue<'a>>> {
        self.0.remove(&number)
    }
}

pub fn merged(parts: &[WireValue]) -> Result<Vec<u8>, DecodeError> {
    let mut whole = Vec::new();
    for part in parts {
        match part {
            WireValue::Delimited(bytes) | WireValue::Group(bytes) => whole.extend_from_slice(bytes),
            _ => return Err(DecodeError::mismatch()),
        }
    }
    Ok(whole)
}
