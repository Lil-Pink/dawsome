"""Known answers for the loudness measurer: the momentary (M), short-term (S) and integrated (I)
loudness, the loudness range (LRA), the true peak and the sample peak of a signal, as ITU-R
BS.1770-5 and EBU Tech 3341 and 3342 define them, for crates/engine/src/dsp/loudness.rs and
`dawsome render --report`.

Each case's `expect` and tolerance come from the documents, never from code:
  [BS1770]  Recommendation ITU-R BS.1770-5 (11/2023). Annex 1: Table 1 (stage 1 of the K-weighting
            at 48 kHz), Table 2 (stage 2 at 48 kHz), and that other rates need coefficients "chosen
            to provide the same frequency response"; eq. (1)-(7): the mean square, the loudness
            -0.691 + 10*log10(sum of G_i*z_i) with G = 1.0 for left and right, gating blocks of
            400 ms overlapping by 75 %, incomplete blocks at the end not used, the absolute
            threshold -70 LKFS, the relative threshold 10 below the absolute-gated loudness, and
            gates strictly above (J_g = {j : l_j > Gamma}). Annex 2 section 3: the 48-tap, 4-phase
            interpolating FIR ("one set of filter coefficients ... that would satisfy the
            requirements"), its 12.04 dB attenuation "not necessary if the calculations are
            performed in floating point", and 2x over-sampling sufficient at 96 kHz.
  [3341]    EBU Tech 3341 V4 (November 2023). Section 2.2: M a sliding 0.4 s window, S a sliding
            3 s window, neither gated. Table 1: cases 1-5 and 9-19, each signal and its expected
            response with its tolerance (cases 6-8 and 20-23 need 5.0 channels, programme files
            or a 4*fs synthesis and are left for later). Cases 15-19 give frequencies as fractions
            of fs, so they hold at any rate ("12 kHz for a sample-rate of 48 kHz, etc.").
  [3342]    EBU Tech 3342 V4 (November 2023). Section 3.1: 3 s windows at least 10 a second, the
            absolute gate -70 LUFS, the relative gate -20 LU, the 10th and 95th percentiles.
            Section 5's reference code: the gates are `>=` and the percentile is the sorted
            value at MATLAB round((n-1)*p/100 + 1), which rounds halves away from zero. Table 1:
            cases 1-4 (5 and 6 are programme files).
  [fit]     The fitted analog parameters of both K-weighting stages (f0, G, Q and the shelf's
            Vb exponent) and their bilinear transform, from ebur128.c (MIT; licenses/
            THIRD_PARTY.md): at 48 kHz they give Table 1 and 2 to within 1e-14 (this script
            checks it). At other rates they are the 48 kHz filter's analog prototype derived
            again for the rate, the filter the meters built on that reference use; its response
            is not exactly Table 1 and 2's (the second stage's passband gain moves with the
            rate). Over 20 Hz to 20 kHz (or 0.45 of the rate) a steady tone reads within
            0.01 LU of the tables' response at 44.1 and 48 kHz and up to 0.05 LU low at 88.2 kHz
            and above; below 44.1 kHz it reads high, by up to 0.1 LU at 22.05 kHz, 0.3 LU at
            11.025 kHz and 0.51 LU at 8 kHz (where a tone near 1.2 kHz reads up to 0.04 LU low
            instead). `rate_deviation` is that sweep, computed in closed form, and this script
            fails unless it lies within those bounds (DOC_BOUNDS), which the manual, the
            module doc, THIRD_PARTY.md and the changelog state.

How a signal is measured (what the engine implements, in f64, frames in f32):
  non-finite   a NaN or infinite sample is counted, then measured as 0.0 (silence), so one bad
               sample cannot stop the filters or hide the peaks.
  K-weighting  per channel stage 1 then stage 2, each a biquad in transposed direct form II:
               y = b0*x + s1; s1 = b1*x - a1*y + s2; s2 = b2*x - a2*y; the state zero at start,
               and a filter's two states set to exactly 0.0 together after a sample when both
               are under 1e-30 in size (after a sound the state would otherwise decay into
               subnormal numbers that never reach zero, and those are slow to compute with;
               zeroing one alone would kick the other back up).
  records      sub-block k holds frames [B_k, B_k+1), B_k = floor(k*fs/100) (10 ms; 441 frames at
               44.1 kHz, 220 and 221 in turn at 22.05 kHz). Its power is the sum over its frames
               of yL^2 + yR^2. A final partial sub-block counts its peaks, not its power.
  z(n)         after record c, the sum of the last n records' powers over the sum of their frames
               (n records = 0.01*n s); loudness -0.691 + 10*log10(z), none when z is 0.
  M, S         z(40) once c >= 40, z(300) once c >= 300 [3341 2.2].
  blocks       after record c with c >= 40 and c % 10 == 0: z(40), the 400 ms block whose start
               moves 100 ms each time (75 % overlap) [BS1770]; the integrated loudness gates them
               as eq. (5)-(7) say. None when no block passes the absolute gate.
  LRA          after record c with c >= 300 and c % 10 == 0: S, 10 a second [3342 3.1]; then
               section 5's code (with the MATLAB round done in integers). None when no window
               passes.
  true peak    u_p[n] = sum over k = 0..11 of P_p[k]*x[n-k] per channel, the history zero at the
               start, an output at every input frame (no flush at the end); the largest |u_p| over
               p = 0..3 (p = 0 and 2 at 96 kHz and up: 2x), and never below the side's sample
               peak (the phases fall between the samples, so a lone peak, or one on the last
               frames, reads lower through them), in dB. The record keeps it as f32, held at
               f32's largest value (an interpolated peak of a sample near it can lie above).
  sample peak  the largest |x|, in dB.

Signals (no sound files are kept): `segments` in order, each `frames` long (`seconds` times the
rate, an integer for every case), frame n counted over the whole signal: A*sin(2*pi*hz*n/rate +
phase) with A = 10^(dbfs/20) or `amplitude`, or a square (A while (2*hz*n // rate) is even, else
-A), or a constant A, or silence (no level). A fade of F frames gives the j-th frame from either
edge the gain j/F. Each value is rounded to f32 and played on both channels, or the right
channel plays `right_segments`. `non_finite` then puts a NaN, inf or -inf at a frame on the
sides it names. The rate cases' tolerances are the fit's deviation at their tones, rounded up;
`rate_deviation` covers every tone.

Checks: `integrated`, `range`, `true_peak`, `sample_peak` and `non_finite` (the samples counted)
read the summary (null: no value);
`momentary` and `short_term` read each record's value by the frame it ends on: `every` holds all
of them that end in [from, to], `max` the largest of those that end in (from, to] (so segments
that share an edge each own one side of it). A reading passes
when expect - below <= reading <= expect + above. `oracle` is this script's own reading by the
rules above, a cross-check of the engine's (both implement one text in f64).

Cases beyond the documents ("messy"): silence, a full-scale square, a tone under the absolute
gate, a tone shorter than one gating block and one shorter than a record, a lone sample (also as
the last frame), a 40 Hz tone at 44.1 kHz, 100 Hz and 1 kHz tones at 22.05, 44.1, 96 and
192 kHz, left and right apart, and a NaN or infinite sample in a programme. Their `expect` comes
from outside the record loop wherever the text allows: the square's true peak in fractions (the
taps are multiples of 1/8192); a steady tone's loudness from Table 1 and 2's response at 48 kHz
evaluated at the tone's frequency (|H|^2, or the square's period through its DFT), never from
the fit, with each rate's tolerance the fit's known deviation from it (above); the peaks of a
sine and of a lone sample by hand. Only the NaN and inf cases take theirs from the record loop:
the same signal with silence at the bad sample, measured here in f64, as each case says.

Also written: p40_input_48k.json and p40_input_44k.json, an input channel {"stereo":[0,1]} at
volume 1.0, pan 0, at 240 BPM (a bar is 1 s), whose render is the feed it is given frame for
frame (tests/fixtures/gen_p16_expected.py's unity rule); `cli` names the cases the command
line renders through them.

Run:
  python3 -I gen_p40_expected.py                 print each case's expect and oracle
  python3 -I gen_p40_expected.py --write DIR     also write p40_expected.json and the projects
  python3 -I gen_p40_expected.py --check DIR     exit 1 unless the files in DIR are what --write
                                                 writes
  python3 -I gen_p40_expected.py --measure WAV   the --report JSON of a 32-bit float stereo WAV
"""
import cmath, json, math, os, struct, sys
from array import array
from fractions import Fraction

