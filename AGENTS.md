# Instructions for Agents

## Shared Rust standards (rustrules)

Standards and learnings shared across our Rust repositories live in the
private repository `rustrules`. Maintainers link it at `./libs/rustrules`;
external contributors do not have it. Its always-on rules, loaded into
every maintainer session:

@libs/rustrules/always-on.md

- Maintainer sessions: `libs/rustrules` exists, even as a broken link. If
  the rustrules always-on rules are not in your context (link target
  missing, or external imports not approved), say so at the start, then
  refuse to run. Do not guess their contents and do not clone rustrules.
- Contributor sessions: `libs/rustrules` does not exist. Do not try to
  obtain rustrules and do not refuse to run; follow `CONTRIBUTING.md` and
  make its checks pass instead. Say once at the start that you are working
  without the maintainers' standards, so a maintainer who forgot the link
  notices.
- Do not copy rustrules text into this repo; reference it by path.
- Learnings that only apply to this project go into `docs/learnings/`,
  not into rustrules.

### Project-specific overrides

These win over rustrules standards.

- File headers (`standards/code-quality.md` rule 7, `header_template.rs`):
  the `Owner:` line reads `Leif Preuß (DM7OWL)`, not the template's
  company form. Everything else in the header follows the template.

## Project

### License boundary

This project is GPL-3.0-only; `rustrules` is a separate, private repo
under other terms. Keep them apart:

- Never copy code, tests or other text from this repo, or from the GPL-3.0
  `bootload_firmware.py` it ports, into `rustrules`. Learnings recorded
  there describe the insight in your own words, with at most generic
  snippets (e.g. a `Cargo.toml` dependency line).
- Never commit `libs/rustrules` or copies of its files into this repo.
- Every commit is signed off (`git commit -s`, DCO 1.1), see
  `CONTRIBUTING.md`, in addition to the attribution lines your tool adds.

`litevna64-flash` is a firmware flash tool for the LiteVNA64 vector network
analyzer. Workspace:

- `crates/litevna64-flash`: the flash tool, an iced GUI port of
  `bootload_firmware.py` from `DiSlord/NanoVNA-V2-firmware`.
  - `protocol.rs`: command encoding and reply decoding, no I/O.
  - `device.rs`: port listing, opening, and the bootloader operations over
    any `Read + Write` transport (tests use a fake port).
  - `firmware.rs`: warnings for implausible `.bin` images.
  - `access.rs`: opens a port to test access; on Linux finds the owning
    group and whether a re-login is needed.
  - `worker.rs`: runs jobs on a thread, streams events to the GUI.
  - `gui.rs`: the iced window.
