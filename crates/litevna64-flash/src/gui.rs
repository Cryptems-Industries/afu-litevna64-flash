/*==============================================
  Owner:       Leif Preuß (DM7OWL)
  Created by:  Claude Opus 5.5
  Author:      Leif Preuß
  Created on:  13.12.2026
================================================*/
//! The iced window: pick a port and a firmware file, then detect, flash or reboot.

//-~ Imports ~-

//Standard imports
use std::path::PathBuf;

//External imports
use iced::widget::{
    Column, button, checkbox, column, container, pick_list, progress_bar, row, scrollable, text,
    text_input,
};
use iced::{Element, Fill, Task, Theme};

//Internal imports
use crate::access::{self, PortAccess};
use crate::device::{self, PortChoice};
use crate::worker::{self, Event, Job};

//-~ Imports End ~-

//-~ Implementation of the application state ~-

/// Legal notice that GPL-3.0 section 5d asks interactive programs to show.
const LEGAL_NOTICE: &str = concat!(
    "litevna64-flash ",
    env!("CARGO_PKG_VERSION"),
    " · © 2026 Leif Preuß (DM7OWL) and contributors · GPL-3.0-only · no warranty as far as the law allows (see README) · source: ",
    env!("CARGO_PKG_REPOSITORY"),
);

/// Keeps the log from growing without bound in a long session.
const MAX_LOG_LINES: usize = 500;

/// Starts the GUI and blocks until the window is closed.
pub fn run() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("LiteVNA64 Flasher")
        .theme(App::theme)
        .window_size((760.0, 640.0))
        .run()
}

#[derive(Debug, Clone)]
enum Message {
    RefreshPorts,
    PortSelected(PortChoice),
    FirmwareEdited(String),
    BrowseFirmware,
    FirmwarePicked(Option<PathBuf>),
    AdvancedToggled(bool),
    UserArgumentEdited(String),
    CopyToClipboard(String),
    Start(Action),
    Worker(Event),
}

#[derive(Debug, Clone, Copy)]
enum Action {
    Detect,
    Flash,
    Reboot,
}

#[derive(Debug, Default)]
struct App {
    //-Variables/state-
    ports: Vec<PortChoice>,
    port: Option<PortChoice>,
    /// Result of opening the selected port; `None` while nothing is selected.
    access: Option<PortAccess>,
    firmware: String,
    /// Shows the advanced options; while hidden they are not sent.
    advanced: bool,
    user_argument: String,
    busy: bool,
    progress: Option<(usize, usize)>,
    log: Vec<String>,
    /// Outcome of the last job: `Ok` text or error report.
    status: Option<Result<String, String>>,
}

