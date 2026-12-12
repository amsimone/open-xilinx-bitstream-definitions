//! Series-7 configuration CRC, using the public Project X-Ray ICAP definition.
//! See licenses/Project-X-Ray-ISC.txt.

use crate::{Bitstream, FormatError, Operation, CMD, CRC, RCRC};

const REFLECTED_CASTAGNOLI: u32 = 0x82f6_3b78;

/// One CRC register write and the value predicted from preceding writes.
#[derive(Debug, PartialEq, Eq)]
pub struct ConfigurationCrcCheck {
    pub word_offset: usize,
    pub stored: u32,
    pub expected: u32,
}

pub(crate) fn update(mut current: u32, register: u16, value: u32) -> u32 {
    // Feed the least-significant bit first, then the five register address bits.
    let mut input = u64::from(value) | (u64::from(register) << 32);
    for _ in 0..37 {
        let carry = (current ^ input as u32) & 1;
        current >>= 1;
        if carry != 0 {
            current ^= REFLECTED_CASTAGNOLI;
        }
        input >>= 1;
    }
    current
}

impl Bitstream<'_> {
    /// Recompute explicit CRC register writes in packet order.
    ///
    /// An empty result means the stream contains no explicit CRC check.
    pub fn configuration_crc_checks(&self) -> Result<Vec<ConfigurationCrcCheck>, FormatError> {
        let mut result = Vec::new();
        let mut current = 0;
        let mut offset = 0;
        for packet in self.packets() {
            if let (Some(Operation::Write), Some(register)) =
                (packet.operation(), packet.register())
            {
                if register >= 32 || (register == CRC && packet.data().len() > 1) {
                    return Err(FormatError::Packet {
                        word: offset,
                        message: "unsupported configuration CRC register write",
                    });
                }
                for (index, &value) in packet.data().iter().enumerate() {
                    if register == CMD && value == RCRC {
                        current = 0;
                        continue;
                    }
                    if register == CRC {
                        result.push(ConfigurationCrcCheck {
                            word_offset: offset + index + 1,
                            stored: value,
                            expected: current,
                        });
                    }
                    current = update(current, register, value);
                }
            }
            offset += 1 + packet.data().len();
        }
        Ok(result)
    }
}
