# ADR-002: Supported audio formats are mp3, m4a/AAC, FLAC, OGG Vorbis and WAV

Status: accepted, 2026-11-29. Evidence: `docs/spikes/decode-results.md`.

## Context

Format scope decides what the library scanner accepts, what a user is told when a file will not
play, and whether the decoder needs a second engine. The plan dropped opus and 3gp on the assumption
that Symphonia 0.6.1 has no opus codec, no AMR codec, and no 3gp container extension.

## Decision

Support exactly: **mp3, m4a (ISO base-media: mp4/m4a/m4p/m4b/m4r/m4v/mov) carrying AAC, FLAC, OGG
Vorbis, WAV**. Everything else is refused at scan time with a stated reason rather than accepted and
then failing during playback.

Measured: `tone.opus` is rejected by the decoder (`unsupported audio codec: Opus`), and a 3gp file
carrying AMR is rejected by the demuxer (`no audio track`).

## Correction to the earlier assumption

The plan's 3gp reasoning was half right and half wrong, and the measurement settled it: **a 3gp
container with an AAC payload demuxes and decodes fine** — Symphonia matches it as ISO base media and
reports it as AAC. What is missing is the AMR codec, which is what 3gp files usually carry. So the
gap is a codec gap, not a container gap. 3gp stays out because the same extension can hold either
payload, and a format that works or fails depending on what is inside the file is not a support
promise the app can make.

## Alternatives rejected

- **Add opus via a second crate** (`symphonia-adapter-libopus` or `libopus` bindings). Rejected for
  now: it adds a codec dependency and a second decode path for one format. Recorded in Deferred with
  the upgrade path named, so adding it later is a decision, not an accident.
- **Accept 3gp/AMR.** Rejected: no pure-Rust AMR decoder in the chosen stack.
- **Silently skip unsupported files.** Rejected: the library scan must record them so the UI can say
  why a folder shows fewer tracks than the file count.

## Consequences

- The scanner needs an explicit "unsupported format" outcome in `crates/core`, and a UI surface for it.
- Adding opus later is additive: one decoder feature plus a scan-time allowance, no schema change.
- `m4p` (FairPlay DRM) is inside the accepted container list but is not playable; expect it to fail
  at decode and handle it as an error, not as a supported format.
