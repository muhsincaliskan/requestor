use std::fmt;

pub(super) const VARINT: u32 = 0;
pub(super) const FIXED64: u32 = 1;
pub(super) const LENGTH_DELIMITED: u32 = 2;
pub(super) const GROUP_START: u32 = 3;
pub(super) const GROUP_END: u32 = 4;
pub(super) const FIXED32: u32 = 5;
pub(super) const WIRE_TYPE_BITS: u32 = 3;
const WIRE_TYPE_MASK: u32 = 0b111;
pub(super) const VARINT_PAYLOAD_BITS: usize = 7;
pub(super) const VARINT_PAYLOAD_MASK: u8 = 0x7f;
const VARINT_MAX_BYTES: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireProblem {
    CutOff,
    NotProtobuf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WireValue<'a> {
    Varint(u64),
    Fixed64([u8; 8]),
    Delimited(&'a [u8]),
    Group(&'a [u8]),
    Fixed32([u8; 4]),
}

pub struct WireReader<'a> {
    bytes: &'a [u8],
}

impl fmt::Display for WireProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            WireProblem::CutOff => "the body ends in the middle of a field",
            WireProblem::NotProtobuf => "the body is not protobuf data",
        })
    }
}

impl<'a> WireReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        WireReader { bytes }
    }

    pub fn is_finished(&self) -> bool {
        self.bytes.is_empty()
    }

    pub fn record(&mut self) -> Result<(u32, WireValue<'a>), WireProblem> {
        let (number, wire_type) = self.tag()?;
        let value = match wire_type {
            GROUP_START => WireValue::Group(self.group(number)?),
            GROUP_END => return Err(WireProblem::NotProtobuf),
            _ => self.value(wire_type)?,
        };
        Ok((number, value))
    }

    pub fn varint(&mut self) -> Result<u64, WireProblem> {
        let mut value = 0;
        for index in 0..VARINT_MAX_BYTES {
            let [byte] = self.array()?;
            value |= u64::from(byte & VARINT_PAYLOAD_MASK) << (index * VARINT_PAYLOAD_BITS);
            if byte <= VARINT_PAYLOAD_MASK {
                return Ok(value);
            }
        }
        Err(WireProblem::NotProtobuf)
    }

    pub fn array<const LENGTH: usize>(&mut self) -> Result<[u8; LENGTH], WireProblem> {
        let (taken, rest) = self.bytes.split_first_chunk().ok_or(WireProblem::CutOff)?;
        self.bytes = rest;
        Ok(*taken)
    }

    fn tag(&mut self) -> Result<(u32, u32), WireProblem> {
        let tag = u32::try_from(self.varint()?).map_err(|_| WireProblem::NotProtobuf)?;
        match tag >> WIRE_TYPE_BITS {
            0 => Err(WireProblem::NotProtobuf),
            number => Ok((number, tag & WIRE_TYPE_MASK)),
        }
    }

    fn value(&mut self, wire_type: u32) -> Result<WireValue<'a>, WireProblem> {
        Ok(match wire_type {
            VARINT => WireValue::Varint(self.varint()?),
            FIXED64 => WireValue::Fixed64(self.array()?),
            LENGTH_DELIMITED => WireValue::Delimited(self.delimited()?),
            FIXED32 => WireValue::Fixed32(self.array()?),
            _ => return Err(WireProblem::NotProtobuf),
        })
    }

    fn delimited(&mut self) -> Result<&'a [u8], WireProblem> {
        let length = usize::try_from(self.varint()?).map_err(|_| WireProblem::CutOff)?;
        let (taken, rest) = self
            .bytes
            .split_at_checked(length)
            .ok_or(WireProblem::CutOff)?;
        self.bytes = rest;
        Ok(taken)
    }

    fn group(&mut self, number: u32) -> Result<&'a [u8], WireProblem> {
        let content = self.bytes;
        let mut open = vec![number];
        while let Some(innermost) = open.last().copied() {
            let end = content.len() - self.bytes.len();
            let (number, wire_type) = self.tag()?;
            match wire_type {
                GROUP_START => open.push(number),
                GROUP_END if number != innermost => return Err(WireProblem::NotProtobuf),
                GROUP_END if open.len() == 1 => return Ok(&content[..end]),
                GROUP_END => drop(open.pop()),
                _ => drop(self.value(wire_type)?),
            }
        }
        Err(WireProblem::NotProtobuf)
    }
}
