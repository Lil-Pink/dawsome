#!/usr/bin/env python3
"""Tempo detection's field set: 88 sounds built differently from gen_p44_expected.py's designed
cases (70 sounds and 18 jittered click files, written without reading its `build`), read through
the `dawsome tempo` binary and classed against the tempo each was built at.

NOT HELD OUT. The rule's fixes (thirds, the midpoints' double, the length's 1/300) were made
while looking at these readings. They are a regression set now: a reading that is sure and
wrong fails the full check. `--seed N` (N >= 1) makes the same cases at other tempos (each
case's within +-12%, the jitter files' 200 BPM within +-3%) and other noise and jitter seeds;
a set made with a seed nobody looked at before the rule was final is held out once, and only
until someone tunes against it.

Standard library only. Hit shapes (a swept kick, a soft-attack tone, a long-tailed pluck with
harmonics, a noise snare, a differenced-noise hat, a held bass note) and patterns (four on the
floor with bass, a breakbeat with an empty beat, half time, shuffle, triplets, 5/4, 7/8, plucks
alone, sparse, tresillo, a dotted pulse, 3 against 4, offbeats only) as first built,
tempos 50 to 220 BPM including non-integers, loops of 1/2/4/8 bars cut exactly or 0.35-1.5%
wrong, leading silence, 3-minute files, 44.1/48/96 kHz, mono and stereo, -40 dBFS, clipped,
noise beds, jitter, drift. The sounds go to a temporary folder, one at a time, removed after
their reading (none is committed: 3-minute files, 530 MB in all).

Each case's truth is the tempo of the quarter note it was built at (for 7/8 too: the bar is 3.5
of them). Class: exact within 0.1%, 0.5% within 0.5%, relation (x2 x4 x3, their inverses, 3:2,
4:3, their inverses) within 0.5%, else wrong. A reading is refused when it is sure and wrong,
or sure at a third or three times its truth (the comb's pick on jittered fast beats).

    gen_p44_field.py --check DAWSOME [--song BPM] [--seed N]   the table, the counts; exit 1
                                                               on a refused reading
    gen_p44_field.py --write DIR [--seed N]                    the sounds and DIR/cases.json

`scripts/check.sh` runs `--check` on the debug binary in its full tier (about 2 minutes).
"""
import array
import json
import math
import os
import random
import shutil
import struct
import subprocess
import sys
import tempfile


class Lcg:
    def __init__(self, seed):
        self.x = seed & 0xFFFFFFFF

    def next(self):
        self.x = (self.x * 1103515245 + 12345) & 0x7FFFFFFF
        return self.x / 0x7FFFFFFF * 2.0 - 1.0


def kick(rate):
    out, phase = [], 0.0
    for n in range(int(0.30 * rate)):
        t = n / rate
        f = 45.0 + 80.0 * math.exp(-t / 0.035)
        phase += 2 * math.pi * f / rate
        out.append(math.sin(phase) * (1 - math.exp(-t / 0.0015)) * math.exp(-t / 0.13))
    return out


def soft(rate):
    # A tone with a 40 ms straight attack: no sharp edge for the onset rule to find.
    out = []
    for n in range(int(0.45 * rate)):
        t = n / rate
        env = min(1.0, t / 0.040) * math.exp(-max(0.0, t - 0.040) / 0.20)
        out.append(env * (0.7 * math.sin(2 * math.pi * 220 * t) + 0.3 * math.sin(2 * math.pi * 440 * t)))
    return out


def pluck(rate, hz):
    # Harmonics with a 0.6 s decay: the tail runs on under the next hits.
    out = []
    for n in range(int(1.6 * rate)):
        t = n / rate
        env = (1 - math.exp(-t / 0.003)) * math.exp(-t / 0.6)
        v = sum(math.sin(2 * math.pi * hz * k * t) / k for k in (1, 2, 3, 4))
        out.append(0.5 * env * v)
    return out


def snare(rate, seed=11):
    noise, out = Lcg(seed), []
    for n in range(int(0.25 * rate)):
        t = n / rate
        out.append(0.8 * noise.next() * math.exp(-t / 0.055)
                   + 0.5 * math.sin(2 * math.pi * 185 * t) * math.exp(-t / 0.07))
    return out


