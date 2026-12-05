//! Why does the mp3 path return digital silence after a seek? Tests the variants that could
//! explain it: reset vs fresh decoder, accurate vs coarse mode, and what the reader reports on the
//! packets that follow a seek (pts, frames, trims).

use std::fs::File;
use std::num::NonZero;
use std::path::Path;

use symphonia::core::codecs::CodecParameters;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Time, TimeBase, Timestamp};

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "scratch/fixtures".to_string());
    let name = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "tone.mp3".to_string());
    let target_ms: i64 = std::env::args()
        .nth(3)
        .unwrap_or_else(|| "1000".to_string())
        .parse()
        .unwrap();
    let path = Path::new(&dir).join(&name);

    for (label, mode, fresh_decoder, do_reset) in [
        ("accurate + reset", SeekMode::Accurate, false, true),
        ("accurate + fresh decoder", SeekMode::Accurate, true, false),
        ("accurate + no reset", SeekMode::Accurate, false, false),
        ("coarse + reset", SeekMode::Coarse, false, true),
        ("coarse + fresh decoder", SeekMode::Coarse, true, false),
    ] {
        match probe(&path, target_ms, mode, fresh_decoder, do_reset) {
            Ok(rows) => {
                println!("{label:26} {}", rows.join(" | "));
            }
            Err(e) => println!("{label:26} error: {e}"),
        }
    }
}

fn probe(
    path: &Path,
    target_ms: i64,
    mode: SeekMode,
    fresh_decoder: bool,
    do_reset: bool,
) -> Result<Vec<String>, String> {
    let mut opened = open(path)?;
    let params = opened
        .params
        .audio()
        .cloned()
        .ok_or("no audio params".to_string())?;

    // Warm the decoder with the first packet, like a player that was already playing.
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &Default::default())
        .map_err(|e| e.to_string())?;
    let mut buf: Vec<f32> = Vec::new();
    let warm = opened
        .format
        .next_packet()
        .map_err(|e| e.to_string())?
        .ok_or("no packets".to_string())?;
    let warm_audio = decoder.decode(&warm).map_err(|e| e.to_string())?;
    buf.resize(warm_audio.samples_interleaved(), 0.0);
    warm_audio.copy_to_slice_interleaved(&mut buf);
    let pre_seek_peak = peak(&buf);

    let seeked = opened
        .format
        .seek(
            mode,
            SeekTo::Time {
                time: Time::from_millis(target_ms),
                track_id: None,
            },
        )
        .map_err(|e| e.to_string())?;

    if do_reset {
        decoder.reset();
    }
    if fresh_decoder {
        decoder = symphonia::default::get_codecs()
            .make_audio_decoder(&params, &Default::default())
            .map_err(|e| e.to_string())?;
    }

    let mut rows = vec![format!(
        "seek landed {:.3}s",
        seconds(seeked.actual_ts, opened.time_base)
    )];
    let mut samples = 0usize;
    let mut packets = 0usize;
    while samples < 4608 && packets < 12 {
        let Ok(Some(packet)) = opened.format.next_packet() else {
            break;
        };
        packets += 1;
        let audio = decoder.decode(&packet).map_err(|e| e.to_string())?;
        buf.resize(audio.samples_interleaved(), 0.0);
        audio.copy_to_slice_interleaved(&mut buf);
        samples += buf.len();
        rows.push(format!(
            "pts{} {:.3}s frames{} trims {}..{} peak{:.4}",
            packet.pts.get(),
            seconds(packet.pts, opened.time_base),
            audio.frames(),
            packet.trim_start.get(),
            packet.trim_end.get(),
            peak(&buf),
        ));
    }
    rows.push(format!("(pre-seek peak {:.4})", pre_seek_peak));
    Ok(rows)
}

fn open(path: &Path) -> Result<Opened, String> {
    let src = File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(src), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
        hint.with_extension(ext);
    }
    let format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| e.to_string())?;
    let track = format
        .default_track(TrackType::Audio)
        .cloned()
        .ok_or("no audio track".to_string())?;
    let params = track
        .codec_params
        .clone()
        .ok_or("no codec parameters".to_string())?;
    let time_base = track.time_base.unwrap_or_else(|| {
        TimeBase::from_recip(
            NonZero::new(params.audio().and_then(|p| p.sample_rate).unwrap_or(44_100))
                .expect("non-zero"),
        )
    });
    Ok(Opened {
        format,
        params,
        time_base,
    })
}

struct Opened {
    format: Box<dyn FormatReader>,
    params: CodecParameters,
    time_base: TimeBase,
}

fn seconds(ts: Timestamp, base: TimeBase) -> f64 {
    ts.get() as f64 * base.numer.get() as f64 / base.denom.get() as f64
}

fn peak(buf: &[f32]) -> f32 {
    buf.iter().map(|s| s.abs()).fold(0.0f32, f32::max)
}
