"""Known answers for slice markers, the one split and Chop at the snap: a sound's slice markers
carried through each edit of it and back, the marker edits and their refusals, a list holding
only markers (which plays, saves and caches as no list), and audio clips cut at every snap line
inside them, one undo step.

Expected values come from the rules written out below (restated from the design, never from
engine code). The sounds are gen_p37's, gen_p38's and gen_p39's, which those generators write
and describe; this one adds none. gen_p30_expected.py's op shape and frame map, gen_p37's and
gen_p38's and gen_p39's projects and renders (the declick, the stretch, the warp read) are
imported.

The rules:
  s(t)        the one tick-to-sample rule, floor(t * 60 * rate * 1000 / (mbpm * ppq)), from the
              absolute tick: at 174.5 BPM and 48 kHz s(a) - s(b) is not always s(a - b), and four
              beats are s(384) = 66017 frames where 4 * s(96) is 66016 (sanity() holds it)
  markers     a sound's slice markers are frames of the sound as its ops leave it (n frames),
              sorted, each once, each strictly inside it (0 < m < n): where a slice begins. At
              most 256. Written "edits":{"ops":[...],"source":{...},"markers":[...]}, the markers
              only when there is one; a list of markers alone is written (format version 8, the
              edits' own) and is no list for what plays: it renders, compares, hashes and caches
              as no edits at all
  remap       an op appended to a list on a sound of n frames carries each marker m by the
              op's frame map (gen_p30's, on its range cut to the sound, [lo, hi)):
                crop     m -> clamp(m, lo, hi) - lo
                delete   m < lo -> m; lo <= m <= hi -> lo; m > hi -> m - (hi - lo)
                reverse  lo < m < hi -> lo + hi - m (a marker is the edge between two frames,
                         and the frames between the range's edges turn round); else m
                others   m (silence, fades, gain and normalize move no frame)
              then every marker that lands on 0 or on the new end (or past it) is dropped and
              two landing together are one. An op whose cut range is empty moves nothing
  revert      the list back to no op carries each marker back through the ops, last first, on
              the sound's length before each: crop m -> m + lo; delete m < lo -> m, else
              m + (hi - lo); reverse as above (its own inverse); others m; the same dropping and
              merging. A marker an op dropped stays dropped. An undo of any step gives back the
              document byte for byte, dropped markers too
  marker edit add f: refused unless 0 < f < n, refused when f is a marker already, refused
              when the list holds 256; move f -> g: refused when f is no marker, when g is
              out of range or another marker; remove f: refused when f is no marker; clear:
              refused when there is none. Each is one step whose undo gives the document back
  lines       Chop cuts at the snap's lines strictly inside a clip (start < t < start + length):
              bar lines and beat lines of the song's meter map (each change starting a bar,
              bars counted from each segment's start, a beat a bar's start plus whole beats,
              never past the next bar's start), or step lines every ppq / 4 ticks from tick 0
              (Snap None chops by step)
  split       a clip cut at ticks t1 < ... < tk keeps its ID as its first piece, which keeps
              its start and ends at t1; piece j (j >= 1) is a new clip from tj to the next tick
              or the old end, on the same track, of the same channel, gain and stretch, its
              frame_offset off + s(tj) - s(start) (stretched frames on a stretched clip), the
              clip's warp markers whole (they map the whole sound). The fade in stays on the
              first piece, the fade out on the last; the cuts themselves are no fade. New IDs
              from next_clip_id in the order of the cut clips' IDs, then of their pieces. One
              step: the first pieces resized (a fade out taken off), then the pieces placed,
              then their markers
  fades       Chop leaves uncut every line strictly inside an audio clip's fade in or fade out
              (s(t) - s(start) < fade_in, or s(end) - s(t) < fade_out; a line exactly at a
              fade's end is cut), and counts them; with no line left nothing is cut (no step).
              Why: a piece's fade in starts from silence and its fade out ends in it, so a fade
              cannot go on into the next piece, and pieces left in place play the uncut bits.
              Split (Ctrl+E) cuts where asked, as since 0.1.6: inside a fade, the left piece
              keeps the stored fade, the right none, so the fade ends at the cut
  on a cut   a tick that is the clip's own start tick, or the tick of the cut kept before it, is
              no cut and is counted apart (on_a_cut): the line is cut already (a clip's start is
              its edge), however far its marker lies from the other's in frames
  too close   a cut fewer than D frames away is no cut (one exactly D away is cut), D the 2 ms
              declick ((2 * rate + 500) // 1000, 96 at 48 kHz): Chop and Split at markers leave
              uncut, and count apart from the fade ones and those on a cut, every tick t with
              s(t) - s(p) < D for p the cut kept before it (or the clip's start, when the start
              cuts into the sound: frame_offset > 0), or with s(end) - s(t) < D when the end
              cuts into the sound (frame_offset + the frames it plays < the frames of what it
              plays: the stretched file's on a stretched clip, the sound's else, the end counted
              as cutting while the sound's length is not known), or otherwise not strictly
              inside the clip (before its start tick, at or past its end). Why: a piece shorter
              than the declick ramps both its seams once moved, and a first or last piece
              shorter than its own edge's ramp makes the seam ramp too, so pieces left in place
              would no longer play the uncut bits. A tick is under 2 ms only when
              60000 / (BPM * ppq) < 2, past 312.5 BPM at ppq 96 (past 31.25 at ppq 960), so at
              ppq 96 a chop at slower tempos never meets it
  at markers  Split at markers cuts each selected audio clip at the slice markers of its
              channel's sound that fall strictly inside what it plays: marker m plays at frame
              o of the clip's file (m on a clip not stretched; through its warp markers, gen_p39's
              out_of_source, on a warped one; on the straight line (0, 0)-(S, T) half up on one
              stretched alone, S the sound's frames and T the stretch's), and is inside when
              off < o < off + s(end) - s(start); it is cut at the last tick at or before song
              frame n = s(start) + o - off: the tick before the first one at or after n + 1,
              ceil((n + 1) * mbpm * ppq / (60 * rate * 1000)) - 1, so s(t) <= n < s(t + 1) and
              a piece starts at or under a tick before its marker, its hit's attack whole. A
              marker whose tick is the clip's own start makes no cut, and two on one tick cut
              once (both counted on a cut, above). Then the fade and too-close rules above,
              the cut itself the split's. With nothing cut, why: no marker on the clips' sounds, none
              inside the clips, or every one left uncut
  refusals    more than 256 pieces of one clip refuses the chop (and Split at markers), naming
              that clip and its count (the first such clip by ID); more than 4096 audio clips in
              the song refuses it. Nothing changes either way. A chop that cuts no clip is no step
  playing     every rendered project's last clip ends on the bar line (tick 384), so one bar in
              song mode is the whole song (song mode starts again at the song's end).
              gen_p38's: an audio clip plays sound frame off + n - s(start) at song sample n
              of the clip, times its gain, ramped over the 2 ms declick (96 frames at 48 kHz)
              at an edge that cuts into its sound unless one clip going on with the same sound
              (gen_p39's: the same stretch and markers too) meets it there and no far ramp
              reaches the seam. So pieces left touching play the clip's own bits, and a piece
              moved away ramps at its two edges and at the edges it left

  p41_<case>.json, p41_<case>_after.json   the projects the command line renders, before and
                                           after a chop (and p41_moved.json, a piece moved)
  p41_marked.json, p41_unmarked.json       one audio clip, its channel's list holding only
                                           markers, and the same with no list
  p41_at_markers_<case>.json, _after.json  the projects Split at markers renders and the app
                                           opens, before and after
  p41_close_<case>.json, _after.json       a chop's lines too close to an edge, likewise
  p41_layered.json, p41_layered_after.json three clips sounding together, one cut: the renders
                                           within "tolerance" of each other, not bit for bit
  p41_expected.json  "layered", "remap", "chain", "marker_edits", "broken", "markers_only",
                     "chops", "global", "chops_close", "at_markers", "at_markers_global"; every other
                     document is held there as its text

Run:
  python3 -I gen_p41_expected.py              print the known answers
  python3 -I gen_p41_expected.py --write DIR  also write the files above into DIR
  python3 -I gen_p41_expected.py --check DIR  exit 1 unless the files in DIR are what --write
                                              writes
"""
import copy, importlib.util, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))


def module(name):
    """A generator beside this one, whose functions restate rules this one shares."""
    sys.dont_write_bytecode = True                   # no __pycache__ beside the fixtures
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


