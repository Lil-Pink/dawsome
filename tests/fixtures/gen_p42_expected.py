"""Known answers for Find hits: slice markers placed where a sound's hits are, at a sensitivity,
beside those placed by hand.

Expected values come from the rules written out below and from each signal's construction,
never from engine code. One hit is what gen_p39's onset rule says it is: this generator imports
that rule (onset_hits) and moves only its rise constant. gen_p41's marker carry (remap,
reverted) and its Split at markers (at_markers) are imported too, so the found markers move and
cut by the very rules the hand-placed ones do.

The rules:
  rise        the onset rule's K for sensitivity s (an integer 0..100): K(s) = 210 / (s + 20)
              - 0.5, in f64 as written. K(0) = 10 (a block ten times the mean before it, 10 dB),
              K(50) = 2.5 exactly (gen_p39's own constant, so the hits at 50 are gen_p39's
              onsets), K(100) = 1.25 (1 dB: a hair above a steady sound's level; at K <= 1 any
              wobble of a steady sound would be a hit). Falling as s rises: more hits. The
              floor (1.28e-4) and the gap (24 blocks) are gen_p39's and do not move
  strength    a hit's block energy E over the mean M it was held to plus the floor,
              E / (M + 1.28e-4) in f64: finite, and of two hits out of silence the louder is
              the stronger
  snap        a hit's frame f moves to the nearest rising zero crossing within R frames,
              R = rate * 2 // 1000 (96 at 48 kHz): a boundary at i > 0 where m(i - 1) <= 0 <=
              m(i) and not both 0, m the sides summed in f64 (0 past the end; a NaN is never a
              boundary), the earlier of two as near; f itself when none is in reach
  found       the hits' snapped frames, two on one frame made one (the stronger strength
              kept), those closer than the declick's 2 ms to the sound's start or to its end
              passed over (kept when D <= f and n - f >= D, D = (2 * rate + 500) // 1000, 96 at
              48 kHz, gen_p38's declick; dropped on "<" as Split at markers' keeper drops a cut
              closer than D, so a hit exactly D from an edge stays), then those within R of a
              slice marker placed by hand (|f - h| <= R) passed over: the hand's marker stands
              for that hit. Only Find hits applies the edge rule: an op carries found markers
              by gen_p41's remap as it carries the hand's, wherever they land. "found" counts what is left; when that is more than
              256 less the hand's markers, the strongest are kept (on equal strength the
              earlier), "kept" of them, then sorted
  document    "edits":{"ops":[...],"source":{...},"markers":[...],"found_hits":{"sensitivity":S,
              "frames":[...]}}: the found markers and the sensitivity that found them, written
              once Find hits has run (its frames may be none), after the hand's markers; marks
              only, so a list of them alone is written at the edits' own version 8 and plays,
              compares and caches as no list; a build before them reads past the field. The
              sound's slice markers are both lists together, sorted. A file holds the found
              frames sorted, each once, strictly inside (frame 0 refused), none also a hand
              marker, at most 256 of both lists in all, the sensitivity at most 100
  edits       Find hits at s: the found list replaced by the hits at s (the hand's untouched).
              Clear found hits: the found list gone (refused when there is none). The marker
              edits on both lists: add f refused where either list has f and when both hold
              256 in all; move f -> g of a found marker makes it the hand's (taken from the one
              list, put in the other, the sensitivity kept), refused onto a marker of either
              list; remove f takes it from its list; Clear slice markers takes both lists
              (refused when there is nothing to take). Each is one step; its undo gives the
              document back byte for byte
  carry       an op appended carries the found frames by gen_p41's remap, as the hand's; then
              a found frame landing on a hand marker is dropped (the hand's wins). Revert takes
              both back by gen_p41's reverted, the same drop after
  at markers  Split at markers cuts at the sound's slice markers, both lists: gen_p41's rule
              on their union

  p42_sound/*.wav    the sounds (32-bit float, 48 kHz, mono): "silence"; "graded" a quiet
                     triangle (period 128, height 0.02) from frame 2000 under clicks of five
                     heights, some on a rising crossing and some not; "roll" the triangle
                     from 0 under twelve clicks 24 blocks apart, each 3/4 of the one before;
                     "under" a loud decaying triangle from 4800 and a quiet click on its tail;
                     "nan_clicks" clicks on silence with a NaN in the block before one click
                     and in the block of another
  p42_clicks_audio.json  gen_p39's clicks on an audio clip, for Find hits then Split at markers
  p42_expected.json  "rise", "detect" (each sound's hits and slice markers at 0, 25, 50, 75
                     and 100), "found" (the found rule on authored hits: the merge, the hand's
                     reach and the cap of 256 on 300 hits), "documents", "edits", "carry",
                     "broken", "split"

Run:
  python3 -I gen_p42_expected.py              print the known answers
  python3 -I gen_p42_expected.py --write DIR  also write the files above into DIR
  python3 -I gen_p42_expected.py --check DIR  exit 1 unless the files in DIR are what --write
                                              writes
"""
import copy, importlib.util, json, math, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))


