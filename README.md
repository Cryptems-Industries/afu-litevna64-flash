# afu-litevna64-flash

Firmware flash tool for the LiteVNA64, written in Rust with an
[iced](https://iced.rs) GUI. Runs on Linux and Windows. It is a port of
[`bootload_firmware.py`](https://github.com/DiSlord/NanoVNA-V2-firmware/blob/master/bootload_firmware.py)
and speaks the same protocol, so it should work with other NanoVNA-V2-family
devices as well.

## Usage

1. Put the device into bootloader mode: menu CONFIG -> BOOTLOAD, or hold down
   JOG LEFT and power cycle the device.
2. Start `litevna64-flash`, pick the serial port (LiteVNA / NanoVNA-V2 ports,
   USB ID `04b4:0008`, are listed first and preselected) and the firmware `.bin`.
3. Optional: **Detect** shows device info, serial number and whether the
   bootloader is running.
4. **Flash** writes the image to `0x08004000` and reboots the device.
   **Reboot only** leaves the bootloader without flashing.
5. **Advanced options** (hidden by default) holds the user argument, like `-a`
   of the Python tool: a `u32` (decimal or `0x` hex) the bootloader leaves in
   RAM for the firmware after reset. Stock firmware ignores it; `0xdeadbabe`
   makes the device come back in bootloader mode. While the section is hidden
   nothing is sent.

Below the port list the app shows in green whether the selected port can be
opened, or in red why not (no permission, or in use by another program).

On Linux your user must be in the group that owns the port, usually
`dialout` (`uucp` on Arch). The app shows the exact command, with a Copy
button, until access works:

```sh
sudo usermod -aG dialout $USER
```

Then log out and back in (or reboot) and press Refresh.

## Build

```sh
cargo build --release
```

Linux builds need no system libraries beyond those for the window (X11 or
Wayland). Windows builds need the MSVC toolchain; release builds open no
console window.

## Development

All you need is the Rust toolchain; `rust-toolchain.toml` pins the version.
Before sending a change, make sure these pass:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

Contributions are welcome. They are licensed under GPL-3.0-only like the
rest of the project; see [CONTRIBUTING.md](CONTRIBUTING.md).

Maintainers also link their internal coding standards into `libs/` (ignored
by git); contributors do not need them:

```sh
mkdir -p libs && ln -s "$RUSTRULES_DIR" libs/rustrules
```

## License

Copyright (C) 2026 Leif Preuß (DM7OWL) and contributors

This program is free software: you can redistribute it and/or modify it
under the terms of version 3 of the GNU General Public License, as published
by the Free Software Foundation, and no later version (GPL-3.0-only). See
[LICENSE](LICENSE).

This program is distributed in the hope that it will be useful, but WITHOUT
ANY WARRANTY, to the extent permitted by applicable law (sections 15 to 17
of the license). Flashing firmware is at your own risk.

Liability that cannot be excluded by law remains unaffected. Since the
program is provided free of charge, under German law the authors are liable
only for intent and gross negligence, and for defects they fraudulently
concealed (§§ 521, 523, 524 BGB).

*Deutsch:* Die Software wird unentgeltlich überlassen. Die Haftung ist auf
Vorsatz und grobe Fahrlässigkeit sowie arglistig verschwiegene Mängel
beschränkt (§§ 521, 523, 524 BGB); zwingende gesetzliche Haftung bleibt
unberührt.

The flashing procedure is a Rust port of
[`bootload_firmware.py`](https://github.com/DiSlord/NanoVNA-V2-firmware/blob/master/bootload_firmware.py)
from DiSlord/NanoVNA-V2-firmware (forked from nanovna-v2/NanoVNA2-firmware),
licensed under GPL-3.0.

The Cryptems `rustrules` linked at `libs/rustrules` are a separate, private
repository. They are not part of this project, not tracked or distributed
with it and not built into the program, and they are not covered by its
license.

Third-party crates keep their own licenses: iced, rfd and thiserror (MIT or
MIT/Apache-2.0), proptest (MIT/Apache-2.0, tests only) and serialport
(MPL-2.0, source at <https://github.com/serialport/serialport-rs>).
