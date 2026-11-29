# ADR-001: Decode library is Symphonia (0.6.1) with explicit `mp3`, `isomp4`, `aac` features

Status: accepted, 2026-11-29. Evidence: `docs/spikes/decode-results.md`.

## Context

`crates/playback` needs one library that demuxes, reads tags, and decodes mp3, m4a/AAC, FLAC, OGG
Vorbis and WAV in pure Rust, with seek and a timestamp model that a playback clock can be built on.
Museeks ships mp3, m4a, flac, ogg, wav (and opus, which is out of scope here).

## Decision

Use `symphonia = "0.6.1"` with `features = ["mp3", "isomp4", "aac"]`. The default feature set covers
only royalty-free formats, so the three flags are load-bearing and belong in one reviewed line of
`Cargo.toml`, not sprinkled through the code.

Measured on synthetic fixtures: all five target formats open, decode, report correct sample rate,
channel count and duration, and support `SeekMode::Accurate`. MP3 seeking needs the strategy in
ADR-003; the library itself is not the blocker.

## Alternatives rejected

- **FFmpeg** (`rust-ffmpeg` or a subprocess). Best format coverage including opus and AMR, but it
  brings a native dependency, GPL/LGPL build-mode questions, and per-OS packaging burden for a
  desktop app that must ship an installer. Rejected for scope, not quality.
- **GStreamer.** Same class of problem: a runtime stack the app cannot bundle on Windows.
- **Per-format crates** (`minimp3` + `hound` + `flac` + ...). N decoders, N error types, no shared
  demuxer/tag/timestamp model. Rejected: the app's complexity would move into a decode adapter layer.
- **`rodio` as the primary API.** Rodio is an output layer that already uses Symphonia underneath;
  its own seek handling resets the decoder, which the spike measured as digital silence on MP3.
  Rodio stays a candidate for the *output* spike, not the decode boundary.

## Consequences

- Known upstream defects are inherited and must be handled in `crates/playback`, not upstream:
  Symphonia #274 (MP3 seek noise, open), #402 (MP3 encoder delay ignored, open), #563
  (divide-by-zero in `preseek_coarse` on a degenerate MP3, open).
- Opus and AMR are out of the supported set (ADR-002).
- Pin the version. `0.6.1` is the newest stable line; an upgrade is a playback-behavior change and
  needs the decode spike re-run, not just a green `cargo test`.
