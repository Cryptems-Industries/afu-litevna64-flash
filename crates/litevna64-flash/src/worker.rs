/*==============================================
  Owner:       Leif Preuß (DM7OWL)
  Created by:  Claude Opus 5.5
  Author:      Leif Preuß
  Created on:  13.12.2026
================================================*/
//! Runs device jobs on a background thread, since serial I/O blocks, and
//! reports their progress as a stream of events the GUI consumes.

//-~ Imports ~-

//Standard imports
use std::io::{Read, Write};
use std::path::PathBuf;
use std::thread;

//External imports
use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};

//Internal imports
use crate::device::{self, Device};
use crate::error::Error;
use crate::firmware;

//-~ Imports End ~-

//-~ Implementation of jobs ~-

/// What to do with the device; mirrors the modes of `bootload_firmware.py`.
#[derive(Debug, Clone)]
pub enum Job {
    /// Show device info and serial number (`-p`, plus the info `detect` prints).
    Detect,
    /// Flash a firmware file, then reboot (`-f`).
    Flash {
        path: PathBuf,
        user_argument: Option<u32>,
    },
    /// Reboot without flashing (`-r`).
    Reboot { user_argument: Option<u32> },
}

/// Progress of a running job.
#[derive(Debug, Clone)]
pub enum Event {
    Log(String),
    Progress {
        done: usize,
        total: usize,
    },
    /// The job ended; `Err` holds the full error report.
    Finished(Result<(), String>),
}

/// Starts `job` on `port` in a new thread and returns its events.
pub fn spawn(port: String, job: Job) -> UnboundedReceiver<Event> {
    let (sender, receiver) = mpsc::unbounded();
    let reporter = Reporter(sender);
    thread::spawn(move || {
        let result = run(&reporter, &port, job).map_err(|e| e.report());
        reporter.send(Event::Finished(result));
    });
    receiver
}

/// Sends events to the GUI.
struct Reporter(UnboundedSender<Event>);

impl Reporter {
    fn send(&self, event: Event) {
        // Fails only if the GUI dropped the receiver, i.e. the window closed:
        // then nobody is left to tell.
        let _closed = self.0.unbounded_send(event);
    }

    fn log(&self, line: impl Into<String>) {
        self.send(Event::Log(line.into()));
    }
}

fn run(reporter: &Reporter, port: &str, job: Job) -> Result<(), Error> {
    reporter.log(format!("Opening {port}"));
    let mut device = device::open(port)?;
    match job {
        Job::Detect => detect(reporter, &mut device),
        Job::Flash {
            path,
            user_argument,
        } => {
            let image = read_image(reporter, path)?;
            require_bootloader(reporter, &mut device)?;
            let total = image.len();
            reporter.log(format!("Writing {total} bytes"));
            reporter.send(Event::Progress { done: 0, total });
            device.flash(&image, |done| {
                reporter.send(Event::Progress { done, total })
            })?;
            finish(reporter, &mut device, user_argument)
        }
        Job::Reboot { user_argument } => {
            require_bootloader(reporter, &mut device)?;
            finish(reporter, &mut device, user_argument)
        }
    }
}

fn detect<T: Read + Write>(reporter: &Reporter, device: &mut Device<T>) -> Result<(), Error> {
    let info = device.read_info()?;
    reporter.log(format!("  Device variant:   0x{:02x}", info.variant));
    reporter.log(format!(
        "  Protocol version: 0x{:02x}",
        info.protocol_version
    ));
    reporter.log(format!(
        "  Hardware version: 0x{:02x}",
        info.hardware_revision
    ));
    reporter.log(format!(
        "  Firmware version: 0x{:02x}.0x{:02x}",
        info.firmware_major, info.firmware_minor
    ));
    // A missing serial number does not make detection fail: report it and go on.
    match device.read_serial_number() {
        Ok(sn) => reporter.log(format!("  SN: {sn}")),
        Err(e) => reporter.log(format!("  SN: not available ({})", e.report())),
    }
    reporter.log(if info.in_bootloader() {
        "Device is in bootloader mode: ready to flash"
    } else {
        "Device runs its application: enter bootloader mode (CONFIG -> BOOTLOAD, \
         or hold down JOG LEFT and power cycle) before flashing"
    });
    Ok(())
}

fn read_image(reporter: &Reporter, path: PathBuf) -> Result<Vec<u8>, Error> {
    let image = match std::fs::read(&path) {
        Ok(image) => image,
        Err(source) => return Err(Error::ReadImage { path, source }),
    };
    if image.is_empty() {
        return Err(Error::EmptyImage { path });
    }
    reporter.log(format!(
        "Firmware file {} ({} bytes)",
        path.display(),
        image.len()
    ));
    for warning in firmware::check(&image) {
        reporter.log(format!("WARNING: {warning}; is this the right .bin file?"));
    }
    Ok(image)
}

fn require_bootloader<T: Read + Write>(
    reporter: &Reporter,
    device: &mut Device<T>,
) -> Result<(), Error> {
    let info = device.read_info()?;
    if !info.in_bootloader() {
        return Err(Error::NotInBootloader { info });
    }
    reporter.log(format!(
        "Bootloader version 0x{:02x} found",
        info.firmware_minor
    ));
    Ok(())
}

fn finish<T: Read + Write>(
    reporter: &Reporter,
    device: &mut Device<T>,
    user_argument: Option<u32>,
) -> Result<(), Error> {
    if let Some(argument) = user_argument {
        reporter.log(format!("Sending user argument {argument}"));
        device.set_user_argument(argument)?;
    }
    reporter.log("Resetting");
    device.reboot()?;
    reporter.log("Done");
    Ok(())
}