impl App {
    fn new() -> Self {
        let mut app = Self::default();
        app.refresh_ports();
        app.log(
            "Put the LiteVNA64 into bootloader mode (CONFIG -> BOOTLOAD, or hold down \
                 JOG LEFT and power cycle), pick its port and a firmware .bin, then Flash.",
        );
        app
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::RefreshPorts => self.refresh_ports(),
            Message::PortSelected(port) => {
                self.port = Some(port);
                self.check_access();
            }
            Message::FirmwareEdited(path) => self.firmware = path,
            Message::BrowseFirmware => {
                return Task::perform(
                    rfd::AsyncFileDialog::new()
                        .set_title("Select LiteVNA64 firmware")
                        .add_filter("Firmware image", &["bin"])
                        .add_filter("All files", &["*"])
                        .pick_file(),
                    |file| Message::FirmwarePicked(file.map(|f| f.path().to_path_buf())),
                );
            }
            Message::FirmwarePicked(Some(path)) => self.firmware = path.display().to_string(),
            Message::FirmwarePicked(None) => {}
            Message::AdvancedToggled(advanced) => self.advanced = advanced,
            Message::UserArgumentEdited(value) => self.user_argument = value,
            Message::CopyToClipboard(contents) => return iced::clipboard::write(contents),
            Message::Start(action) => return self.start(action),
            Message::Worker(event) => self.on_worker_event(event),
        }
        Task::none()
    }

    fn refresh_ports(&mut self) {
        match device::list_ports() {
            Ok(ports) => {
                // Keep the selection if the port still exists, else prefer a VNA.
                let keep = self
                    .port
                    .as_ref()
                    .and_then(|p| ports.iter().find(|q| q.name == p.name));
                self.port = keep.or_else(|| ports.iter().find(|p| p.is_vna)).cloned();
                self.ports = ports;
            }
            Err(e) => self.log(format!("ERROR: {}", e.report())),
        }
        self.check_access();
    }

    /// Opens the selected port once to show whether flashing could use it.
    fn check_access(&mut self) {
        // A running job holds the port; opening it again would only report "busy".
        if self.busy {
            return;
        }
        self.access = self.port.as_ref().map(|port| access::check(&port.name));
    }

    fn start(&mut self, action: Action) -> Task<Message> {
        let Some(port) = self.port.as_ref().map(|p| p.name.clone()) else {
            self.status = Some(Err("Select a serial port first".to_owned()));
            return Task::none();
        };
        let user_argument = match self.user_argument() {
            Ok(argument) => argument,
            Err(message) => {
                self.status = Some(Err(message));
                return Task::none();
            }
        };
        let job = match action {
            Action::Detect => Job::Detect,
            Action::Flash => {
                let path = self.firmware.trim();
                if path.is_empty() {
                    self.status = Some(Err("Select a firmware file first".to_owned()));
                    return Task::none();
                }
                Job::Flash {
                    path: PathBuf::from(path),
                    user_argument,
                }
            }
            Action::Reboot => Job::Reboot { user_argument },
        };
        self.busy = true;
        self.progress = None;
        self.status = None;
        Task::run(worker::spawn(port, job), Message::Worker)
    }

    /// The user argument to send; none while the advanced options are hidden,
    /// so a value typed there earlier is never sent unseen.
    fn user_argument(&self) -> Result<Option<u32>, String> {
        if self.advanced {
            parse_user_argument(&self.user_argument)
        } else {
            Ok(None)
        }
    }

    fn on_worker_event(&mut self, event: Event) {
        match event {
            Event::Log(line) => self.log(line),
            Event::Progress { done, total } => self.progress = Some((done, total)),
            Event::Finished(result) => {
                self.busy = false;
                if let Err(report) = &result {
                    self.log(format!("ERROR: {report}"));
                }
                self.status = Some(result.map(|()| "Finished".to_owned()));
            }
        }
    }

    fn log(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
        let excess = self.log.len().saturating_sub(MAX_LOG_LINES);
        self.log.drain(..excess);
    }

    fn view(&self) -> Element<'_, Message> {
        let idle = |message: Message| (!self.busy).then_some(message);

        let port_row = row![
            text("Port").width(90),
            pick_list(
                self.ports.as_slice(),
                self.port.as_ref(),
                Message::PortSelected
            )
            .placeholder("No serial port found")
            .width(Fill),
            button("Refresh").on_press_maybe(idle(Message::RefreshPorts)),
        ]
        .spacing(8)
        .align_y(iced::Center);

        let firmware_row = row![
            text("Firmware").width(90),
            text_input("Path to the .bin firmware image", &self.firmware)
                .on_input_maybe((!self.busy).then_some(Message::FirmwareEdited))
                .width(Fill),
            button("Browse…").on_press_maybe(idle(Message::BrowseFirmware)),
        ]
        .spacing(8)
        .align_y(iced::Center);

        let advanced_toggle = checkbox(self.advanced)
            .label("Advanced options")
            .on_toggle_maybe((!self.busy).then_some(Message::AdvancedToggled));

        let actions = row![
            button("Detect").on_press_maybe(idle(Message::Start(Action::Detect))),
            button("Flash")
                .style(button::success)
                .on_press_maybe(idle(Message::Start(Action::Flash))),
            button("Reboot only")
                .style(button::secondary)
                .on_press_maybe(idle(Message::Start(Action::Reboot))),
        ]
        .spacing(8);

        let (fraction, label) = match self.progress {
            Some((done, total)) => (
                done as f32 / total.max(1) as f32,
                format!("{done} / {total} B"),
            ),
            None => (0.0, String::new()),
        };
        let progress = row![progress_bar(0.0..=1.0, fraction), text(label).width(140),]
            .spacing(8)
            .align_y(iced::Center);

        let status = match &self.status {
            None if self.busy => text("Working…"),
            None => text(""),
            Some(Ok(message)) => text(message).style(text::success),
            Some(Err(message)) => text(message).style(text::danger),
        };

        let log = Column::with_children(self.log.iter().map(|line| text(line).size(13).into()))
            .spacing(2);
        let log = container(scrollable(log).anchor_bottom().width(Fill).height(Fill))
            .padding(8)
            .style(container::bordered_box)
            .height(Fill);

        column![
            port_row,
            self.view_access(),
            self.view_linux_help(),
            firmware_row,
            advanced_toggle,
            self.view_advanced(),
            actions,
            progress,
            status,
            log,
            text(LEGAL_NOTICE).size(11).style(text::secondary),
        ]
        .spacing(12)
        .padding(16)
        .into()
    }
}