P30 = module("gen_p30_expected")
P37 = module("gen_p37_expected")
P38 = module("gen_p38_expected")
P39 = module("gen_p39_expected")
op = P30.op
PPQ = 96
MAX_MARKERS, MAX_PIECES, MAX_AUDIO_CLIPS = 256, 256, 4096
RAMP_FRAMES = 60000                                  # gen_p38's ramp, 240 ticks at 120 BPM


def J(d): return json.dumps(d, separators=(",", ":"), ensure_ascii=False)


def sample(doc):
    """The project's tick-to-sample rule."""
    rate, mbpm = doc["sample_rate"], doc["tempo_mbpm"]
    return lambda t: t * 60 * rate * 1000 // (mbpm * PPQ)


# ---------- slice markers, by the rules ----------
def settle(markers, n): return sorted(set(m for m in markers if 0 < m < n))


def marker_after(o, n, m):
    kind, _, lo, hi = P30.cut(o, n)
    if lo >= hi: return m
    if kind == "reverse": return lo + hi - m if lo < m < hi else m
    return P30.map_frame(o, n, m)


def marker_before(o, n, m):
    """Where marker m of the sound after `o` (n frames before it) was before it."""
    kind, _, lo, hi = P30.cut(o, n)
    if lo >= hi: return m
    if kind == "crop": return m + lo
    if kind == "delete": return m if m < lo else m + (hi - lo)
    if kind == "reverse": return lo + hi - m if lo < m < hi else m
    return m


def remap(markers, o, n):
    return settle([marker_after(o, n, m) for m in markers], P30.frames_after(o, n))


def reverted(markers, ops, n):
    """The markers taken back through `ops` (the sound n frames before the first), last first."""
    lengths = [n]
    for o in ops: lengths.append(P30.frames_after(o, lengths[-1]))
    for o, before in reversed(list(zip(ops, lengths))):
        markers = settle([marker_before(o, before, m) for m in markers], before)
    return markers


# ---------- the documents ----------
def edits_json(ops, source, markers):
    """The list as the project file writes it, or None when it has nothing to write."""
    if not ops and not markers: return None
    d = {"ops": ops}
    if source: d["source"] = source
    if markers: d["markers"] = markers
    return d


def sampler_doc(ops=(), source=None, markers=()):
    """One sampler of gen_p38's ramp (60000 frames at 48 kHz), its list as given."""
    ch = {"id": 1, "name": "Ramp", "kind": "sampler", "sample": P38.path_of("ramp"),
          "volume": 1.0, "pan": 0.0, "mute": False}
    edits = edits_json(list(ops), source, list(markers))
    if edits: ch["edits"] = edits
    return {"format_version": 8 if edits else 2, "sample_rate": 48000, "tempo_mbpm": 120000,
            "ppq": PPQ, "next_channel_id": 2, "channels": [ch],
            "patterns": [{"id": 1, "name": "Pattern 1", "length_bars": 1, "notes": []}]}


def list_of(doc):
    e = doc["channels"][0].get("edits", {})
    return e.get("ops", []), e.get("source"), e.get("markers", [])


def appended(doc, o, n):
    """`doc` after `o` appended to its one channel's list, the sound n frames long."""
    ops, source, markers = list_of(doc)
    if not ops: source = {"frames": n, "rate": doc["sample_rate"]}
    return sampler_doc(ops + [o], source, remap(markers, o, n))


SOURCE = {"frames": RAMP_FRAMES, "rate": 48000}
M0 = [6000, 10000, 18000, 30000, 40000, 54000]
MARKED = sampler_doc(markers=M0)
# (name, op): each op once on M0's 60000 frames, a range past the end, one wholly past it.
REMAP = [
    ("crop", op("crop", 12000, 42000)),            # 18000, 30000, 40000 kept; the rest dropped
    ("delete", op("delete", 15000, 30000)),        # 18000 and 30000 (= hi) close up on 15000
    ("reverse", op("reverse", 10000, 40000)),      # 18000 <-> 32000, 30000 <-> 20000; the edges stay
    ("silence", op("silence", 0, 60000)),
    ("fade_in", op("fade_in", 0, 30000)),
    ("fade_out", op("fade_out", 30000, 60000)),
    ("gain", op("gain", 0, 60000, centi_db=-600)),
    ("normalize", op("normalize", 0, 60000)),
    ("crop_past_end", op("crop", 50000, 70000)),   # cut to [50000, 60000): 54000 -> 4000
    ("delete_past_end", op("delete", 70000, 80000)),  # nothing moves
]
CHAIN = [op("crop", 5000, 55000), op("reverse", 0, 20000), op("delete", 30000, 35000)]
DROPPING = [op("crop", 12000, 42000)]


def remap_cases():
    return [{"name": name, "op": o, "frames": RAMP_FRAMES,
             "markers": remap(M0, o, RAMP_FRAMES),
             "after": J(appended(MARKED, o, RAMP_FRAMES))} for name, o in REMAP]


def chain_case(ops):
    doc, n, steps = MARKED, RAMP_FRAMES, []
    for o in ops:
        doc = appended(doc, o, n)
        steps.append({"op": o, "frames": n, "markers": list_of(doc)[2], "after": J(doc)})
        n = P30.frames_after(o, n)
    back = reverted(list_of(doc)[2], ops, RAMP_FRAMES)
    return {"fixture": J(MARKED), "steps": steps,
            "revert": {"frames": RAMP_FRAMES, "markers": back, "after": J(sampler_doc(markers=back))}}


# Marker edits: (name, the document, edit, its fields, the sound's frames, the markers after
# or the refusal).
EDIT_BASE = sampler_doc(markers=[12000, 24000])
CROPPED = sampler_doc([op("crop", 6000, 54000)], SOURCE)
FULL = sampler_doc(markers=[200 * k for k in range(1, MAX_MARKERS + 1)])
PLAIN = sampler_doc()


def marker_edit(markers, n, edit, a, b=None):
    """The markers after the edit, or the name of its refusal."""
    inside = lambda f: 0 < f < n
    if edit == "add":
        if not inside(a): return "out_of_range"
        if a in markers: return "exists"
        if len(markers) >= MAX_MARKERS: return "full"
        return sorted(markers + [a])
    if edit == "move":
        if a not in markers: return "missing"
        if a == b: return "nothing"
        if not inside(b): return "out_of_range"
        if b in markers: return "exists"
        return sorted([m for m in markers if m != a] + [b])
    if edit == "remove":
        return [m for m in markers if m != a] if a in markers else "missing"
    if edit == "clear":
        return [] if markers else "nothing"
    raise ValueError(edit)


MARKER_EDITS = [
    ("add", EDIT_BASE, "add", 36000, None, RAMP_FRAMES),
    ("add_first_place", EDIT_BASE, "add", 6000, None, RAMP_FRAMES),
    ("add_at_0", EDIT_BASE, "add", 0, None, RAMP_FRAMES),
    ("add_at_end", EDIT_BASE, "add", RAMP_FRAMES, None, RAMP_FRAMES),
    ("add_past_end", EDIT_BASE, "add", 70000, None, RAMP_FRAMES),
    ("add_twice", EDIT_BASE, "add", 12000, None, RAMP_FRAMES),
    ("add_to_none", PLAIN, "add", 30000, None, RAMP_FRAMES),
    ("add_to_full", FULL, "add", 59000, None, RAMP_FRAMES),
    ("add_after_crop", CROPPED, "add", 30000, None, 48000),
    ("add_at_cropped_end", CROPPED, "add", 48000, None, 48000),
    ("move", EDIT_BASE, "move", 12000, 30000, RAMP_FRAMES),
    ("move_onto_another", EDIT_BASE, "move", 12000, 24000, RAMP_FRAMES),
    ("move_out", EDIT_BASE, "move", 12000, RAMP_FRAMES, RAMP_FRAMES),
    ("move_missing", EDIT_BASE, "move", 13000, 20000, RAMP_FRAMES),
    ("move_in_place", EDIT_BASE, "move", 12000, 12000, RAMP_FRAMES),
    ("remove", EDIT_BASE, "remove", 24000, None, RAMP_FRAMES),
    ("remove_missing", EDIT_BASE, "remove", 25000, None, RAMP_FRAMES),
    ("clear", EDIT_BASE, "clear", None, None, RAMP_FRAMES),
    ("clear_none", PLAIN, "clear", None, None, RAMP_FRAMES),
]