def hat(rate, seed=29):
    noise, out, prev = Lcg(seed), [], 0.0
    for n in range(int(0.07 * rate)):
        t = n / rate
        v = noise.next()
        out.append(0.6 * (v - prev) * math.exp(-t / 0.014))
        prev = v
    return out


def bass(rate, seconds):
    out = []
    for n in range(int(seconds * rate)):
        t = n / rate
        env = min(1.0, t / 0.006) * min(1.0, max(0.0, (seconds - t) / 0.012))
        out.append(0.55 * env * math.sin(2 * math.pi * 55 * t))
    return out


# Patterns: (beats per bar, [(beat in the bar, kind, gain)]).
PITCHES = [196.0, 246.9, 293.7, 220.0, 329.6, 261.6, 174.6, 233.1]
STYLES = {
    "four": (4, [(b, "kick", 1.0) for b in range(4)] + [(b, "bass", 1.0) for b in range(4)]
             + [(b + 0.5, "hat", 0.7) for b in range(4)]),
    # Beat 2 (the third) holds nothing at all.
    "break": (4, [(0, "kick", 1.0), (0.75, "kick", 0.8), (2.5, "kick", 0.9), (1, "snare", 1.0),
                  (3, "snare", 1.0), (3.75, "snare", 0.3), (0.5, "hat", 0.6), (1.5, "hat", 0.6),
                  (3.5, "hat", 0.6)]),
    "half": (4, [(0, "kick", 1.0), (2, "snare", 1.0)] + [(b, "hat", 0.5) for b in range(4)]),
    "shuffle": (4, [(0, "kick", 1.0), (2, "kick", 1.0), (1, "snare", 0.9), (3, "snare", 0.9)]
                + [(b + x, "hat", 0.6) for b in range(4) for x in (0, 2 / 3)]),
    "triplets": (4, [(b + x / 3, "pluck", 1.0 if x == 0 else 0.6) for b in range(4) for x in range(3)]),
    "five": (5, [(0, "kick", 1.0), (3, "kick", 1.0), (2, "snare", 1.0), (4, "snare", 1.0)]
             + [(b, "hat", 0.6) for b in range(5)]),
    # 7/8 as 2+2+3 eighths; the truth is the quarter.
    "seven8": (3.5, [(0, "kick", 1.0), (2, "kick", 0.9), (1, "snare", 1.0), (2.5, "snare", 0.8)]
               + [(e / 2, "hat", 0.5) for e in range(7)]),
    "pluck": (4, [(b, "pluck", 1.0) for b in range(4)] + [(2.5, "pluck", 0.6)]),
    "softpad": (4, [(b, "soft", 1.0) for b in range(4)]),
    "sparse": (4, [(0, "kick", 1.0), (1.5, "snare", 0.8), (2, "kick", 0.8)]),
    # 3+3+2 sixteenths twice a bar, a snare on 2 and 4.
    "tresillo": (4, [(x, "kick", 1.0) for x in (0, 0.75, 1.5, 2, 2.75, 3.5)]
                 + [(1, "snare", 0.8), (3, "snare", 0.8)]),
    # A dotted-eighth echo: hits every 0.75 beat, the bar's downbeat louder.
    "dotted": (3, [(0.75 * i, "snare", 1.0 if i == 0 else 0.7) for i in range(4)]),
    # Three plucks against four kicks.
    "poly34": (4, [(b, "kick", 1.0) for b in range(4)] + [(4 * i / 3, "pluck", 0.8) for i in range(3)]),
    # Offbeats only (a skank), no downbeat at all.
    "skank": (4, [(b + 0.5, "snare", 1.0) for b in range(4)]),
}