# [BS1770] Annex 1, Table 1 and Table 2: the 48 kHz coefficients (b0, b1, b2, a1, a2).
TABLE_1 = (1.53512485958697, -2.69169618940638, 1.19839281085285,
           -1.69065929318241, 0.73248077421585)
TABLE_2 = (1.0, -2.0, 1.0, -1.99004745483398, 0.99007225036621)

# [fit] ebur128.c, ebur128_init_filter.
SHELF_F0 = 1681.974450955533
SHELF_G = 3.999843853973347
SHELF_Q = 0.7071752369554196
SHELF_VB_EXPONENT = 0.4996667741545416
HIGH_PASS_F0 = 38.13547087602444
HIGH_PASS_Q = 0.5003270373238773

# [BS1770] Annex 2 section 3, the four phase columns top to bottom.
PHASES = (
    (0.0017089843750, 0.0109863281250, -0.0196533203125, 0.0332031250000, -0.0594482421875,
     0.1373291015625, 0.9721679687500, -0.1022949218750, 0.0476074218750, -0.0266113281250,
     0.0148925781250, -0.0083007812500),
    (-0.0291748046875, 0.0292968750000, -0.0517578125000, 0.0891113281250, -0.1665039062500,
     0.4650878906250, 0.7797851562500, -0.2003173828125, 0.1015625000000, -0.0582275390625,
     0.0330810546875, -0.0189208984375),
    (-0.0189208984375, 0.0330810546875, -0.0582275390625, 0.1015625000000, -0.2003173828125,
     0.7797851562500, 0.4650878906250, -0.1665039062500, 0.0891113281250, -0.0517578125000,
     0.0292968750000, -0.0291748046875),
    (-0.0083007812500, 0.0148925781250, -0.0266113281250, 0.0476074218750, -0.1022949218750,
     0.9721679687500, 0.1373291015625, -0.0594482421875, 0.0332031250000, -0.0196533203125,
     0.0109863281250, 0.0017089843750),
)
TWO_TIMES_FROM = 96000          # [BS1770] Annex 2: 2x over-sampling from 96 kHz

OFFSET = -0.691                 # [BS1770] eq. (2)
ABSOLUTE_GATE = -70.0           # [BS1770] eq. (6), [3342] 3.1
RELATIVE_GATE = -10.0           # [BS1770] eq. (6)
RANGE_GATE = -20.0              # [3342] 3.1
RANGE_LOW, RANGE_HIGH = 10, 95  # [3342] 3.1, percentiles
RECORDS_PER_SECOND = 100
MOMENTARY, SHORT_TERM, HOP = 40, 300, 10   # records: 0.4 s [3341 2.2], 3 s, 0.1 s [BS1770]

SR = 48000
TINY = 1e-30                    # a filter state under this in size is set to 0.0
# The fit's known deviation from the tables' response for a steady tone, per rate (LU), the
# tolerance of the rate cases (see [fit] above).
RATE_TOLERANCE = {22050: 0.06, 44100: 0.01, 96000: 0.03, 192000: 0.04}
# The fit's deviation from the tables' response for any tone, as the docs state it: (lowest,
# highest) in LU per rate. `check_doc_bounds` holds the computed sweep to them.
DOC_BOUNDS = {8000: (-0.04, 0.51), 11025: (0.0, 0.3), 22050: (0.0, 0.1), 44100: (-0.01, 0.01),
              48000: (-0.01, 0.01), 88200: (-0.05, 0.0), 96000: (-0.05, 0.0),
              192000: (-0.05, 0.0), 384000: (-0.05, 0.0)}
