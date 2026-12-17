//! Uncompressed full-device 7-series assembly from a resolved feature ledger.
//! The part layout supplies the IDCODE and frame ranges, so one profile serves any part.
//!
//! Frame ECC and programming order follow the public Project X-Ray Series-7
//! descriptions and reference code. See licenses/Project-X-Ray-ISC.txt.

use std::collections::BTreeMap;
use std::io::{self, Write};

use crate::{configuration_crc, CMD, CRC, FAR, FDRI, IDCODE, RCRC, SYNC};

const FRAME_WORDS: usize = 101;
const ECC_WORD: usize = 50;
const ECC_MASK: u32 = 0x1fff;

#[derive(Default)]
struct Frame {
    words: Vec<u32>,
    assigned: Vec<u32>,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn hex(text: &str) -> io::Result<u32> {
    u32::from_str_radix(text, 16).map_err(|_| invalid(format!("invalid hex value {text}")))
}

fn read_layout(layout: &str) -> io::Result<(u32, BTreeMap<u32, Frame>)> {
    let mut lines = layout.lines();
    let idcode = lines
        .next()
        .and_then(|line| line.strip_prefix("idcode "))
        .ok_or_else(|| invalid("the part layout must start with its IDCODE"))
        .and_then(hex)?;

    let mut frames = BTreeMap::new();
    for line in lines {
        let (address, length) = line
            .split_once(' ')
            .ok_or_else(|| invalid(format!("invalid frame range {line}")))?;
        let address = hex(address)?;
        let length: u32 = length
            .parse()
            .map_err(|_| invalid(format!("invalid range length on {line}")))?;
        if address >= 1 << 26 || address & 127 != 0 || !(1..=128).contains(&length) {
            return Err(invalid(format!("invalid frame range {line}")));
        }
        for offset in 0..length {
            if frames.insert(address + offset, Frame::default()).is_some() {
                return Err(invalid(format!("duplicate frame in {line}")));
            }
        }
    }
    if !frames.contains_key(&0) {
        return Err(invalid(
            "the part layout must list every configuration frame, starting at address 0",
        ));
    }
    Ok((idcode, frames))
}

fn apply_assignment(frames: &mut BTreeMap<u32, Frame>, field: &str) -> io::Result<()> {
    let (coordinate, value) = field
        .split_once('=')
        .ok_or_else(|| invalid(format!("invalid configuration assignment {field}")))?;
    let mut parts = coordinate.split('_');
    let (Some(address), Some(word), Some(bit), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(invalid(format!(
            "invalid configuration coordinate {coordinate}"
        )));
    };
    let index: usize = word
        .parse()
        .map_err(|_| invalid("invalid frame word index"))?;
    let bit: u32 = bit
        .parse()
        .map_err(|_| invalid("invalid frame bit index"))?;
    if index >= FRAME_WORDS || bit >= 32 || !matches!(value, "0" | "1") {
        return Err(invalid(format!("invalid configuration assignment {field}")));
    }
    let mask = 1u32 << bit;
    if index == ECC_WORD && mask & ECC_MASK != 0 {
        return Err(invalid(format!(
            "feature writes to frame ECC at {coordinate}"
        )));
    }

    let frame = frames
        .get_mut(&hex(address)?)
        .ok_or_else(|| invalid(format!("frame {address} is outside the part layout")))?;
    if frame.words.is_empty() {
        frame.words = vec![0; FRAME_WORDS];
        frame.assigned = vec![0; FRAME_WORDS];
    }
    let set = value == "1";
    if frame.assigned[index] & mask != 0 && (frame.words[index] & mask != 0) != set {
        return Err(invalid(format!("conflicting assignments at {coordinate}")));
    }
    frame.assigned[index] |= mask;
    if set {
        frame.words[index] |= mask;
    }
    Ok(())
}

fn read_assignments(ledger: &str, frames: &mut BTreeMap<u32, Frame>) -> io::Result<()> {
    let mut lines = ledger.lines();
    if lines.next() != Some("feature\tindex\torigin\ttile_type\txray_status\tframe_bits") {
        return Err(invalid("expected a feature ledger with frame assignments"));
    }
    for line in lines {
        let mut fields = line.splitn(6, '\t');
        let name = fields.next().unwrap_or_default();
        let status = fields
            .nth(3)
            .ok_or_else(|| invalid("missing feature status"))?;
        let assignments = fields
            .next()
            .ok_or_else(|| invalid("missing frame assignments"))?;
        match status {
            "bit_mapping" if !assignments.is_empty() => {
                for field in assignments.split(';') {
                    apply_assignment(frames, field)?;
                }
            }
            "no_direct_bits" if assignments.is_empty() => {}
            _ => {
                return Err(invalid(format!(
                    "feature {name} has no usable resolved mapping"
                )));
            }
        }
    }
    Ok(())
}

/// Compute the configuration SECDED syndrome stored in frame word 50.
fn frame_ecc(words: &[u32]) -> u32 {
    let mut syndrome = 0;
    for (index, &word) in words.iter().enumerate() {
        // Skip syndrome power-of-two positions reserved by the code.
        let first_code =
            0x1320 + 32 * (index as u32 + u32::from(index >= 7) + u32::from(index >= 38));
        let data = if index == ECC_WORD {
            word & !ECC_MASK
        } else {
            word
        };
        let mut remaining = data;
        while remaining != 0 {
            syndrome ^= first_code + remaining.trailing_zeros();
            remaining &= remaining - 1;
        }
    }
    (syndrome ^ (((syndrome & 0xfff).count_ones() & 1) << 12)) & ECC_MASK
}

fn frame_payload(frames: BTreeMap<u32, Frame>) -> Vec<u32> {
    let mut data = Vec::new();
    let mut previous_row = None;
    for (address, mut frame) in frames {
        // Block type, half, and row collectively identify a configuration row.
        let row = address >> 17;
        if previous_row.is_some_and(|previous| previous != row) {
            data.extend([0; 2 * FRAME_WORDS]);
        }
        if frame.words.is_empty() {
            data.extend([0; FRAME_WORDS]);
        } else {
            frame.words[ECC_WORD] = (frame.words[ECC_WORD] & !ECC_MASK) | frame_ecc(&frame.words);
            data.extend(frame.words);
        }
        previous_row = Some(row);
    }
    data.extend([0; 2 * FRAME_WORDS]);
    data
}

struct PacketWriter<W> {
    output: W,
    crc: Option<u32>,
    idcode: u32,
}

impl<W: Write> PacketWriter<W> {
    fn word(&mut self, word: u32) -> io::Result<()> {
        self.output.write_all(&word.to_be_bytes())
    }

