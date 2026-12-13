//! Lossless parsing and writing of uncompressed Series-7 configuration streams.

use std::fmt;
use std::io::{self, Write};

mod assemble;
mod configuration_crc;
pub use assemble::{assemble_basys3, assemble_basys3_with_crc, assemble_basys3_with_startup};
pub use configuration_crc::ConfigurationCrcCheck;

const BIT_PREFIX: &[u8] = &[
    0, 9, 0x0f, 0xf0, 0x0f, 0xf0, 0x0f, 0xf0, 0x0f, 0xf0, 0, 0, 1,
];
const SYNC: u32 = 0xaa99_5566;
pub const CRC: u16 = 0;
pub const FAR: u16 = 1;
pub const FDRI: u16 = 2;
pub const IDCODE: u16 = 12;
const CMD: u16 = 4;
const RCRC: u32 = 7;

#[derive(Debug, PartialEq, Eq)]
pub enum FormatError {
    Container(&'static str),
    UnalignedPayload,
    MissingSync,
    Packet { word: usize, message: &'static str },
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Container(message) => write!(f, "invalid .bit header: {message}"),
            Self::UnalignedPayload => write!(f, "configuration payload is not word-aligned"),
            Self::MissingSync => write!(f, "configuration synchronization word is missing"),
            Self::Packet { word, message } => {
                write!(
                    f,
                    "invalid configuration packet at word {word} after sync: {message}"
                )
            }
        }
    }
}

impl std::error::Error for FormatError {}

#[derive(Debug)]
pub struct HeaderField<'a> {
    pub tag: u8,
    pub value: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Nop,
    Read,
    Write,
}

#[derive(Debug)]
pub struct Packet {
    raw_header: u32,
    operation: Option<Operation>,
    register: Option<u16>,
    word_count: usize,
    data: Vec<u32>,
}

impl Packet {
    pub fn packet_type(&self) -> Option<u8> {
        self.operation.map(|_| (self.raw_header >> 29) as u8)
    }

    pub fn operation(&self) -> Option<Operation> {
        self.operation
    }

    pub fn register(&self) -> Option<u16> {
        self.register
    }

    /// The word count in the header, including words requested by reads.
    pub fn word_count(&self) -> usize {
        self.word_count
    }

    /// Words present in this stream. Read requests carry no data words.
    pub fn data(&self) -> &[u32] {
        &self.data
    }
}

#[derive(Debug)]
pub struct Bitstream<'a> {
    header: Option<Vec<HeaderField<'a>>>,
    preamble: &'a [u8],
    packets: Vec<Packet>,
    payload_size: u32,
}

impl<'a> Bitstream<'a> {
    /// Parse a Vivado .bit container or a raw, big-endian .bin payload.
    pub fn parse(input: &'a [u8]) -> Result<Self, FormatError> {
        let (header, payload) = split_container(input)?;
        if payload.len() % 4 != 0 {
            return Err(FormatError::UnalignedPayload);
        }
        let payload_size =
            u32::try_from(payload.len()).map_err(|_| FormatError::Container("payload too long"))?;
        let sync = payload
            .chunks_exact(4)
            .position(|word| word == SYNC.to_be_bytes())
            .ok_or(FormatError::MissingSync)?;
        let after_sync = (sync + 1) * 4;
        Ok(Self {
            header,
            preamble: &payload[..sync * 4],
            packets: parse_packets(&payload[after_sync..])?,
            payload_size,
        })
    }

    pub fn header(&self) -> Option<&[HeaderField<'a>]> {
        self.header.as_deref()
    }

    pub fn packets(&self) -> &[Packet] {
        &self.packets
    }

    pub fn register_writes(&self, register: u16) -> impl Iterator<Item = &Packet> {
        self.packets.iter().filter(move |packet| {
            packet.operation == Some(Operation::Write) && packet.register == Some(register)
        })
    }

    /// Write the original container (if present) and the parsed configuration packets.
    pub fn write(&self, mut output: impl Write) -> io::Result<()> {
        if let Some(header) = &self.header {
            output.write_all(BIT_PREFIX)?;
            for field in header {
                output.write_all(&[field.tag])?;
                // The container reader obtained this length from a u16.
                output.write_all(&(field.value.len() as u16).to_be_bytes())?;
                output.write_all(field.value)?;
            }
            output.write_all(b"e")?;
            output.write_all(&self.payload_size.to_be_bytes())?;
        }
        self.write_payload(output)
    }

