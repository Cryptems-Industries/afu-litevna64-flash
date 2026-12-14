/*==============================================
  Owner:       Leif Preuß (DM7OWL)
  Created by:  Claude Opus 5.5
  Author:      Leif Preuß
  Created on:  13.12.2026
================================================*/
//! Talking to a LiteVNA64 over its USB serial port: port discovery, opening,
//! and the bootloader operations of `bootload_firmware.py`.

//-~ Imports ~-

//Standard imports
use std::fmt;
use std::io::{self, Read, Write};
use std::time::Duration;

//External imports
use serialport::{SerialPort, SerialPortType};

//Internal imports
use crate::error::Error;
use crate::protocol::{
    self, BLOCK_ACK_LEN, BLOCK_SIZE, DeviceInfo, FLASH_BASE, INFO_QUERY, INFO_REPLY_LEN,
    RESET_SEQUENCE, SERIAL_QUERY, SERIAL_REPLY_LEN, SerialNumber,
};

//-~ Imports End ~-

//-~ Implementation of port discovery ~-

/// USB IDs the NanoVNA-V2 family, LiteVNA included, enumerates with.
const NANOVNA_V2_USB_ID: (u16, u16) = (0x04b4, 0x0008);

/// Baud rate is ignored by USB CDC devices; any value works.
const BAUD_RATE: u32 = 115_200;

/// Timeout while discarding stale input after opening, as in the Python tool.
const FLUSH_TIMEOUT: Duration = Duration::from_millis(100);

/// Timeout for every device reply, as in the Python tool.
const REPLY_TIMEOUT: Duration = Duration::from_secs(2);

/// Upper bound of reads while flushing, so a chatty device cannot stall us.
const MAX_FLUSH_READS: usize = 64;

/// A serial port as shown in the port list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortChoice {
    //-Settings-
    /// OS name used to open the port, e.g. `COM5` or `/dev/ttyACM0`.
    pub name: String,
    /// Human-readable description, if the port is a USB device.
    pub description: Option<String>,
    /// Whether its USB IDs match the NanoVNA-V2 / LiteVNA family.
    pub is_vna: bool,
}

impl fmt::Display for PortChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.description {
            Some(description) => write!(f, "{} — {description}", self.name),
            None => f.write_str(&self.name),
        }
    }
}

/// Lists serial ports, LiteVNA-compatible ones first.
pub fn list_ports() -> Result<Vec<PortChoice>, Error> {
    let mut ports: Vec<PortChoice> = serialport::available_ports()
        .map_err(Error::ListPorts)?
        .into_iter()
        .map(|info| match info.port_type {
            SerialPortType::UsbPort(usb) => {
                let is_vna = (usb.vid, usb.pid) == NANOVNA_V2_USB_ID;
                let product = usb.product.unwrap_or_else(|| {
                    if is_vna {
                        "LiteVNA / NanoVNA-V2"
                    } else {
                        "USB serial"
                    }
                    .to_owned()
                });
                PortChoice {
                    name: info.port_name,
                    description: Some(format!("{product} ({:04x}:{:04x})", usb.vid, usb.pid)),
                    is_vna,
                }
            }
            _ => PortChoice {
                name: info.port_name,
                description: None,
                is_vna: false,
            },
        })
        .collect();
    ports.sort_by(|a, b| b.is_vna.cmp(&a.is_vna).then_with(|| a.name.cmp(&b.name)));
    Ok(ports)
}

/// Opens `port_name`, discards stale input and sets the reply timeout.
pub fn open(port_name: &str) -> Result<Device<Box<dyn SerialPort>>, Error> {
    let mut port = serialport::new(port_name, BAUD_RATE)
        .timeout(FLUSH_TIMEOUT)
        .open()
        .map_err(|source| Error::Open {
            port: port_name.to_owned(),
            source,
        })?;
    // pyserial raises DTR on open; mirror it so the device sees an open port.
    port.write_data_terminal_ready(true)
        .map_err(Error::Configure)?;
    flush_input(&mut port)?;
    port.set_timeout(REPLY_TIMEOUT).map_err(Error::Configure)?;
    Ok(Device::new(port))
}

fn flush_input(port: &mut Box<dyn SerialPort>) -> Result<(), Error> {
    port.clear(serialport::ClearBuffer::Input)
        .map_err(Error::Configure)?;
    let mut buffer = [0_u8; 4096];
    for _ in 0..MAX_FLUSH_READS {
        match port.read(&mut buffer) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::TimedOut => break,
            Err(source) => return Err(Error::io("flushing input", source)),
        }
    }
    Ok(())
}

//-~ Implementation of the device ~-

/// A device behind any byte transport; the real one is a serial port.
#[derive(Debug)]
pub struct Device<T> {
    //-Variables/state-
    port: T,
}

impl<T: Read + Write> Device<T> {
    /// Wraps an open transport whose reads time out instead of blocking forever.
    pub fn new(port: T) -> Self {
        Self { port }
    }

    /// Reads the identification registers.
    ///
    /// # Errors
    /// [`Error::Timeout`] if the device does not answer, [`Error::Io`] on I/O failure.
    pub fn read_info(&mut self) -> Result<DeviceInfo, Error> {
        const ACTION: &str = "reading device info";
        self.send(&RESET_SEQUENCE, ACTION)?;
        self.send(&INFO_QUERY, ACTION)?;
        let reply: [u8; INFO_REPLY_LEN] = self.receive(ACTION)?;
        Ok(DeviceInfo::from_reply(reply))
    }

