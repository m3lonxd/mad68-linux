# Contributing to MAD68 HE Studio

Thank you for contributing to **MAD68 HE Studio** (`mad68-studio`). Everything here is designed to keep builds fast, dependency-light, and safe for real DuckBread (`VID 0x373B`) keyboard hardware.

## Before You Contribute (Star Requirement)

Before requesting assignment on an issue or opening a pull request, please **star this repository** on GitHub.

- **Claiming an issue:** Issue claims are verified against repository stargazers before assignment. Star the repo first, then comment on the issue with a brief summary of your approach.
- **Pull requests:** External pull requests are automatically checked by [`.github/workflows/star-check.yml`](.github/workflows/star-check.yml) (`star-check`).

## Prerequisites

- **Rust toolchain**: Stable `rustc` and `cargo` (Rust 2021 edition, e.g. via [rustup](https://rustup.rs/)).
- **Linux system libraries** (for `eframe`/`egui` Wayland & X11 windowing):
  ```bash
  sudo apt-get update
  sudo apt-get install -y libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
  ```
- **Optional Windows cross-compilation from Linux**: Install `mingw-w64` and add target `x86_64-pc-windows-gnu`:
  ```bash
  rustup target add x86_64-pc-windows-gnu
  cargo build --release --locked --target x86_64-pc-windows-gnu
  ```

## Linux `udev` Setup (for Hardware Testing)

On Linux, non-root read/write access to `/dev/hidraw*` for `VID 0x373B` devices requires installing [`udev/68-mad68he.rules`](udev/68-mad68he.rules) to `/etc/udev/rules.d/68-mad68he.rules`:

```bash
sudo ./udev/install_udev.sh
```

Alternatively, launch the app and click **udev Kuralını Kur (pkexec)** in the Hardware Status panel. Unplug and replug the keyboard if permissions do not refresh immediately.

Verify device discovery and read-only state parsing without opening the GUI:

```bash
cargo run --locked -- --probe
cargo run --locked -- --dump-json
```

## Running Tests and Building

Run the full locked unit test suite before pushing:

```bash
cargo test --locked
```

Build the optimized release binary:

```bash
cargo build --release --locked
```

This matches the `Linux x86_64` job in [`.github/workflows/build.yml`](.github/workflows/build.yml).

## Guidelines for Changes

- **Keep hardware safety gates intact**: Do not bypass `Mad68::check_packet`, protocol version gating (`KNOWN_PROTOCOL_VERSION`), bootloader PID rejection, or the `BRIGHTNESS_MAX` (`210`) flash-write ceiling.
- **Keep protocol and codec changes covered by unit tests**: Since CI runs without physical keyboards attached, protocol framing (`src/protocol.rs`), keycodes (`src/keycodes.rs`), macro/feature codecs (`src/features.rs`), and profile handling (`src/profiles.rs`) should include deterministic unit tests.
- **Security reports**: Never open public issues or PRs for security vulnerabilities—see [`SECURITY.md`](SECURITY.md).

## Pull Request Checklist

- [ ] `cargo test --locked` passes cleanly with zero warnings on changed code
- [ ] `cargo build --locked` (or `cargo build --release --locked`) succeeds
- [ ] `git diff --check` reports no whitespace or conflict-marker issues
- [ ] Any new protocol, profile, macro, or UI state logic includes tests or hardware verification notes
- [ ] PR description explains *why* the change is needed and references any related issue (e.g. `Fixes #...`)
