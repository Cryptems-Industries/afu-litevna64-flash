/*==============================================
  Owner:       Leif Preuß (DM7OWL)
  Created by:  Claude Opus 5.5
  Author:      Leif Preuß
  Created on:  13.12.2026
================================================*/
//! Byte encoding of the NanoVNA-V2 / LiteVNA USB register protocol, as used
//! by the bootloader. Port of `bootload_firmware.py` from
//! `DiSlord/NanoVNA-V2-firmware`: this module only builds commands and
//! decodes replies; it does no I/O.

//-~ Imports ~-

//Standard imports
use std::fmt;

//-~ Imports End ~-

//-~ Implementation of protocol constants ~-

/// Flash address the application firmware is written to.
pub const FLASH_BASE: u32 = 0x0800_4000;

/// Firmware bytes sent per acknowledged block, as in the Python tool.
pub const BLOCK_SIZE: usize = 1200;

/// Largest payload of one FIFO write command (its length field is one byte).
const FIFO_CHUNK: usize = 255;

const OP_NOP: u8 = 0x00;
/// Asks the device to echo its protocol version: one reply byte.
const OP_INDICATE: u8 = 0x0d;
const OP_READ: u8 = 0x10;
const OP_READ4: u8 = 0x12;
const OP_WRITE: u8 = 0x20;
const OP_WRITE4: u8 = 0x22;
const OP_WRITE_FIFO: u8 = 0x28;

const REG_FLASH_ADDRESS: u8 = 0xe0;
const REG_FLASH_FIFO: u8 = 0xe4;
const REG_USER_ARGUMENT: u8 = 0xe8;
const REG_RESET: u8 = 0xef;
const RESET_MAGIC: u8 = 0x5e;

/// Firmware major version reported while the bootloader runs.
const BOOTLOADER_FIRMWARE_MAJOR: u8 = 0xff;

/// Eight NOPs: brings the device's command parser back to a known state.
pub const RESET_SEQUENCE: [u8; 8] = [OP_NOP; 8];

/// Reads registers 0xf0..=0xf4 (variant, protocol, hardware, fw major, fw minor).
pub const INFO_QUERY: [u8; 10] = [
    OP_READ, 0xf0, OP_READ, 0xf1, OP_READ, 0xf2, OP_READ, 0xf3, OP_READ, 0xf4,
];

/// Length of the reply to [`INFO_QUERY`].
pub const INFO_REPLY_LEN: usize = 5;

/// Reads the three 32-bit serial number registers 0xd0, 0xd4, 0xd8.
pub const SERIAL_QUERY: [u8; 6] = [OP_READ4, 0xd0, OP_READ4, 0xd4, OP_READ4, 0xd8];

/// Length of the reply to [`SERIAL_QUERY`].
pub const SERIAL_REPLY_LEN: usize = 12;

/// Length of the reply that acknowledges a block from [`write_block`].
pub const BLOCK_ACK_LEN: usize = 1;

/// Writes the reset magic: the device reboots into the application.
pub const REBOOT: [u8; 3] = [OP_WRITE, REG_RESET, RESET_MAGIC];

//-~ Implementation of command encoders ~-

/// Builds the command that sets the flash address the next FIFO writes go to.
pub fn set_flash_address(address: u32) -> [u8; 6] {
    write4(REG_FLASH_ADDRESS, address)
}

/// Builds the command that stores a `u32` the application reads after reset.
pub fn set_user_argument(argument: u32) -> [u8; 6] {
    write4(REG_USER_ARGUMENT, argument)
}

fn write4(register: u8, value: u32) -> [u8; 6] {
    let [b0, b1, b2, b3] = value.to_le_bytes();
    [OP_WRITE4, register, b0, b1, b2, b3]
}

/// Builds the commands that write `data` into the flash FIFO, split into
/// chunks of at most 255 bytes, followed by an echo request. The device
/// answers the echo with [`BLOCK_ACK_LEN`] byte(s) once the block is written.
pub fn write_block(data: &[u8]) -> Vec<u8> {
    let chunks = data.len().div_ceil(FIFO_CHUNK);
    let mut command = Vec::with_capacity(data.len() + 3 * chunks + 1);
    for chunk in data.chunks(FIFO_CHUNK) {
        // `chunks(FIFO_CHUNK)` never yields more than 255 bytes, so the
        // fallback is never taken.
        let len = u8::try_from(chunk.len()).unwrap_or(u8::MAX);
        command.extend_from_slice(&[OP_WRITE_FIFO, REG_FLASH_FIFO, len]);
        command.extend_from_slice(chunk);
    }
    command.push(OP_INDICATE);
    command
}

//-~ Implementation of reply decoders ~-