    /// Reads the MCU serial number.
    ///
    /// # Errors
    /// As [`Device::read_info`].
    pub fn read_serial_number(&mut self) -> Result<SerialNumber, Error> {
        const ACTION: &str = "reading the serial number";
        self.send(&RESET_SEQUENCE, ACTION)?;
        self.send(&SERIAL_QUERY, ACTION)?;
        let reply: [u8; SERIAL_REPLY_LEN] = self.receive(ACTION)?;
        Ok(SerialNumber::from_reply(reply))
    }

    /// Writes `image` to [`FLASH_BASE`] in blocks, waiting for each block's
    /// acknowledgement. Calls `progress` with the bytes written so far.
    /// The device must be in bootloader mode.
    ///
    /// # Errors
    /// [`Error::Timeout`] if a block is not acknowledged, [`Error::Io`] on I/O failure.
    pub fn flash(&mut self, image: &[u8], mut progress: impl FnMut(usize)) -> Result<(), Error> {
        const ACTION: &str = "writing firmware";
        self.send(&protocol::set_flash_address(FLASH_BASE), ACTION)?;
        let mut written = 0;
        for block in image.chunks(BLOCK_SIZE) {
            self.send(&protocol::write_block(block), ACTION)?;
            // The ack byte is the protocol version; only its arrival matters.
            let _ack: [u8; BLOCK_ACK_LEN] = self.receive(ACTION)?;
            written += block.len();
            progress(written);
        }
        Ok(())
    }

    /// Stores a value the application can read after the next reset.
    ///
    /// # Errors
    /// [`Error::Io`] on I/O failure.
    pub fn set_user_argument(&mut self, argument: u32) -> Result<(), Error> {
        self.send(
            &protocol::set_user_argument(argument),
            "sending the user argument",
        )
    }

    /// Resets the device; it then starts the application. The port goes away.
    ///
    /// # Errors
    /// [`Error::Io`] on I/O failure.
    pub fn reboot(&mut self) -> Result<(), Error> {
        self.send(&protocol::REBOOT, "rebooting")
    }

    fn send(&mut self, bytes: &[u8], action: &'static str) -> Result<(), Error> {
        self.port
            .write_all(bytes)
            .and_then(|()| self.port.flush())
            .map_err(|source| Error::io(action, source))
    }

    fn receive<const N: usize>(&mut self, action: &'static str) -> Result<[u8; N], Error> {
        let mut reply = [0_u8; N];
        self.port
            .read_exact(&mut reply)
            .map_err(|source| Error::io(action, source))?;
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    /// Records what is written; answers reads from a queue, timing out when empty.
    #[derive(Default)]
    struct FakePort {
        sent: Vec<u8>,
        replies: VecDeque<u8>,
    }

    impl Read for FakePort {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.replies.is_empty() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let n = buf.len().min(self.replies.len());
            for (slot, byte) in buf.iter_mut().zip(self.replies.drain(..n)) {
                *slot = byte;
            }
            Ok(n)
        }
    }

    impl Write for FakePort {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.sent.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn device(replies: &[u8]) -> Device<FakePort> {
        Device::new(FakePort {
            sent: Vec::new(),
            replies: replies.iter().copied().collect(),
        })
    }

    #[test]
    fn read_info_sends_reset_then_query() {
        let mut dev = device(&[0x02, 0x01, 0x00, 0xff, 0x02]);
        let info = dev.read_info().unwrap();
        assert!(info.in_bootloader());
        let expected: Vec<u8> = [&RESET_SEQUENCE[..], &INFO_QUERY[..]].concat();
        assert_eq!(dev.port.sent, expected);
    }

    #[test]
    fn missing_reply_is_a_timeout() {
        let mut dev = device(&[0x02, 0x01]);
        assert!(matches!(dev.read_info(), Err(Error::Timeout { .. })));
    }

    #[test]
    fn flash_sends_address_then_acknowledged_blocks() {
        let image: Vec<u8> = (0..2500_u32).map(|i| i as u8).collect();
        // 2500 bytes = 3 blocks of at most 1200
        let mut dev = device(&[b'2'; 3]);
        let mut seen = Vec::new();
        dev.flash(&image, |n| seen.push(n)).unwrap();
        assert_eq!(seen, vec![1200, 2400, 2500]);

        let mut expected = protocol::set_flash_address(FLASH_BASE).to_vec();
        for block in image.chunks(BLOCK_SIZE) {
            expected.extend(protocol::write_block(block));
        }
        assert_eq!(dev.port.sent, expected);
    }

    #[test]
    fn flash_stops_when_a_block_is_not_acknowledged() {
        let mut dev = device(b"2");
        let mut seen = Vec::new();
        let result = dev.flash(&[0; 2000], |n| seen.push(n));
        assert!(matches!(result, Err(Error::Timeout { .. })));
        assert_eq!(seen, vec![1200]);
    }

    #[test]
    fn reboot_and_user_argument_bytes() {
        let mut dev = device(&[]);
        dev.set_user_argument(7).unwrap();
        dev.reboot().unwrap();
        assert_eq!(dev.port.sent, [0x22, 0xe8, 7, 0, 0, 0, 0x20, 0xef, 0x5e]);
    }

    #[test]
    fn serial_number_is_read() {
        let mut dev = device(&[1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0]);
        let sn = dev.read_serial_number().unwrap();
        assert_eq!(sn.to_string(), "00000001-00000002-00000003");
    }
}
