/*==============================================
  Owner:       Leif Preuß (DM7OWL)
  Created by:  Claude Opus 5.5
  Author:      Leif Preuß
  Created on:  13.12.2026
================================================*/
//! Errors of talking to the device and of reading firmware files.

//-~ Imports ~-

//Standard imports
use std::io;
use std::path::PathBuf;

//Internal imports
use crate::protocol::DeviceInfo;

//-~ Imports End ~-

//-~ Implementation of the error type ~-

/// Everything that can go wrong while detecting, flashing or rebooting.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot list serial ports")]
    ListPorts(#[source] serialport::Error),

    #[error("cannot open serial port {port}")]
    Open {
        port: String,
        #[source]
        source: serialport::Error,
    },

    #[error("cannot configure serial port")]
    Configure(#[source] serialport::Error),

    #[error("serial I/O failed while {action}")]
    Io {
        action: &'static str,
        #[source]
        source: io::Error,
    },

    #[error("no answer from the device while {action} (timeout)")]
    Timeout { action: &'static str },

    #[error(
        "device is not in bootloader mode (firmware {}.{}); enter it through \
         CONFIG -> BOOTLOAD, or hold down JOG LEFT and power cycle the device",
        info.firmware_major,
        info.firmware_minor
    )]
    NotInBootloader { info: DeviceInfo },

    #[error("cannot read firmware file {}", path.display())]
    ReadImage {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("firmware file {} is empty", path.display())]
    EmptyImage { path: PathBuf },
}

impl Error {
    /// Classifies an I/O error of a device exchange; timeouts get their own variant.
    pub fn io(action: &'static str, source: io::Error) -> Self {
        match source.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock | io::ErrorKind::UnexpectedEof => {
                Self::Timeout { action }
            }
            _ => Self::Io { action, source },
        }
    }

    /// The message with every source in the chain, for showing to the user.
    pub fn report(&self) -> String {
        let mut text = self.to_string();
        let mut source = std::error::Error::source(self);
        while let Some(cause) = source {
            text.push_str(": ");
            text.push_str(&cause.to_string());
            source = cause.source();
        }
        text
    }
}
