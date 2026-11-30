"""Known answers for tempo detection: the tempo of a sound read from its hits, and the two
actions that use it on an audio clip (Fit to song, Use as song tempo).

Expected values come from the rules written out below and from each sound's construction, never
from engine code. A hit is what gen_p39's onset rule says it is (this generator imports
onset_hits at its own rise, 2.5); everything after the hits is integer arithmetic, so the
command line, the app and this script agree bit for bit on any platform. The truth of each case
is the tempo its sound was built at (clicks put at the tick -> sample frames); each case is held
twice: the program must give this script's reading exactly (milli-BPM, level, source, ticks),
and that reading must lie within the case's tolerance of the truth.

The sounds: 16-bit PCM (mono, or two equal sides), built from + - * / and a seeded linear
congruential generator alone (no sin, cos or log), so their bytes are the same everywhere. A
decoded value is q / 32768, exact in f32 and f64.

The rule (f_1 < ... < f_H the hits in frames, sr the rate, PPQ 96, tempos in milli-BPM):
  pairs       h[b] = #{i < j : d = f_j - f_i <= 4 sr, b = (d + 64) // 128}
  comb        G(x) = sum of h[b] for |b - x| <= x // 64 + 1; C(p) = G(p) + G(2p) + G(3p) + G(4p)
              for p from ceil(60 sr / (200 * 128)) to (60 sr) // (60 * 128) (60 to 200 BPM);
              p* = the first maximum scanning from the slowest p; no pairs: no beat
  peak        q_ok = C(p*) * (number of p) >= 2 * (sum of C(p))
  walk        P0 = 128 p*, tau = P0 // 16. The anchor: the earliest hit (from the hit after
              the last segment's last) with a hit within tau of each of f + k P0, k = 1..3.
              Forward n = 1, 2, ...: the predicted frame is f_anchor + n P0 while one point is
              fitted, then the least-squares line through the fitted points (n, f):
              P = (M Snf - Sn Sf) / (M Snn - Sn^2), a = (Sf - P Sn) / M, exact rationals; the
              hit nearest the prediction within tau (after the last taken; the earlier on a
              tie) is taken and refitted; 8 beats in a row without one, or a prediction past
              the last hit by more than tau, end the walk. Back n = -1, -2, ... the same, among
              the hits before the first taken and after the last segment's. Then the next
              segment from the hit after this one's last
  grid        the walk's line puts beat n at a + P n; a beat splits in k when a hit lies within
              P / (16 k) (1/16 of the beat k times as fast) of a + P (n + j / k) for every j in
              1..k-1; "most beats" = at least half of the M points taken
  thirds      when most beats split in 3: the walk again at P0 = floor(P / 3); it replaces the
              first when its tempo (round(60000 sr / P)) lies within 60..200 BPM, it spans the
              first's beats (s3 >= 3 s - 2), its share of beats taken is no smaller (M3 s >=
              M s3) and its mean distance from its line no larger (floor(1000 spread / (M den))
              in milli-frames, its own no more than the first's; why the span: a jittered fast
              walk breaks off, and 3 beats taken of 3 fit any grid). The level is then at most
              unsure, unless the faster walk took a larger
              share (M3 s > M s3): the hits fit a grid three times as fast and no less well, or
              the slower one with a hit on every third of its beats; neither is sure
  halves      the walk's two halves of 8 beats or more each whose periods differ by more than 2%
              (50 |P1 - P2| > min) say the tempo changes. Span s = n_last - n_first + 1 (beats,
              both ends counted), M the points; spread: tight when 100 * sum |f_i - (a + P n_i)|
              <= sr M (10 ms on average), loose at 40 (25 ms)
  double_ok   most beats split in 2 (hits at the walked beats' midpoints)
  octave      T = round(60000 sr / P); candidates T / 2 (kept within 60..200 BPM), T (always),
              2T (within 60..200 BPM and double_ok), the nearest the song's tempo S by ratio:
              of c1 < c2, c1 wins when c1 c2 > S^2 (a tie goes to c2). The beat P' = P scaled
  length      for the part the clip plays (its first frame x0, L frames): b = round(L / P');
              the length is the evidence when 4 <= b <= 64, 16 |L - b P'| <= P', the length's
              tempo agrees with the beats' within 1/300 (300 |L - b P'| <= L: 0.33%; why: the
              fit of an exact 2-bar cut whose hits jitter by up to 5 ms is off by 0.041% in
              case 12 (8x inside the bound) and by at most 0.29% over 1100 such hit lists at 80
              to 180 BPM (1.15x), while the field set's 2-bar loops cut 0.7% and 0.75% long (cases
              13 is one) must read from their beats (2.1x outside)) and the fit's beat grid
              passes within P / 16 of x0.
              Then T = round(60000 sr b / L), ticks = b PPQ (the part holds b beats)
  rounding    from the beats alone: within 20 mBPM of a multiple of 250, that multiple; else
              to 10 mBPM. Halves round up throughout
  level       sure: (s >= 16 or the length with b >= 8), 4M >= 3s, tight, q_ok, not capped by
              the thirds. Unsure: s >= 8,
              2M >= s, loose. Else a guess when the part is under 30 s and some block of the
              sound is over the onset floor: n in 1, 2, 4, 8, 16 bars of the song's signature
              (bar_ticks), T(n) = round(60000 sr n bar_ticks / (PPQ L)) within 60..200 BPM, the
              nearest S by the same ratio rule, ticks = n bar_ticks. Else none. Tempo changes:
              "changes", no tempo
Fit to song: the clip's end moved to start + ticks (the length evidence or the guess), else
start + round(L T PPQ / (60000 sr)), through the Alt edge drag's stretch rule (gen_p39 / arc:
T_new = round(T_old len_new / played), the offset scaled the same, the clip's own mode or
Stretch). Use as song tempo: the song's tempo set to T and the clip trimmed to that many ticks,
one step.

Usage: gen_p44_expected.py [--write DIR | --check DIR | --holdout DIR]
  --holdout DIR writes p44_holdout.json's sounds into DIR and prints this script's reading of
  each beside its truth (and into DIR/readings.json), exit status 1 on any FAIL; the command
  line's test reads the same sounds through the binary. Run it at the end of a slice only (see
  that file).
"""
import bisect, importlib.util, json, os, struct, sys

