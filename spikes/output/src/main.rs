//! Output spike: cpal device open/close, pause/resume, volume, and behavior when the audio
//! device changes mid-playback. Runs a 440 Hz stereo sine generated in the stream callback.
//!
//! Modes:
//!   output-spike          interactive: stdin commands p (pause/play), v <0..1> (volume),
//!                         d (list devices), r (recreate stream), q (quit)
//!   output-spike auto     scripted: play 2 s, pause 1.5 s, resume 2 s at volume 0.3, then quit
//!
//! Device-change test: during a run, change the default output device or disable it in the OS
//! sound settings. The spike must notice via the error callback, recreate the stream on the new
//! default, and keep playing. Nothing here should crash.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

const FREQ: f32 = 440.0;
const AMPLITUDE: f32 = 0.1;

struct Player {
    phase: Mutex<f64>,
    gain_bits: AtomicU32,
    frames_out: AtomicU32,
    stream_error: AtomicBool,
    rate_bits: AtomicU32,
}

impl Player {
    fn set_gain(&self, gain: f32) {
        self.gain_bits.store(gain.to_bits(), Ordering::Relaxed);
    }

    fn set_rate(&self, rate: f32) {
        self.rate_bits.store(rate.to_bits(), Ordering::Relaxed);
    }

    fn fill<T: cpal::Sample + cpal::FromSample<f32>>(&self, data: &mut [T]) {
        let gain = f32::from_bits(self.gain_bits.load(Ordering::Relaxed));
        let rate = f64::from(f32::from_bits(self.rate_bits.load(Ordering::Relaxed)));
        let mut phase = self.phase.lock().unwrap();
        for s in data.iter_mut() {
            let value = (*phase * FREQ as f64 / rate).sin() as f32 * AMPLITUDE * gain;
            *phase += 1.0;
            *s = T::from_sample(value);
        }
        drop(phase);
        self.frames_out
            .fetch_add(data.len() as u32, Ordering::Relaxed);
    }
}

fn build_stream(player: &Arc<Player>, device: &cpal::Device) -> Result<cpal::Stream, String> {
    use cpal::SampleFormat;
    let supported = device
        .default_output_config()
        .map_err(|e| format!("default output config: {e}"))?;
    let config = supported.config();
    let name = device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "?".into());
    player.set_rate(config.sample_rate as f32);
    println!("stream: {name} @ {} Hz", config.sample_rate);
    let player_for_err = player.clone();
    let err_cb = move |err| {
        eprintln!("[stream error] {err} — device invalidation is expected here");
        player_for_err.stream_error.store(true, Ordering::Relaxed);
    };
    let stream = match supported.sample_format() {
        SampleFormat::F32 => {
            let p = player.clone();
            device.build_output_stream(config, move |d: &mut [f32], _| p.fill(d), err_cb, None)
        }
        SampleFormat::I16 => {
            let p = player.clone();
            device.build_output_stream(config, move |d: &mut [i16], _| p.fill(d), err_cb, None)
        }
        SampleFormat::U16 => {
            let p = player.clone();
            device.build_output_stream(config, move |d: &mut [u16], _| p.fill(d), err_cb, None)
        }
        other => return Err(format!("unsupported sample format {other}")),
    }
    .map_err(|e| format!("build stream on {name}: {e}"))?;
    Ok(stream)
}

