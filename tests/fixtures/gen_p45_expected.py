"""Known answers for decoding the compressed formats a sound can be: FLAC (lossless), Ogg Vorbis
and MP3 (lossy), through the media crate's decoder (dawsome_media::decode) and a command-line
render of a project that plays each file.

Expected values come from each source sound's construction and from the files' own structure
(read here by their specs), never from a decoder. The sources: integer PCM WAVs built from
+ - * // and a seeded linear congruential generator alone (no sin), so their bytes are the same
everywhere. A source value q at b bits decodes to q / 2^(b-1), exact in f32.

The rules:
  FLAC     lossless: the decoded frames are the source WAV's, every one: the same rate,
           channels and frame count, and every value bit for bit (the SHA-256 of the values as
           f32 little-endian, interleaved, is the source's)
  Vorbis   no gapless trimming either: the frames every audio packet's decode adds, the
           packets after the first each giving a quarter of its own block and a quarter of the
           one before (the Vorbis I spec's overlap-add; block sizes from the identification
           header, each packet's block from its mode number and the setup header's modes, read
           here from the Ogg pages), which is more than the last page's granule position (the
           frames the encoder was told, "granule_frames", that a gapless decoder would trim
           to). The source's frame i is decoded frame i; its values within "tolerance" there,
           and a decode one frame early or late is off by more than it ("shift_error", the
           least the source itself moves in a frame, worked out here)
  MP3      no gapless trimming: every MPEG frame after the Info frame decodes to 1152 frames, so
           the count is 1152 times the audio frames counted from the frame headers here (the
           Info frame, LAME's tag, holds no audio). The source's frame i is decoded frame
           enc_delay + 529 + i (enc_delay from the LAME tag, 529 every MPEG-1 Layer III
           decoder's own delay); its values within "tolerance" there, and off by more than
           it one frame either side. A project that plays the file plays those frames: its
           clip offsets and markers count them. MPEG-2 the same with 576 frames per MPEG frame
  MP3 with CRC  (lame -p) its Info frame decodes to 1152 frames of silence (576 for MPEG-2) in
           front: 0.1.6's decoder (symphonia 0.5) looked for the tag's zero side information
           from the end of the header, so the two CRC bytes there failed it, and it decoded
           the frame as audio; a release must keep 0.1.6's frames. So when the Info frame's
           protection bit is 0 (a CRC follows the header), the CRC bytes are not both zero and
           the bytes from the CRC to the tag are, the count is 1152 times the frames counted
           plus one, and the source's frame i is decoded frame 1152 + enc_delay + 529 + i
  Vorbis cut  (ffmpeg -ss T -c copy) its audio packets are the last ones of the file it was cut
           from, so it decodes to that file's frames from the first its second packet adds (the
           first only primes the overlap): the source's frame i is decoded frame i - start,
           start the frames the packets before them add there, and the frame count is that
           file's less start. Its granule positions do not count from the cut, so are not read
  refused  FLAC deeper than 24 bits: 0.1.6 refused it and 0.6.1 decodes it to wrong values
           (from frame 8192 on, in the review's 5 s file), so the decoder refuses it, naming the
           depth

The sounds (in p45_formats/):
  FLAC sources  64 silent frames, then 32 frames alternating the largest and the smallest
           code (2^(b-1) - 1, -2^(b-1)), then a triangle (period 50 on the left, 77 on the
           right, peak 3/5 of full scale) plus seeded noise of 1/16 of full scale, clipped to
           the codes, and the last 16 frames the smallest code on the left, the largest on the
           right; 16-bit mono 44.1 kHz (4411 frames), 16-bit stereo 48 kHz (4801), 24-bit mono
           48 kHz (4801), 24-bit stereo 44.1 kHz (4411): each more than one 4096-frame block
  lossy source  16-bit stereo 44.1 kHz, 13337 frames: a parabola sine (a half period of
           4 A x (H - x) / H^2, the sign turning each half) with H = 15 and A = 16000 on the
           left, H = 9 and A = 13000 on the right
  lossy_22k  the lossy source's first 4000 frames at 22.05 kHz, for MPEG-2
  f32_mono_44k  the FLAC sources' signal at 32 bits, mono 44.1 kHz, 600 frames

The encoded files were made once from the sources and are committed; --check holds them to the
SHA-256 below and never encodes:
  flac 1.5.0:  flac --silent -8 --no-padding -o <name>.flac <name>.wav
  ffmpeg n9.1 (libvorbis 1.3.7):  ffmpeg -nostdin -loglevel error -i lossy.wav -map_metadata -1
               -fflags +bitexact -flags:a +bitexact -c:a libvorbis -q:a 10 lossy.ogg
  LAME 4.0:    lame --quiet --cbr -b 320 lossy.wav lossy.mp3
               lame --quiet -p --cbr -b 320 lossy.wav crc.mp3
               lame --quiet -p --cbr -b 160 lossy_22k.wav crc_22k.mp3
  ffmpeg n9.1: ffmpeg -nostdin -loglevel error -i lossy.ogg -fflags +bitexact -c copy
               -page_duration 20000 paged.ogg (pages of 20 ms, so a cut lands inside the file),
               then ffmpeg -nostdin -loglevel error -ss 0.1 -i paged.ogg -fflags +bitexact
               -c copy -page_duration 20000 cut.ogg (paged.ogg is not kept)
  flac 1.5.0:  flac --silent -8 --no-padding -o f32_mono_44k.flac f32_mono_44k.wav

Usage: gen_p45_expected.py [--write DIR | --check DIR]  (DIR: tests/fixtures)
"""