def module(name):
    """A generator beside this one, whose functions restate rules this one shares."""
    sys.dont_write_bytecode = True                   # no __pycache__ beside the fixtures
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


P30 = module("gen_p30_expected")
P38 = module("gen_p38_expected")
P39 = module("gen_p39_expected")
P41 = module("gen_p41_expected")
op, f32 = P30.op, P30.f32
RATE = 48000
REACH = RATE * 2 // 1000                             # 96
EDGE = P38.declick(RATE)                             # 96: no found marker closer to an edge
MAX_MARKERS = 256
SENSITIVITIES = [0, 25, 50, 75, 100]
SHOT = 90                                            # the sample editor's second picture
FLOOR = P39.ONSET_FLOOR


def J(d): return json.dumps(d, separators=(",", ":"), ensure_ascii=False)


# ---------- the rules ----------
def rise(s): return 210.0 / (s + 20.0) - 0.5


def hits(sides, s):
    """(frame, strength) of each hit of the sound at sensitivity s."""
    return [(frame, energy / (mean + FLOOR)) for frame, energy, mean in
            P39.onset_hits(sides, rise(s))]


def summed(sides):
    frames = list(zip(*sides))
    return lambda i: sum(frames[i]) if 0 <= i < len(frames) else 0.0


def snap(sides, f, reach=REACH):
    m = summed(sides)
    def boundary(i):
        if i <= 0: return False
        a, b = m(i - 1), m(i)
        return a <= 0.0 <= b and not (a == 0.0 and b == 0.0)
    for d in range(0, reach + 1):
        for i in ([f - d, f + d] if d else [f]):
            if boundary(i): return i
    return f


def found(snapped, hand, n, reach=REACH, edge=EDGE):
    """(the found frames kept, sorted; how many were found) of `snapped` (frame, strength)."""
    best = {}
    for frame, strength in snapped:
        best[frame] = max(strength, best.get(frame, strength))
    left = [(f, x) for f, x in best.items()
            if edge <= f and n - f >= edge and not any(abs(f - h) <= reach for h in hand)]
    room = max(MAX_MARKERS - len(hand), 0)
    kept = sorted(left, key=lambda fx: (-fx[1], fx[0]))[:room]
    return sorted(f for f, _ in kept), len(left)


def strength_text(x): return repr(x)


# ---------- the sounds ----------
def triangle(n, height, start=0):
    """gen_p39's triangle (period 128, from 0 up) from `start`, each value rounded to f32 (the
    file holds f32)."""
    return [0.0] * start + [f32(v) for v in P39.triangle(n - start, height)]


def with_clicks(values, clicks):
    out = list(values)
    for at, height in clicks: out[at] = f32(out[at] + height)
    return out


# Heights 0.49, 0.29, 0.2, 0.14 and 0.09 over the triangle's 0.02: from far clearer than K(0) to
# under K(75). Their places in the triangle's period (it starts at 2000): 7200 at 80, 21540 and
# 36004 at 84 (the triangle under 0 there: the click is a rising crossing itself), 14336 at 48 and
# 28772 at 20 (above 0: the nearest rising crossing is the one after the period's start, 47 and 19
# frames back, where the sum steps up from 0).
GRADED_CLICKS = [(7200, 0.49), (14336, 0.29), (21540, 0.2), (28772, 0.14), (36004, 0.09)]
ROLL_CLICKS = [(4096 + 3072 * k, f32(0.6 * 0.75 ** k)) for k in range(12)]


