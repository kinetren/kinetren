#!/usr/bin/env bash
# Generation of test fixtures (conformance test 10, golden test 11).
# Deterministic: fixed ffmpeg generators, no time/randomness.
# The write is atomic (tmp + mv) — a parallel reader will not see an unfinished file. Runs meet: a
# full test run starts one per test process, and on a fresh tree each finds the fixtures missing.
# So one generates and the rest wait, and a temp name is its run's own (t1670): on a shared one a
# run moved another's half-written file into place, then failed on its own `mv`.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p out

if [ -z "${KT_GEN_LOCKED:-}" ] && command -v flock > /dev/null; then
    exec env KT_GEN_LOCKED=1 flock out/.gen.lock bash "$(basename "$0")" "$@"
fi

gen() { # gen <target> <ffmpeg args...>
    local target="$1"; shift
    [ -f "out/$target" ] && return 0
    ffmpeg -v error -y "$@" "out/.tmp.$$.$target"
    mv "out/.tmp.$$.$target" "out/$target"
}

# 2 s of a 440 Hz sine, 44.1k mono AAC (a check of resampling and the lossy anchor)
gen sine44k_mono.m4a -f lavfi -i "sine=frequency=440:sample_rate=44100:duration=2" \
    -c:a aac -b:a 128k -f mp4

# 2 s of a 440 Hz sine, 48k stereo FLAC (lossless: sample accuracy is checked exactly)
gen sine48k_stereo.flac -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=2" \
    -af "pan=stereo|c0=c0|c1=c0" -c:a flac -f flac

# 2 s testsrc 30 fps H.264 (MT decoder, backward seek)
gen testsrc_h264.mp4 -f lavfi -i "testsrc=size=320x180:rate=30:duration=2" \
    -c:v libx264 -preset veryfast -g 15 -pix_fmt yuv420p -f mp4

# A timecode in the muxer's tmcd track (multicam-convenience 2.1): NDF at 25
gen testsrc_tc_25.mp4 -f lavfi -i "testsrc=size=320x180:rate=25:duration=1" \
    -c:v libx264 -preset veryfast -g 12 -pix_fmt yuv420p -timecode 01:20:30:12 -f mp4

# A DROP-FRAME timecode at 30000/1001 (the ';'): the skipped frames are added
# back on read, the answer is the continuous frame index of the file's grid
gen testsrc_tc_df.mov -f lavfi -i "testsrc=size=320x180:rate=30000/1001:duration=1" \
    -c:v libx264 -preset veryfast -g 15 -pix_fmt yuv420p -r 30000/1001 -timecode "01:20:30;12" -f mov

# 2 s testsrc 25 fps H.264 (item 14 round 14: the fps of the source ≠ the fps of the project —
# only on such a fixture is the difference between floor/ceil in frame sampling visible;
# at 30 fps both branches degenerate into the same frame)
gen testsrc_25fps.mp4 -f lavfi -i "testsrc=size=320x180:rate=25:duration=2" \
    -c:v libx264 -preset veryfast -g 13 -pix_fmt yuv420p -f mp4

# 12 s testsrc 30 fps H.264, a keyframe a second (export-throughput t1453/t1454: a jump forward
# past the decoder's look-ahead must seek, not decode every picture in between)
gen testsrc_12s.mp4 -f lavfi -i "testsrc=size=320x180:rate=30:duration=12" \
    -c:v libx264 -preset veryfast -g 30 -pix_fmt yuv420p -f mp4

# render-speed-no-card (t1760-t1762): the same 12 s as VP9 with sound and as an MP4 with its index
# at the head. A test cuts a copy in half, so the header promises more than the file holds.
gen testsrc_12s.webm -f lavfi -i "testsrc=size=320x180:rate=30:duration=12" \
    -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=12" \
    -c:v libvpx-vp9 -cpu-used 8 -g 30 -c:a libopus -b:a 64k -f webm
gen testsrc_12s_head.mp4 -f lavfi -i "testsrc=size=320x180:rate=30:duration=12" \
    -c:v libx264 -preset veryfast -g 30 -pix_fmt yuv420p -movflags +faststart -f mp4