import hashlib, json, os, struct, sys

DIR = "p45_formats"

FLAC = {  # name: (bits, rate, channels, frames, seed)
    "f16_mono_44k": (16, 44100, 1, 4411, 1),
    "f16_stereo_48k": (16, 48000, 2, 4801, 2),
    "f24_mono_48k": (24, 48000, 1, 4801, 3),
    "f24_stereo_44k": (24, 44100, 2, 4411, 4),
}
REFUSED = {"f32_mono_44k": (32, 44100, 1, 600, 5)}  # as FLAC above
LOSSY_RATE, LOSSY_FRAMES = 44100, 13337
LOSSY_22K_RATE, LOSSY_22K_FRAMES = 22050, 4000
LOSSY_SIDES = ((15, 16000), (9, 13000))  # (H, A) left, right
# About 3.5 times the worst error symphonia 0.5.5's decode showed when the files were made
# (Vorbis 0.0087, MP3 0.0111, both at the last frames), and under half of the least one-frame
# move (shift_error, 0.1215), so a decode within it is never one frame off. The MPEG-2 file's
# own: 0.5.5's worst error there was 0.0452 (LAME's -q 0 and no lowpass gave the same), so it
# sits between that and half the shift error.
TOLERANCE = {"vorbis": 0.03, "mp3": 0.04, "mp3_crc": 0.04, "mp3_crc_22k": 0.055,
             "vorbis_cut": 0.03}
DECODER_DELAY = 529