def make(case):
    rate, sides, bpm = case["rate"], case["sides"], case["bpm"]
    per_bar, events = STYLES[case["style"]]
    beat = 60.0 / bpm
    bars = case["bars"]
    loop_s = bars * per_bar * beat
    length_s = loop_s * case.get("cut", 1.0)
    lead = case.get("lead", 0.0)
    total = int(round((lead + length_s) * rate))
    left = [0.0] * total
    right = [0.0] * total
    shapes = {"kick": kick(rate), "soft": soft(rate), "snare": snare(rate), "hat": hat(rate)}
    plucks = {}
    bass_note = bass(rate, beat / 2)
    bar, bar_start = 0, 0.0
    jitter = Lcg(case.get("seed", 5) + 1000)
    end_bpm = case.get("drift_to", bpm)
    while bar_start < length_s + 1e-9:
        bar_bpm = bpm + (end_bpm - bpm) * bar / max(1, bars - 1)
        bar_beat = 60.0 / bar_bpm
        for (at, kind, gain) in events:
            when = lead + bar_start + at * bar_beat + case.get("jitter_ms", 0) / 1000 * jitter.next()
            start = int(round(when * rate))
            if start >= total:
                continue
            if kind == "pluck":
                hz = PITCHES[(bar * 3 + int(at * 3)) % len(PITCHES)]
                shape = plucks.setdefault(hz, pluck(rate, hz))
            elif kind == "bass":
                shape = bass_note
            else:
                shape = shapes[kind]
            pan = (0.7, 1.0) if kind == "hat" else (1.0, 1.0)
            end = min(total, start + len(shape))
            for i in range(start, end):
                v = gain * shape[i - start]
                left[i] += v * pan[0]
                right[i] += v * pan[1]
        bar_start += per_bar * bar_beat
        bar += 1
    peak = max(1e-9, max(abs(v) for v in left), max(abs(v) for v in right))
    level = case.get("dbfs", -6.0)
    scale = 10 ** (level / 20) / peak * case.get("drive", 1.0)
    noise_db = case.get("noise")
    noise = Lcg(case.get("seed", 5))
    n_amp = 10 ** (noise_db / 20) if noise_db is not None else 0.0
    data = array.array("h")
    for i in range(total):
        for side in ((left, right) if sides == 2 else (left,)):
            v = side[i] * scale
            if n_amp:
                v += n_amp * noise.next()
            v = max(-1.0, min(1.0, v))
            data.append(int(round(v * 32767)))
    return data, total


def wav16(path, rate, sides, data):
    if sys.byteorder != "little":
        data.byteswap()
    raw = data.tobytes()
    with open(path, "wb") as f:
        f.write(b"RIFF" + struct.pack("<I", 36 + len(raw)) + b"WAVE")
        f.write(b"fmt " + struct.pack("<IHHIIHH", 16, 1, sides, rate, rate * sides * 2, sides * 2, 16))
        f.write(b"data" + struct.pack("<I", len(raw)) + raw)


def C(name, style, bpm, bars=8, rate=48000, sides=2, **more):
    return dict(name=name, style=style, bpm=bpm, bars=bars, rate=rate, sides=sides, **more)


