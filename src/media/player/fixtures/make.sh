#!/bin/sh
# Regenerates the player test clips, with and without an audio track.
set -e
cd "$(dirname "$0")"
video="-f lavfi -i testsrc2=size=64x64:rate=30:duration=1"
tone="-f lavfi -i sine=frequency=441:sample_rate=44100:duration=1"
h264="-c:v libx264 -profile:v high -preset veryslow -crf 30 -g 10 -bf 2 -pix_fmt yuv420p"
aac="-c:a aac -b:a 24k -ac 1"
exact="-map_metadata -1 -fflags +bitexact -flags:v +bitexact -flags:a +bitexact"
mp4="-movflags +faststart"
ffmpeg -y -loglevel error $video $tone $h264 $aac $exact $mp4 av.mp4
ffmpeg -y -loglevel error $video $h264 $exact $mp4 v.mp4