ENCODED = {  # the committed files' SHA-256
    "f16_mono_44k.flac":
        "08d9523c6b12d78aaa02d58edf3a78f420df7f148c318809ab50ae59301751a0",
    "f16_stereo_48k.flac":
        "3e466a758aa427b8845422a0e2b1d7a06b51ef908682d0ee05372cba238c39c0",
    "f24_mono_48k.flac":
        "814316f35d79269246c8010cc5c2c46bf09eb309a498788674c74ba97aa4a597",
    "f24_stereo_44k.flac":
        "da4a4eee807e005a01ba8ae228d8dd3ea2f449e7127a5f17f59e6993ae3c5c92",
    "lossy.ogg":
        "03c466998d2d81bd9d649c4d41aa73ab4654a42c7ce28fd6f4cba31151ffd2ee",
    "lossy.mp3":
        "6f44aa2a51cb14e7e87634a461ebd6276a4ac4085336376dd46eaff35e7c2b80",
    "crc.mp3":
        "a51fe488bbad389c65c0d0ff3c377d47f2952cdeb7c595d5132854f19a93c492",
    "crc_22k.mp3":
        "c3efa921c4a8ed4095f4f5b418e884e6097502b825f333788d6c13cca0d2e95e",
    "cut.ogg":
        "6c1b6ecbcf96080798057382ec6b0bf06acd0f051bfc4682c53ed6da103095fa",
    "f32_mono_44k.flac":
        "feb2f9d6ecbe77b12fbdcbdb1d469b67fa8c352f96170dad76084a49ac4e0928",
}


def lcg(seed):
    x = seed
    while True:
        x = (x * 1103515245 + 12345) % 2 ** 31
        yield x