    /// Write the raw configuration payload, without the .bit container.
    pub fn write_payload(&self, mut output: impl Write) -> io::Result<()> {
        output.write_all(self.preamble)?;
        output.write_all(&SYNC.to_be_bytes())?;
        for packet in &self.packets {
            output.write_all(&packet.raw_header.to_be_bytes())?;
            for word in &packet.data {
                output.write_all(&word.to_be_bytes())?;
            }
        }
        Ok(())
    }
}

type Container<'a> = (Option<Vec<HeaderField<'a>>>, &'a [u8]);

fn split_container(input: &[u8]) -> Result<Container<'_>, FormatError> {
    let Some(mut cursor) = input.strip_prefix(BIT_PREFIX) else {
        return Ok((None, input));
    };
    let mut fields = Vec::new();
    loop {
        let (&tag, rest) = cursor
            .split_first()
            .ok_or(FormatError::Container("missing payload field"))?;
        if tag == b'e' {
            let (size, payload) = rest
                .split_at_checked(4)
                .ok_or(FormatError::Container("truncated payload length"))?;
            let declared = u32::from_be_bytes(size.try_into().unwrap()) as usize;
            if declared != payload.len() {
                return Err(FormatError::Container("payload length does not match file"));
            }
            return Ok((Some(fields), payload));
        }
        let (length, field_and_rest) = rest
            .split_at_checked(2)
            .ok_or(FormatError::Container("truncated field length"))?;
        let length = u16::from_be_bytes(length.try_into().unwrap()) as usize;
        let (value, remaining) = field_and_rest
            .split_at_checked(length)
            .ok_or(FormatError::Container("truncated header field"))?;
        fields.push(HeaderField { tag, value });
        cursor = remaining;
    }
}

fn parse_packets(mut bytes: &[u8]) -> Result<Vec<Packet>, FormatError> {
    let mut packets = Vec::new();
    let mut offset = 0;
    let mut type_one = None;

    while let Some((header_bytes, remaining)) = bytes.split_at_checked(4) {
        let raw_header = u32::from_be_bytes(header_bytes.try_into().unwrap());
        bytes = remaining;
        let invalid = |message| FormatError::Packet {
            word: offset,
            message,
        };

        // Preserve literal zero and all-ones padding outside write data.
        if raw_header == 0 || raw_header == u32::MAX {
            packets.push(Packet {
                raw_header,
                operation: None,
                register: None,
                word_count: 0,
                data: Vec::new(),
            });
            type_one = None;
            offset += 1;
            continue;
        }

        let operation = match (raw_header >> 27) & 3 {
            0 => Operation::Nop,
            1 => Operation::Read,
            2 => Operation::Write,
            _ => return Err(invalid("reserved operation")),
        };
        let (register, word_count) = match raw_header >> 29 {
            1 => {
                let register = ((raw_header >> 13) & 0x3fff) as u16;
                let count = (raw_header & 0x7ff) as usize;
                type_one = Some((operation, register, count));
                (register, count)
            }
            2 => {
                let Some((previous, register, 0)) = type_one.take() else {
                    return Err(invalid(
                        "type 2 packet requires a preceding empty type 1 header",
                    ));
                };
                if previous != operation || operation == Operation::Nop {
                    return Err(invalid("type 2 operation does not match type 1"));
                }
                (register, (raw_header & 0x07ff_ffff) as usize)
            }
            _ => return Err(invalid("unsupported header type")),
        };

        if operation == Operation::Nop && word_count != 0 {
            return Err(invalid("NOP has a nonzero word count"));
        }
        let stored_words = if operation == Operation::Write {
            word_count
        } else {
            0
        };
        let (data_bytes, next) = bytes
            .split_at_checked(stored_words * 4)
            .ok_or_else(|| invalid("truncated write data"))?;
        let data = data_bytes
            .chunks_exact(4)
            .map(|word| u32::from_be_bytes(word.try_into().unwrap()))
            .collect();
        packets.push(Packet {
            raw_header,
            operation: Some(operation),
            register: (operation != Operation::Nop).then_some(register),
            word_count,
            data,
        });
        bytes = next;
        offset += 1 + stored_words;
    }
    if packets.is_empty() {
        return Err(FormatError::Packet {
            word: 0,
            message: "no packets after sync",
        });
    }
    Ok(packets)
}