    fn nops(&mut self, count: usize) -> io::Result<()> {
        for _ in 0..count {
            self.word(0x2000_0000)?;
        }
        Ok(())
    }

    fn write_register(&mut self, register: u16, value: u32) -> io::Result<()> {
        self.word(0x3000_0001 | (u32::from(register) << 13))?;
        self.word(value)?;
        if let Some(crc) = &mut self.crc {
            *crc = if register == CMD && value == RCRC {
                0
            } else {
                configuration_crc::update(*crc, register, value)
            };
        }
        Ok(())
    }

    fn cmd(&mut self, value: u32) -> io::Result<()> {
        self.write_register(CMD, value)
    }

    fn fdri(&mut self, data: &[u32]) -> io::Result<()> {
        self.word(0x3000_0000 | (u32::from(FDRI) << 13))?;
        self.word(0x5000_0000 | data.len() as u32)?;
        for &word in data {
            self.word(word)?;
        }
        if let Some(crc) = &mut self.crc {
            for &word in data {
                *crc = configuration_crc::update(*crc, FDRI, word);
            }
        }
        Ok(())
    }

    fn check_or_reset_crc(&mut self) -> io::Result<()> {
        match self.crc {
            Some(value) => self.write_register(CRC, value),
            None => self.cmd(RCRC),
        }
    }