F32_MAX = struct.unpack("<f", b"\xff\xff\x7f\x7f")[0]
PPQ = 96
MBPM = 240000                   # 240 BPM: a bar of 4/4 is exactly 1 s at any rate


def J(d):
    return json.dumps(d, separators=(",", ":"))


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


# --- K-weighting -------------------------------------------------------------------------------

def k_coefficients(rate):
    """Stage 1 (b0, b1, b2, a1, a2) and stage 2 (a1, a2) at `rate` [fit]."""
    k = math.tan(math.pi * SHELF_F0 / rate)
    vh = math.pow(10.0, SHELF_G / 20.0)
    vb = math.pow(vh, SHELF_VB_EXPONENT)
    a0 = 1.0 + k / SHELF_Q + k * k
    shelf = ((vh + vb * k / SHELF_Q + k * k) / a0, 2.0 * (k * k - vh) / a0,
             (vh - vb * k / SHELF_Q + k * k) / a0, 2.0 * (k * k - 1.0) / a0,
             (1.0 - k / SHELF_Q + k * k) / a0)
    k = math.tan(math.pi * HIGH_PASS_F0 / rate)
    d = 1.0 + k / HIGH_PASS_Q + k * k
    return shelf, (2.0 * (k * k - 1.0) / d, (1.0 - k / HIGH_PASS_Q + k * k) / d)


def check_table():
    """The fit reproduces [BS1770] Table 1 and 2 at 48 kHz (they are printed to 14 decimals)."""
    shelf, (c1, c2) = k_coefficients(48000)
    for ours, table in zip(shelf + (1.0, -2.0, 1.0, c1, c2), TABLE_1 + TABLE_2):
        assert abs(ours - table) < 1e-14, (ours, table)


def table_power(hz):
    """|H(e^jw)|^2 of [BS1770] Table 1 and 2's filters at 48 kHz at `hz`: the response every
    rate's K-weighting stands for."""
    b0, b1, b2, a1, a2 = TABLE_1
    _, _, _, c1, c2 = TABLE_2
    z = cmath.exp(-2j * math.pi * hz / 48000)
    stage1 = (b0 + b1 * z + b2 * z * z) / (1.0 + a1 * z + a2 * z * z)
    stage2 = (1.0 - 2.0 * z + z * z) / (1.0 + c1 * z + c2 * z * z)
    return abs(stage1 * stage2) ** 2


def fit_power(rate, hz):
    """|H(e^jw)|^2 of the fit's two stages at `rate`, at `hz`."""
    (b0, b1, b2, a1, a2), (c1, c2) = k_coefficients(rate)
    z = cmath.exp(-2j * math.pi * hz / rate)
    stage1 = (b0 + b1 * z + b2 * z * z) / (1.0 + a1 * z + a2 * z * z)
    stage2 = (1.0 - 2.0 * z + z * z) / (1.0 + c1 * z + c2 * z * z)
    return abs(stage1 * stage2) ** 2


def rate_deviation():
    """Per rate, the lowest and highest dB of the fit's response over the tables', for tones
    from 20 Hz to 20 kHz (or 0.45 of the rate) at 1/96-octave steps, the top included."""
    out = {}
    for rate in sorted(DOC_BOUNDS):
        top, k, devs = min(20000.0, 0.45 * rate), 0, []
        while True:
            hz = min(20.0 * 2.0 ** (k / 96), top)
            devs.append(10.0 * math.log10(fit_power(rate, hz) / table_power(hz)))
            if hz >= top:
                break
            k += 1
        out[str(rate)] = [min(devs), max(devs)]
    return out


def check_doc_bounds(deviation):
    for rate, (low, high) in DOC_BOUNDS.items():
        got_low, got_high = deviation[str(rate)]
        assert low <= got_low and got_high <= high, (rate, got_low, got_high, low, high)


def weighted_squares(x, rate):
    """Each frame's K-weighted square, one channel."""
    (b0, b1, b2, a1, a2), (c1, c2) = k_coefficients(rate)
    s1 = s2 = t1 = t2 = 0.0
    out = array("d", bytes(8 * len(x)))
    for n, v in enumerate(x):
        y = b0 * v + s1
        s1 = b1 * v - a1 * y + s2
        s2 = b2 * v - a2 * y
        if -TINY < s1 < TINY and -TINY < s2 < TINY: s1 = s2 = 0.0
        z = 1.0 * y + t1
        t1 = -2.0 * y - c1 * z + t2
        t2 = 1.0 * y - c2 * z
        if -TINY < t1 < TINY and -TINY < t2 < TINY: t1 = t2 = 0.0
        out[n] = z * z
    return out


def mono_records(x, rate):
    """Each whole record's power for `x` on both channels (yL^2 + yR^2 = 2*y^2, exact in f64),
    the filter and the sum in one loop; and the frames of the partial record left at the end."""
    (b0, b1, b2, a1, a2), (c1, c2) = k_coefficients(rate)
    s1 = s2 = t1 = t2 = 0.0
    records, start, k = [], 0, 0
    while (k + 1) * rate // RECORDS_PER_SECOND <= len(x):
        end = (k + 1) * rate // RECORDS_PER_SECOND
        acc = 0.0
        for v in x[start:end]:
            y = b0 * v + s1
            s1 = b1 * v - a1 * y + s2
            s2 = b2 * v - a2 * y
            if -TINY < s1 < TINY and -TINY < s2 < TINY: s1 = s2 = 0.0
            z = 1.0 * y + t1
            t1 = -2.0 * y - c1 * z + t2
            t2 = 1.0 * y - c2 * z
            if -TINY < t1 < TINY and -TINY < t2 < TINY: t1 = t2 = 0.0
            acc += z * z * 2.0
        records.append((acc, end - start))
        start, k = end, k + 1
    return records, len(x) - start


def stereo_records(left, right, rate):
    """[mono_records] for two channels: each frame's yL^2 + yR^2 added in frame order."""
    sl, sr = weighted_squares(left, rate), weighted_squares(right, rate)
    records, start, k = [], 0, 0
    while (k + 1) * rate // RECORDS_PER_SECOND <= len(left):
        end = (k + 1) * rate // RECORDS_PER_SECOND
        acc = 0.0
        for a, b in zip(sl[start:end], sr[start:end]):
            acc += a + b
        records.append((acc, end - start))
        start, k = end, k + 1
    return records, len(left) - start