def decaying(n, start, height, per_frame):
    """A triangle of period 128 from `start`, `height` falling by `per_frame` each frame (a
    product taken frame by frame, the same bits on every platform)."""
    out, level = [0.0] * n, height
    for k in range(start, n):
        out[k] = f32(level * P39.triangle(1 + (k - start) % 128, 1.0)[-1])
        level *= per_frame
    return out


UNDER_CLICK = (28800, 0.15)


def lcg(seed):
    """A stated noise: x -> 1664525 x + 1013904223 mod 2^32, its top 16 bits over [-0.5, 0.5)."""
    state = seed
    while True:
        state = (1664525 * state + 1013904223) % 2 ** 32
        yield (state >> 16) / 65536 - 0.5


def drums():
    """Two seconds of a drum-like bar at 120 BPM (16 sixteenths of 6000 frames) over a quiet
    noise bed: kicks (a 60 Hz triangle, long), snares (noise), hats (short noise) and two ghost
    notes barely over the bed, each a burst falling by a stated factor each frame, summed in f64
    and rounded to f32 once."""
    n, step = 96000, 6000
    noise = lcg(7)
    out = [0.05 * 2 * next(noise) for _ in range(n)]
    # (step, kind): K kick, S snare, h hat, g ghost.
    pattern = [(0, "K"), (2, "h"), (4, "S"), (6, "h"), (7, "g"), (8, "K"), (9, "h"), (11, "h"),
               (12, "S"), (14, "g"), (15, "h")]
    kinds = {"K": (0.9, 0.99965, True), "S": (0.6, 0.9993, False), "h": (0.12, 0.996, False),
             "g": (0.05, 0.998, False)}
    for at, kind in pattern:
        level, fall, tone = kinds[kind]
        start = at * step
        for k in range(start, n):
            wave = P39.triangle(1 + (k - start) % 800, 1.0)[-1] if tone else 2 * next(noise)
            out[k] += level * wave
            level *= fall
            if level < 1e-5: break
    return [f32(v) for v in out]


SOUNDS = {
    "silence": [[0.0] * 24000],
    "graded": [with_clicks(triangle(48000, 0.02, 2000), GRADED_CLICKS)],
    "roll": [with_clicks(triangle(48000, 0.02), ROLL_CLICKS)],
    "under": [with_clicks(decaying(48000, 4800, 0.8, 0.99985), [UNDER_CLICK])],
    "nan_clicks": [P39.silence_with(48000, [3000, 20000, 30000, 40000])],
    "drums": [drums()],
}
SOUNDS["nan_clicks"][0][19900] = math.nan            # the block before the click at 20000
SOUNDS["nan_clicks"][0][30010] = math.nan            # the click at 30000's own block
# gen_p39's sounds that fit: clicks on silence, a steady triangle, two hits closer than the gap,
# a 6 dB and a 2 dB step, silence with a NaN, the clicks on both sides in opposite phase.
P39_SOUNDS = ["clicks", "steady", "close", "step6", "step2", "nan", "inverted"]


def sides_of(name):
    return SOUNDS[name] if name in SOUNDS else P39.SOUNDS[name][1]


def file_of(name):
    return ("p42_sound/%s.wav" % name) if name in SOUNDS else P39.path_of(name)


def detect_case(name):
    sides = sides_of(name)
    n = len(sides[0])
    at = {}
    for s in SENSITIVITIES + ([SHOT] if name == "drums" else []):
        hit = hits(sides, s)
        kept, count = found([(snap(sides, f), x) for f, x in hit], [], n)
        at[str(s)] = {"hits": [[f, strength_text(x)] for f, x in hit], "slice_markers": kept,
                      "found": count}
    return {"file": file_of(name), "frames": n, "sides": len(sides), "at": at}


