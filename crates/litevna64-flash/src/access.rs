/*==============================================
  Owner:       Leif Preuß (DM7OWL)
  Created by:  Claude Opus 5.5
  Author:      Leif Preuß
  Created on:  13.12.2026
================================================*/
//! Checks whether a serial port can be opened, and on Linux works out which
//! group grants access to it, so the GUI can tell the user how to fix it.

//-~ Imports ~-

//Standard imports
use std::io;

//External imports
use serialport::ErrorKind;

//-~ Imports End ~-

//-~ Implementation of the access check ~-

/// Group that owns serial ports on most distributions (Arch uses `uucp`).
pub const DEFAULT_SERIAL_GROUP: &str = "dialout";

/// Result of trying to open a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortAccess {
    /// The port opens for reading and writing.
    Granted,
    /// The OS refused: on Linux a missing group membership.
    Denied { group: Option<GroupMembership> },
    /// Another program holds the port.
    Busy,
    /// Anything else, with the OS message.
    Failed(String),
}

/// The group owning a Linux device file, and whether the user is in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMembership {
    //-Settings-
    pub name: String,
    /// The user is listed in `/etc/group` for it; the running session just
    /// predates that, so logging out and back in fixes access.
    pub user_listed: bool,
}

/// Opens and closes `port` to find out whether flashing could use it.
/// Writes nothing to the device.
pub fn check(port: &str) -> PortAccess {
    match serialport::new(port, 115_200).open() {
        Ok(_port) => PortAccess::Granted,
        Err(e) => match e.kind() {
            // On Windows "access denied" means another program has the port open.
            ErrorKind::Io(io::ErrorKind::PermissionDenied) if cfg!(windows) => PortAccess::Busy,
            ErrorKind::Io(io::ErrorKind::PermissionDenied) => PortAccess::Denied {
                group: owning_group(port),
            },
            // serialport reports EBUSY (exclusive lock held) as NoDevice.
            ErrorKind::NoDevice => PortAccess::Busy,
            _ => PortAccess::Failed(e.to_string()),
        },
    }
}

/// The shell command that adds the current user to `group`.
pub fn add_to_group_command(group: &str) -> String {
    format!("sudo usermod -aG {group} $USER")
}

#[cfg(target_os = "linux")]
fn owning_group(port: &str) -> Option<GroupMembership> {
    use std::os::unix::fs::MetadataExt;

    let gid = std::fs::metadata(port).ok()?.gid();
    let etc_group = std::fs::read_to_string("/etc/group").ok()?;
    let (name, members) = linux::find_group(&etc_group, gid)?;
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_default();
    let user_listed = !user.is_empty() && members.contains(&user.as_str());
    Some(GroupMembership {
        name: name.to_owned(),
        user_listed,
    })
}

#[cfg(not(target_os = "linux"))]
fn owning_group(_port: &str) -> Option<GroupMembership> {
    None
}

#[cfg(target_os = "linux")]
mod linux {
    /// Finds the entry for `gid` in `/etc/group` text (`name:password:gid:members`)
    /// and returns its name and member list.
    pub fn find_group(etc_group: &str, gid: u32) -> Option<(&str, Vec<&str>)> {
        etc_group.lines().find_map(|line| {
            let mut fields = line.split(':');
            let name = fields.next()?;
            let _password = fields.next()?;
            if fields.next()?.trim().parse::<u32>().ok()? != gid {
                return None;
            }
            let members = fields
                .next()
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|m| !m.is_empty())
                .collect();
            Some((name, members))
        })
    }

    #[cfg(test)]
    mod tests {
        use proptest::prelude::*;

        use super::*;

        const ETC_GROUP: &str = "root:x:0:\n\
                                 # comment line\n\
                                 dialout:x:20:alice,bob\n\
                                 uucp:x:986:\n\
                                 broken\n";

        #[test]
        fn finds_group_and_members() {
            assert_eq!(
                find_group(ETC_GROUP, 20),
                Some(("dialout", vec!["alice", "bob"]))
            );
        }

        #[test]
        fn group_without_members() {
            assert_eq!(find_group(ETC_GROUP, 986), Some(("uucp", vec![])));
        }

        #[test]
        fn unknown_gid() {
            assert_eq!(find_group(ETC_GROUP, 1234), None);
        }

        proptest! {
            #[test]
            fn never_panics(text in ".*", gid in any::<u32>()) {
                let _found = find_group(&text, gid);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fix_command_names_the_group() {
        assert_eq!(add_to_group_command("uucp"), "sudo usermod -aG uucp $USER");
    }

    #[test]
    fn missing_port_is_not_granted() {
        assert_ne!(check("/dev/does-not-exist-litevna"), PortAccess::Granted);
    }
}