def marker_edit_cases():
    cases = []
    for name, doc, edit, a, b, n in MARKER_EDITS:
        ops, source, markers = list_of(doc)
        result = marker_edit(markers, n, edit, a, b)
        refused = result if isinstance(result, str) else None
        after = None if refused else J(sampler_doc(ops, source, result))
        cases.append({"name": name, "fixture": J(doc), "edit": edit, "frame": a, "to": b,
                      "frames": n, "refused": refused, "after": after})
    return cases


def broken_cases():
    """Lists no project holds: markers out of order, twice, at 0, more than 256."""
    def with_markers(markers):
        doc = sampler_doc(markers=[1])
        doc["channels"][0]["edits"]["markers"] = markers
        return J(doc)
    return [{"name": "out_of_order", "text": with_markers([24000, 12000])},
            {"name": "twice", "text": with_markers([12000, 12000])},
            {"name": "at_zero", "text": with_markers([0, 12000])},
            {"name": "too_many", "text": with_markers(list(range(1, MAX_MARKERS + 2)))}]


# A list of markers alone on an audio clip's channel: the clip from frame 1000 for 200 ticks
# (frames 1000..51000 of the ramp), cutting into the sound at both edges, ending on the bar line
# (tick 384) as every rendered project here does, so one bar is the whole song.
UNMARKED = P38.project(["ramp"], [P38.audio(1, 1, 184, 200, offset=1000)])
MARKED_AUDIO = copy.deepcopy(UNMARKED)
MARKED_AUDIO["channels"][0]["edits"] = {"ops": [], "markers": [12000, 30000]}
MARKED_AUDIO["format_version"] = 8