# 2 s testsrc VP9 (threads=1 path)
gen testsrc_vp9.webm -f lavfi -i "testsrc=size=320x180:rate=30:duration=2" \
    -c:v libvpx-vp9 -cpu-used 8 -g 15 -f webm

# R.67 (t796): a SINGLE PICTURE — JPEG and PNG with alpha. Stills were not
# covered by any fixture: “static pictures are not displayed at all, there is
# an eternal Loading...” (the owner). Deterministic lavfi generators.
gen still.jpg -f lavfi -i "testsrc=size=320x180:rate=1:duration=1" -frames:v 1 -q:v 3 -f image2
gen still_alpha.png -f lavfi -i "color=c=red@0.5:size=320x180:rate=1:duration=1,format=rgba" \
    -frames:v 1 -f image2

# still-image-frame-rule (t936/t937): a SQUARE still and a square one-second video of the SAME
# lavfi pattern on a 320×180 canvas — under fit a still and a video must place alike; with the
# 320×180 stills above fit equals stretch, and the defect (a still stretched under every rule)
# could not show. 176, not 180: a video decoded at a width that is not a multiple of 8 comes
# with its last columns unwritten (a decoder defect of its own, outside this change).
gen still_square.png -f lavfi -i "testsrc=size=176x176:rate=1:duration=1" -frames:v 1 -f image2
gen square.mp4 -f lavfi -i "testsrc=size=176x176:rate=30:duration=1" \
    -c:v libx264 -preset veryfast -g 15 -pix_fmt yuv420p -f mp4

# R.62 (t711): the SAME pixels 640×480, a DIFFERENT SAR (1:1 and 2:1) — a 4:3 view
# against 8:3; decoded frames at equal Quality must match byte for byte,
# the difference lives only in MediaInfo.sar. One encoder pass for both
# files is impossible (SAR is written into the SPS), therefore — identical deterministic
# generators and identical x264 parameters.
gen testsrc_sar11.mp4 -f lavfi -i "testsrc=size=640x480:rate=25:duration=1" \
    -vf "setsar=1/1" -c:v libx264 -preset veryfast -g 25 -pix_fmt yuv420p -f mp4
gen testsrc_sar21.mp4 -f lavfi -i "testsrc=size=640x480:rate=25:duration=1" \
    -vf "setsar=2/1" -c:v libx264 -preset veryfast -g 25 -pix_fmt yuv420p -f mp4

# source-colour-matrix (t2892): one colour patch #C03020 converted to YUV with BT.709 limited.
# Tagged at HD and at SD (the tag beats the size), and untagged at HD (the rule: HD → BT.709).
# Read as BT.601, the patch comes back 12–14 levels off in red and green.
for f in "colour709_tagged_hd.mp4 1280x720 1" "colour709_tagged_sd.mp4 320x180 1" \
         "colour709_untagged_hd.mp4 1280x720 0"; do
    set -- $f
    tags=()
    [ "$3" = 1 ] && tags=(-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv)
    gen "$1" -f lavfi -i "color=c=0xC03020:size=$2:rate=10:duration=0.3,format=rgb24" \
        -vf "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p" \
        -c:v libx264 -preset veryfast -crf 4 "${tags[@]}" -f mp4
done

# hdr-sources-to-sdr (t3800–t3807): 10-bit patches of known light, HEVC LOSSLESS, so a decode is the codes
# below whatever the encoder's version. Four frames at 10 a second, 32 pixels a patch.
if [ ! -f out/hdr_pq_box.mp4 ]; then
    python3 - "out/.tmp.$$" <<'PY'
import struct, sys
tmp = sys.argv[1]

def pq(nits):
    y = (nits / 10000) ** (2610 / 16384)
    return ((3424 / 4096 + 2413 / 128 * y) / (1 + 2392 / 128 * y)) ** (2523 / 32)