/// Open the current default output device and build a stream, retrying once after 500 ms.
/// Returns the stream and the device name it was built on.
fn open_default(player: &Arc<Player>) -> Result<(cpal::Stream, String), String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("no default output device".to_string())?;
    let name = device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "?".into());
    let mut last_err = String::new();
    for attempt in 0..2 {
        match build_stream(player, &device) {
            Ok(stream) => return Ok((stream, name)),
            Err(e) => {
                last_err = e;
                if attempt == 0 {
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        }
    }
    Err(last_err)
}

fn list_devices() {
    let host = cpal::default_host();
    println!("output devices:");
    let default_id = host.default_output_device().and_then(|d| d.id().ok());
    let Ok(devices) = host.output_devices() else {
        println!("  (query failed)");
        return;
    };
    for d in devices {
        let name = d
            .description()
            .map(|desc| desc.name().to_string())
            .unwrap_or_else(|_| "?".into());
        let is_default = default_id
            .as_ref()
            .is_some_and(|id| d.id().ok().as_ref() == Some(id));
        println!("  {}{name}", if is_default { "* " } else { "  " });
    }
}

fn main() {
    let auto = std::env::args().nth(1).as_deref() == Some("auto");
    let player = Arc::new(Player {
        phase: Mutex::new(0.0),
        gain_bits: AtomicU32::new(1.0f32.to_bits()),
        frames_out: AtomicU32::new(0),
        stream_error: AtomicBool::new(false),
        rate_bits: AtomicU32::new(44_100f32.to_bits()),
    });

    let (mut stream, device_name) = match open_default(&player) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("FATAL: {e}");
            std::process::exit(1);
        }
    };
    println!("device: {device_name}");
    stream.play().expect("play");
    println!("playing 440 Hz stereo sine at volume 1.0");

    if auto {
        auto_run(&player, &stream);
        return;
    }

    println!("commands: p=pause/play  v <0..1>=volume  d=list devices  r=recreate  q=quit");
    let mut paused = false;
    let stdin = std::io::stdin();
    let mut line = String::new();
    loop {
        line.clear();
        if stdin.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("q") => break,
            Some("p") => {
                // cpal has no query for stream state, so track it here.
                let now_paused = !paused;
                let result = if now_paused {
                    stream.pause()
                } else {
                    stream.play()
                };
                match result {
                    Ok(()) => {
                        paused = now_paused;
                        println!("{}", if paused { "paused" } else { "resumed" });
                    }
                    Err(e) => println!("toggle failed: {e}"),
                }
            }
            Some("v") => {
                let gain: f32 = parts
                    .next()
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(1.0)
                    .clamp(0.0, 1.0);
                player.set_gain(gain);
                println!("volume {gain}");
            }
            Some("d") => list_devices(),
            Some("r") => {
                // Assigning a fresh stream drops the old one implicitly.
                match open_default(&player) {
                    Ok((s, name)) => {
                        stream = s;
                        stream.play().expect("play");
                        println!("recreated on {name}");
                    }
                    Err(e) => println!("recreate failed: {e}"),
                }
            }
            Some(_) => println!("unknown command"),
            None => {}
        }
    }
}

fn auto_run(player: &Arc<Player>, stream: &cpal::Stream) {
    // Phase 1: play 2 s.
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        if player.stream_error.load(Ordering::Relaxed) {
            println!("t=0.0 ERROR during initial playback — device changed?");
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    println!(
        "t=2.0 played 2 s ({} frames out)",
        player.frames_out.load(Ordering::Relaxed)
    );

    // Phase 2: pause 1.5 s. cpal pause is native, so no samples should be consumed.
    let before = player.frames_out.load(Ordering::Relaxed);
    stream.pause().expect("pause");
    println!("t=2.0 paused");
    std::thread::sleep(Duration::from_millis(1500));
    let during = player.frames_out.load(Ordering::Relaxed);
    println!(
        "t=3.5 pause consumed {} frames (expect ~0; a few hundred is fine, thousands is a bug)",
        during.saturating_sub(before)
    );

    // Phase 3: resume at volume 0.3 for 2 s. The click or absence of one at resume is a human
    // judgment; this only proves the stream survives the pause/resume cycle.
    player.set_gain(0.3);
    stream.play().expect("resume");
    println!("t=3.5 resumed at volume 0.3");
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        if player.stream_error.load(Ordering::Relaxed) {
            println!("t={:.1} ERROR after resume", start.elapsed().as_secs_f32());
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    println!(
        "t=5.5 done ({} frames total). Now rerun without 'auto' and change the default output \
         device mid-play to test the device-change path.",
        player.frames_out.load(Ordering::Relaxed)
    );
}