# ---------- the found rule on authored hits ----------
# 300 hits 137 frames apart from 1000 (snapped already), strengths in 50 steps so many tie; two
# more on one frame (the stronger kept), one at 0 and one at the end (passed over).
MANY = [(1000 + 137 * k, float((k * 7) % 50)) for k in range(300)]
MANY_EXTRA = [(1000 + 137 * 5, 99.0), (0, 1000.0), (60000, 1000.0)]
FOUND_CASES = [
    ("cap", MANY + MANY_EXTRA, [], 60000),
    # Ten hand markers: room for 246. 2466 lies 96 frames after the hit at 2370 and 41 before
    # 2507 (both passed over), 3837 lies 97 after 3740 (kept) and 40 before 3877 (passed over),
    # 5110 is a hit's own frame; 50000.. lie past every hit.
    ("cap_with_hand", MANY + MANY_EXTRA,
     [1000 + 137 * 10 + 96, 1000 + 137 * 20 + 97, 1000 + 137 * 30] + [50000 + k for k in range(7)],
     60000),
    ("merge", [(500, 2.0), (500, 3.0), (700, 1.0), (59999, 1.0)], [], 60000),
    ("reach", [(1000, 5.0), (2000, 5.0), (3000, 5.0)], [1096, 2097, 3000], 60000),
    ("full", [(1000, 5.0)], [100 + k for k in range(256)], 60000),
    # The edges: 95 frames from the start or the end is under the declick's 96 (passed over),
    # 96 exactly is not (kept).
    ("edges", [(95, 1.0), (96, 1.0), (60000 - 96, 1.0), (60000 - 95, 1.0)], [], 60000),
]


def found_cases():
    out = []
    for name, snapped, hand, n in FOUND_CASES:
        kept, count = found(snapped, hand, n)
        out.append({"name": name, "hits": [[f, strength_text(x)] for f, x in snapped],
                    "hand": hand, "frames": n, "rate": RATE, "kept": kept, "found": count})
    return out


# ---------- the documents ----------
def edits_json(ops, source, markers, found_hits):
    if not ops and not markers and found_hits is None: return None
    d = {"ops": ops}
    if source: d["source"] = source
    if markers: d["markers"] = markers
    if found_hits is not None:
        d["found_hits"] = {"sensitivity": found_hits[0], "frames": found_hits[1]}
    return d


def doc_of(ops=(), source=None, markers=(), found_hits=None):
    """gen_p41's sampler of the ramp (60000 frames at 48 kHz), its list as given; found_hits
    (sensitivity, frames) or None."""
    doc = P41.sampler_doc()
    edits = edits_json(list(ops), source, list(markers), found_hits)
    if edits:
        doc["channels"][0]["edits"] = edits
        doc["format_version"] = 8
    return doc


def list_of(doc):
    e = doc["channels"][0].get("edits", {})
    f = e.get("found_hits")
    return (e.get("ops", []), e.get("source"), e.get("markers", []),
            None if f is None else (f["sensitivity"], f["frames"]))


RAMP = 60000
HAND = [12000, 24000]
AUTO = (50, [6000, 18000, 30000, 40000, 54000])
BASE = doc_of(markers=HAND, found_hits=AUTO)
ONLY_FOUND = doc_of(found_hits=AUTO)
NONE_FOUND = doc_of(found_hits=(0, []))
PLAIN = doc_of()
FULL = doc_of(markers=[100 * k for k in range(1, 201)],
              found_hits=(80, [30000 + 100 * k for k in range(56)]))


def marker_edit(doc, n, edit, a=None, b=None, s=None, snapped=None):
    """The document after the edit, or the name of its refusal."""
    ops, source, hand, auto = list_of(doc)
    frames = auto[1] if auto else []
    inside = lambda f: 0 < f < n
    held = lambda f: f in hand or f in frames
    if edit == "find":
        if s > 100: return "sensitivity"
        kept, _ = found(snapped, hand, n)
        return doc_of(ops, source, hand, (s, kept))
    if edit == "clear_found":
        return "nothing" if auto is None else doc_of(ops, source, hand, None)
    if edit == "add":
        if not inside(a): return "out_of_range"
        if held(a): return "exists"
        if len(hand) + len(frames) >= MAX_MARKERS: return "full"
        return doc_of(ops, source, sorted(hand + [a]), auto)
    if edit == "move":
        if not held(a): return "missing"
        if a == b: return "nothing"
        if not inside(b): return "out_of_range"
        if held(b): return "exists"
        rest = [f for f in hand if f != a]
        auto = auto and (auto[0], [f for f in frames if f != a])
        return doc_of(ops, source, sorted(rest + [b]), auto)
    if edit == "remove":
        if not held(a): return "missing"
        auto = auto and (auto[0], [f for f in frames if f != a])
        return doc_of(ops, source, [f for f in hand if f != a], auto)
    if edit == "clear":
        return "nothing" if not hand and auto is None else doc_of(ops, source, [], None)
    raise ValueError(edit)