# ---------- the meter map and the lines, by the rules ----------
def meter(first, changes):
    """Segments (start, first bar, beats, unit) of `first` from 0 and each (at, beats, unit)."""
    segments = [(0, 0) + first]
    for at, beats, unit in changes:
        start, bar0, b, u = segments[-1]
        bar = b * PPQ * 4 // u
        segments.append((at, bar0 + -(-(at - start) // bar), beats, unit))
    return segments


def bar_ticks(seg): return seg[2] * PPQ * 4 // seg[3]


def bar_at(segments, t):
    seg = [x for x in segments if x[0] <= t][-1]
    k = (t - seg[0]) // bar_ticks(seg)
    return seg[1] + k, seg[0] + k * bar_ticks(seg), seg


def bar_start(segments, n):
    seg = [x for x in segments if x[1] <= n][-1]
    return seg[0] + (n - seg[1]) * bar_ticks(seg)


def next_line(segments, by, t):
    if by == "step": return (t // (PPQ // 4) + 1) * (PPQ // 4)
    bar, start, seg = bar_at(segments, t)
    after = bar_start(segments, bar + 1)
    if by == "bar": return after
    beat = PPQ * 4 // seg[3]
    return min(start + (t - start) // beat * beat + beat, after)


def lines(segments, by, start, end):
    out, t = [], start
    while True:
        t = next_line(segments, by, t)
        if t >= end: return out
        out.append(t)


COMMON = meter((4, 4), [])


# ---------- the chop, by the rules ----------
def order(c):
    keys = ["id", "track", "start", "length", "kind", "pattern", "channel", "frame_offset",
            "gain", "stretch", "fade_in", "fade_out", "offset", "muted"]
    return {k: c[k] for k in keys if k in c}


def inside_fade(c, t, s):
    """Whether line t lies strictly inside audio clip c's fade in or fade out: fewer frames from
    its start than its fade in, or from its end than its fade out (a line at a fade's end is
    not inside it)."""
    from_start = s(t) - s(c["start"])
    to_end = s(c["start"] + c["length"]) - s(t)
    return from_start < c.get("fade_in", 0) or to_end < c.get("fade_out", 0)


def audio_clips(doc, ids):
    """The audio clips of `doc` whose IDs are in `ids`, by ID."""
    return sorted((c for c in doc["playlist"]["clips"] if c["id"] in ids and c["kind"] == "audio"),
                  key=lambda c: c["id"])


def played_frames(c, sound):
    """The frames of what audio clip c plays: its stretched file's, else its sound's (`sound`,
    None while not known)."""
    return c["stretch"]["frames"] if c.get("stretch") else sound


def keep_cuts(c, ticks, s, d, frames):
    """The cuts audio clip c keeps of `ticks` (in order), and how many it leaves uncut inside a
    fade, too close and on a cut (the rules above); `frames` what it plays, None while not
    known."""
    start, end = c["start"], c["start"] + c["length"]
    off = c.get("frame_offset", 0)
    start_cuts = off > 0
    end_cuts = frames is None or off + s(end) - s(start) < frames
    kept, faded, close, on_cut = [], 0, 0, 0
    for t in ticks:
        if t == start or (kept and t == kept[-1]):   # the line is cut already
            on_cut += 1
        elif not start < t < end:                  # no piece of its own on either side
            close += 1
        elif inside_fade(c, t, s):
            faded += 1
        elif ((kept or start_cuts) and s(t) - s(kept[-1] if kept else start) < d) or (
                end_cuts and s(end) - s(t) < d):
            close += 1
        else:
            kept.append(t)
    return kept, faded, close, on_cut


def chop(doc, ids, by, segments=COMMON, frames=None):
    """("cut", the document after, the pieces, the new IDs, the lines inside a fade left
    uncut, those too close), ("refused", reason), or ("nothing", the lines inside a fade, those
    too close); `frames` the sounds' frames by channel ID, none known when None."""
    doc = copy.deepcopy(doc)
    s, d = sample(doc), P38.declick(doc["sample_rate"])
    chosen = audio_clips(doc, ids)
    cuts, faded, close = [], 0, 0
    for c in chosen:
        every = lines(segments, by, c["start"], c["start"] + c["length"])
        sound = (frames or {}).get(c["channel"])
        kept, f, k, on_cut = keep_cuts(c, every, s, d, played_frames(c, sound))
        assert on_cut == 0, "a chop's lines are each once and strictly inside"
        faded, close = faded + f, close + k
        cuts.append((c, kept))
    result = cut_clips(doc, chosen, cuts)
    if result[0] == "nothing": return ("nothing", faded, close)
    if result[0] == "refused": return result
    return result + (faded, close)


def cut_clips(doc, chosen, cuts):
    """`doc` (a copy, `chosen` its clips) with each clip of `cuts` cut at its ticks, by the
    split's rule: ("cut", the document, the pieces, the new IDs), ("refused", reason) or
    ("nothing",)."""
    s = sample(doc)
    playlist = doc["playlist"]
    for c, ticks in cuts:
        if len(ticks) + 1 > MAX_PIECES:
            return ("refused", {"clip": c["id"], "pieces": len(ticks) + 1})
    first = playlist["next_clip_id"]
    warps = {w["clip"]: w for w in playlist.get("warps", [])}
    rights, cut = [], []
    for c, ticks in cuts:
        if not ticks: continue
        bounds = [c["start"]] + ticks + [c["start"] + c["length"]]
        for j in range(1, len(bounds) - 1):
            piece = copy.deepcopy(c)
            piece["id"] = first + len(rights)
            piece["start"], piece["length"] = bounds[j], bounds[j + 1] - bounds[j]
            piece["frame_offset"] = c.get("frame_offset", 0) + s(bounds[j]) - s(c["start"])
            if not piece["frame_offset"]: del piece["frame_offset"]
            piece.pop("fade_in", None)
            if j < len(bounds) - 2: piece.pop("fade_out", None)
            if c["id"] in warps: warps[piece["id"]] = dict(warps[c["id"]], clip=piece["id"])
            rights.append(order(piece))
        c["length"] = ticks[0] - c["start"]
        c.pop("fade_out", None)
        cut.append(c["id"])
    if not rights: return ("nothing",)
    held = sum(1 for c in playlist["clips"] if c["kind"] == "audio")
    if held + len(rights) > MAX_AUDIO_CLIPS: return ("refused", "audio_clips")
    by_id = {c["id"]: c for c in playlist["clips"]}
    for c in chosen: by_id[c["id"]] = order(c)
    playlist["clips"] = [by_id[i] for i in sorted(by_id)] + rights
    playlist["next_clip_id"] = first + len(rights)
    if warps: playlist["warps"] = [warps[i] for i in sorted(warps)]
    new = [r["id"] for r in rights]
    return ("cut", doc, sorted(cut + new), new)


def p38_doc(clips, extra=()):
    doc = P38.project(["ramp"], clips)
    doc["playlist"]["clips"] += [order(c) for c in extra]
    doc["playlist"]["next_clip_id"] = max(c["id"] for c in doc["playlist"]["clips"]) + 1
    return doc


def meter_doc(clips):
    """gen_p38's ramp in 3/4, changing to 6/8 at tick 576 (bar 2), format version 10."""
    doc = p38_doc(clips)
    out = {k: doc[k] for k in ["sample_rate", "tempo_mbpm", "ppq"]}
    out = dict({"format_version": 10}, **out)
    out["time_signature"] = {"beats": 3, "unit": 4}
    out["signature_changes"] = [{"at": 576, "beats": 6, "unit": 8}]
    for k in ["next_channel_id", "channels", "patterns", "playlist"]: out[k] = doc[k]
    return out


METER = meter((3, 4), [(576, 6, 8)])
MIXED_PATTERN = {"id": 3, "track": 3, "start": 0, "length": 384, "kind": "pattern", "pattern": 1}
PATTERN_CLIP = {"id": 2, "track": 2, "start": 0, "length": 384, "kind": "pattern", "pattern": 1}
BEAT = P38.audio(1, 1, 184, 200, offset=1000)         # frames 1000..51000: cuts in at both ends
# Its fades end before the first cut and start after the last (a fade reaching a seam ramps the
# seam too, gen_p38's far-ramp rule: the pieces would then play near the clip, not its bits).
FADED = P38.audio(1, 1, 184, 200, offset=1000, fade_in=1500, fade_out=5000)
FADE30 = P38.audio(1, 1, 184, 200, offset=1000, fade_in=30000, fade_out=30000)
# (name, the document, the clips chopped, by, the meter, how it renders: None, or
# (module, bars) whose render(doc) is one bar in song mode).
CHOPS = [
    # The spec's grid (120 BPM, a tick 250 frames): a clip at 384, 768 long, from frame 0.
    ("grid_bar", p38_doc([P38.audio(1, 1, 384, 768)]), [1], "bar", COMMON, None),
    ("grid_beat", p38_doc([P38.audio(1, 1, 384, 768)]), [1], "beat", COMMON, None),
    ("grid_step", p38_doc([P38.audio(1, 1, 384, 768)]), [1], "step", COMMON, None),
    # Off the grid: from 400 for 200 ticks, from frame 1000, by beat.
    ("off_grid", p38_doc([P38.audio(1, 1, 400, 200, offset=1000)]), [1], "beat", COMMON, None),
    # Pieces touching render the clip's bits: by beat and by step.
    ("beat", p38_doc([BEAT]), [1], "beat", COMMON, P38),
    ("step", p38_doc([BEAT]), [1], "step", COMMON, P38),
    # A faded clip: the fade in stays on the first piece, the fade out on the last.
    ("faded", p38_doc([FADED]), [1], "beat", COMMON, P38),
    # 174.5 BPM from tick 0 (the spec's: offsets 0, 16504, 33008, 49512, the bar at 66017),
    # and gen_p37's clip at 40, from frame 1234 at gain 0.5, by beat.
    ("fast", P37.project([P37.RAMP_AUDIO], [], [P37.audio(1, 1, 0, 480, 1)]), [1], "beat",
     COMMON, None),
    ("fast_render", P37.project([P37.RAMP_AUDIO], [], [P37.audio(1, 1, 40, 344, 1, offset=1234,
                                                                gain=0.5)]),
     [1], "beat", COMMON, P37),
    # Stretched (resampled to 36000 of 24000) and warped (gen_p39's three markers): the pieces
    # keep the stretch and the list and play the whole clip's bits.
    ("stretched", P39.CASES["plain"], [1], "beat", COMMON, P39),
    ("warped", P39.CASES["warp3"], [1], "beat", COMMON, P39),
    ("warped_faded", P39.CASES["warp3_faded"], [1], "beat", COMMON, P39),
    # 3/4 changing to 6/8 at 576: the lines follow the meter map.
    ("meter_bar", meter_doc([P38.audio(1, 1, 192, 768)]), [1], "bar", METER, None),
    ("meter_beat", meter_doc([P38.audio(1, 1, 192, 768)]), [1], "beat", METER, None),
    ("meter_step", meter_doc([P38.audio(1, 1, 192, 768)]), [1], "step", METER, None),
    # The caps: 256 pieces of one clip chop, 257 refuse, a three-minute clip by step (1440)
    # refuses; a pattern clip beside it in the selection is passed over.
    ("cap_256", p38_doc([P38.audio(1, 1, 0, 255 * 24 + 24)]), [1], "step", COMMON, None),
    ("cap_257", p38_doc([P38.audio(1, 1, 0, 256 * 24 + 24)]), [1], "step", COMMON, None),
    ("three_minutes", p38_doc([P38.audio(1, 1, 0, 1440 * 24)], [PATTERN_CLIP]), [1, 2], "step",
     COMMON, None),
    # Nothing to cut: inside one beat, on two lines one beat apart, a pattern clip alone, and
    # shorter than a step.
    ("inside_a_beat", p38_doc([P38.audio(1, 1, 100, 10)]), [1], "beat", COMMON, None),
    ("one_beat_on_lines", p38_doc([P38.audio(1, 1, 96, 96)]), [1], "beat", COMMON, None),
    ("pattern_only", p38_doc([P38.audio(1, 1, 0, 240)], [PATTERN_CLIP]), [2], "beat", COMMON,
     None),
    ("under_a_step", p38_doc([P38.audio(1, 1, 30, 10)]), [1], "step", COMMON, None),
    # Fades and the lines inside them, which a chop leaves uncut: fades of 30000 frames in and
    # out on "beat"'s clip (both lines inside: nothing cut), the same fades on a whole-bar clip
    # (the middle line cut, two left), a fade in covering the whole clip, and fades ending
    # exactly on a line (cut there): a one-beat fade in on a clip starting on a beat, the
    # same 1 and 200 frames shorter, and a one-beat fade out ending on the clip's end.
    ("fade_cross", p38_doc([FADE30]), [1], "beat", COMMON, None),
    ("fade_cross_bar", p38_doc([P38.audio(1, 1, 0, 384, fade_in=30000, fade_out=30000)]), [1],
     "beat", COMMON, P38),
    ("fade_whole", p38_doc([P38.audio(1, 1, 184, 200, offset=1000, fade_in=50000)]), [1],
     "beat", COMMON, None),
    ("fade_on_line", p38_doc([P38.audio(1, 1, 192, 192, fade_in=24000)]), [1], "beat", COMMON,
     P38),
    ("fade_line_minus1", p38_doc([P38.audio(1, 1, 192, 192, fade_in=23999)]), [1], "beat",
     COMMON, P38),
    ("fade_line_minus200", p38_doc([P38.audio(1, 1, 192, 192, fade_in=23800)]), [1], "beat",
     COMMON, P38),
    ("fade_out_on_line", p38_doc([P38.audio(1, 1, 192, 192, fade_out=24000)]), [1], "beat",
     COMMON, P38),
    # A mixed selection: an audio clip cut twice, one no line crosses (a beat on two lines) and
    # a pattern clip; every one stays selected, with the new pieces.
    ("mixed", p38_doc([BEAT, P38.audio(2, 2, 96, 96)], [MIXED_PATTERN]), [1, 2, 3], "beat",
     COMMON, None),
    # Messy: shorter than a step but across a line; starting and ending on lines (no piece of
    # no length); two clips, the later ID first in time.
    ("across_a_step", p38_doc([P38.audio(1, 1, 40, 10)]), [1], "step", COMMON, None),
    ("on_lines", p38_doc([P38.audio(1, 1, 96, 288)]), [1], "beat", COMMON, None),
    ("two", p38_doc([P38.audio(1, 1, 200, 100), P38.audio(2, 2, 20, 100, offset=500)]),
     [1, 2], "beat", COMMON, None),
]
# Cases the app's window test opens, written as files though nothing renders them.
FILED = {"mixed", "fade_cross", "fade_cross_bar"}
# A piece of "beat" moved to track 2: it ramps at both its edges, and its neighbours where it
# left them.
MOVED_PIECE, MOVED_TRACK = 2, 2


def chop_case(name):
    _, doc, ids, by, segments, how = next(c for c in CHOPS if c[0] == name)
    result = chop(doc, ids, by, segments)
    filed = how or name in FILED
    case = {"fixture": ("p41_%s.json" % name) if filed else None, "before": J(doc), "ids": ids,
            "by": by, "refused": None, "after": None, "pieces": [], "new": [],
            "inside_fades": 0, "selected": sorted(ids), "render": None}
    if result[0] == "refused": case["refused"] = result[1]
    elif result[0] == "nothing": case["inside_fades"] = result[1]
    else:
        _, after, pieces, new, faded, _ = result
        case.update(after=J(after), pieces=pieces, new=new, inside_fades=faded,
                    selected=sorted(set(ids) | set(new)))
        if filed: case["cut"] = "p41_%s_after.json" % name
    if how: case["render"] = render_case(how, doc)
    return case


def moved():
    after = chop(dict(CHOPS[[c[0] for c in CHOPS].index("beat")][1]), [1], "beat")[1]
    after = copy.deepcopy(after)
    for c in after["playlist"]["clips"]:
        if c["id"] == MOVED_PIECE: c["track"] = MOVED_TRACK
    return after


def render_case(how, doc):
    left = how.render(doc)
    flat = [x for v in left for x in (v, v)]
    nonzero = [i for i, v in enumerate(left) if v != 0.0]
    probes = sorted(set(nonzero[:3] + nonzero[-3:] + nonzero[::5000]))
    case = {"frames": len(left), "sha256": P30.sha(flat), "sounding": len(nonzero),
            "probes": [[i, left[i], left[i]] for i in probes]}
    if how is P38: case["lengths"] = [[c["id"]] + list(P38.lengths(doc, c))
                                      for c in doc["playlist"]["clips"]]
    return case


# The global cap: clip 1 (0..384) by beat adds 3 pieces to a song of 1 + F audio clips, F of
# them copies of FILLER: allowed up to 4096 in all, refused past it.
GLOBAL = p38_doc([P38.audio(1, 1, 0, 384)])
FILLER = P38.audio(0, 8, 0, 96)


def global_case():
    def run(fillers):
        doc = copy.deepcopy(GLOBAL)
        start = doc["playlist"]["next_clip_id"]
        doc["playlist"]["clips"] += [dict(FILLER, id=start + k) for k in range(fillers)]
        doc["playlist"]["next_clip_id"] = start + fillers
        result = chop(doc, [1], "beat")
        return {"fillers": fillers, "refused": result[1] if result[0] == "refused" else None,
                "new": len(result[3]) if result[0] == "cut" else 0}
    return {"before": J(GLOBAL), "ids": [1], "by": "beat", "filler": order(FILLER),
            "cases": [run(4092), run(4093)]}


# Split (Ctrl+E) inside a fade, as it has cut since 0.1.6: a clip of the ramp from frame 0 for
# the bar, fading in over 48000 frames (two beats), cut at tick 96 (24000 frames in). The left
# piece keeps the whole stored fade in and plays the fade's first part as the uncut clip does,
# up to the seam's 2 ms declick (its fade in reaches across the seam, so the seam ramps); the
# right piece has no fade and plays at full level after its own declick, where the uncut clip
# was still fading in.
SPLIT_IN_FADE = p38_doc([P38.audio(1, 1, 0, 384, fade_in=48000)])
SPLIT_TICK, SPLIT_FRAME, FADE_FRAMES = 96, 24000, 48000


def split_in_fade():
    doc = copy.deepcopy(SPLIT_IN_FADE)
    doc["playlist"]["clips"] = [order(c) for c in P38.split_at(doc["playlist"]["clips"][0],
                                                               SPLIT_TICK)]
    doc["playlist"]["next_clip_id"] = 3
    return doc


def split_in_fade_case():
    uncut, cut = P38.render(SPLIT_IN_FADE), P38.render(split_in_fade())
    d = P38.declick(48000)
    case = render_case(P38, split_in_fade())
    edges = [SPLIT_FRAME - d - 1, SPLIT_FRAME - d, SPLIT_FRAME - 1, SPLIT_FRAME,
             SPLIT_FRAME + d - 1, SPLIT_FRAME + d, 30000, FADE_FRAMES - 1]
    case["probes"] = sorted({tuple(p) for p in map(tuple, case["probes"])} |
                            {(i, cut[i], cut[i]) for i in edges})
    return {"fixture": "p41_split_in_fade.json", "cut": "p41_split_in_fade_after.json",
            "ids": [1], "tick": SPLIT_TICK, "new": [2], "after": J(split_in_fade()),
            "same_as_uncut_before": SPLIT_FRAME - d, "full_level_from": SPLIT_FRAME + d,
            "fade_frames": FADE_FRAMES, "render": case, "uncut_sha256": P30.sha(
                [x for v in uncut for x in (v, v)])}


# ---------- a chop's lines too close to an edge ----------
# 400 BPM (R2's tempo in gen_p38): a tick is 75 frames, under the 96-frame declick. A clip from
# frame 1000 one tick before the step line at 336 (its start cuts into the sound) leaves that
# line uncut and cuts at 360; the same clip from frame 0 cuts at both (its start cuts nothing);
# a clip from frame 0 ending one tick after the line at 48 (its end cuts into the ramp) leaves
# that line.
FAST = P38.R2_MBPM
CHOPS_CLOSE = [
    ("start", P38.project(["ramp"], [P38.audio(1, 1, 335, 49, offset=1000)], mbpm=FAST), [1],
     P38),
    ("from_zero", P38.project(["ramp"], [P38.audio(1, 1, 335, 49)], mbpm=FAST), [1], P38),
    ("end", P38.project(["ramp"], [P38.audio(1, 1, 0, 49)], mbpm=FAST), [1], None),
]


def sounds_of(doc):
    """The frames of each channel's sound, by channel ID (the sounds of gen_p37, p38 and p39)."""
    def frames(path):
        folder, name = path.split("/")[0], path.split("/")[1][:-len(".wav")]
        if folder == "p37_sound": return len(P37.SOUNDS[name])
        if folder == "p38_sound": return len(P38.SOUNDS[name][1])
        return len(P39.values_of(name))
    return {ch["id"]: frames(ch["sample"]) for ch in doc["channels"]}


def chop_close_case(name):
    _, doc, ids, how = next(c for c in CHOPS_CLOSE if c[0] == name)
    sounds = sounds_of(doc)
    result = chop(doc, ids, "step", COMMON, sounds)
    case = {"fixture": "p41_close_%s.json" % name, "before": J(doc), "ids": ids, "by": "step",
            "frames": [[ch, n] for ch, n in sorted(sounds.items())], "after": None,
            "pieces": [], "new": [], "inside_fades": 0, "too_close": 0, "render": None}
    if result[0] == "nothing": case.update(inside_fades=result[1], too_close=result[2])
    else:
        _, after, pieces, new, faded, close = result
        case.update(after=J(after), pieces=pieces, new=new, inside_fades=faded, too_close=close,
                    cut="p41_close_%s_after.json" % name)
    if how: case["render"] = render_case(how, doc)
    return case


# ---------- Split at markers ----------
def with_markers(doc, markers):
    """`doc` with its first channel's list holding only these slice markers (version 8 at
    least: the edits' own)."""
    doc = copy.deepcopy(doc)
    doc["channels"][0]["edits"] = {"ops": [], "markers": markers}
    doc["format_version"] = max(doc["format_version"], 8)
    return doc


def tick_at_or_before(n, doc):
    """The last tick whose sample is at or before song frame n: the one before the first tick
    at or after n + 1."""
    return -(-((n + 1) * doc["tempo_mbpm"] * PPQ) // (60 * doc["sample_rate"] * 1000)) - 1


def file_frame(doc, c, m, sound):
    """The frame of what audio clip c plays that sound frame m plays at (the rules above)."""
    st = c.get("stretch")
    if not st: return m
    warp = next((w for w in doc["playlist"].get("warps", []) if w["clip"] == c["id"]), None)
    if warp:
        pairs = [(x["source"], x["out"]) for x in warp["markers"]]
        return P39.out_of_source(pairs, warp["frames"], st["frames"], m)
    return P39.out_of_source([], sound, st["frames"], m)


def marker_ticks(doc, c, sound):
    """The slice markers of audio clip c's sound, and the tick each one inside c is cut at."""
    s = sample(doc)
    ch = next(x for x in doc["channels"] if x["id"] == c["channel"])
    marks = ch.get("edits", {}).get("markers", [])
    start, off = s(c["start"]), c.get("frame_offset", 0)
    played = s(c["start"] + c["length"]) - start
    ticks = []
    for m in marks:
        o = file_frame(doc, c, m, sound)
        if off < o < off + played: ticks.append(tick_at_or_before(start + o - off, doc))
    return marks, ticks


def at_markers(doc, ids):
    """(the cut's result as cut_clips gives it, the counts, the cuts kept by clip ID)."""
    doc = copy.deepcopy(doc)
    s, d, sounds = sample(doc), P38.declick(doc["sample_rate"]), sounds_of(doc)
    chosen = audio_clips(doc, ids)
    counts = {"markers": 0, "inside": 0, "inside_fades": 0, "too_close": 0, "on_a_cut": 0}
    cuts = []
    for c in chosen:
        sound = sounds[c["channel"]]
        marks, ticks = marker_ticks(doc, c, sound)
        kept, faded, close, on_cut = keep_cuts(c, sorted(ticks), s, d, played_frames(c, sound))
        counts["markers"] += len(marks)
        counts["inside"] += len(ticks)
        counts["inside_fades"] += faded
        counts["too_close"] += close
        counts["on_a_cut"] += on_cut
        cuts.append((c, kept))
    kept = [[c["id"], ticks] for c, ticks in cuts]
    return cut_clips(doc, chosen, cuts), counts, kept


BEAT_PART = P38.audio(1, 1, 184, 40, offset=20000)     # frames 20000..30000 of the ramp
# (name, the document, the clips cut, how it renders: None or the module that renders it).
AT_MARKERS = [
    # 120 BPM, frames 1000..51000 played from tick 184: 500 and 55000 lie outside; 12000 lands on
    # tick 228 exactly, the others go to the tick before (20100 -> 260, 33333 -> 313).
    ("plain", with_markers(p38_doc([BEAT]), [500, 12000, 20100, 33333, 45000, 55000]), [1],
     P38),
    # Only frames 20000..30000 shown: 15000 and 35000 are not cut.
    ("part", with_markers(p38_doc([BEAT_PART]), [15000, 25000, 35000]), [1], None),
    # 174.5 BPM, gen_p37's clip at 40 from frame 1234 at gain 0.5.
    ("fast", with_markers(P37.project([P37.RAMP_AUDIO], [], [P37.audio(1, 1, 40, 344, 1,
                                                                       offset=1234, gain=0.5)]),
                          [5000, 23456, 40000, 59000]), [1], P37),
    # Stretched (24000 to 36000, half up: 12345 plays at 18518, tick 314) and warped (gen_p39's
    # three).
    ("stretched", with_markers(P39.CASES["plain"], [6000, 12345, 20000]), [1], P39),
    ("warped", with_markers(P39.CASES["warp3"], [5000, 15000, 22000]), [1], P39),
    # Two markers inside one tick: one cut, the second on it.
    ("same_tick", with_markers(p38_doc([BEAT]), [12010, 12050]), [1], P38),
    # 60 BPM, a tick 500 frames (10.4 ms): 10210 is 200 frames (4.2 ms) after 10010 and 20490
    # 485 frames after 20005, but each falls on the tick of the cut before it (20, 40): on a
    # cut, not too close.
    ("slow", with_markers(P38.project(["ramp"], [P38.audio(1, 1, 0, 384)], mbpm=60000),
                          [10010, 10210, 20005, 20490]), [1], P38),
    # 400 BPM, a tick 75 frames: 1050 falls in the clip's first tick (its tick is the start: on a
    # cut), 5060 a tick after 5000's cut (237): too close; 5200 (240) and 15900 (382, two ticks
    # before the end) are cut.
    ("close", with_markers(P38.project(["ramp"], [P38.audio(1, 1, 184, 200, offset=1000)],
                                       mbpm=FAST), [1050, 5000, 5060, 5200, 15900]), [1], P38),
    # From frame 0: 50 falls in the first tick (on its start: no cut), 5000 is cut at 250.
    ("from_zero", with_markers(P38.project(["ramp"], [P38.audio(1, 1, 184, 200)], mbpm=FAST),
                               [50, 5000]), [1], P38),
    # Added with the rule at or before: 15950 plays in the clip's last tick (383), 75 frames from
    # an end that cuts into the sound: too close. And from frame 0, 80 plays 5 frames into the
    # second tick (185): a first piece of one tick (75 frames) after a start that cuts nothing
    # is cut.
    ("close_end", with_markers(P38.project(["ramp"], [P38.audio(1, 1, 184, 200, offset=1000)],
                                           mbpm=FAST), [5000, 15950]), [1], P38),
    ("from_zero_tick", with_markers(P38.project(["ramp"], [P38.audio(1, 1, 184, 200)], mbpm=FAST),
                                    [80, 5000]), [1], P38),
    # Faded 1500 in and 5000 out: 1500 and 49000 fall inside the fades.
    ("faded", with_markers(p38_doc([FADED]), [1500, 12000, 30000, 49000]), [1], P38),
    # The caps at 200 BPM (a tick 150 frames), the clip the whole ramp: 255 markers make 256
    # pieces, 256 make 257, refused.
    ("cap_256", with_markers(P38.project(["ramp"], [P38.audio(1, 1, 0, 400)], mbpm=200000),
                             [230 * k for k in range(1, 256)]), [1], None),
    ("cap_257", with_markers(P38.project(["ramp"], [P38.audio(1, 1, 0, 400)], mbpm=200000),
                             [230 * k for k in range(1, 257)]), [1], None),
    # Nothing to cut, and why: no marker; none inside the clip; every one inside a fade.
    ("no_markers", p38_doc([BEAT]), [1], None),
    ("none_inside", with_markers(p38_doc([BEAT]), [500, 55000]), [1], None),
    ("all_uncut", with_markers(p38_doc([FADED]), [1500, 49000]), [1], None),
    # Two clips of the sound and a pattern clip: each audio clip cut at its own.
    ("mixed", with_markers(p38_doc([BEAT, P38.audio(2, 2, 0, 96, offset=6000)],
                                   [MIXED_PATTERN]), [12000, 20100]), [1, 2, 3], None),
]
# Cases the app's window tests open, written as files though nothing renders them.
AT_MARKERS_FILED = {"no_markers", "none_inside", "all_uncut", "mixed"}


def why_nothing(counts):
    if counts["markers"] == 0: return "no_markers"
    return "none_inside" if counts["inside"] == 0 else "all_uncut"


def at_markers_case(name):
    _, doc, ids, how = next(c for c in AT_MARKERS if c[0] == name)
    result, counts, kept = at_markers(doc, ids)
    filed = how or name in AT_MARKERS_FILED
    case = {"fixture": ("p41_at_markers_%s.json" % name) if filed else None, "before": J(doc),
            "ids": ids, "frames": [[ch, n] for ch, n in sorted(sounds_of(doc).items())],
            "refused": None, "after": None, "pieces": [], "new": [], "cuts": kept,
            "nothing": None, "selected": sorted(ids), "render": None}
    case.update(counts)
    if result[0] == "refused": case["refused"] = result[1]
    elif result[0] == "nothing": case["nothing"] = why_nothing(counts)
    else:
        _, after, pieces, new = result
        case.update(after=J(after), pieces=pieces, new=new, selected=sorted(set(ids) | set(new)))
        if filed: case["cut"] = "p41_at_markers_%s_after.json" % name
    if how: case["render"] = render_case(how, doc)
    return case


# The global cap: three markers inside clip 1 add 3 pieces to a song of 1 + F audio clips.
AT_MARKERS_GLOBAL = with_markers(GLOBAL, [12000, 24000, 48000])


def at_markers_global_case():
    def run(fillers):
        doc = copy.deepcopy(AT_MARKERS_GLOBAL)
        start = doc["playlist"]["next_clip_id"]
        doc["playlist"]["clips"] += [dict(FILLER, id=start + k) for k in range(fillers)]
        doc["playlist"]["next_clip_id"] = start + fillers
        result = at_markers(doc, [1])[0]
        return {"fillers": fillers, "refused": result[1] if result[0] == "refused" else None,
                "new": len(result[3]) if result[0] == "cut" else 0}
    return {"before": J(AT_MARKERS_GLOBAL), "ids": [1], "filler": order(FILLER),
            "frames": [[1, RAMP_FRAMES]], "cases": [run(4092), run(4093)]}


# Three clips of the ramp sounding together (clip 1 from tick 0, clip 2 from tick 10 at gain 0.3,
# clip 3 from tick 20 at gain 0.7, each on a track of its own), clip 1 alone cut at the slice
# marker 24000 (tick 96). Why it is not held to the uncut bits: the player sums the clips
# sounding in a block in the plan's order, by start, and the second piece starts after clips 2
# and 3, so from frame 24000 the sum is c2 + c3 + c1 where it was c1 + c2 + c3. Float addition
# is not associative: with three or more clips sounding at a cut, a sample can differ in its
# last bits (about 1e-7 of full scale, -137 dBFS, far below hearing). With at most two sounding
# together the sum is exact either way round, so pieces left in place play the uncut bits.
LAYERED = with_markers(p38_doc([P38.audio(1, 1, 0, 384),
                                P38.audio(2, 2, 10, 200, offset=7777, gain=0.3),
                                P38.audio(3, 3, 20, 140, offset=23333, gain=0.7)]), [24000])
LAYERED_TOLERANCE = 2e-7


def layered_case():
    result, _, kept = at_markers(LAYERED, [1])
    after = result[1]
    uncut, cut = P38.render(LAYERED), P38.render(after)
    return {"fixture": "p41_layered.json", "cut": "p41_layered_after.json", "ids": [1],
            "cuts": kept, "render": render_case(P38, LAYERED),
            "render_cut": render_case(P38, after), "tolerance": LAYERED_TOLERANCE,
            "differs": uncut != cut,
            "max_difference": max(abs(a - b) for a, b in zip(uncut, cut))}


def expected():
    return {
        "layered": layered_case(),
        "split_in_fade": split_in_fade_case(),
        "remap": remap_cases(),
        "chain": chain_case(CHAIN),
        "dropping": chain_case(DROPPING),
        "marker_edits": marker_edit_cases(),
        "broken": broken_cases(),
        "markers_only": {"marked": "p41_marked.json", "unmarked": "p41_unmarked.json",
                         "render": render_case(P38, UNMARKED)},
        "chops": {name: chop_case(name) for name, *_ in CHOPS},
        "moved": {"fixture": "p41_moved.json", "clip": MOVED_PIECE, "track": MOVED_TRACK,
                  "render": render_case(P38, moved())},
        "global": global_case(),
        "chops_close": {name: chop_close_case(name) for name, *_ in CHOPS_CLOSE},
        "at_markers": {name: at_markers_case(name) for name, *_ in AT_MARKERS},
        "at_markers_global": at_markers_global_case(),
    }


def files():
    """Every file --write makes, by its path under DIR, as bytes."""
    out = {"p41_marked.json": J(MARKED_AUDIO), "p41_unmarked.json": J(UNMARKED),
           "p41_moved.json": J(moved())}
    for name, doc, ids, by, segments, how in CHOPS:
        if not how and name not in FILED: continue
        out["p41_%s.json" % name] = J(doc)
        result = chop(doc, ids, by, segments)
        if result[0] == "cut": out["p41_%s_after.json" % name] = J(result[1])
    for name, doc, ids, how in CHOPS_CLOSE:
        out["p41_close_%s.json" % name] = J(doc)
        result = chop(doc, ids, "step", COMMON, sounds_of(doc))
        if result[0] == "cut": out["p41_close_%s_after.json" % name] = J(result[1])
    for name, doc, ids, how in AT_MARKERS:
        if not how and name not in AT_MARKERS_FILED: continue
        out["p41_at_markers_%s.json" % name] = J(doc)
        result = at_markers(doc, ids)[0]
        if result[0] == "cut": out["p41_at_markers_%s_after.json" % name] = J(result[1])
    out["p41_layered.json"] = J(LAYERED)
    out["p41_layered_after.json"] = J(at_markers(LAYERED, [1])[0][1])
    out["p41_split_in_fade.json"] = J(SPLIT_IN_FADE)
    out["p41_split_in_fade_after.json"] = J(split_in_fade())
    out["p41_expected.json"] = J(expected())
    return {path: (text + "\n").encode() for path, text in out.items()}


def sanity():
    """What the rules and the spec state outright, held here so a rule restated wrong fails."""
    r = dict((name, remap(M0, o, RAMP_FRAMES)) for name, o in REMAP)
    assert r["crop"] == [6000, 18000, 28000], r["crop"]
    assert r["delete"] == [6000, 10000, 15000, 25000, 39000], r["delete"]
    assert r["reverse"] == [6000, 10000, 20000, 32000, 40000, 54000], r["reverse"]
    assert all(r[k] == M0 for k in ["silence", "fade_in", "fade_out", "gain", "normalize",
                                    "delete_past_end"])
    assert r["crop_past_end"] == [4000]
    chain = chain_case(CHAIN)
    assert [s["markers"] for s in chain["steps"]] == [
        [1000, 5000, 13000, 25000, 35000, 49000], [7000, 15000, 19000, 25000, 35000, 49000],
        [7000, 15000, 19000, 25000, 30000, 44000]]
    assert chain["revert"]["markers"] == M0                    # nothing dropped: all back
    assert chain_case(DROPPING)["revert"]["markers"] == [18000, 30000, 40000]
    edits = {c["name"]: c for c in marker_edit_cases()}
    assert [edits[k]["refused"] for k in ["add_at_0", "add_at_end", "add_past_end", "add_twice",
                                           "add_to_full", "add_at_cropped_end"]] == [
        "out_of_range", "out_of_range", "out_of_range", "exists", "full", "out_of_range"]
    assert J(sampler_doc(markers=[])) == J(PLAIN)              # cleared: the list goes
    # The spec's grid (120 BPM: s(t) = 250 t).
    def pieces(name):
        result = chop_case(name)
        clips = json.loads(result["after"])["playlist"]["clips"]
        return [(c["start"], c["length"], c.get("frame_offset", 0)) for c in clips
                if c["id"] in result["pieces"]]
    assert [p[2] for p in pieces("grid_bar")] == [0, 96000]
    assert [p[2] for p in pieces("grid_beat")] == [24000 * k for k in range(8)]
    assert [p[2] for p in pieces("grid_step")] == [6000 * k for k in range(32)]
    assert pieces("off_grid") == [(400, 80, 1000), (480, 96, 21000), (576, 24, 45000)]
    assert [p[2] for p in pieces("fast")] == [0, 16504, 33008, 49512, 66017]
    assert 4 * P37.s(96) == 66016 != P37.s(384)
    fast = pieces("fast_render")
    assert any(o != 1234 + P37.s(t - 40) for t, _, o in fast[1:]), fast   # no shortcut
    assert [p[0] for p in pieces("meter_bar")] == [192, 288, 576, 864]
    assert [p[0] for p in pieces("meter_beat")] == [192, 288, 384, 480] + list(range(576, 960, 48))
    assert len(pieces("meter_step")) == 32
    assert len(pieces("cap_256")) == 256
    assert chop_case("cap_257")["refused"] == {"clip": 1, "pieces": 257}
    assert chop_case("three_minutes")["refused"] == {"clip": 1, "pieces": 1440}
    for name in ["inside_a_beat", "one_beat_on_lines", "pattern_only", "under_a_step"]:
        assert chop_case(name)["after"] is None and chop_case(name)["refused"] is None, name
    assert pieces("across_a_step") == [(40, 8, 0), (48, 2, 2000)]
    # Lines inside fades: left uncut and counted; a line on a fade's end cut.
    for name in ["fade_cross", "fade_whole"]:
        case = chop_case(name)
        assert (case["after"], case["refused"], case["inside_fades"]) == (None, None, 2), name
    assert pieces("fade_cross_bar") == [(0, 192, 0), (192, 192, 48000)]
    assert chop_case("fade_cross_bar")["inside_fades"] == 2
    for name in ["fade_on_line", "fade_line_minus1", "fade_line_minus200", "fade_out_on_line"]:
        assert pieces(name) == [(192, 96, 0), (288, 96, 24000)], name
        assert chop_case(name)["inside_fades"] == 0, name
    on_line = chop(p38_doc([P38.audio(1, 1, 192, 192, fade_in=24000)]), [1], "beat")[1]
    assert [P38.lengths(on_line, c) for c in on_line["playlist"]["clips"]] == [
        (24000, 0), (0, 96)], "the fade reaches full level at the seam: no cut there"
    mixed = chop_case("mixed")
    assert (mixed["new"], mixed["selected"]) == ([4, 5], [1, 2, 3, 4, 5])
    # Split inside a fade: the left piece as the uncut clip up to the seam's declick, the right
    # at full level after its own, where the uncut clip still fades in.
    uncut, cut = P38.render(SPLIT_IN_FADE), P38.render(split_in_fade())
    d = P38.declick(48000)
    ramp = P38.SOUNDS["ramp"][1]
    assert cut[:SPLIT_FRAME - d] == uncut[:SPLIT_FRAME - d]
    assert cut[SPLIT_FRAME - d] != uncut[SPLIT_FRAME - d]
    for n in range(SPLIT_FRAME + d, FADE_FRAMES):
        assert cut[n] == P30.f32(ramp[n]) and uncut[n] < cut[n], n
    assert [p[:2] for p in pieces("on_lines")] == [(96, 96), (192, 96), (288, 96)]
    assert chop_case("two")["new"] == [3, 4]
    faded = json.loads(chop_case("faded")["after"])["playlist"]["clips"]
    assert [(c.get("fade_in", 0), c.get("fade_out", 0)) for c in faded] == [
        (1500, 0), (0, 0), (0, 5000)]
    warped = json.loads(chop_case("warped")["after"])["playlist"]
    assert [w["clip"] for w in warped["warps"]] == [1, 2]       # 264..384: one beat line, 288
    assert len({J(w["markers"]) for w in warped["warps"]}) == 1
    # Pieces touching play the clip's bits; a piece moved away ramps.
    for name, doc, ids, by, segments, how in CHOPS:
        if how: assert how.render(doc) == how.render(chop(doc, ids, by, segments)[1]), name
    assert P38.render(UNMARKED) == P38.render(MARKED_AUDIO)
    moved_doc = moved()
    lengths = {c["id"]: P38.lengths(moved_doc, c) for c in moved_doc["playlist"]["clips"]}
    assert lengths == {1: (96, 96), 2: (96, 96), 3: (96, 96)}, lengths
    assert P38.render(moved_doc) != P38.render(chop(p38_doc([BEAT]), [1], "beat")[1])
    g = global_case()["cases"]
    assert (g[0]["refused"], g[0]["new"], g[1]["refused"]) == (None, 3, "audio_clips")
    # Too close, in a chop at 400 BPM (75 frames a tick, the declick 96).
    assert P38.s(1, 48000, FAST) == 75 and P38.declick(48000) == 96
    close = {name: chop_close_case(name) for name, *_ in CHOPS_CLOSE}
    starts = lambda case: [c["start"] for c in json.loads(case["after"])["playlist"]["clips"]]
    assert (starts(close["start"]), close["start"]["too_close"]) == ([335, 360], 1)
    assert (starts(close["from_zero"]), close["from_zero"]["too_close"]) == ([335, 336, 360], 0)
    assert (starts(close["end"]), close["end"]["too_close"]) == ([0, 24], 1)
    forced = cut_clips(copy.deepcopy(CHOPS_CLOSE[0][1]),
                       audio_clips(copy.deepcopy(CHOPS_CLOSE[0][1]), [1]), [])
    assert forced == ("nothing",)
    doc = copy.deepcopy(CHOPS_CLOSE[0][1])
    every = cut_clips(doc, audio_clips(doc, [1]), [(audio_clips(doc, [1])[0], [336, 360])])[1]
    assert P38.render(every) != P38.render(CHOPS_CLOSE[0][1]), "the start's cut would ramp"
    # Split at markers: the ticks by hand.
    cases = {name: at_markers_case(name) for name, *_ in AT_MARKERS}
    cuts = lambda name: cases[name]["cuts"][0][1]
    assert cuts("plain") == [228, 260, 313, 360], cuts("plain")
    assert (cases["plain"]["markers"], cases["plain"]["inside"]) == (6, 4)
    assert cuts("part") == [P38.s(184) // 250 + (25000 - 20000) // 250]          # tick 204
    fast_doc = next(c[1] for c in AT_MARKERS if c[0] == "fast")
    for m, t in zip([5000, 23456, 40000, 59000], cuts("fast")):
        n = P37.s(40) + m - 1234
        assert P37.s(t) <= n < P37.s(t + 1), (m, t)
    assert any(P37.s(t) != P37.s(40) + m - 1234 for m, t in zip([5000, 23456, 40000], cuts("fast")))
    # One function, exact: at 174.5 BPM s(t) = floor(t * 30000 / 1745); tick 48511 lands on
    # 8340000 exactly (the tick rule's own case), 8339999 falls in the tick before.
    doc174 = {"tempo_mbpm": 174500, "sample_rate": 48000}
    assert P37.s(48511) == 8340000 and P37.s(48510) < 8339999
    assert [tick_at_or_before(n, doc174) for n in (8340000, 8339999, 8340001)] == [
        48511, 48510, 48511]
    assert P39.out_of_source([], 24000, 36000, 12345) == 18518
    assert cuts("stretched") == [276, 314, 360], cuts("stretched")
    assert len(cuts("warped")) == 3
    on = lambda name: (cases[name]["too_close"], cases[name]["on_a_cut"])
    assert (cuts("same_tick"), on("same_tick")) == ([228], (0, 1))
    assert (cuts("slow"), on("slow")) == ([20, 40], (0, 2)), cases["slow"]
    assert (cuts("close"), on("close")) == ([237, 240, 382], (1, 1)), cases["close"]
    assert (cuts("from_zero"), on("from_zero")) == ([250], (0, 1))
    assert (cuts("close_end"), cases["close_end"]["too_close"]) == ([237], 1)
    assert (cuts("from_zero_tick"), cases["from_zero_tick"]["too_close"]) == ([185, 250], 0)
    assert (cuts("faded"), cases["faded"]["inside_fades"]) == ([228, 300], 2)
    assert len(cases["cap_256"]["pieces"]) == 256
    assert cases["cap_257"]["refused"] == {"clip": 1, "pieces": 257}
    assert [cases[k]["nothing"] for k in ["no_markers", "none_inside", "all_uncut"]] == [
        "no_markers", "none_inside", "all_uncut"]
    assert cases["mixed"]["cuts"] == [[1, [228, 260]], [2, [24, 56]]]
    assert (cases["mixed"]["new"], cases["mixed"]["selected"]) == ([4, 5, 6, 7], [1, 2, 3, 4, 5, 6, 7])
    # The start's cut 75 frames in would ramp the seam: the rule keeps the uncut bits.
    close_doc = next(c[1] for c in AT_MARKERS if c[0] == "close")
    doc = copy.deepcopy(close_doc)
    forced = cut_clips(doc, audio_clips(doc, [1]), [(audio_clips(doc, [1])[0], [185, 238, 240])])
    assert P38.render(forced[1]) != P38.render(close_doc)
    for name, doc, ids, how in AT_MARKERS:
        if how:
            assert how.render(doc) == how.render(at_markers(doc, ids)[0][1]), name
    for name, doc, ids, how in CHOPS_CLOSE:
        if how:
            assert how.render(doc) == how.render(chop(doc, ids, "step", COMMON,
                                                     sounds_of(doc))[1]), name
    g = at_markers_global_case()["cases"]
    assert (g[0]["refused"], g[0]["new"], g[1]["refused"]) == (None, 3, "audio_clips")
    # Three clips sounding at the cut: the bits may differ, but never by more than the tolerance.
    layered = layered_case()
    assert layered["cuts"] == [[1, [96]]], layered["cuts"]
    assert 0 < layered["max_difference"] <= LAYERED_TOLERANCE, layered["max_difference"]


def main():
    sanity()
    args = sys.argv[1:]
    if len(args) == 2 and args[0] in ("--write", "--check"):
        stale = []
        for path, content in sorted(files().items()):
            target = os.path.join(args[1], path)
            if args[0] == "--write":
                with open(target, "wb") as f: f.write(content)
            else:
                try:
                    with open(target, "rb") as f: same = f.read() == content
                except OSError: same = False
                if not same: stale.append(path)
        if stale: sys.exit("not what gen_p41_expected.py writes: " + ", ".join(stale))
        if args[0] == "--check": return
    elif args: sys.exit(__doc__)
    answers = expected()
    for case in answers["remap"]:
        print("remap %-16s -> %s" % (case["name"], case["markers"]))
    for name, case in answers["chops"].items():
        print("chop %-18s by %-4s: %s" % (name, case["by"], case["refused"] or (
            "%d pieces" % len(case["pieces"]) if case["after"] else "nothing to cut")))


if __name__ == "__main__":
    main()