    fn open_basys3_profile(&mut self, frame_data: &[u32], startup_cor0: u32) -> io::Result<()> {
        self.output.write_all(&[0xff; 32])?;
        self.word(0x0000_00bb)?;
        self.word(0x1122_0044)?;
        self.output.write_all(&[0xff; 8])?;
        self.word(SYNC)?;
        self.nops(1)?;
        self.write_register(17, 0)?; // TIMER
        self.write_register(16, 0)?; // WBSTAR
        self.cmd(0)?; // NULL
        self.nops(1)?;
        self.cmd(RCRC)?;
        self.nops(2)?;
        self.write_register(19, 0)?; // RBCRC_SW
        self.write_register(9, startup_cor0)?; // COR0
        self.write_register(14, 0)?; // COR1
        self.write_register(IDCODE, self.idcode)?;
        self.cmd(9)?; // SWITCH
        self.nops(1)?;
        self.write_register(6, 0x401)?; // MASK
        self.write_register(5, 0x501)?; // CTL0
        self.write_register(6, 0)?;
        self.write_register(24, 0)?; // CTL1
        self.nops(8)?;
        self.write_register(FAR, 0)?;
        self.cmd(1)?; // WCFG
        self.nops(1)?;
        self.fdri(frame_data)?;
        self.check_or_reset_crc()?;
        self.nops(2)?;
        self.cmd(10)?; // GRESTORE
        self.nops(1)?;
        self.cmd(3)?; // LFRM
        self.nops(100)?;
        self.cmd(5)?; // START
        self.nops(1)?;
        self.write_register(FAR, 0x03be_0000)?;
        self.write_register(6, 0x501)?;
        self.write_register(5, 0x501)?;
        self.check_or_reset_crc()?;
        self.nops(2)?;
        self.cmd(13)?; // DESYNC
        self.nops(400)
    }
}

const DEFAULT_STARTUP_COR0: u32 = 0x0200_3fe5;
const COR0_STARTUP_FIELDS: u32 = 0x0201_ffff;

/// Assemble a full raw Basys 3 stream with the OpenXC7 CRC-off programming
/// profile. The feature lookup and part layout are caller-supplied. No
/// programming stream or frame-data template is read by this operation.
pub fn assemble_basys3(layout: &str, feature_ledger: &str, output: impl Write) -> io::Result<()> {
    assemble_basys3_with_startup(layout, feature_ledger, output, DEFAULT_STARTUP_COR0, false)
}

/// Assemble the same full Basys 3 profile with configuration CRC checks.
pub fn assemble_basys3_with_crc(
    layout: &str,
    feature_ledger: &str,
    output: impl Write,
) -> io::Result<()> {
    assemble_basys3_with_startup(layout, feature_ledger, output, DEFAULT_STARTUP_COR0, true)
}

/// Assemble a full Basys 3 stream with explicit COR0 startup fields.
/// Supply the complete COR0 word, keeping its other fields at the Basys 3 defaults.
pub fn assemble_basys3_with_startup(
    layout: &str,
    feature_ledger: &str,
    output: impl Write,
    startup_cor0: u32,
    crc: bool,
) -> io::Result<()> {
    if (startup_cor0 ^ DEFAULT_STARTUP_COR0) & !COR0_STARTUP_FIELDS != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the COR0 word changes fields outside the Basys 3 startup profile",
        ));
    }
    let (idcode, mut frames) = read_layout(layout)?;
    read_assignments(feature_ledger, &mut frames)?;
    PacketWriter {
        output,
        crc: crc.then_some(0),
        idcode,
    }
    .open_basys3_profile(&frame_payload(frames), startup_cor0)
}
