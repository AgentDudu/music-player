# ADR-004: Output stack is cpal with error-driven device recovery

Status: accepted, 2026-12-06. Evidence: `docs/spikes/output-results.md`.

## Context

The output spike measured cpal 0.18.2 on Windows (WASAPI) against the machine's real default
device, which negotiates 192 kHz stereo:

- Streams are built paused; `play()` starts, `pause()` halts the data callback entirely
  (0 frames consumed over 1.5 s of pause).
- A device change or disable mid-playback does not crash: the error callback reports "The stream
  configuration is no longer valid and must be rebuilt", and rebuilding the stream on the current
  default device resumes playback.
- cpal exposes no hot-plug or default-device-changed notification; stream errors are the only signal.
- The device's sample rate and format must be read from the negotiated config; this machine runs
  192 kHz, far from any constant a player might assume.

## Decision

1. **cpal is the output library** for `crates/playback`. It is a thin, safe wrapper over WASAPI with
   the control the playback engine needs: raw callbacks, native pause, and explicit stream lifetime.
2. **Device recovery is error-driven.** A stream error means "device gone": drop the stream, rebuild
   on `host.default_output_device()`, resume. No polling for device changes, because cpal has no
   change API to poll. Rebuild failure (no default device) retries with backoff and parks playback
   rather than spinning.
3. **The resampler targets the negotiated device config** — sample rate, channels, and format come
   from `default_output_config()`, never constants.
4. **Volume is a gain factor applied in the data callback**, not a device-level API. This keeps
   volume deterministic across devices and testable without hardware.
5. **Pause uses native `Stream::pause()`.** Position stays a count of samples handed to the device
   (ADR-003), so pause needs no extra bookkeeping.

## Alternatives rejected

- **rodio** (the plan's other candidate). A playback loop on top of cpal; hides the stream
  lifetime and error surface this ADR depends on, and pulls in its own decoder graph we would not
  use (ADR-001 already chose Symphonia). More abstraction, less control, no measured benefit.
- **Poll `host.default_output_device()` on a timer for hot-plug.** Works, but reacts late, wastes a
  thread, and duplicates what the error callback reports instantly. Revisit only if the error
  callback proves unreliable on another platform.
- **Device-level volume via Windows APIs.** Platform-specific, inconsistent across devices, and
  untestable without audio hardware.

## Consequences

- `crates/playback` must implement the rebuild-on-error path before any release; it is the only
  defense against unplugged headphones.
- The engine cannot assume 44.1/48 kHz. Tests need synthetic device configs, not real hardware.
- Not verified: total device loss with no fallback default, exclusive-mode devices, and rate changes
  while paused. These stay open until the playback crate's own tests cover them.