HERE = os.path.dirname(os.path.abspath(__file__))


def module(name):
    """A generator beside this one, whose functions restate rules this one shares."""
    sys.dont_write_bytecode = True                   # no __pycache__ beside the fixtures
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


P39 = module("gen_p39_expected")
PPQ = 96
BLOCK = 128
FLOOR = P39.ONSET_FLOOR
SLOWEST, FASTEST = 60_000, 200_000                   # the beats read, in milli-BPM
MISSES = 8
AGREE = 300                                          # the length's tempo within 1/300 of the beats'
GUESS_BARS = [1, 2, 4, 8, 16]


def J(d): return json.dumps(d, separators=(",", ":"), ensure_ascii=False)


def half_up(n, d): return (2 * n + d) // (2 * d)


# ---------- the sounds ----------
class Lcg:
    def __init__(self, seed): self.x = seed & 0xFFFFFFFF

    def next(self):
        self.x = (self.x * 1664525 + 1013904223) & 0xFFFFFFFF
        return self.x

    def noise(self):
        """In [-1, 1), a multiple of 2^-23: exact."""
        return (self.next() >> 8) / 8388608.0 - 1.0


HIT_FRAMES = {"click": 600, "kick": 6000, "snare": 4000, "hat": 1200, "crash": 30000}