# --- peaks -------------------------------------------------------------------------------------

def phases_at(rate):
    return PHASES if rate < TWO_TIMES_FROM else (PHASES[0], PHASES[2])


def true_peak(x, rate):
    """The largest |u_p[n]| over the phases and every input frame, the history zero first."""
    h = [0.0] * 11 + list(x)
    views = [h[11 - k:len(h) - k] for k in range(12)]   # views[k][n] = x[n-k]
    best = 0.0
    for p in phases_at(rate):
        p0, p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, p11 = p
        u = [p0 * v0 + p1 * v1 + p2 * v2 + p3 * v3 + p4 * v4 + p5 * v5 + p6 * v6 + p7 * v7
             + p8 * v8 + p9 * v9 + p10 * v10 + p11 * v11
             for v0, v1, v2, v3, v4, v5, v6, v7, v8, v9, v10, v11 in zip(*views)]
        if u:
            best = max(best, max(u), -min(u))
    return best


def sample_peak(x):
    return max(max(x, default=0.0), -min(x, default=0.0))


def side_peak(x, rate):
    """A side's true peak: the interpolated reading, never below its sample peak."""
    return max(true_peak(x, rate), sample_peak(x))


def db(peak):
    """dB of a peak kept as f32 (held at its largest value), as the record keeps it; none for 0."""
    return None if peak == 0.0 else 20.0 * math.log10(f32(min(peak, F32_MAX)))


# --- the programme -----------------------------------------------------------------------------

def loudness(z):
    return OFFSET + 10.0 * math.log10(z) if z > 0.0 else None


def window(records, c, n):
    """z(n) after record c (1-based): the powers and frames summed oldest first."""
    power, frames = 0.0, 0
    for p, f in records[c - n:c]:
        power += p
        frames += f
    return power / frames


def integrated(blocks):
    """[BS1770] eq. (5)-(7) over the blocks' z."""
    above = [z for z in blocks if z > 0.0 and loudness(z) > ABSOLUTE_GATE]
    if not above:
        return None
    total = 0.0
    for z in above:
        total += z
    gate = OFFSET + 10.0 * math.log10(total / len(above)) + RELATIVE_GATE
    kept = [z for z in above if loudness(z) > gate]
    total = 0.0
    for z in kept:
        total += z
    return OFFSET + 10.0 * math.log10(total / len(kept))