def write(name, columns, height=64):
    """A picture of limited-range 10-bit (Y, Cb, Cr) columns, 4:2:0, four times."""
    plane = lambda row, rows: struct.pack("<%dH" % len(row), *row) * rows
    y = plane([c[0] for c in columns], height)
    cb = plane([c[1] for c in columns[::2]], height // 2)
    cr = plane([c[2] for c in columns[::2]], height // 2)
    with open(f"{tmp}.{name}.yuv", "wb") as f:
        f.write((y + cb + cr) * 4)

def ycc(rgb, kr, kb):
    r, g, b = rgb
    y = kr * r + (1 - kr - kb) * g + kb * b
    q = lambda v: int(v + 0.5)
    return (q(64 + 876 * y), q(512 + 896 * (b - y) / (2 * (1 - kb))), q(512 + 896 * (r - y) / (2 * (1 - kr))))

patches = lambda cs: [c for c in cs for _ in range(32)]
grey = lambda v: (int(64 + 876 * v + 0.5), 512, 512)
write("pq", patches([grey(pq(n)) for n in (1, 10, 26, 50, 100, 203, 400, 1000)]))
write("hlg", patches([grey(v) for v in (0.38, 0.5, 0.75, 1.0)]))
write("ramp", [(c, 512, 512) for c in range(64, 64 + round(876 * pq(1000)) + 1) for _ in range(2)][:1312], 16)
colours = [(0.25,) * 3, (0.5,) * 3, (0.75,) * 3, (1, 1, 1), (1, 0, 0), (0, 1, 0), (0, 0, 1), (0.9, 0.6, 0.1)]
write("bt2020", patches([ycc(c, 0.2627, 0.0593) for c in colours]))
write("bt709", patches([ycc(c, 0.2126, 0.0722) for c in colours]))
write("bt601", patches([ycc(c, 0.299, 0.114) for c in colours]))
PY
    # name, source, size, transfer, primaries, matrix, x265's own
    hdr() {
        ffmpeg -v error -y -f rawvideo -pix_fmt yuv420p10le -s "$3" -r 10 -i "out/.tmp.$$.$2.yuv" \
            -color_range tv -color_trc "$4" -color_primaries "$5" -colorspace "$6" \
            -c:v libx265 -preset ultrafast -x265-params "log-level=none:lossless=1:keyint=2:min-keyint=2:bframes=0:repeat-headers=1$7" \
            -f "${8:-mp4}" "out/.tmp.$$.$1"
    }
    disp=':master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(40000000,50)'
    pq="smpte2084 bt2020 bt2020nc"
    hdr hdr_pq_cll.mp4 pq 256x64 $pq "$disp:max-cll=4000,400"
    hdr hdr_pq_disp.mp4 pq 256x64 $pq "$disp"
    hdr hdr_pq.mp4 pq 256x64 $pq ""
    hdr hdr_pq_a.hevc pq 256x64 $pq "" hevc
    hdr hdr_pq_b.hevc pq 256x64 $pq ":max-cll=4000,400" hevc
    cat "out/.tmp.$$.hdr_pq_a.hevc" "out/.tmp.$$.hdr_pq_b.hevc" >"out/.tmp.$$.ab.hevc"
    ffmpeg -v error -y -f hevc -r 10 -i "out/.tmp.$$.ab.hevc" -c copy -f mp4 "out/.tmp.$$.hdr_pq_late.mp4"
    hdr hdr_ramp.mp4 ramp 1312x16 $pq ""
    hdr hdr_hlg.mp4 hlg 128x64 arib-std-b67 bt2020 bt2020nc ""
    hdr hdr_bt2020.mp4 bt2020 256x64 bt2020-10 bt2020 bt2020nc ""
    hdr hdr_p3.mp4 bt709 256x64 bt709 smpte432 bt709 ""
    hdr hdr_sdr709.mp4 bt709 256x64 bt709 bt709 bt709 ""
    hdr hdr_sdr601.mp4 bt601 256x64 smpte170m smpte170m smpte170m ""
    hdr hdr_hlg_tagless.mp4 hlg 128x64 unknown unknown unknown ""
    for f in hdr_pq_cll hdr_pq_disp hdr_pq hdr_pq_late hdr_ramp hdr_hlg hdr_bt2020 hdr_p3 hdr_sdr709 hdr_sdr601 hdr_hlg_tagless; do
        mv "out/.tmp.$$.$f.mp4" "out/$f.mp4"
    done
    # the light level in the container alone (the `clli` box of the sample entry)
    cp out/hdr_pq.mp4 "out/.tmp.$$.box.mp4"
    python3 - "out/.tmp.$$.box.mp4" <<'PY'
import struct, sys
d = bytearray(open(sys.argv[1], "rb").read())

def boxes(a, b):
    while a + 8 <= b:
        n = struct.unpack_from(">I", d, a)[0]
        yield a, n, bytes(d[a + 4:a + 8])
        a += n

path, (a, b) = [], (0, len(d))
for kind, head in ((b"moov", 8), (b"trak", 8), (b"mdia", 8), (b"minf", 8), (b"stbl", 8), (b"stsd", 16), (b"hev1", 0)):
    at, n, _ = next(x for x in boxes(a, b) if x[2] == kind)
    path.append(at)
    a, b = at + head, at + n
d[b:b] = struct.pack(">I4sHH", 12, b"clli", 4000, 400)
for at in path:
    struct.pack_into(">I", d, at, struct.unpack_from(">I", d, at)[0] + 12)
open(sys.argv[1], "wb").write(d)
PY
    mv "out/.tmp.$$.box.mp4" out/hdr_pq_box.mp4
    rm -f "out/.tmp.$$".*.yuv "out/.tmp.$$".*.hevc
fi

# 2 s muxed A/V (h264 + aac 48k stereo)
gen muxed_av.mp4 \
    -f lavfi -i "testsrc=size=320x180:rate=30:duration=2" \
    -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=2" \
    -af "pan=stereo|c0=c0|c1=c0" \
    -c:v libx264 -preset veryfast -g 15 -pix_fmt yuv420p -c:a aac -shortest -f mp4

# 2 s 330 Hz sine ogg/vorbis + COVER ART through METADATA_BLOCK_PICTURE
# (as in real files). A regression of item 26: libavformat exposes the cover
# as a separate attached_pic stream; a foreign stream_index on the lazy
# ogg demuxer hit av_assert0 (stream_index < ogg->nstreams) → abort.
if [ ! -f out/cover_art.ogg ]; then
    ffmpeg -v error -y -f lavfi -i "testsrc=size=64x64:rate=1:duration=1" \
        -frames:v 1 -q:v 5 out/.tmp.$$.cover.jpg
    ffmpeg -v error -y -f lavfi -i "sine=frequency=330:sample_rate=48000:duration=2" \
        -c:a libvorbis -f ogg out/.tmp.$$.plain.ogg
    python3 - "out/.tmp.$$" <<'PY'
import base64, struct, sys
tmp = sys.argv[1]
jpg = open(tmp + '.cover.jpg','rb').read()
mime = b'image/jpeg'
# FLAC METADATA_BLOCK_PICTURE: type=3 (front cover), BE fields
blk = struct.pack('>I', 3)
blk += struct.pack('>I', len(mime)) + mime
blk += struct.pack('>I', 0)                     # the description is empty
blk += struct.pack('>IIII', 64, 64, 24, 0)      # w, h, depth, colors
blk += struct.pack('>I', len(jpg)) + jpg
open(tmp + '.mbp.txt','w').write(base64.b64encode(blk).decode())
PY
    ffmpeg -v error -y -i out/.tmp.$$.plain.ogg -c copy \
        -metadata METADATA_BLOCK_PICTURE="$(cat out/.tmp.$$.mbp.txt)" \
        -f ogg out/.tmp.$$.cover_art.ogg
    rm -f out/.tmp.$$.cover.jpg out/.tmp.$$.plain.ogg out/.tmp.$$.mbp.txt
    mv out/.tmp.$$.cover_art.ogg out/cover_art.ogg
fi

echo ok