FIND_HITS = [(3000, 2.0), (12050, 9.0), (24200, 1.0), (45000, 4.0), (45000, 6.0), (0, 1.0)]
EDITS = [
    # Find hits: 12050 lies within the reach of the hand's 12000, 45000 twice is one, 0 is out.
    ("find", BASE, "find", None, None, 75, FIND_HITS),
    ("find_on_plain", PLAIN, "find", None, None, 50, FIND_HITS),
    ("find_none", PLAIN, "find", None, None, 0, []),
    ("find_past_100", BASE, "find", None, None, 101, FIND_HITS),
    ("clear_found", BASE, "clear_found"),
    ("clear_found_none", PLAIN, "clear_found"),
    ("clear_found_empty", NONE_FOUND, "clear_found"),
    ("move_found", BASE, "move", 18000, 20000),
    ("move_found_onto_hand", BASE, "move", 18000, 24000),
    ("move_hand_onto_found", BASE, "move", 12000, 30000),
    ("move_last_found", doc_of(found_hits=(50, [6000])), "move", 6000, 7000),
    ("remove_found", BASE, "remove", 30000),
    ("remove_hand", BASE, "remove", 12000),
    ("add_on_found", BASE, "add", 40000),
    ("add", BASE, "add", 36000),
    ("add_to_full", FULL, "add", 59000),
    ("clear", BASE, "clear"),
    ("clear_only_found", NONE_FOUND, "clear"),
    ("clear_nothing", PLAIN, "clear"),
]


def edit_cases():
    out = []
    for name, doc, edit, *rest in EDITS:
        a, b, s, snapped = (list(rest) + [None] * 4)[:4]
        result = marker_edit(doc, RAMP, edit, a, b, s, snapped)
        refused = result if isinstance(result, str) else None
        out.append({"name": name, "fixture": J(doc), "edit": edit, "frame": a, "to": b,
                    "sensitivity": s, "reach": REACH,
                    "hits": None if snapped is None else [[f, strength_text(x)] for f, x in snapped],
                    "frames": RAMP, "refused": refused,
                    "after": None if refused else J(result)})
    return out


def appended(doc, o, n):
    ops, source, hand, auto = list_of(doc)
    if not ops: source = {"frames": n, "rate": RATE}
    hand = P41.remap(hand, o, n)
    auto = auto and (auto[0], [f for f in P41.remap(auto[1], o, n) if f not in hand])
    return doc_of(ops + [o], source, hand, auto)


def reverted(doc, n):
    ops, _, hand, auto = list_of(doc)
    hand = P41.reverted(hand, ops, n)
    auto = auto and (auto[0], [f for f in P41.reverted(auto[1], ops, n) if f not in hand])
    return doc_of([], None, hand, auto)


CARRY = [(name, o) for name, o in P41.REMAP] + [
    # 30000..42000 closes up on 30000: the found 40000 lands on the found 30000 (one stays).
    ("delete_merge", op("delete", 30000, 42000)),
    # 20000..30000 closes up on 20000: the hand's 24000 and the found 30000 land on it together
    # (the hand's stays).
    ("delete_hand", op("delete", 20000, 30000)),
]
# A found marker that lands on a hand marker: the found 30000 deleted onto the hand's 24000.
COLLIDE = doc_of(markers=[24000], found_hits=(50, [30000, 40000]))
CHAIN = [op("crop", 5000, 55000), op("reverse", 0, 20000), op("delete", 30000, 35000)]


def carry_cases():
    cases = [{"name": name, "fixture": J(BASE), "op": o, "frames": RAMP,
              "after": J(appended(BASE, o, RAMP))} for name, o in CARRY]
    cases.append({"name": "collide", "fixture": J(COLLIDE), "op": op("delete", 24000, 30000),
                  "frames": RAMP, "after": J(appended(COLLIDE, op("delete", 24000, 30000),
                                                      RAMP))})
    doc, n, steps = BASE, RAMP, []
    for o in CHAIN:
        doc = appended(doc, o, n)
        steps.append({"op": o, "frames": n, "after": J(doc)})
        n = P30.frames_after(o, n)
    return {"ops": cases, "chain": {"fixture": J(BASE), "steps": steps,
                                    "revert": {"frames": RAMP, "after": J(reverted(doc, RAMP))}}}


