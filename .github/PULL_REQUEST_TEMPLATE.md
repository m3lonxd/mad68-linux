## Summary

<!-- Briefly describe what this PR changes and why. -->

Fixes #

## Verification

```bash
cargo test --locked
cargo build --locked
git diff --check
```

<!-- Add hardware verification notes if tested against a real DuckBread keyboard. -->

## Checklist

- [ ] I have starred this repository (required by [`.github/workflows/star-check.yml`](.github/workflows/star-check.yml))
- [ ] Changes target `main` and stay focused on a single issue or improvement
- [ ] `cargo test --locked` and `cargo build --locked` pass cleanly
- [ ] Hardware safety gates (`Mad68::check_packet`, `KNOWN_PROTOCOL_VERSION`, bootloader PID checks, `BRIGHTNESS_MAX`) remain intact