def flac_source(bits, channels, frames, seed):
    """Frames of integer codes, one list per frame."""
    full = 2 ** (bits - 1)
    noise = lcg(seed)
    out = []
    for k in range(frames):
        frame = []
        for c in range(channels):
            if k < 64:
                v = 0
            elif k < 96:
                v = full - 1 if (k + c) % 2 == 0 else -full
            elif k >= frames - 16:
                v = -full if c == 0 else full - 1
            else:
                period, peak = (50 if c == 0 else 77), full * 3 // 5
                p = k % period
                rise = 4 * peak * p // period
                tri = rise if 4 * p < period else (
                    2 * peak - rise if 4 * p < 3 * period else rise - 4 * peak)
                v = tri + next(noise) % (full // 8) - full // 16
                v = max(-full, min(full - 1, v))
            frame.append(v)
        out.append(frame)
    return out


def parabola(k, h, a):
    x = k % (2 * h)
    sign = 1 if x < h else -1
    x %= h
    return sign * (4 * a * x * (h - x) // (h * h))


def lossy_source():
    return [[parabola(k, h, a) for h, a in LOSSY_SIDES] for k in range(LOSSY_FRAMES)]


def wav_bytes(bits, rate, frames):
    width = bits // 8
    channels = len(frames[0])
    data = b"".join(v.to_bytes(width, "little", signed=True) for f in frames for v in f)
    fmt = struct.pack("<HHIIHH", 1, channels, rate, rate * channels * width, channels * width,
                      bits)
    body = b"WAVE" + b"fmt " + struct.pack("<I", 16) + fmt + b"data" + struct.pack(
        "<I", len(data)) + data
    return b"RIFF" + struct.pack("<I", len(body)) + body


def values_sha(bits, frames):
    """SHA-256 of q / 2^(bits-1) as f32 little-endian, interleaved."""
    scale = 2.0 ** (bits - 1)
    return hashlib.sha256(b"".join(struct.pack("<f", v / scale) for f in frames for v in f)
                          ).hexdigest()


def shift_error(frames):
    """The least, over the two sides, of the largest move of a side's value in one frame: a
    decode one frame early or late is off by at least this somewhere."""
    return min(max(abs(frames[k + 1][c] - frames[k][c]) for k in range(len(frames) - 1))
               for c in range(len(frames[0]))) / 32768


# ---------- Ogg pages, the Vorbis headers (Vorbis I specification, sections 4 and A) ----------
def ogg_packets(data):
    """The packets of a single-stream Ogg file, and its last page's granule position."""
    packets, partial, pos, granule = [], b"", 0, None
    while pos < len(data):
        assert data[pos:pos + 4] == b"OggS", "an Ogg page at %d" % pos
        granule = int.from_bytes(data[pos + 6:pos + 14], "little", signed=True)
        count = data[pos + 26]
        laces = data[pos + 27:pos + 27 + count]
        pos += 27 + count
        for lace in laces:
            partial += data[pos:pos + lace]
            pos += lace
            if lace < 255:
                packets.append(partial)
                partial = b""
    return packets, granule


def bits(packet, start, count):
    """`count` bits of `packet` from bit `start`, least significant first (Vorbis bit order)."""
    return sum(((packet[(start + k) // 8] >> ((start + k) % 8)) & 1) << k for k in range(count))


def vorbis_frames(data):
    """(frames an untrimmed decode gives, the last granule position, the audio packets and
    their block sizes). The setup header ends in
    its modes (blockflag 1 bit, windowtype 16, transformtype 16, mapping 8, each), the 6-bit
    count before them and a framing bit after: found from the end. libvorbis writes two, a
    short block's then a long one's, which is held here rather than guessed between candidates."""
    packets, granule = ogg_packets(data)
    ident, setup = packets[0], packets[2]
    assert ident[:7] == b"\x01vorbis" and setup[:7] == b"\x05vorbis"
    short, long = 1 << (ident[28] & 15), 1 << (ident[28] >> 4)
    framing = max(n for n in range(len(setup) * 8) if bits(setup, n, 1))
    start = framing - 2 * 41
    assert bits(setup, start - 6, 6) == 1, "two modes"
    flags = [bits(setup, start + 41 * j, 1) for j in range(2)]
    assert flags == [0, 1] and all(bits(setup, start + 41 * j + 1, 32) == 0 for j in range(2))
    sizes = []
    for packet in packets[3:]:
        assert bits(packet, 0, 1) == 0, "an audio packet"
        sizes.append(long if flags[bits(packet, 1, 1)] else short)
    frames = sum(a // 4 + b // 4 for a, b in zip(sizes, sizes[1:]))
    return frames, granule, packets[3:], sizes


def vorbis_cut(full, cut):
    """(frames, start) of `cut`, whose audio packets are the last ones of `full`'s: the frames
    its untrimmed decode gives, and the frames `full`'s packets before them add (the cut's
    first packet included: in the cut it only primes the overlap)."""
    whole, _, packets, sizes = vorbis_frames(full)
    frames, _, cut_packets, _ = vorbis_frames(cut)
    first = len(packets) - len(cut_packets)
    assert first > 0 and packets[first:] == cut_packets, "a cut of the file"
    start = sum(a // 4 + b // 4 for a, b in zip(sizes[:first], sizes[1:first + 1]))
    assert start + frames == whole, (start, frames, whole)
    return frames, start


# ---------- MP3 frame headers (ISO/IEC 11172-3, 13818-3), LAME's Info tag ----------
BITRATES = {3: [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320],
            2: [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160]}
RATES = {3: [44100, 48000, 32000], 2: [22050, 24000, 16000]}  # by the version bits


def mp3_frames(data):
    """(audio frames, enc_delay, enc_padding, frames per MPEG frame, silent_info): MPEG-1 or
    MPEG-2 Layer III frames from the first sync, the first one checked for an Info/Xing tag and
    its LAME extension. silent_info: that Info frame decodes to silence (the rule above, "MP3
    with CRC"): its protection bit 0, the two CRC bytes after the header not both zero and the
    bytes from them to the tag all zero."""
    pos = 0
    if data[:3] == b"ID3":
        size = data[6] << 21 | data[7] << 14 | data[8] << 7 | data[9]
        pos = 10 + size
    count, delay, padding, first, silent_info = 0, None, None, True, False
    while pos + 4 <= len(data):
        h = int.from_bytes(data[pos:pos + 4], "big")
        version = (h >> 19) & 3
        assert h >> 21 == 0x7FF and version in (2, 3) and (h >> 17) & 3 == 1, "L3 at %d" % pos
        per_frame = 1152 if version == 3 else 576
        bitrate = BITRATES[version][(h >> 12) & 15] * 1000
        rate = RATES[version][(h >> 10) & 3]
        size = per_frame // 8 * bitrate // rate + ((h >> 9) & 1)
        mono = (h >> 6) & 3 == 3
        side = (17 if mono else 32) if version == 3 else (9 if mono else 17)
        tag = data[pos + 4 + side:pos + 8 + side]
        if first and tag in (b"Info", b"Xing"):
            crc = data[pos + 4:pos + 6]
            silent_info = not (h >> 16) & 1 and crc != b"\0\0" and not any(
                data[pos + 6:pos + 4 + side])
            flags = int.from_bytes(data[pos + 8 + side:pos + 12 + side], "big")
            # flags: 1 frames, 2 bytes, 4 TOC (100 bytes), 8 quality (4 bytes)
            at = pos + 12 + side + (4 if flags & 1 else 0) + (4 if flags & 2 else 0) + (
                100 if flags & 4 else 0) + (4 if flags & 8 else 0)
            lame = data[at:at + 36]
            assert lame[:4] == b"LAME" or lame[:4] == b"Lavc", lame[:9]
            d = data[at + 21:at + 24]
            delay = d[0] << 4 | d[1] >> 4
            padding = (d[1] & 15) << 8 | d[2]
        else:
            count += 1
        first = False
        pos += size
    assert pos == len(data), "trailing bytes"
    return count, delay, padding, per_frame, silent_info


def read(path):
    with open(path, "rb") as f:
        return f.read()


def files():
    made = {}
    for name, (bits, rate, channels, frames, seed) in FLAC.items():
        made["%s/%s.wav" % (DIR, name)] = wav_bytes(bits, rate,
                                                    flac_source(bits, channels, frames, seed))
    made["%s/lossy.wav" % DIR] = wav_bytes(16, LOSSY_RATE, lossy_source())
    made["%s/lossy_22k.wav" % DIR] = wav_bytes(16, LOSSY_22K_RATE,
                                               lossy_source()[:LOSSY_22K_FRAMES])
    for name, (bits, rate, channels, frames, seed) in REFUSED.items():
        made["%s/%s.wav" % (DIR, name)] = wav_bytes(bits, rate,
                                                    flac_source(bits, channels, frames, seed))
    for name in FLAC:
        made["p45_%s.json" % name] = project(FLAC[name][1], name + ".flac")
        made["p45_%s_wav.json" % name] = project(FLAC[name][1], name + ".wav")
    for name in ("lossy.ogg", "lossy.mp3", "lossy.wav"):
        made["p45_%s.json" % name.replace(".", "_")] = project(LOSSY_RATE, name)
    return made


def project(rate, sound):
    """A project at the sound's rate whose one audio clip plays it from tick 0 for one beat
    (96 ticks: 22050 frames at 44.1 kHz, 24000 at 48 kHz, more than any sound here)."""
    doc = {"format_version": 2, "sample_rate": rate, "tempo_mbpm": 120000, "ppq": 96,
           "next_channel_id": 2,
           "channels": [{"id": 1, "name": "Sound", "kind": "audio",
                         "sample": "%s/%s" % (DIR, sound), "volume": 1.0, "pan": 0.0,
                         "mute": False}],
           "patterns": [{"id": 1, "name": "Pattern 1", "length_bars": 1, "notes": []}],
           "playlist": {"next_track_id": 2, "next_clip_id": 2,
                        "tracks": [{"id": 1, "name": "Track 1", "mute": False}],
                        "clips": [{"id": 1, "track": 1, "start": 0, "length": 96,
                                   "kind": "audio", "channel": 1}]}}
    return (json.dumps(doc, separators=(",", ":")) + "\n").encode()


def expected(root):
    sounds = os.path.join(root, DIR)
    answers = {"dir": DIR, "flac": {}, "lossy": {}, "refused": {}}
    for name, (bits, rate, channels, frames, seed) in FLAC.items():
        source = flac_source(bits, channels, frames, seed)
        answers["flac"][name] = {
            "file": name + ".flac", "source": name + ".wav", "bits": bits, "rate": rate,
            "channels": channels, "frames": frames, "values_sha256": values_sha(bits, source)}
    for kind, file, source, rate, count in (
            ("vorbis", "lossy.ogg", "lossy.wav", LOSSY_RATE, LOSSY_FRAMES),
            ("mp3", "lossy.mp3", "lossy.wav", LOSSY_RATE, LOSSY_FRAMES),
            ("mp3_crc", "crc.mp3", "lossy.wav", LOSSY_RATE, LOSSY_FRAMES),
            ("mp3_crc_22k", "crc_22k.mp3", "lossy_22k.wav", LOSSY_22K_RATE, LOSSY_22K_FRAMES),
            ("vorbis_cut", "cut.ogg", "lossy.wav", LOSSY_RATE, LOSSY_FRAMES)):
        shift = shift_error(lossy_source()[:count])
        assert TOLERANCE[kind] < shift / 2
        case = {"file": file, "source": source, "rate": rate, "channels": 2,
                "source_frames": count, "tolerance": TOLERANCE[kind], "shift_error": shift}
        data = read(os.path.join(sounds, file))
        if kind == "vorbis":
            frames, granule, packets, sizes = vorbis_frames(data)
            assert granule == count <= frames < granule + max(sizes) // 2, (granule, frames)
            case.update(frames=frames, offset=0, granule_frames=granule)
        elif kind == "vorbis_cut":
            frames, start = vorbis_cut(read(os.path.join(sounds, "lossy.ogg")), data)
            case.update(frames=frames, offset=-start, cut_start=start)
        else:
            audio, delay, padding, per_frame, silent = mp3_frames(data)
            assert audio * per_frame == delay + count + padding, (audio, delay, padding)
            assert silent == (kind != "mp3"), kind
            lead = per_frame if silent else 0
            case.update(frames=lead + audio * per_frame, offset=lead + delay + DECODER_DELAY,
                        audio_frames=audio, enc_delay=delay, enc_padding=padding,
                        silent_info_frames=lead)
        answers["lossy"][kind] = case
    for name, (bits, rate, channels, frames, seed) in REFUSED.items():
        answers["refused"][name] = {"file": name + ".flac", "source": name + ".wav",
                                    "bits": bits, "says": "%d-bit" % bits}
    return (json.dumps(answers, indent=1, sort_keys=True) + "\n").encode()


def check_encoded(root):
    bad = []
    for name, sha in ENCODED.items():
        try:
            got = hashlib.sha256(read(os.path.join(root, DIR, name))).hexdigest()
        except OSError:
            got = None
        if got != sha:
            bad.append("%s (%s)" % (name, got))
    return bad


def main():
    args = sys.argv[1:]
    if len(args) != 2 or args[0] not in ("--write", "--check"):
        sys.exit(__doc__)
    root = args[1]
    made = files()
    if args[0] == "--write":  # the sources first: the encoded files are made from them
        for path, content in made.items():
            os.makedirs(os.path.dirname(os.path.join(root, path)), exist_ok=True)
            with open(os.path.join(root, path), "wb") as f:
                f.write(content)
    bad = check_encoded(root)
    if bad:
        sys.exit("encoded files not as recorded in gen_p45_expected.py: " + ", ".join(bad))
    made["p45_expected.json"] = expected(root)
    total = sum(len(c) for path, c in made.items() if path.startswith(DIR)) + sum(
        os.path.getsize(os.path.join(root, DIR, n)) for n in ENCODED)
    assert total < 300_000, total
    stale = []
    for path, content in sorted(made.items()):
        target = os.path.join(root, path)
        if args[0] == "--write":
            os.makedirs(os.path.dirname(target), exist_ok=True)
            with open(target, "wb") as f:
                f.write(content)
        else:
            try:
                same = read(target) == content
            except OSError:
                same = False
            if not same:
                stale.append(path)
    if stale:
        sys.exit("not what gen_p45_expected.py writes: " + ", ".join(stale))


if __name__ == "__main__":
    main()