CASES = [
    C("four_120", "four", 120),
    C("four_128_441", "four", 128, bars=4, rate=44100),
    C("four_174", "four", 174),
    C("four_60_4bar", "four", 60, bars=4),
    C("four_200_16bar", "four", 200, bars=16),
    C("four_199p5", "four", 199.5, bars=16),
    C("four_60p5", "four", 60.5),
    C("four_50_out", "four", 50, bars=4),
    C("four_220_out", "four", 220, bars=16),
    C("four_87p3", "four", 87.3),
    C("four_133p333", "four", 400 / 3),
    C("four_117p19", "four", 117.19),
    C("break_95", "break", 95),
    C("break_170_16bar", "break", 170, bars=16),
    C("break_110p4_96k_mono", "break", 110.4, rate=96000, sides=1),
    C("half_140", "half", 140),
    C("half_80", "half", 80),
    C("half_186", "half", 186, bars=16),
    C("shuffle_100", "shuffle", 100),
    C("shuffle_132", "shuffle", 132),
    C("shuffle_196_16bar", "shuffle", 196, bars=16),
    C("triplets_90", "triplets", 90),
    C("triplets_150", "triplets", 150),
    C("five_120", "five", 120),
    C("five_150", "five", 150),
    C("five_96p5", "five", 96.5),
    C("seven8_160", "seven8", 160),
    C("seven8_100", "seven8", 100),
    C("pluck_75", "pluck", 75),
    C("pluck_118", "pluck", 118),
    C("pluck_160_16bar", "pluck", 160, bars=16),
    C("softpad_92", "softpad", 92),
    C("sparse_124", "sparse", 124),
    C("loop_126_1bar", "four", 126, bars=1),
    C("loop_126_2bar", "four", 126, bars=2),
    C("loop_126_4bar_long1pc", "four", 126, bars=4, cut=1.01),
    C("loop_126_8bar_short0p7pc", "four", 126, bars=8, cut=0.993),
    C("loop_break_102_2bar", "break", 102, bars=2),
    C("loop_break_102_4bar_long1p5pc", "break", 102, bars=4, cut=1.015),
    C("loop_61_2bar_441", "four", 61, bars=2, rate=44100),
    C("lead_122", "four", 122, lead=0.731),
    C("long_four_128_3min", "four", 128, bars=96),
    C("long_break_136_3min_441_mono", "break", 136, bars=102, rate=44100, sides=1),
    C("four_120_96k", "four", 120, rate=96000),
    C("quiet40_four_145", "four", 145, dbfs=-40.0),
    C("quiet40_break_105", "break", 105, dbfs=-40.0),
    C("clip_four_116", "four", 116, dbfs=-1.0, drive=8.0),
    C("clip_break_125", "break", 125, dbfs=-1.0, drive=6.0),
    C("noise40_four_112", "four", 112, noise=-40.0),
    C("noise24_four_112", "four", 112, noise=-24.0),
    C("noise14_four_112", "four", 112, noise=-14.0),
    C("noise20_break_98", "break", 98, noise=-20.0),
    C("noise30_pluck_64", "pluck", 64, noise=-30.0),
    C("tresillo_120", "tresillo", 120),
    C("tresillo_96", "tresillo", 96),
    C("dotted_120", "dotted", 120, bars=12),
    C("dotted_140", "dotted", 140, bars=16),
    C("poly34_100", "poly34", 100),
    C("skank_150", "skank", 150),
    C("skank_80", "skank", 80),
    C("jitter8_break_100", "break", 100, jitter_ms=8),
    C("jitter15_four_126", "four", 126, jitter_ms=15),
    C("jitter25_softpad_110", "softpad", 110, jitter_ms=25),
    C("drift_120_to_123_16bar", "four", 120, bars=16, drift_to=123),
    C("drift_100_to_102_32bar_snare", "dotted", 100, bars=32, drift_to=102),
    # Two bars cut within 1/16 beat of whole but not on it: the length rule takes the length.
    C("loop2_126_long0p7pc", "four", 126, bars=2, cut=1.007),
    C("loop2_140_long0p75pc", "half", 140, bars=2, cut=1.0075),
    C("loop2_102_short0p6pc", "break", 102, bars=2, cut=0.994),
    C("loop2_95_long0p7pc_shuffle", "shuffle", 95, bars=2, cut=1.007),
    C("loop4_126_long0p35pc", "four", 126, bars=4, cut=1.0035),
]


def jitter_click(bpm, jit_ms, minutes, seed, rate=48000):
    """Appendix C: clicks at `bpm`, each moved by up to `jit_ms` (uniform), 48 kHz mono."""
    rng = random.Random(seed)
    beat = 60.0 / bpm
    n = int(minutes * 60 / beat)
    total = int((n + 1) * beat * rate)
    buf = [0.0] * total
    click = [math.sin(2 * math.pi * 1800 * i / rate) * math.exp(-i / (0.004 * rate))
             for i in range(int(0.03 * rate))]
    for k in range(n):
        at = int(round((0.05 + k * beat + rng.uniform(-jit_ms, jit_ms) / 1000) * rate))
        for i, v in enumerate(click):
            if 0 <= at + i < total: buf[at + i] += 0.5 * v
    return array.array("h", (int(max(-1, min(1, v)) * 32767) for v in buf))


def jitter_cases(seed):
    draw = Lcg(seed * 104729 + 3)
    out = []
    for jit in (15, 18, 20):
        for k in range(1, 7):
            bpm = 200.0 if not seed else round(200.0 * (1 + 0.03 * draw.next()), 3)
            out.append(dict(name="j%d_s%d" % (jit, 6 * seed + k), jitter=True, bpm=bpm,
                            jitter_ms=jit, seed=6 * seed + k, rate=48000, sides=1))
    return out


