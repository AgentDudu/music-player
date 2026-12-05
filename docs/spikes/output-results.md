# Output Spike Results

Throwaway code: `spikes/output/` (`output-spike` binary). Measured 2026-12-06 against `cpal` 0.18.2,
Windows (WASAPI host), device "Speakers (Realtek High Definition Audio)" running at 192000 Hz stereo.

## How to reproduce

```sh
cargo run --release --manifest-path spikes/output/Cargo.toml --bin output-spike -- auto   # scripted
cargo run --release --manifest-path spikes/output/Cargo.toml --bin output-spike           # interactive
```

The spike generates a 440 Hz stereo sine at peak 0.088 in the stream callback. No real audio files.

## Results

| Check | Result |
|---|---|
| Open default output device, build stream, play | Works. Streams come back paused; `play()` starts the callback. |
| Callback sample format | Dispatched on the device's format; this device negotiated F32 at 192 kHz. The tone generator must use the device's actual rate — a hardcoded 44.1 kHz phase increment on a 192 kHz device plays ~4.35x too high. |
| Pause (`Stream::pause`) | Consumed **0 frames** over 1.5 s. Native pause stops the data callback entirely; no sample-drain accounting needed. |
| Resume after pause | `play()` restarts without error; audible continuation. |
| Volume | Gain applied in the callback via an atomic; `v 0.3` audibly dropped level mid-playback with no glitch reported. |
| Device change mid-playback | Changing/disabling the default device fired the error callback: "The stream configuration is no longer valid and must be rebuilt." (twice). **No crash, no panic.** |
| Recovery after device change | `r` (drop stream, reopen default, rebuild, play) succeeded on the new default and resumed audio. Verified by hand 2026-12-06. |

## Findings that shape the playback crate

1. **cpal has no hot-plug notification.** Device changes surface only as stream errors. The playback
   crate must treat a stream error as "device gone" and rebuild on the current default, which is
   exactly what the interactive `r` command does.
2. **Pause is free.** Native `pause()` halts the callback; position tracking stays a simple count of
   samples handed to the device, consistent with ADR-003.
3. **cpal 0.18 API notes** (differ from older docs): `StreamConfig.sample_rate` is a plain `u32`;
   `Device::description()` returns a `DeviceDescription` (use `.name()`); `Device::id()` returns
   `Result<DeviceId, Error>`; `build_output_stream` takes callbacks by value.
4. **Devices can run at unusual rates.** This machine's default output is 192 kHz. Any resampler
   target must come from the negotiated device config, never a constant.

## Not verified

- Behavior when the device disappears entirely (no fallback default) — rebuild would fail; the crate
  needs a retry/backoff policy, untested here.
- Exclusive-mode devices and sample-rate changes made while paused.
- Click artifacts at pause/resume on other hardware (judged clean by ear on this machine only).