def broken_cases():
    def with_found(found_hits, markers=(12000,)):
        doc = doc_of(markers=list(markers), found_hits=(50, [1]))
        doc["channels"][0]["edits"]["found_hits"] = found_hits
        return J(doc)
    return [
        {"name": "sensitivity", "text": with_found({"sensitivity": 101, "frames": [6000]})},
        {"name": "at_zero", "text": with_found({"sensitivity": 50, "frames": [0, 6000]})},
        {"name": "out_of_order", "text": with_found({"sensitivity": 50, "frames": [9000, 6000]})},
        {"name": "twice", "text": with_found({"sensitivity": 50, "frames": [6000, 6000]})},
        {"name": "both_lists", "text": with_found({"sensitivity": 50, "frames": [6000, 12000]})},
        {"name": "too_many", "text": with_found(
            {"sensitivity": 50, "frames": [30000 + k for k in range(57)]},
            [100 * k for k in range(1, 201)])},
    ]


# What an older build reads: the list as it was before found hits, the field read past.
OLD_READ = J(list_of(BASE)[2])


# ---------- Find hits then Split at markers ----------
CLICKS_AUDIO = P39.project("clicks", [P39.audio(1, 0, 384)])


def split_case():
    sides = P39.SOUNDS["clicks"][1]
    hit = hits(sides, 50)
    kept, _ = found([(snap(sides, f), x) for f, x in hit], [], len(sides[0]))
    doc = copy.deepcopy(CLICKS_AUDIO)
    doc["channels"][0]["edits"] = {"ops": [], "found_hits": {"sensitivity": 50, "frames": kept}}
    doc["format_version"] = max(doc["format_version"], 8)
    marked = copy.deepcopy(CLICKS_AUDIO)
    marked["channels"][0]["edits"] = {"ops": [], "markers": kept}
    marked["format_version"] = max(marked["format_version"], 8)
    _, _, cuts = P41.at_markers(marked, [1])
    return {"fixture": "p42_clicks_audio.json", "channel": 1, "sensitivity": 50,
            "slice_markers": kept, "found": J(doc), "cuts": cuts}


# The sample editor's pictures: the drums on an audio clip with two slice markers placed by hand
# (mid-sixteenth, clear of every hit) and those Find hits found at 50 and at 90.
DRUMS_HAND = [33000, 81000]


def drums_doc(s):
    sides = SOUNDS["drums"]
    kept, _ = found([(snap(sides, f), x) for f, x in hits(sides, s)], DRUMS_HAND, len(sides[0]))
    doc = P39.project("clicks", [P39.audio(1, 0, 384)])
    doc["channels"][0].update(name="Drums", sample="p42_sound/drums.wav")
    doc["channels"][0]["edits"] = {"ops": [], "markers": DRUMS_HAND,
                                   "found_hits": {"sensitivity": s, "frames": kept}}
    doc["format_version"] = max(doc["format_version"], 8)
    return doc


def expected():
    return {
        "shots": {str(s): {"fixture": "p42_drums_%d.json" % s, "hand": DRUMS_HAND,
                           "found": drums_doc(s)["channels"][0]["edits"]["found_hits"]["frames"]}
                  for s in (50, SHOT)},
        "rise": {str(s): repr(rise(s)) for s in range(0, 101)},
        "reach": REACH, "max_markers": MAX_MARKERS,
        "detect": {name: detect_case(name) for name in list(SOUNDS) + P39_SOUNDS},
        "found": found_cases(),
        "documents": {"base": J(BASE), "only_found": J(ONLY_FOUND), "none_found": J(NONE_FOUND),
                      "old_read_markers": OLD_READ},
        "edits": edit_cases(),
        "carry": carry_cases(),
        "broken": broken_cases(),
        "split": split_case(),
    }