def hit_value(kind, k, h, noise):
    """Frame k of a hit of height h: frame 0 is h itself (the onset frame), then a decay."""
    n = HIT_FRAMES[kind]
    if k == 0: return h
    left = 1.0 - k / n
    if kind == "kick": return h * left * left * (1.0 if (k // 60) % 2 == 0 else -1.0)
    if kind == "crash": return h * left * noise.noise()
    return h * left * left * noise.noise()


def frame_of(recipe, tick):
    """The frame of `tick`: the one tick rule at a steady tempo; along a drift each beat k
    lasts 60 sr 1000 // T_k frames, T_k going linearly from tempo to tempo_to over the beats."""
    rate, tempo = recipe["rate"], recipe["tempo"]
    to = recipe.get("tempo_to")
    if to is None: return tick * 60 * rate * 1000 // (tempo * PPQ)
    beats = recipe["beats"] + recipe.get("lead", 0)
    beat, into = divmod(tick, PPQ)
    at, length = 0, 0
    for k in range(beat + 1):
        t = tempo + (to - tempo) * k // max(1, beats - 1)
        length = 60 * rate * 1000 // t
        if k < beat: at += length
    return at + into * length // PPQ


def build(recipe):
    """The 16-bit values of a recipe's sound, one list per side."""
    rate, seed = recipe["rate"], recipe["seed"]
    lead, beats = recipe.get("lead", 0), recipe["beats"]
    end_ticks = recipe.get("end_ticks", (lead + beats) * PPQ)
    frames = recipe.get("frames") or frame_of(recipe, end_ticks)
    values = [0.0] * frames
    draws, shapes, bed = Lcg(seed), Lcg(seed * 7 + 1), Lcg(seed * 13 + 5)
    jitter = recipe.get("jitter_ms", 0) * rate // 1000
    hits = []
    for layer in recipe.get("layers", []):
        for start in range(lead * PPQ, (lead + beats) * PPQ, layer["every"]):
            for offset in layer["at"]:
                dropped = draws.next() % 100 < recipe.get("drop", 0)
                vary = layer.get("vary", 0) * (draws.next() % 1000) / 100000.0
                shift = draws.next() % (2 * jitter + 1) - jitter if jitter else 0
                if not dropped:
                    at = max(0, frame_of(recipe, start + offset) + shift)
                    hits.append((at, layer["hit"], layer["height"] * (1.0 - vary)))
    for _ in range(recipe.get("ghosts", 0)):
        tick = lead * PPQ + (draws.next() % (beats * 4)) * (PPQ // 4)
        hits.append((frame_of(recipe, tick), "snare", 0.06))
    if recipe.get("crash") is not None:
        hits.append((frame_of(recipe, recipe["crash"] * PPQ), "crash", 0.5))
    for at, kind, h in sorted(hits, key=lambda hit: (hit[0], hit[1])):
        for k in range(min(HIT_FRAMES[kind], frames - at)):
            values[at + k] += hit_value(kind, k, h, shapes)
    pad = recipe.get("pad")
    if pad:
        y = 0.0
        for k in range(min(pad["frames"], frames)):
            y += (bed.noise() - y) / 16.0
            rise = min(1.0, k / pad["rise"]) if pad["rise"] else 1.0
            values[k] += 2.0 * pad["height"] * rise * y
    if recipe.get("noise"):
        a = recipe["noise"]
        for k in range(frames): values[k] += a * bed.noise()
    if recipe.get("dc"):
        for k in range(frames): values[k] += recipe["dc"]
    q = [max(-32768, min(32767, int((v * 32768.0 + 0.5) // 1))) for v in values]
    return [q] * recipe["sides"]


def wav16(rate, sides):
    n = len(sides)
    flat = [v for frame in zip(*sides) for v in frame]
    data = struct.pack("<%dh" % len(flat), *flat)
    fmt = struct.pack("<HHIIHH", 1, n, rate, rate * 2 * n, 2 * n, 16)
    body = b"WAVE" + b"fmt " + struct.pack("<I", 16) + fmt + b"data" + struct.pack(
        "<I", len(data)) + data
    return b"RIFF" + struct.pack("<I", len(body)) + body


def decoded(sides): return [[v / 32768.0 for v in side] for side in sides]


# ---------- the rule ----------
def sounding(sides):
    """Whether some block's energy is over the onset floor (finite: these values always are)."""
    frames = list(zip(*sides))
    for b in range(0, len(frames), BLOCK):
        e = 0.0
        for frame in frames[b:b + BLOCK]:
            for v in frame: e += v * v
        if e > FLOOR: return True
    return False


def comb(hits, rate):
    reach = 4 * rate
    h = [0] * ((reach + 64) // 128 + 1)
    for i, a in enumerate(hits):
        for b in hits[i + 1:]:
            if b - a > reach: break
            h[(b - a + 64) // 128] += 1
    prefix = [0]
    for v in h: prefix.append(prefix[-1] + v)

    bins, pairs = len(h), prefix[-1]

    def window(x):
        w = x // 64 + 1
        return max(0, x - w), min(bins - 1, x + w)

    def G(x):
        lo, hi = window(x)
        return prefix[hi + 1] - prefix[lo] if lo <= hi else 0

    def C(p): return G(p) + G(2 * p) + G(3 * p) + G(4 * p)

    def above(p):
        """C(p) less the pairs its windows would hold if the pairs lay evenly over the bins,
        times the bins: a wider window (a slower beat's) gains nothing from spread pairs."""
        out = 0
        for k in (1, 2, 3, 4):
            lo, hi = window(k * p)
            out += G(k * p) * bins - max(0, hi - lo + 1) * pairs
        return out
    lo, hi = -(-60 * rate // (FASTEST // 1000 * 128)), 60 * rate // (SLOWEST // 1000 * 128)
    best, top, total = None, None, 0
    for p in range(hi, lo - 1, -1):
        total += C(p)
        a = above(p)
        if C(p) > 0 and (top is None or a > top): best, top = p, a
    if best is None: return None
    # The beat's frames from the pairs its four windows hold: their mean lag, each window's
    # lags over k (12 / k keeps it whole), so a beat between two blocks starts where it is.
    num = den = 0
    for k in (1, 2, 3, 4):
        lo_k, hi_k = window(k * best)
        for b in range(lo_k, hi_k + 1):
            num += 128 * b * h[b] * (12 // k)
            den += 12 * h[b]
    return {"p": best, "p0": num // den if den else 128 * best,
            "q_ok": C(best) * (hi - lo + 1) >= 2 * total}


WINDOW = 8                                           # the points a prediction is drawn from


def sums(points):
    return (len(points), sum(n for n, _ in points), sum(f for _, f in points),
            sum(n * n for n, _ in points), sum(n * f for n, f in points))


def period(points):
    """The least-squares beat through (n, f) points: pn / pd frames."""
    m, sn, sf, snn, snf = sums(points)
    return m * snf - sn * sf, m * snn - sn * sn


def predict(points, n):
    """(num, den): the frame num / den the least-squares line through `points` puts beat n at."""
    m, sn, sf, snn, snf = sums(points)
    pn, pd = period(points)
    return sf * pd - pn * sn + pn * n * m, m * pd


def nearest(hits, lo, hi, num, den, tau, step):
    """The hit of index lo..hi (inclusive, scanned by step) nearest num / den within tau; the
    earlier on a tie."""
    best, gap = None, None
    j = lo
    while (j <= hi if step > 0 else j >= hi):
        f = hits[j] * den
        if step > 0 and f > num + tau * den: break
        if step < 0 and f < num - tau * den: break
        d = abs(f - num)
        if d <= tau * den and (best is None or d < gap or (step < 0 and d == gap)):
            best, gap = j, d
        j += step
    return best


def walk(hits, p0, tau):
    """The beats taken, (n, frame) rising, from the best-supported anchor; None without one."""
    def near(x):
        i = bisect.bisect_left(hits, x - tau)
        return i < len(hits) and hits[i] <= x + tau
    anchor, support = None, 0
    for i, f in enumerate(hits):
        if all(near(f + k * p0) for k in (1, 2, 3)):
            s = sum(1 for k in range(1, 9) if near(f + k * p0))
            if s > support: anchor, support = i, s
    if anchor is None: return None
    points = [(0, hits[anchor])]
    first = last = anchor
    for step in (1, -1):
        n, misses = 0, 0
        while True:
            n += step
            near_end = points[-WINDOW:] if step > 0 else points[:WINDOW]
            if len(near_end) < 2: num, den = hits[anchor] + n * p0, 1
            else: num, den = predict(near_end, n)
            if step > 0: j = nearest(hits, last + 1, len(hits) - 1, num, den, tau, 1)
            else: j = nearest(hits, first - 1, 0, num, den, tau, -1)
            if j is None:
                misses += 1
                gone = (num - tau * den > hits[-1] * den if step > 0
                        else num + tau * den < hits[0] * den)
                if misses == MISSES or gone: break
                continue
            misses = 0
            if step > 0: points.append((n, hits[j])); last = j
            else: points.insert(0, (n, hits[j])); first = j
    return points


def line(points):
    """The least-squares line through (n, f) points: the beat pn / pd, beat n at (A + pn M n) / D."""
    m, sn, sf, snn, snf = sums(points)
    pn, pd = m * snf - sn * sf, m * snn - sn * sn
    return pn, pd, sf * pd - pn * sn, m * pd


def spread(points):
    """The sum of the points' distances from their line, times D; and D."""
    pn, pd, a, d = line(points)
    m = len(points)
    return sum(abs(f * d - a - pn * m * n) for n, f in points), d


def mean_milli(points):
    """The points' mean distance from their line in milli-frames, rounded down."""
    total, d = spread(points)
    return 1000 * total // (len(points) * d)


def span(points): return points[-1][0] - points[0][0] + 1


def split(hits, points, k):
    """The walked beats with a hit within P / (16 k) of a + P (n + j / k) for every j in 1..k-1."""
    pn, pd, a, d = line(points)
    m, count = len(points), 0
    for n, _ in points:
        ok = True
        for j in range(1, k):
            num, den = k * a + pn * m * (k * n + j), k * d       # the point num / den
            i = bisect.bisect_left(hits, -(-num // den))         # the first hit at or after it
            if not any(16 * abs(hits[c] * den - num) <= pn * m for c in (i - 1, i)
                       if 0 <= c < len(hits)):
                ok = False
                break
        count += ok
    return count


def analyse(hits, rate, frames, loud):
    """What the reading needs of a sound, whatever the part a clip plays or the song's tempo."""
    out = {"rate": rate, "frames": frames, "sounding": loud, "fit": None, "changes": False}
    peak = comb(hits, rate) if len(hits) > 1 else None
    if peak is None: return out
    p0 = peak["p0"]
    points = walk(hits, p0, p0 // 16)
    if points is None or len(points) < 2: return out
    # A beat that splits in three: the comb's wider windows at 3p and 4p can pick a third of a
    # jittered fast beat (200 BPM read at 66.67, sure, before this split was checked).
    capped = False
    if 2 * split(hits, points, 3) >= len(points):
        capped = True
        pn, pd, _, _ = line(points)
        p3 = pn // (3 * pd)
        fast = walk(hits, p3, p3 // 16) if p3 > 0 else None
        if fast is not None and len(fast) >= 2:
            fn, fd, _, _ = line(fast)
            t3 = half_up(60000 * rate * fd, fn) if fn > 0 and fd > 0 else 0
            m, s, m3, s3 = len(points), span(points), len(fast), span(fast)
            if (SLOWEST <= t3 <= FASTEST and s3 >= 3 * s - 2 and m3 * s >= m * s3
                    and mean_milli(fast) <= mean_milli(points)):
                capped = m3 * s == m * s3
                points = fast
    # A tempo that drifts bends the walk: its two halves, fitted apart, differ.
    halves = [points[:len(points) // 2], points[len(points) // 2:]]
    if all(len(h) >= 2 and h[-1][0] - h[0][0] + 1 >= 8 for h in halves):
        (n1, d1), (n2, d2) = period(halves[0]), period(halves[1])
        a, b = n1 * d2, n2 * d1
        out["changes"] = 50 * abs(a - b) > min(a, b)
    m = len(points)
    spread, den = 0, 1
    for n, f in points:
        num, den = predict(points, n)
        spread += abs(f * den - num)
    out["fit"] = {"sums": sums(points), "span": points[-1][0] - points[0][0] + 1,
                  "tight": 100 * spread <= rate * m * den, "loose": 40 * spread <= rate * m * den,
                  "q_ok": peak["q_ok"], "double_ok": 2 * split(hits, points, 2) >= m,
                  "capped": capped}
    return out


def nearest_song(cands, song):
    """Of candidates (num, den, x) rising, the one nearest the song's tempo by ratio."""
    best = cands[0]
    for c in cands[1:]:
        if not best[0] * c[0] > song * song * best[1] * c[1]: best = c
    return best


def reading(a, x0, L, song, bar_ticks):
    """(level, source, mbpm, ticks) of the part of L frames from x0 of an analysed sound."""
    rate, fit = a["rate"], a["fit"]
    if a["changes"]: return ("changes", "none", None, None)
    if fit is not None:
        m, sn, sf, snn, snf = fit["sums"]
        pn, pd = m * snf - sn * sf, m * snn - sn * sn
        t = half_up(60000 * rate * pd, pn)
        cands = []
        if 2 * SLOWEST <= t <= 2 * FASTEST: cands.append((t, 2, (1, 2)))
        cands.append((t, 1, (1, 1)))
        if fit["double_ok"] and SLOWEST <= 2 * t <= FASTEST: cands.append((2 * t, 1, (2, 1)))
        up, down = nearest_song(cands, song)[2]
        bn, bd = pn * down, pd * up                  # the beat P' = bn / bd frames
        length, b = False, 0
        if L > 0:
            b = half_up(L * bd, bn)
            an, ad = sf * pd - pn * sn, m * pd       # the grid's first beat a = an / ad
            r, unit = x0 * ad - an, pn * m           # in 1 / ad frames
            k = (2 * r + unit) // (2 * unit)
            on_grid = 16 * abs(r - k * unit) <= unit
            off = abs(L * bd - b * bn)               # the length less b beats, in 1 / bd frames
            length = 4 <= b <= 64 and 16 * off <= bn and AGREE * off <= L * bd and on_grid
        if length:
            mbpm, source, ticks = half_up(60000 * rate * b, L), "length", b * PPQ
        else:
            exact = 60000 * rate * bd                # mBPM = exact / bn
            snap = half_up(exact, 250 * bn) * 250
            mbpm = snap if abs(exact - snap * bn) <= 20 * bn else half_up(exact, 10 * bn) * 10
            source, ticks = "beats", None
        s = fit["span"]
        if ((s >= 16 or (length and b >= 8)) and 4 * m >= 3 * s and fit["tight"]
                and fit["q_ok"] and not fit["capped"]):
            return ("sure", source, mbpm, ticks)
        if s >= 8 and 2 * m >= s and fit["loose"] and fit["q_ok"]:
            return ("unsure", source, mbpm, ticks)
    if 0 < L < 30 * rate and a["sounding"]:
        cands = []
        for n in GUESS_BARS:
            t = half_up(60000 * rate * n * bar_ticks, PPQ * L)
            if SLOWEST <= t <= FASTEST: cands.append((t, 1, n))
        if cands:
            t, _, n = nearest_song(cands, song)
            return ("guess", "guess", t, n * bar_ticks)
    return ("none", "none", None, None)


def read_sound(sides, rate):
    hits = [f for f, _, _ in P39.onset_hits(decoded(sides))]
    return analyse(hits, rate, len(sides[0]), sounding(decoded(sides))), hits


# ---------- the cases ----------
KIT = [{"hit": "kick", "every": 192, "at": [0], "height": 0.8},
       {"hit": "snare", "every": 192, "at": [96], "height": 0.6},
       {"hit": "hat", "every": 48, "at": [0], "height": 0.25}]
SOUNDS = {
    "clicks120": {"rate": 16000, "sides": 1, "seed": 11, "tempo": 120000, "beats": 8,
                  "layers": [{"hit": "click", "every": 96, "at": [0], "height": 0.5}]},
    "kit174_5": {"rate": 44100, "sides": 2, "seed": 12, "tempo": 174500, "beats": 16,
                 "end_ticks": 16 * PPQ + 48,
                 "layers": [{"hit": "kick", "every": 96, "at": [0], "height": 0.8},
                            {"hit": "hat", "every": 96, "at": [0, 48], "height": 0.25}]},
    "offbeat84": {"rate": 16000, "sides": 1, "seed": 13, "tempo": 84000, "beats": 16,
                  "layers": [{"hit": "kick", "every": 96, "at": [0], "height": 0.8},
                             {"hit": "hat", "every": 96, "at": [48], "height": 0.3}]},
    "offbeat86": {"rate": 16000, "sides": 1, "seed": 14, "tempo": 86000, "beats": 8,
                  "layers": [{"hit": "kick", "every": 96, "at": [0], "height": 0.8},
                             {"hit": "hat", "every": 96, "at": [48], "height": 0.3}]},
    "swing90": {"rate": 16000, "sides": 1, "seed": 15, "tempo": 90000, "beats": 8,
                "layers": [{"hit": "kick", "every": 96, "at": [0], "height": 0.8},
                           {"hit": "hat", "every": 96, "at": [64], "height": 0.3}]},
    "loop128": {"rate": 48000, "sides": 1, "seed": 16, "tempo": 128000, "beats": 8,
                "noise": 0.0173, "layers": KIT},
    "loop128_long": {"rate": 48000, "sides": 1, "seed": 16, "tempo": 128000, "beats": 8,
                     "noise": 0.0173, "frames": 181800, "layers": KIT},
    "three_four": {"rate": 16000, "sides": 1, "seed": 17, "tempo": 120000, "beats": 9,
                   "layers": [{"hit": "kick", "every": 288, "at": [0], "height": 0.8},
                              {"hit": "snare", "every": 288, "at": [96, 192], "height": 0.5}]},
    "silence": {"rate": 48000, "sides": 1, "seed": 18, "tempo": 120000, "beats": 2},
    "dc": {"rate": 48000, "sides": 1, "seed": 19, "tempo": 120000, "beats": 2, "dc": 0.0005},
    "pad": {"rate": 16000, "sides": 1, "seed": 20, "tempo": 120000, "beats": 8,
            "pad": {"frames": 64000, "rise": 16000, "height": 0.4}},
    "messy100": {"rate": 16000, "sides": 1, "seed": 21, "tempo": 100000, "beats": 16, "lead": 4,
                 "pad": {"frames": 48000, "rise": 16000, "height": 0.3},
                 "layers": [{"hit": "kick", "every": 96, "at": [0], "height": 0.8, "vary": 30},
                            {"hit": "snare", "every": 192, "at": [96], "height": 0.6, "vary": 30},
                            {"hit": "hat", "every": 48, "at": [0], "height": 0.2, "vary": 50}],
                 "jitter_ms": 12, "drop": 10, "ghosts": 6, "crash": 4},
    "drift": {"rate": 16000, "sides": 1, "seed": 22, "tempo": 110000, "tempo_to": 130000,
              "beats": 32,
              "layers": [{"hit": "kick", "every": 96, "at": [0], "height": 0.8},
                         {"hit": "hat", "every": 96, "at": [48], "height": 0.25}]},
    # Clicks at 200 BPM jittered by up to 18 ms: the comb picks a third of the beat (66.67
    # BPM), which the rule before the thirds' split read as sure.
    "thirds200": {"rate": 22050, "sides": 1, "seed": 33, "tempo": 200000, "beats": 39,
                  "jitter_ms": 18,
                  "layers": [{"hit": "click", "every": 96, "at": [0], "height": 0.5}]},
    # Two bars cut exactly, the hits jittered by up to 5 ms: the length still counts.
    "loop2_jitter5": {"rate": 24000, "sides": 1, "seed": 40, "tempo": 136000, "beats": 8,
                      "jitter_ms": 5, "layers": KIT},
    # Two bars cut 0.7% long (within 1/16 beat of 8 beats): the beats, not the length.
    "loop2_long": {"rate": 24000, "sides": 1, "seed": 41, "tempo": 126000, "beats": 8,
                   "frames": 92068, "layers": KIT},
    # A kick on each beat with two clicks after it, set apart on the odd beats: the comb picks
    # the half (60), every walked beat's midpoint holds a hit, so 120 is offered.
    "double120": {"rate": 48000, "sides": 1, "seed": 31, "tempo": 120000, "beats": 16,
                  "layers": [{"hit": "click", "every": 96, "at": [0], "height": 0.8},
                             {"hit": "click", "every": 192, "at": [13, 26], "height": 0.3},
                             {"hit": "click", "every": 192, "at": [113, 127], "height": 0.3}]},
}
# (case, sound, song tempo, truth, tolerance, levels allowed, what else is held)
CASES = [
    ("1_clicks120", "clicks120", 120000, 120000, 0, ["sure"], {"source": "length", "ticks": 768}),
    ("2_kit174_5_song170", "kit174_5", 170000, 174500, 0, ["sure", "unsure"], {"source": "beats"}),
    ("2_kit174_5_song120", "kit174_5", 120000, 87250, 0, ["sure", "unsure"], {"source": "beats"}),
    ("3_offbeat84", "offbeat84", 120000, 168000, 0, ["sure", "unsure"], {}),
    ("3_offbeat86", "offbeat86", 120000, 86000, 0, ["sure", "unsure"], {}),
    ("4_swing90", "swing90", 120000, 90000, 0, ["sure", "unsure"], {}),
    ("5_loop128", "loop128", 120000, 128000, 0, ["sure"], {"source": "length", "ticks": 768}),
    ("5_loop128_long", "loop128_long", 120000, 128000, 200, ["sure", "unsure"],
     {"source": "beats"}),
    ("6_three_four", "three_four", 120000, 120000, 0, ["sure", "unsure"],
     {"source": "length", "ticks": 864}),
    ("7_silence", "silence", 120000, None, None, ["none"], {}),
    ("7_dc", "dc", 120000, None, None, ["none"], {}),
    ("8_pad", "pad", 120000, 120000, 0, ["guess"], {"ticks": 768}),
    ("9_messy100", "messy100", 120000, 100000, 300, ["sure", "unsure"], {}),
    ("10_drift", "drift", 120000, None, None, ["changes", "unsure"], {}),
    # Readings the field set (gen_p44_field.py) found wrong, one case each (the rule before their
    # fixes read 66.667 sure, 136.001 sure, 125.125 sure and 60.000 sure).
    ("11_thirds200", "thirds200", 120000, 200000, 300, ["unsure"], {}),
    ("12_loop2_jitter5", "loop2_jitter5", 120000, 136000, 2, ["sure"],
     {"source": "length", "ticks": 768}),
    ("13_loop2_long", "loop2_long", 120000, 126000, 0, ["sure", "unsure"],
     {"source": "beats", "ticks": None}),
    ("14_double120", "double120", 120000, 120000, 0, ["sure"], {"source": "length", "ticks": 1536}),
]
# A case read at a relation of its truth, held at the levels above: the third the comb picks,
# never sure.
READ_AS = {"11_thirds200": [1, 3]}
BAR = 4 * PPQ                                        # the cases' song is in 4/4


def sound_path(name): return "p44_sound/%s.wav" % name


_built = {}


def sound(name):
    if name not in _built:
        recipe = SOUNDS[name]
        sides = build(recipe)
        analysis, hits = read_sound(sides, recipe["rate"])
        _built[name] = (sides, analysis, hits)
    return _built[name]


def case_reading(name, song):
    sides, analysis, _ = sound(name)
    return reading(analysis, 0, len(sides[0]), song, BAR)


def cases():
    out = []
    for name, snd, song, truth, tol, levels, held in CASES:
        level, source, mbpm, ticks = case_reading(snd, song)
        out.append({"name": name, "sound": sound_path(snd), "song_mbpm": song,
                    "truth_mbpm": truth, "tolerance_mbpm": tol, "levels": levels,
                    "read_as": READ_AS.get(name, [1, 1]),
                    "reading": {"level": level, "source": source, "mbpm": mbpm, "ticks": ticks}})
    return out


# ---------- the actions on a clip ----------
RATE = 48000


def t2s(tick, mbpm, rate=RATE): return tick * 60 * rate * 1000 // (mbpm * PPQ)


def project(sound_name, length, tempo=120000, stretch=None):
    clip = {"id": 1, "track": 1, "start": 0, "length": length, "kind": "audio", "channel": 1}
    if stretch: clip["stretch"] = stretch
    return {"format_version": 2, "sample_rate": RATE, "tempo_mbpm": tempo, "ppq": PPQ,
            "next_channel_id": 2,
            "channels": [{"id": 1, "name": "Loop", "kind": "audio",
                          "sample": sound_path(sound_name), "volume": 1.0, "pan": 0.0,
                          "mute": False}],
            "patterns": [{"id": 1, "name": "Pattern 1", "length_bars": 1, "notes": []}],
            "playlist": {"next_track_id": 9, "next_clip_id": 2,
                         "tracks": [{"id": i, "name": "Track %d" % i, "mute": False}
                                    for i in range(1, 9)],
                         "clips": [clip]}}


def fitted(doc, ticks):
    """Fit to song on clip 1, played whole from frame 0: its end at start + ticks through the
    stretch rule: T_new = round(T_old len_new / played), played = min(len_old, T_old - 0)."""
    out = json.loads(J(doc))
    c = out["playlist"]["clips"][0]
    frames = len(sound(doc["channels"][0]["sample"][len("p44_sound/"):-4])[0][0])
    old = t2s(c["start"] + c["length"], doc["tempo_mbpm"]) - t2s(c["start"], doc["tempo_mbpm"])
    new = t2s(c["start"] + ticks, doc["tempo_mbpm"]) - t2s(c["start"], doc["tempo_mbpm"])
    source = c["stretch"]["frames"] if "stretch" in c else frames
    played = min(old, source)
    c["length"] = ticks
    c["stretch"] = {"mode": c.get("stretch", {}).get("mode", "stretch"),
                    "frames": half_up(source * new, played)}
    return out


def used(doc, mbpm, ticks):
    out = json.loads(J(doc))
    out["tempo_mbpm"] = mbpm
    out["playlist"]["clips"][0]["length"] = ticks
    return out


def fit_ticks(level, mbpm, ticks, L, rate=RATE):
    if ticks is not None: return ticks
    return half_up(L * mbpm * PPQ, 60000 * rate)


def actions():
    """The documents Fit to song and Use as song tempo leave, from p44_clip*.json."""
    out = {}
    for name, snd in (("loop", "loop128"), ("long", "loop128_long")):
        frames = len(sound(snd)[0][0])
        length = half_up(frames * 120000 * PPQ, 60000 * RATE)     # as a drop places it
        doc = project(snd, length)
        L = min(t2s(length, 120000), frames)                      # the frames the clip plays
        level, source, mbpm, ticks = reading(sound(snd)[1], 0, L, 120000, BAR)
        end = fit_ticks(level, mbpm, ticks, L)
        out[name] = {"project": doc, "reading": [level, source, mbpm, ticks],
                     "fit": fitted(doc, end), "use": used(doc, mbpm, end)}
    # Song tempo 10: the loop reads 64 (its half, the nearer 10) from 4 of its beats; fitted
    # to 4 beats at 10 BPM it would be stretched 6.4 times, past four: refused.
    out["slow"] = {"project": project("loop128", 60, tempo=10000)}
    return out


def files():
    out = {}
    for name in SOUNDS:
        out[sound_path(name)] = wav16(SOUNDS[name]["rate"], sound(name)[0])
    acts = actions()
    for name in ("loop", "long"):
        for kind in ("project", "fit", "use"):
            suffix = "" if kind == "project" else "_" + kind
            out["p44_clip_%s%s.json" % (name, suffix)] = J(acts[name][kind]).encode()
    out["p44_clip_slow.json"] = J(acts["slow"]["project"]).encode()
    # The strip's "none" picture: 1 s of silence on a clip as long as it.
    out["p44_clip_none.json"] = J(project("silence", 192)).encode()
    expected = {"cases": cases(),
                "actions": {name: acts[name]["reading"] for name in ("loop", "long")}}
    out["p44_expected.json"] = (json.dumps(expected, indent=1) + "\n").encode()
    return out


def sanity():
    """Each reading lies within its case's tolerance of the truth, at a level allowed."""
    bad = []
    for c in cases():
        r, held = c["reading"], dict(CASES[[x[0] for x in CASES].index(c["name"])][6])
        ok = r["level"] in c["levels"]
        if c["truth_mbpm"] is not None:
            up, down = c["read_as"]
            ok = ok and r["mbpm"] is not None and abs(r["mbpm"] * down - c["truth_mbpm"] * up) <= c[
                "tolerance_mbpm"] * down
        if c["name"].startswith("10_"): ok = ok and r["level"] != "sure"
        for k, v in held.items(): ok = ok and r[k] == v
        if not ok: bad.append((c["name"], r))
    if bad: sys.exit("readings off their truth: %r" % bad)
    acts = actions()
    assert acts["loop"]["fit"]["playlist"]["clips"][0]["stretch"] == {"mode": "stretch",
                                                                     "frames": 192000}
    assert acts["loop"]["use"]["tempo_mbpm"] == 128000
    assert t2s(768, 128000) == 180000 == len(sound("loop128")[0][0])
    slow = reading(sound("loop128")[1], 0, 180000, 10000, BAR)
    assert slow == ("unsure", "length", 64000, 384) and t2s(384, 10000) * 10 == 180000 * 64


def holdout(out_dir):
    with open(os.path.join(HERE, "p44_holdout.json")) as f: spec = json.load(f)
    os.makedirs(out_dir, exist_ok=True)
    failed, readings = False, {}
    for case in spec["cases"]:
        recipe = case["sound"]
        sides = build(recipe)
        path = os.path.join(out_dir, case["name"] + ".wav")
        with open(path, "wb") as f: f.write(wav16(recipe["rate"], sides))
        analysis, _ = read_sound(sides, recipe["rate"])
        r = reading(analysis, 0, len(sides[0]), case["song_mbpm"], BAR)
        ok = (r[0] in case["levels"] and r[2] is not None
              and abs(r[2] - case["truth_mbpm"]) <= case["tolerance_mbpm"])
        print("%-24s truth %6d  read %-8s %-6s %s ticks %s  %s" % (
            case["name"], case["truth_mbpm"], r[0], r[1], r[2], r[3], "pass" if ok else "FAIL"))
        failed = failed or not ok
        readings[case["name"]] = {"level": r[0], "source": r[1], "mbpm": r[2], "ticks": r[3]}
    with open(os.path.join(out_dir, "readings.json"), "w") as f: f.write(J(readings) + "\n")
    if failed: sys.exit(1)


def main():
    args = sys.argv[1:]
    if len(args) == 2 and args[0] == "--holdout":
        return holdout(args[1])
    sanity()
    if len(args) == 2 and args[0] in ("--write", "--check"):
        stale = []
        for path, content in sorted(files().items()):
            target = os.path.join(args[1], path)
            if args[0] == "--write":
                os.makedirs(os.path.dirname(target), exist_ok=True)
                with open(target, "wb") as f: f.write(content)
            else:
                try:
                    with open(target, "rb") as f: same = f.read() == content
                except OSError: same = False
                if not same: stale.append(path)
        if stale: sys.exit("not what gen_p44_expected.py writes: " + ", ".join(stale))
        return
    elif args: sys.exit(__doc__)
    for c in cases():
        print("%-22s %s" % (c["name"], c["reading"]))


if __name__ == "__main__":
    main()
