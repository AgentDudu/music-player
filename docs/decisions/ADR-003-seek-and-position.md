# ADR-003: Seek by decoded-sample position; forward-decode to the target for MP3

Status: accepted, 2026-11-29. Evidence: `docs/spikes/decode-results.md`.

## Context

The decode spike measured what Symphonia 0.6.1 actually delivers after `SeekMode::Accurate` on a
synthetic 4 s tone:

- FLAC, WAV, OGG Vorbis: post-seek audio is bit-identical to sequential decode (landing 2-38 ms
  before the request).
- AAC in m4a: the **first** buffer after the seek is wrong, every later buffer is identical.
- MP3: **every** buffer after the seek is wrong — diff ~0.090 against a full-track peak of 0.091, and
  no time shift up to +/-0.5 s makes it match. The output is audible but corrupted, not silent and
  not merely displaced.
- Calling `decoder.reset()` after a seek, which is what rodio and librespot do, turns MP3 post-seek
  output into exact digital silence at every position.
- The container's reported landing position can disagree with the first packet actually delivered by
  ~23 ms (measured on Vorbis), so `SeekedTo.actual_ts` is not a playback clock.

## Decision

`crates/playback` owns position, not the demuxer:

1. **Track position is a count of decoded samples**, advanced from the audio buffers actually handed
   to the output device. `SeekedTo.actual_ts` and container timestamps are used for seeking requests
   and duration display, never as the running position.
2. **MP3 seeks forward-decode.** Seek to the last anchor at or before the target, then decode and
   discard until the target timestamp, discarding the partial frame. Cost measured in release:
   3 s of MP3 in 1-2 ms, i.e. ~150-300 ms to reach any point in a 5 minute track. Format-flagged, not
   global: FLAC/WAV/OGG use the direct seek result.
3. **Never call `decoder.reset()` between seeks inside one track.** The spike shows it destroys MP3
   output. Decoder state is dropped only when the track changes or the reader is re-opened.
4. **Discard the first buffer after a seek** for AAC (and for Vorbis when the reader was already
   playing). The first buffer after a seek is a partial frame in both cases.
5. If a seek lands after the requested timestamp, clamp: forward-decode from the previous anchor
   instead of trimming the delivered buffer. Symphonia #261 says this can happen.

## Alternatives rejected

- **Trust in-place seek for every format.** Measured failure on MP3; upstream Symphonia #274
  (open) reports the same audible noise.
- **Reset the decoder on seek** (rodio, librespot). Measured digital silence on MP3.
- **Coarse seek for MP3 only.** Untested with a warm decoder, and Symphonia #563 (open) is a
  divide-by-zero in `preseek_coarse` on a degenerate MP3. Not chosen; re-test before relying on it.
- **Cross-fade the first post-seek buffer** instead of discarding it. A real option for gapless
  seeking, but it hides the underlying position error rather than fixing it. Deferred until the
  output spike measures whether the audible artifact is actually a click.

## Consequences

- The playback engine needs a per-format `seek_reliable` flag. It is behavior-bearing data, so it
  belongs in one table in `crates/playback` with this ADR as its justification.
- Seeking in MP3 is not O(1). The UI must not present a progress bar as sample-accurate for MP3
  during a seek.
- This is the part of the audio stack most likely to change if upstream fixes #274, so the flag and
  the spike must stay re-runnable.