/// Identification registers read with [`INFO_QUERY`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceInfo {
    //-Settings-
    pub variant: u8,
    pub protocol_version: u8,
    /// Always 0 while the bootloader runs.
    pub hardware_revision: u8,
    /// 0xff while the bootloader runs.
    pub firmware_major: u8,
    /// Bootloader version while the bootloader runs.
    pub firmware_minor: u8,
}

impl DeviceInfo {
    /// Decodes the reply to [`INFO_QUERY`].
    pub fn from_reply(reply: [u8; INFO_REPLY_LEN]) -> Self {
        let [
            variant,
            protocol_version,
            hardware_revision,
            firmware_major,
            firmware_minor,
        ] = reply;
        Self {
            variant,
            protocol_version,
            hardware_revision,
            firmware_major,
            firmware_minor,
        }
    }

    /// Whether the device runs its bootloader and so accepts firmware.
    pub fn in_bootloader(&self) -> bool {
        self.firmware_major == BOOTLOADER_FIRMWARE_MAJOR
    }
}

/// The 96-bit MCU serial number read with [`SERIAL_QUERY`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SerialNumber([u32; 3]);

impl SerialNumber {
    /// Decodes the reply to [`SERIAL_QUERY`] (three little-endian words).
    pub fn from_reply(reply: [u8; SERIAL_REPLY_LEN]) -> Self {
        let mut words = [0_u32; 3];
        let (chunks, _) = reply.as_chunks::<4>();
        for (word, bytes) in words.iter_mut().zip(chunks) {
            *word = u32::from_le_bytes(*bytes);
        }
        Self(words)
    }
}

impl fmt::Display for SerialNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c] = self.0;
        write!(f, "{a:08x}-{b:08x}-{c:08x}")
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    /// Decodes [`write_block`] output back into payload bytes, checking framing.
    fn decode_block(mut command: &[u8]) -> Vec<u8> {
        let mut data = Vec::new();
        while let [OP_WRITE_FIFO, REG_FLASH_FIFO, len, rest @ ..] = command {
            let len = usize::from(*len);
            assert!(len <= FIFO_CHUNK && len > 0);
            data.extend_from_slice(&rest[..len]);
            command = &rest[len..];
        }
        assert_eq!(command, [OP_INDICATE]);
        data
    }

    #[test]
    fn flash_address_matches_python() {
        // b"\x22\xe0" + (0x08004000).to_bytes(4, "little")
        assert_eq!(
            set_flash_address(FLASH_BASE),
            [0x22, 0xe0, 0x00, 0x40, 0x00, 0x08]
        );
    }

    #[test]
    fn user_argument_matches_python() {
        assert_eq!(
            set_user_argument(0x1234_5678),
            [0x22, 0xe8, 0x78, 0x56, 0x34, 0x12]
        );
    }

    #[test]
    fn full_block_is_split_into_255_byte_chunks() {
        let data: Vec<u8> = (0..BLOCK_SIZE).map(|i| i as u8).collect();
        let command = write_block(&data);
        // 1200 = 4 * 255 + 180
        assert_eq!(command.len(), BLOCK_SIZE + 5 * 3 + 1);
        assert_eq!(&command[..3], &[0x28, 0xe4, 255]);
        assert_eq!(&command[4 * 258..4 * 258 + 3], &[0x28, 0xe4, 180]);
        assert_eq!(command.last(), Some(&0x0d));
    }

    #[test]
    fn empty_block_is_only_the_echo() {
        assert_eq!(write_block(&[]), vec![0x0d]);
    }

    #[test]
    fn device_info_detects_bootloader() {
        let info = DeviceInfo::from_reply([0x02, 0x01, 0x00, 0xff, 0x03]);
        assert!(info.in_bootloader());
        assert_eq!(info.firmware_minor, 3);
        let app = DeviceInfo::from_reply([0x02, 0x01, 0x05, 0x01, 0x02]);
        assert!(!app.in_bootloader());
    }

    #[test]
    fn serial_number_formats_like_python() {
        let reply = [
            0x78, 0x56, 0x34, 0x12, 0xef, 0xbe, 0xad, 0xde, 0x01, 0x00, 0x00, 0x00,
        ];
        assert_eq!(
            SerialNumber::from_reply(reply).to_string(),
            "12345678-deadbeef-00000001"
        );
    }

    proptest! {
        #[test]
        fn write_block_round_trips(data in proptest::collection::vec(any::<u8>(), 0..3000)) {
            prop_assert_eq!(decode_block(&write_block(&data)), data);
        }

        #[test]
        fn write4_round_trips(value in any::<u32>()) {
            let [op, reg, rest @ ..] = set_user_argument(value);
            prop_assert_eq!((op, reg), (OP_WRITE4, REG_USER_ARGUMENT));
            prop_assert_eq!(u32::from_le_bytes(rest), value);
        }
    }
}