def all_cases(seed):
    """The set's own cases (seed 0), or the same at other tempos and noise/jitter seeds."""
    out = []
    draw = Lcg(seed * 7919 + 17)
    for case in CASES:
        c = dict(case)
        if seed:
            factor = 1 + 0.12 * draw.next()
            c["bpm"] = round(case["bpm"] * factor, 3)
            if "drift_to" in c: c["drift_to"] = round(case["drift_to"] * factor, 3)
            c["seed"] = case.get("seed", 5) + 1000 * seed
        out.append(c)
    return out + jitter_cases(seed)


def sound(case):
    if case.get("jitter"):
        return jitter_click(case["bpm"], case["jitter_ms"], 3, case["seed"]), 48000, 1
    data, _ = make(case)
    return data, case["rate"], case["sides"]


RELATIONS = {2.0: "x2", 0.5: "/2", 4.0: "x4", 0.25: "/4", 1.5: "3:2", 2 / 3: "2:3", 3.0: "x3",
             1 / 3: "/3", 0.75: "3:4", 4 / 3: "4:3"}


def classify(truth, got):
    if got is None: return "none", ""
    err = abs(got - truth) / truth
    if err <= 0.001: return "exact", ""
    if err <= 0.005: return "0.5%", ""
    for ratio, name in RELATIONS.items():
        if abs(got / truth / ratio - 1) <= 0.005: return "relation", name
    return "wrong", ""


def refused(level, cls, rel):
    return level == "sure" and (cls == "wrong" or rel in ("/3", "x3"))


def check(binary, song, seed):
    counts, bad = {}, []
    work = tempfile.mkdtemp(prefix="dawsome-p44-field-")
    try:
        print("| case | truth | reading | level | source | class | ticks |")
        print("|-|-|-|-|-|-|-|")
        for case in all_cases(seed):
            data, rate, sides = sound(case)
            path = os.path.join(work, case["name"] + ".wav")
            wav16(path, rate, sides, data)
            out = subprocess.run([binary, "tempo", path, "--song-tempo", song, "--json"],
                                 capture_output=True, text=True)
            os.remove(path)
            if out.returncode != 0:
                sys.exit("%s: %s" % (case["name"], out.stderr.strip()))
            r = json.loads(out.stdout)
            truth = round(case["bpm"] * 1000, 3)
            cls, rel = classify(truth, r["mbpm"])
            group = "jitter" if case.get("jitter") else "set"
            key = (group, r["level"], cls)
            counts[key] = counts.get(key, 0) + 1
            if refused(r["level"], cls, rel): bad.append(case["name"])
            print("| %s | %.3f | %s | %s | %s | %s | %s |" % (
                case["name"], truth / 1000, "-" if r["mbpm"] is None else "%.3f" % (r["mbpm"] / 1000),
                r["level"], r["source"], cls + (" " + rel if rel else ""), r["ticks"]))
    finally:
        shutil.rmtree(work)
    print()
    for key in sorted(counts): print(" ".join(key), counts[key])
    if bad: sys.exit("sure and wrong (or a third, sure) at song %s, seed %d: %s" % (song, seed, ", ".join(bad)))


def write(out_dir, seed):
    os.makedirs(out_dir, exist_ok=True)
    listing = []
    for case in all_cases(seed):
        data, rate, sides = sound(case)
        wav16(os.path.join(out_dir, case["name"] + ".wav"), rate, sides, data)
        listing.append(dict(case, truth_mbpm=round(case["bpm"] * 1000, 3)))
    with open(os.path.join(out_dir, "cases.json"), "w") as f: json.dump(listing, f, indent=1)


def main():
    args, song, seed = sys.argv[1:], "120", 0
    if "--song" in args:
        i = args.index("--song"); song = args[i + 1]; del args[i:i + 2]
    if "--seed" in args:
        i = args.index("--seed"); seed = int(args[i + 1]); del args[i:i + 2]
    if len(args) == 2 and args[0] == "--check": return check(args[1], song, seed)
    if len(args) == 2 and args[0] == "--write": return write(args[1], seed)
    sys.exit(__doc__)


if __name__ == "__main__":
    main()