impl App {
    /// One coloured line: green if the selected port opens, red with the reason if not.
    fn view_access(&self) -> Option<Element<'_, Message>> {
        let port = &self.port.as_ref()?.name;
        let line = match self.access.as_ref()? {
            PortAccess::Granted => {
                return Some(
                    text(format!("Access OK: {port} can be opened"))
                        .style(text::success)
                        .into(),
                );
            }
            PortAccess::Denied { group: Some(group) } if group.user_listed => format!(
                "No access to {port}: you are already in group '{}', but this login session \
                 started before that. Log out and back in (or reboot).",
                group.name
            ),
            PortAccess::Denied { group: Some(group) } => format!(
                "No access to {port}: permission denied. Add your user to group '{}' (see below).",
                group.name
            ),
            PortAccess::Denied { group: None } => {
                format!("No access to {port}: permission denied.")
            }
            PortAccess::Busy => format!(
                "No access to {port}: it is in use by another program. Close other VNA \
                 software, then press Refresh."
            ),
            PortAccess::Failed(reason) => format!("Cannot open {port}: {reason}"),
        };
        Some(text(line).style(text::danger).into())
    }

    /// The user argument field; `None` while the advanced options are hidden.
    fn view_advanced(&self) -> Option<Element<'_, Message>> {
        if !self.advanced {
            return None;
        }
        let argument_row = row![
            text("User arg").width(90),
            text_input(
                "Optional u32, decimal or 0x hex; leave empty normally",
                &self.user_argument
            )
            .on_input_maybe((!self.busy).then_some(Message::UserArgumentEdited))
            .width(Fill),
        ]
        .spacing(8)
        .align_y(iced::Center);
        let help = text(
            "Sent to the bootloader before the reset (like -a of bootload_firmware.py) and left \
             in RAM for the firmware. Stock firmware ignores it; 0xdeadbabe makes the device \
             come back in bootloader mode after the reset.",
        )
        .size(13);
        Some(
            container(column![argument_row, help].spacing(6))
                .padding(10)
                .style(container::bordered_box)
                .width(Fill)
                .into(),
        )
    }

    /// How to get serial port access on Linux; hidden once access works.
    fn view_linux_help(&self) -> Option<Element<'_, Message>> {
        if !cfg!(target_os = "linux") || self.access == Some(PortAccess::Granted) {
            return None;
        }
        let group = match &self.access {
            Some(PortAccess::Denied { group: Some(group) }) => group.name.as_str(),
            _ => access::DEFAULT_SERIAL_GROUP,
        };
        let command = access::add_to_group_command(group);
        let help = column![
            text("Linux: serial port access").size(15),
            text(format!(
                "Your user must be in the group that owns the serial port ('{group}'; on Arch \
                 Linux usually 'uucp'). Run this once in a terminal, then log out and back in \
                 (or reboot) and press Refresh:"
            ))
            .size(13),
            row![
                text_input("", &command)
                    .font(iced::Font::MONOSPACE)
                    .width(Fill),
                button("Copy").on_press(Message::CopyToClipboard(command.clone())),
            ]
            .spacing(8)
            .align_y(iced::Center),
            text("Check with: ls -l /dev/ttyACM*  (shows the owning group) and: groups").size(13),
        ]
        .spacing(6);
        Some(
            container(help)
                .padding(10)
                .style(container::bordered_box)
                .width(Fill)
                .into(),
        )
    }
}

/// Parses the optional user argument: empty means none; decimal or `0x` hex.
fn parse_user_argument(input: &str) -> Result<Option<u32>, String> {
    let input = input.trim();
    if input.is_empty() {
        return Ok(None);
    }
    let parsed = match input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))
    {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => input.parse(),
    };
    parsed
        .map(Some)
        .map_err(|_| format!("User argument {input:?} is not a u32 (decimal or 0x hex)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_user_argument_is_not_sent() {
        let mut app = App {
            user_argument: "0xdeadbabe".to_owned(),
            ..App::default()
        };
        assert_eq!(app.user_argument(), Ok(None));
        app.advanced = true;
        assert_eq!(app.user_argument(), Ok(Some(0xdead_babe)));
    }

    #[test]
    fn user_argument_parsing() {
        assert_eq!(parse_user_argument(""), Ok(None));
        assert_eq!(parse_user_argument("  42 "), Ok(Some(42)));
        assert_eq!(parse_user_argument("0xDEADbeef"), Ok(Some(0xdead_beef)));
        assert!(parse_user_argument("-1").is_err());
        assert!(parse_user_argument("4294967296").is_err());
        assert!(parse_user_argument("0x").is_err());
    }
}