def files():
    """Every file --write makes, by its path under DIR, as bytes."""
    out = {"p42_sound/%s.wav" % name: P39.wav_bytes(RATE, sides)
           for name, sides in SOUNDS.items()}
    out["p42_clicks_audio.json"] = (J(CLICKS_AUDIO) + "\n").encode()
    for s in (50, SHOT):
        out["p42_drums_%d.json" % s] = (J(drums_doc(s)) + "\n").encode()
    out["p42_expected.json"] = (J(expected()) + "\n").encode()
    return out


def margins(sides, s):
    """The least relative distance of a block's energy from its threshold at s, over the blocks
    the gap lets be tried: no fixture may hold a block within a hair of it."""
    BLOCK, HISTORY, GAP = 128, 16, 24
    frames = list(zip(*sides))
    blocks = (len(frames) + BLOCK - 1) // BLOCK
    energy = []
    for b in range(blocks):
        e = 0.0
        for frame in frames[b * BLOCK:(b + 1) * BLOCK]:
            for v in frame: e += v * v
        energy.append(e)
    found_at = {f // BLOCK for f, _, _ in P39.onset_hits(sides, rise(s))}
    least, last = math.inf, None
    for b in range(blocks):
        if last is not None and b - last < GAP: continue
        if not math.isfinite(energy[b]): continue
        before = sum(energy[j] for j in range(max(b - HISTORY, 0), b) if math.isfinite(energy[j]))
        line = rise(s) * (before / HISTORY) + FLOOR
        least = min(least, abs(energy[b] - line) / line)
        if b in found_at: last = b
    return least


def sanity():
    """What the rules state outright, held here so a rule restated wrong fails at once."""
    assert rise(50) == 2.5 == P39.ONSET_K
    assert (rise(0), rise(100)) == (10.0, 1.25)
    assert all(rise(s) > rise(s + 1) for s in range(100))
    assert REACH == 96 and EDGE == 96
    # At 50 the hits are gen_p39's onsets, frame for frame, and those its file holds.
    p39 = json.loads(P39.files()["p39_expected.json"])["onsets"]
    for name in P39_SOUNDS:
        at50 = [f for f, _ in hits(sides_of(name), 50)]
        assert at50 == P39.onset_frames(sides_of(name)), name
        if name in p39: assert at50 == p39[name]["frames"], name
    for name in list(SOUNDS) + P39_SOUNDS:
        sides = sides_of(name)
        assert all(f32(v) == v or math.isnan(v) for side in sides for v in side), name
        for s in SENSITIVITIES + [SHOT]:
            assert margins(sides, s) > 1e-3, (name, s, margins(sides, s))
        # More sensitive finds no fewer.
        counts = [len(hits(sides, s)) for s in SENSITIVITIES]
        assert counts == sorted(counts), (name, counts)
    d = {name: detect_case(name)["at"] for name in list(SOUNDS) + P39_SOUNDS}
    frames = lambda name, s: [f for f, _ in d[name][str(s)]["hits"]]
    marks = lambda name, s: d[name][str(s)]["slice_markers"]
    assert all(frames("silence", s) == [] for s in SENSITIVITIES)
    assert all(frames("nan", s) == [] for s in SENSITIVITIES)
    assert all(frames("nan_clicks", s) == [3000, 20000, 40000] for s in SENSITIVITIES)
    assert all(frames("inverted", s) == P39.CLICKS for s in SENSITIVITIES)
    assert all(frames("close", s) == [5000] for s in SENSITIVITIES)
    assert all(len(frames("steady", s)) == 1 for s in SENSITIVITIES)
    # The triangle from 0 up reaches a quarter of its top at frame 8 (h * 8 / 32): each step's
    # hit is 8 frames into it, snapped back to the crossing after the one on the block's start
    # (the sum is 0 there, above it the frame after).
    assert (frames("step6", 25), frames("step6", 50)) == ([8], [8, P39.STEP + 8]), d["step6"]
    assert frames("step2", 75) == [8] and frames("step2", 100) == [8, P39.STEP + 8], d["step2"]
    # A sound starting on a hit: the one at frame 1 lies under the declick's 96 from the start.
    assert marks("step6", 50) == [P39.STEP + 1]
    assert marks("roll", 50)[0] > EDGE and frames("roll", 50)[0] < EDGE
    clicks = [at for at, _ in GRADED_CLICKS]
    graded = [frames("graded", s)[1:] for s in SENSITIVITIES]   # the first: the triangle's start
    assert graded == [clicks[:1], clicks[:2], clicks[:3], clicks[:4], clicks], graded
    assert frames("graded", 50)[0] == 2008 and marks("graded", 50)[0] == 2001
    # Snapped: a click where the triangle is under 0 is its own rising crossing; one where it
    # is above goes back to the period's start + 1 (the sum 0 at the start, above it after).
    assert marks("graded", 100) == [2001, 7200, 14289, 21540, 28753, 36004], marks("graded", 100)
    roll = [len(frames("roll", s)) for s in SENSITIVITIES]
    assert roll[0] < roll[2] < roll[4], roll
    # The loud triangle's hit 8 frames in, as the steps'; the quiet click (1.5 times the tail's
    # mean) only at 100, where K is 1.25.
    assert frames("under", 75) == [4808] and frames("under", 100) == [4808, UNDER_CLICK[0]]
    assert all(marks("clicks", s) == P39.CLICKS for s in SENSITIVITIES)
    # The found rule on authored hits.
    fc = {c["name"]: c for c in found_cases()}
    assert (len(fc["cap"]["kept"]), fc["cap"]["found"]) == (256, 300)
    assert 1000 + 137 * 5 in fc["cap"]["kept"]                  # the stronger of the two kept
    assert (len(fc["cap_with_hand"]["kept"]), fc["cap_with_hand"]["found"]) == (246, 296)
    assert not {2370, 2507, 3877, 5110} & set(fc["cap_with_hand"]["kept"])
    assert fc["merge"]["kept"] == [500, 700]                     # 59999: 1 frame from the end
    assert fc["edges"]["kept"] == [96, 60000 - 96] and fc["edges"]["found"] == 2
    assert fc["reach"]["kept"] == [2000]
    assert fc["full"]["kept"] == [] and fc["full"]["found"] == 1
    edits = {c["name"]: c for c in edit_cases()}
    assert [edits[k]["refused"] for k in ["find_past_100", "clear_found_none",
                                          "move_found_onto_hand", "move_hand_onto_found",
                                          "add_on_found", "add_to_full", "clear_nothing"]] == [
        "sensitivity", "nothing", "exists", "exists", "exists", "full", "nothing"]
    after = lambda name: list_of(json.loads(edits[name]["after"]))
    assert after("find")[2:] == (HAND, (75, [3000, 24200, 45000]))
    assert after("find_none")[3] == (0, [])
    assert after("move_found")[2:] == ([12000, 20000, 24000], (50, [6000, 30000, 40000, 54000]))
    assert after("move_last_found")[2:] == ([7000], (50, []))
    assert after("clear_found_empty")[3] is None and after("clear")[2:] == ([], None)
    assert after("clear_only_found")[2:] == ([], None)
    assert json.loads(edits["clear"]["after"]) == PLAIN        # nothing left: no list written
    carry = {c["name"]: c for c in carry_cases()["ops"]}
    assert list_of(json.loads(carry["collide"]["after"]))[2:] == ([24000], (50, [34000]))
    assert list_of(json.loads(carry["delete_merge"]["after"]))[3] == (50, [6000, 18000, 30000,
                                                                            42000])
    shots = {s: drums_doc(s)["channels"][0]["edits"]["found_hits"]["frames"] for s in (50, SHOT)}
    assert 0 < len(shots[50]) < len(shots[SHOT]), shots
    assert all(abs(f - h) > REACH for f in shots[SHOT] for h in DRUMS_HAND)
    split = split_case()
    assert split["slice_markers"] == P39.CLICKS
    assert split["cuts"] == [[1, [4, 36, 80, 133, 188]]], split["cuts"]


def main():
    sanity()
    args = sys.argv[1:]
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
        if stale: sys.exit("not what gen_p42_expected.py writes: " + ", ".join(stale))
        if args[0] == "--check": return
    elif args: sys.exit(__doc__)
    answers = expected()
    for s in SENSITIVITIES: print("rise %3d -> %r" % (s, rise(s)))
    for name, case in answers["detect"].items():
        print("%-10s %s" % (name, "  ".join("%s:%d" % (s, len(at["hits"]))
                                            for s, at in case["at"].items())))


if __name__ == "__main__":
    main()
