#!/usr/bin/env bash
# Synthetic fixtures only: ffmpeg-generated tones. Never a real music library, never committed.
set -euo pipefail

out="${1:-scratch/fixtures}"
mkdir -p "$out"
tone="sine=frequency=440:duration=4"

ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$tone" -ar 44100 -ac 2 "$out/tone.wav"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$tone" -ar 44100 -ac 2 "$out/tone.flac"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$tone" -ar 44100 -ac 2 -c:a libvorbis "$out/tone.ogg"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$tone" -ar 44100 -ac 2 -c:a libmp3lame -q:a 4 "$out/tone.mp3"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$tone" -ar 44100 -ac 2 -c:a aac -f mp4 "$out/tone.m4a"

# Out-of-scope formats, generated to record why they are out.
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$tone" -ar 48000 -ac 2 -c:a libopus -f ogg "$out/tone.opus" || echo "opus fixture skipped: no libopus in this ffmpeg build"
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "$tone" -ar 44100 -ac 1 -c:a aac -f 3gp "$out/tone.3gp" || echo "3gp fixture skipped: no 3gp muxer in this ffmpeg build"
# The 3gp question is really about the audio codec, so test the codec the container usually carries.
ffmpeg -hide_banner -loglevel error -y -f lavfi -i "sine=frequency=440:duration=4" -ar 8000 -ac 1 -c:a libopencore_amrnb -f 3gp "$out/tone-amr.3gp" || echo "amr fixture skipped: no AMR encoder in this ffmpeg build"

ls -l "$out"