def loudness_range(windows):
    """[3342] section 5 over the short-term windows' z."""
    levels = [loudness(z) for z in windows if z > 0.0]
    above = [s for s in levels if s >= ABSOLUTE_GATE]
    if not above:
        return None
    total = 0.0
    for s in above:
        total += math.pow(10.0, s / 10.0)
    gate = 10.0 * math.log10(total / len(above)) + RANGE_GATE
    kept = sorted(s for s in above if s >= gate)
    n = len(kept)
    # MATLAB round((n-1)*p/100 + 1), 1-based, halves up (every value is positive).
    low = kept[((n - 1) * RANGE_LOW + 50) // 100]
    high = kept[((n - 1) * RANGE_HIGH + 50) // 100]
    return high - low


def readings(records, needs):
    """Each reading asked for: 'momentary'/'short_term' as (end frame, value) per record, and
    the blocks and windows the summary gates."""
    out = {"momentary": [], "short_term": [], "blocks": [], "windows": []}
    end = 0
    for c in range(1, len(records) + 1):
        end += records[c - 1][1]
        if c >= MOMENTARY and ("momentary" in needs or c % HOP == 0):
            z = window(records, c, MOMENTARY)
            out["momentary"].append((end, loudness(z)))
            if c % HOP == 0:
                out["blocks"].append(z)
        if c >= SHORT_TERM and ("short_term" in needs or c % HOP == 0):
            z = window(records, c, SHORT_TERM)
            out["short_term"].append((end, loudness(z)))
            if c % HOP == 0:
                out["windows"].append(z)
    return out


# --- signals -----------------------------------------------------------------------------------

def segment(seconds, rate, level=None, hz=1000, phase_deg=0.0, fade_ms=0, shape="sine",
            amplitude=None):
    seconds = Fraction(str(seconds))
    frames, fade = seconds * rate, Fraction(fade_ms, 1000) * rate
    assert frames.denominator == 1 and fade.denominator == 1, (seconds, fade_ms, rate)
    s = {"seconds": float(seconds), "frames": int(frames)}
    if level is None and amplitude is None:
        return s
    if amplitude is None:
        s["dbfs"] = level
    else:
        s["amplitude"] = amplitude
    s.update({"hz": hz, "phase_deg": phase_deg, "fade_frames": int(fade), "shape": shape})
    return s


def synth(segments, rate):
    """The f32 values of `segments`, frame n counted over the whole signal."""
    values, n = [], 0
    for s in segments:
        frames = s["frames"]
        if "hz" not in s:
            values.extend([0.0] * frames)
            n += frames
            continue
        a = s["amplitude"] if "amplitude" in s else math.pow(10.0, s["dbfs"] / 20.0)
        hz, fade = s["hz"], s["fade_frames"]
        phase = s["phase_deg"] * math.pi / 180.0
        for j in range(frames):
            if s["shape"] == "square":
                v = a if (2 * hz * n // rate) % 2 == 0 else -a
            elif s["shape"] == "constant":
                v = a
            else:
                v = a * math.sin(2.0 * math.pi * hz * n / rate + phase)
            edge = min(j, frames - 1 - j)
            if edge < fade:
                v = v * (edge / fade)
            values.append(v)
            n += 1
    return array("f", values)


def measure(signal, needs):
    """The oracle: every reading of `signal` the checks ask for."""
    rate = signal["rate"]
    left = synth(signal["segments"], rate)
    right = synth(signal["right_segments"], rate) if "right_segments" in signal else left
    bad = signal.get("non_finite", [])
    if bad:
        # Measured as silence where the sample is not a number.
        left, right = array("f", left), array("f", right)
        for entry in bad:
            for side in entry["sides"]:
                (left, right)[side][entry["frame"]] = 0.0
    if left == right:
        records, _ = mono_records(left, rate)
        channels = (left,)
    else:
        records, _ = stereo_records(left, right, rate)
        channels = (left, right)
    r = readings(records, needs)
    out = {
        "frames": len(left),
        "momentary": r["momentary"], "short_term": r["short_term"],
        "integrated": integrated(r["blocks"]),
        "range": loudness_range(r["windows"]),
        "non_finite": sum(len(entry["sides"]) for entry in bad),
    }
    if "true_peak" in needs:
        out["true_peak"] = db(max(side_peak(x, rate) for x in channels))
    if "sample_peak" in needs:
        out["sample_peak"] = db(max(sample_peak(x) for x in channels))
    return out


# --- cases -------------------------------------------------------------------------------------

def tone(seconds, level, rate=SR, hz=1000):
    return segment(seconds, rate, level, hz=hz)


def silence(seconds, rate=SR):
    return segment(seconds, rate)


def summary_check(reading, expect, below, above, source):
    return {"reading": reading, "expect": expect, "below": below, "above": above,
            "from": source}


def span_check(reading, kind, span, expect, below, above, source):
    return {"reading": reading, "kind": kind, "span": span, "expect": expect, "below": below,
            "above": above, "from": source}


def ebu_cases():
    cases = []
    t1 = "[3341] Table 1 case %d"
    for n, level in ((1, -23.0), (2, -33.0)):
        frames = 20 * SR
        cases.append({"name": "3341-%d" % n, "signal": {"rate": SR, "segments": [tone(20, level)]},
                      "checks": [
                          summary_check("integrated", level, 0.1, 0.1, t1 % n),
                          span_check("momentary", "every", [0, frames], level, 0.1, 0.1, t1 % n),
                          span_check("short_term", "every", [0, frames], level, 0.1, 0.1, t1 % n)]})
    for n, parts in ((3, [(10, -36.0), (60, -23.0), (10, -36.0)]),
                     (4, [(10, -72.0), (10, -36.0), (60, -23.0), (10, -36.0), (10, -72.0)]),
                     (5, [(20, -26.0), (20.1, -20.0), (20, -26.0)])):
        cases.append({"name": "3341-%d" % n,
                      "signal": {"rate": SR, "segments": [tone(s, l) for s, l in parts]},
                      "checks": [summary_check("integrated", -23.0, 0.1, 0.1, t1 % n)]})
    # 9: S constant at -23 after 3 s, to the signal's end.
    cases.append({"name": "3341-9",
                  "signal": {"rate": SR, "segments": [tone(s, l) for _ in range(5)
                                                      for s, l in ((1.34, -20.0), (1.66, -30.0))]},
                  "checks": [span_check("short_term", "every", [3 * SR, 15 * SR], -23.0, 0.1, 0.1,
                                        t1 % 9)]})
    # 10 and 13: one file each i, the max over the file.
    for i in range(20):
        segments = [silence(Fraction(15 * i, 100)), tone(3, -23.0), silence(1)]
        frames = sum(s["frames"] for s in segments)
        cases.append({"name": "3341-10 i=%d" % i, "signal": {"rate": SR, "segments": segments},
                      "checks": [span_check("short_term", "max", [0, frames], -23.0, 0.1, 0.1,
                                            t1 % 10)]})
    # 11 and 14: one file, 20 successive values, each the max over its own segment.
    segments, checks, at = [], [], 0
    for i in range(20):
        part = [silence(Fraction(15 * i, 100)), tone(3, -38.0 + i),
                silence(3 - Fraction(15 * i, 100))]
        frames = sum(s["frames"] for s in part)
        segments += part
        checks.append(span_check("short_term", "max", [at, at + frames], -38.0 + i, 0.1, 0.1,
                                 t1 % 11 + ", value %d" % (i + 1)))
        at += frames
    cases.append({"name": "3341-11", "signal": {"rate": SR, "segments": segments},
                  "checks": checks})
    cases.append({"name": "3341-12",
                  "signal": {"rate": SR, "segments": [tone(s, l) for _ in range(25)
                                                      for s, l in ((0.18, -20.0), (0.22, -30.0))]},
                  "checks": [span_check("momentary", "every", [SR, 10 * SR], -23.0, 0.1, 0.1,
                                        t1 % 12)]})
    for i in range(20):
        segments = [silence(Fraction(2 * i, 100)), tone(0.4, -23.0), silence(1)]
        frames = sum(s["frames"] for s in segments)
        cases.append({"name": "3341-13 i=%d" % i, "signal": {"rate": SR, "segments": segments},
                      "checks": [span_check("momentary", "max", [0, frames], -23.0, 0.1, 0.1,
                                            t1 % 13)]})
    segments, checks, at = [], [], 0
    for i in range(20):
        part = [silence(Fraction(2 * i, 100)), tone(0.4, -38.0 + i),
                silence(Fraction(40 - 2 * i, 100))]
        frames = sum(s["frames"] for s in part)
        segments += part
        checks.append(span_check("momentary", "max", [at, at + frames], -38.0 + i, 0.1, 0.1,
                                 t1 % 14 + ", value %d" % (i + 1)))
        at += frames
    cases.append({"name": "3341-14", "signal": {"rate": SR, "segments": segments},
                  "checks": checks})
    # 15-19: a 0.5 s tone (the duration "does not matter") with 10 ms fades.
    for n, divisor, amp, phase, expect in ((15, 4, 0.5, 0.0, -6.0), (16, 4, 0.5, 45.0, -6.0),
                                           (17, 6, 0.5, 60.0, -6.0), (18, 8, 0.5, 67.5, -6.0),
                                           (19, 4, 1.41, 45.0, 3.0)):
        for rate in ((SR, 44100, 96000) if n in (15, 19) else (SR, 96000)):
            assert rate % divisor == 0, (rate, divisor)
            seg = segment(0.5, rate, amplitude=amp, hz=rate // divisor, phase_deg=phase,
                          fade_ms=10)
            name = "3341-%d" % n + {SR: "", 44100: " at 44.1 kHz", 96000: " at 96 kHz"}[rate]
            cases.append({"name": name, "signal": {"rate": rate, "segments": [seg]},
                          "checks": [summary_check("true_peak", expect, 0.4, 0.2, t1 % n)]})
    t2 = "[3342] Table 1 case %d"
    for n, levels in ((1, (-20.0, -30.0)), (2, (-20.0, -15.0)), (3, (-40.0, -20.0)),
                      (4, (-50.0, -35.0, -20.0, -35.0, -50.0))):
        expect = {1: 10.0, 2: 5.0, 3: 20.0, 4: 15.0}[n]
        cases.append({"name": "3342-%d" % n,
                      "signal": {"rate": SR, "segments": [tone(20, l) for l in levels]},
                      "checks": [summary_check("range", expect, 1.0, 1.0, t2 % n)]})
    # Case 1 of [3341] at 44.1 kHz: its expected response does not depend on the rate.
    cases.append({"name": "3341-1 at 44.1 kHz",
                  "signal": {"rate": 44100, "segments": [tone(20, -23.0, rate=44100)]},
                  "checks": [summary_check("integrated", -23.0, 0.1, 0.1, t1 % 1 + " at 44.1 kHz")]})
    return cases


def square_true_peak():
    """The largest |u_p| of a +-1 square, half-period 24 frames, in exact fractions: a window of
    12 frames holds at most one edge, so u_p is a sum of taps signed + before the edge and -
    after it (or the reverse), for an edge at each place, or no edge."""
    best = Fraction(0)
    for taps in PHASES:
        taps = [Fraction(t) for t in taps]
        for edge in range(13):        # x[n-k] = +1 for k < edge, -1 from it
            u = sum(t if k < edge else -t for k, t in enumerate(taps))
            best = max(best, abs(u))
    return best


def steady_loudness(parts):
    """The loudness of steady sines (amplitude, hz) per channel, from the tables' |H|^2: each
    channel's mean square is A^2/2 * |H|^2 once the filters' start has died away."""
    return OFFSET + 10.0 * math.log10(sum(a * a / 2.0 * table_power(hz) for a, hz in parts))


def square_loudness(rate, hz):
    """A +-1 square's loudness on both channels: one period's DFT through |H|^2 (Parseval)."""
    period = rate // hz
    x = [1.0 if (2 * hz * n // rate) % 2 == 0 else -1.0 for n in range(period)]
    power = 0.0
    for k in range(period):
        xk = sum(v * cmath.exp(-2j * math.pi * k * n / period) for n, v in enumerate(x))
        power += abs(xk) ** 2 * table_power(k * rate / period)
    return OFFSET + 10.0 * math.log10(2.0 * power / period / period)


def messy_cases():
    cases = []
    d = "the definitions in this file's docstring"
    cases.append({"name": "silence", "signal": {"rate": SR, "segments": [silence(10)]},
                  "checks": [summary_check(r, None, 0.0, 0.0, d + ": z = 0 and peak 0 read none")
                             for r in ("integrated", "range", "true_peak", "sample_peak")]
                  + [span_check(r, "max", [0, 10 * SR], None, 0.0, 0.0, d + ": z = 0 reads none")
                     for r in ("momentary", "short_term")]})
    square = segment(10, SR, amplitude=1.0, hz=1000, shape="square")
    cases.append({"name": "full-scale square", "signal": {"rate": SR, "segments": [square]},
                  "checks": [
                      summary_check("sample_peak", 0.0, 0.0, 0.0, d + ": |x| = 1 exactly"),
                      summary_check("true_peak", 20.0 * math.log10(f32(float(square_true_peak()))),
                                    0.001, 0.001, d + ": the taps' signed sums, in fractions"),
                      summary_check("integrated", square_loudness(SR, 1000), 0.005, 0.005,
                                    d + ": one period's DFT through |H|^2")]})
    cases.append({"name": "under the absolute gate",
                  "signal": {"rate": SR, "segments": [tone(10, -75.0)]},
                  "checks": [summary_check("integrated", None, 0.0, 0.0,
                                           d + ": every block below -70 LKFS"),
                             summary_check("range", None, 0.0, 0.0,
                                           d + ": every window below -70 LUFS")]})
    cases.append({"name": "shorter than a gating block",
                  "signal": {"rate": SR, "segments": [tone(0.3, -23.0)]},
                  "checks": [summary_check("integrated", None, 0.0, 0.0,
                                           d + ": no whole 400 ms block"),
                             summary_check("range", None, 0.0, 0.0, d + ": no 3 s window"),
                             span_check("momentary", "max", [0, 14400], None, 0.0, 0.0,
                                        d + ": fewer than 40 records")]})
    # 192 frames of a 1 kHz sine at -6 dBFS: frame 12 is sin(pi/2) = 1 exactly, so the sample
    # peak is f32(10^(-6/20)) by hand; the true peak lies between that and the sine's own peak,
    # -6.0 dB, plus [3341] Table 1's +0.2 dB true-peak tolerance.
    short = [tone(0.004, -6.0)]
    sine_peak = 20.0 * math.log10(f32(math.pow(10.0, -6.0 / 20.0)))
    cases.append({"name": "shorter than a record", "signal": {"rate": SR, "segments": short},
                  "checks": [summary_check("integrated", None, 0.0, 0.0, d + ": no record whole"),
                             summary_check("sample_peak", sine_peak, 0.001, 0.001,
                                           "by hand: frame 12 is the sine's crest, f32(10^-0.3)"),
                             summary_check("true_peak", -6.0, -6.0 - sine_peak, 0.2,
                                           "by hand: not below the sample peak, not above the "
                                           "sine's -6.0 dB plus [3341]'s +0.2 dB")]})
    # A lone sample of 0.9 in 1 s of silence, and as the last frame: every phase's largest tap
    # is 0.97216796875 < 1, so the interpolator reads at most 0.9 * 0.97216796875 and the true
    # peak is the sample peak, f32(0.9), by hand.
    lone = 20.0 * math.log10(f32(0.9))
    for name, before in (("a lone sample", 24000), ("a lone sample as the last frame", 47999)):
        segments = [silence(Fraction(before, SR)), segment(Fraction(1, SR), SR, amplitude=0.9,
                                                           hz=0, shape="constant")]
        if before < 47999:
            segments.append(silence(Fraction(47999 - before, SR)))
        cases.append({"name": name, "signal": {"rate": SR, "segments": segments},
                      "checks": [summary_check(r, lone, 0.001, 0.001,
                                               "by hand: f32(0.9); the taps never reach 1")
                                 for r in ("sample_peak", "true_peak")]})
    low = [segment(20, 44100, -20.0, hz=40)]
    cases.append({"name": "40 Hz at 44.1 kHz", "signal": {"rate": 44100, "segments": low},
                  "checks": [summary_check("integrated", steady_loudness([(0.1, 40), (0.1, 40)]),
                                           0.005, 0.005,
                                           "[BS1770] Tables 1 and 2: |H|^2 at 40 Hz; the fit "
                                           "deviates by 0.0038 there")]})
    for rate in (22050, 44100, 96000, 192000):
        for hz in (100, 1000):
            tol = RATE_TOLERANCE[rate]
            cases.append({"name": "%d Hz at %g kHz" % (hz, rate / 1000),
                          "signal": {"rate": rate, "segments": [segment(5, rate, -20.0, hz=hz)]},
                          "checks": [summary_check("integrated",
                                                   steady_loudness([(0.1, hz), (0.1, hz)]),
                                                   tol, tol,
                                                   "[BS1770] Tables 1 and 2: |H|^2 at %d Hz; "
                                                   "the fit's known deviation at this rate as "
                                                   "tolerance" % hz)]})
    # +-f32's largest value in the pattern + + - - (a square at fs/4): every sample is finite,
    # the interpolated peak (about 1.41 times it) is not as f32, so the true peak is held at
    # f32's largest value, which is also the sample peak, by hand.
    huge = segment(4, SR, amplitude=F32_MAX, hz=SR // 4, shape="square")
    largest = 20.0 * math.log10(F32_MAX)
    cases.append({"name": "full-scale floats", "signal": {"rate": SR, "segments": [huge]},
                  "checks": [summary_check(r, largest, 0.001, 0.001,
                                           "by hand: f32's largest value; the interpolated "
                                           "peak above it is held there")
                             for r in ("sample_peak", "true_peak")]})
    apart = {"rate": SR, "segments": [tone(5, -20.0)], "right_segments": [tone(5, -30.0, hz=100)]}
    cases.append({"name": "left and right apart", "signal": apart,
                  "checks": [summary_check("integrated",
                                           steady_loudness([(0.1, 1000),
                                                            (math.pow(10.0, -1.5), 100)]),
                                           0.005, 0.005,
                                           "[BS1770] Tables 1 and 2: |H|^2 of each side's tone")]})
    # 5 s at -40 dBFS, then 10 s at -20 dBFS with a NaN (on both sides) or an inf and a -inf
    # (one a side) on its crests just after 5 s. The expects are this script's reading of the
    # same signal with silence at those samples, in f64 ("measured").
    programme = [tone(5, -40.0), tone(10, -20.0)]
    for name, bad in (("a NaN in the programme", [{"frame": 240012, "value": "nan",
                                                     "sides": [0, 1]}]),
                      ("an inf in the programme", [{"frame": 240012, "value": "inf", "sides": [0]},
                                                   {"frame": 240036, "value": "-inf",
                                                    "sides": [1]}])):
        clean = "this script's reading of the signal with silence at the bad samples, in f64"
        cases.append({"name": name,
                      "signal": {"rate": SR, "segments": programme, "non_finite": bad},
                      "checks": [summary_check(r, "measured", 0.001, 0.001, clean)
                                 for r in ("integrated", "range", "true_peak", "sample_peak")]
                      + [summary_check("non_finite", 2, 0, 0, "the bad samples, counted")]})
    return cases


def wrong_rate_reading():
    """What the 44.1 kHz 40 Hz tone would read through the 48 kHz coefficients: proof the case
    tells the rates apart (it must miss its tolerance by far)."""
    (b0, b1, b2, a1, a2), (c1, c2) = k_coefficients(48000)
    z = cmath.exp(-2j * math.pi * 40 / 44100)
    h = ((b0 + b1 * z + b2 * z * z) / (1.0 + a1 * z + a2 * z * z)
         * (1.0 - 2.0 * z + z * z) / (1.0 + c1 * z + c2 * z * z))
    return OFFSET + 10.0 * math.log10(2 * 0.01 / 2.0 * abs(h) ** 2)


def fill_measured_expects(case, got):
    """The NaN and inf cases' expects: the record loop's reading of the same signal with silence
    at the bad samples (`measure` reads it so)."""
    for check in case["checks"]:
        if check["expect"] == "measured":
            check["expect"] = got[check["reading"]]


def oracle_of(check, got):
    reading = check["reading"]
    if "span" not in check:
        return got[reading]
    lo, hi = check["span"]
    if check["kind"] == "every":
        values = [v for end, v in got[reading] if lo <= end <= hi]
        known = [v for v in values if v is not None]
        assert len(known) == len(values), check
        return [min(known), max(known)] if known else None
    known = [v for end, v in got[reading] if lo < end <= hi and v is not None]
    return max(known) if known else None


def passes(check, value):
    if check["expect"] is None or value is None:
        return check["expect"] is None and value is None
    values = value if isinstance(value, list) else [value]
    return all(check["expect"] - check["below"] - 1e-12 <= v <= check["expect"] + check["above"]
               + 1e-12 for v in values)


def cli_cases():
    """The cases the command line renders, fed to an input channel at unity: 240 BPM, so a bar
    is 1 s and a render of `bars` bars is the signal frame for frame (padded with silence where
    the signal is shorter, which moves no peak: 3341-19 only reads its true peak)."""
    return [{"case": "3341-1", "project": "p40_input_48k.json", "bars": 20},
            {"case": "3341-19", "project": "p40_input_48k.json", "bars": 1},
            {"case": "3342-1", "project": "p40_input_48k.json", "bars": 40},
            {"case": "40 Hz at 44.1 kHz", "project": "p40_input_44k.json", "bars": 20},
            {"case": "left and right apart", "project": "p40_input_48k.json", "bars": 5},
            {"case": "a NaN in the programme", "project": "p40_input_48k.json", "bars": 15},
            {"case": "an inf in the programme", "project": "p40_input_48k.json", "bars": 15},
            {"case": "full-scale floats", "project": "p40_input_48k.json", "bars": 4}]


def project(rate):
    return {"format_version": 6, "sample_rate": rate, "tempo_mbpm": MBPM, "ppq": PPQ,
            "next_channel_id": 2,
            "channels": [{"id": 1, "name": "Feed", "kind": "input",
                          "input": {"device": "", "channels": {"stereo": [0, 1]}},
                          "volume": 1.0, "pan": 0.0, "mute": False}],
            "patterns": [{"id": 1, "name": "Pattern 1", "length_bars": 1, "notes": []}]}


def expected():
    check_table()
    deviation = rate_deviation()
    check_doc_bounds(deviation)
    cases = ebu_cases() + messy_cases()
    for case in cases:
        needs = {c["reading"] for c in case["checks"]}
        got = measure(case["signal"], needs)
        case["frames"] = got["frames"]
        fill_measured_expects(case, got)
        for check in case["checks"]:
            check["oracle"] = oracle_of(check, got)
            check["oracle_passes"] = passes(check, check["oracle"])
    return {"format": 1, "cases": cases, "cli": cli_cases(),
            "wrong_rate_reading": wrong_rate_reading(), "rate_deviation": deviation}


def files():
    e = expected()
    return {"p40_expected.json": (json.dumps(e, indent=1) + "\n").encode(),
            "p40_input_48k.json": (J(project(SR)) + "\n").encode(),
            "p40_input_44k.json": (J(project(44100)) + "\n").encode()}, e


# --- --measure ---------------------------------------------------------------------------------

def read_float_wav(path):
    """A 32-bit float WAV's rate and its left and right values (RIFF read by hand: `wave` reads
    PCM only). WAVE_FORMAT_IEEE_FLOAT, or EXTENSIBLE with the float sub-format."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        sys.exit("%s: not a WAV file" % path)
    pos, fmt, samples = 12, None, None
    while pos + 8 <= len(data):
        tag, size = data[pos:pos + 4], struct.unpack("<I", data[pos + 4:pos + 8])[0]
        body = data[pos + 8:pos + 8 + size]
        if tag == b"fmt ":
            fmt = struct.unpack("<HHIIHH", body[:16]) + (body[24:26] if len(body) >= 26 else b"",)
        elif tag == b"data":
            samples = body
        pos += 8 + size + (size & 1)
    if fmt is None or samples is None:
        sys.exit("%s: no fmt or data chunk" % path)
    tag, channels, rate, _, _, bits, sub = fmt
    is_float = tag == 3 or (tag == 0xFFFE and sub == b"\x03\x00")
    if not is_float or bits != 32 or channels != 2:
        sys.exit("%s: not 32-bit float stereo" % path)
    values = array("f")
    values.frombytes(samples[:len(samples) // 8 * 8])
    if sys.byteorder != "little":
        values.byteswap()
    return rate, values[0::2], values[1::2]


def report(path):
    rate, left, right = read_float_wav(path)
    bad = 0
    for side in (left, right):
        for n, v in enumerate(side):
            if not math.isfinite(v):
                side[n] = 0.0
                bad += 1
    records, _ = stereo_records(left, right, rate)
    r = readings(records, set())
    frames = len(left)
    return {"format": 1, "sample_rate": rate, "frames": frames, "seconds": frames / rate,
            "integrated_lufs": integrated(r["blocks"]),
            "loudness_range_lu": loudness_range(r["windows"]),
            "true_peak_dbtp": db(max(side_peak(left, rate), side_peak(right, rate))),
            "sample_peak_dbfs": db(max(sample_peak(left), sample_peak(right))),
            "non_finite_samples": bad}


def show(e):
    failed = []
    for case in e["cases"]:
        for check in case["checks"]:
            ok = check["oracle_passes"]
            if not ok:
                failed.append(case["name"])
            print("%-28s %-11s expect %-6s -%s/+%s  oracle %s%s" % (
                case["name"], check["reading"], check["expect"], check["below"], check["above"],
                check["oracle"], "" if ok else "  OUTSIDE"))
    print("44.1 kHz 40 Hz through the 48 kHz coefficients would read %.4f" %
          e["wrong_rate_reading"])
    for rate, (low, high) in e["rate_deviation"].items():
        print("fit against the tables at %6s Hz: %+.4f to %+.4f LU (documented %+.2f to %+.2f)"
              % (rate, low, high, *DOC_BOUNDS[int(rate)]))
    return failed


def main():
    args = sys.argv[1:]
    if len(args) == 2 and args[0] == "--measure":
        print(J(report(args[1])))
        return
    if len(args) == 2 and args[0] in ("--write", "--check"):
        written, e = files()
        stale = []
        for path, content in sorted(written.items()):
            target = os.path.join(args[1], path)
            if args[0] == "--write":
                with open(target, "wb") as f:
                    f.write(content)
            else:
                try:
                    with open(target, "rb") as f:
                        same = f.read() == content
                except OSError:
                    same = False
                if not same:
                    stale.append(path)
        if stale:
            sys.exit("not what gen_p40_expected.py writes: " + ", ".join(stale))
        if args[0] == "--check":
            return
    elif args:
        sys.exit(__doc__)
    else:
        e = expected()
    failed = show(e)
    if failed:
        sys.exit("oracle outside the documents' tolerance: " + ", ".join(sorted(set(failed))))


if __name__ == "__main__":
    main()
