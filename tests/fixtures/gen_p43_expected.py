"""Known answers for keyed slices: a sampler channel whose sound settings say "slices" plays its
sound's slices from keys, slice i (the part before the first slice marker is slice 0) on key
60 + i, each at speed 1; and Slice to keys, the one step that makes such a channel of a sound and
a pattern that plays its slices in order.

Expected values come from the rules written out below (the design's decisions, restated as this
oracle computes them), never from engine code. Written from the rules, not from the Rust: the
slice table, the fade, the cut, the voices' slots and the mix (restated here as gen_p26 states
them, at 48 kHz), the tick a frame lands on (from the tick-to-sample rule's definition, not from
the engine's function), Slice to keys' document (built field by field), the format's version
rule and the refusals. Imported: gen_p30's ops and gen_p41's marker carry (remap), so a crop
carries the markers by the rule the other generators hold the engine to, and gen_p38's WAV
writer and declick length; gen_p39's refusal of version 14 (what a version-13 build says of
these files, recorded when that build was current).

The rules:
  slices    the sound's slice markers are both lists together (by hand and found), sorted,
            each once, those strictly inside the edited sound (0 < m < n); boundaries b_0 = 0,
            b_i = the i-th marker. Slice i is frames [b_i, e_i): e_i = b_(i+1) (n for the last)
            in "keys", e_i = n in "to_end"; slice i < 64 plays on key 60 + i, at speed 1 (a key
            sounds its slice as recorded), and a slice past the 64th, or a key with no slice,
            plays nothing. The zone of a slice: first b_i, last e_i - 1, one-shot (the note's
            end is not heard), no attack (no fade in), gain 1 at velocity 1
  fade out  over the last L read positions of a zone, L = min(D, e_i - b_i), D = (2 rate +
            500) // 1000 = 96 at 48 kHz (gen_p38's declick): the level times (e_i - p) / L at
            read position p when e_i - p < L, else 1; a pure function of the position, so a
            render cut into blocks anywhere gives the same bits. A slice shorter than D fades
            over the whole of itself (L = its length: (e - p)/L from 1 at its first frame)
  cut       on a channel that cuts itself ("cut_itself", which Slice to keys sets and "Play to
            end" clears), a note start at frame F cuts every voice of the channel that began
            before F, at c = F - its start (the first cut kept); from c it falls as
            (C - (t - c)) / C for t - c < C, C = round(0.002 rate) = 96, then ends (gen_p26's
            fall, no release here); its read position goes on as before
  level     the cut's level (1 before a cut) times the fade, in f64, rounded to f32 once
  velocity  a slice's gain is its note's velocity v as a plain sampler's voice takes it: v itself
            at the velocity setting 1 (1 - w (1 - v) in f32 at a setting w), not an instrument
            set's (b/127)^2 curve; the voice's level is f32(gain * f32(level))
  slots     the pattern's zone pool: a note takes the first slot free at its frame (empty, or
            its voice ended by then: a cut voice still falling is not free)
  mixing    out = f32(out + f32(value * f32(f32(f32(level) * volume) * side))) per voice and
            side, slot by slot, gen_p26's rule (a zone's gain at velocity 1 is exactly 1; at v
            the level above is f32(v * f32(level))); side the channel pan law's gain, gen_p11's
            pan_gains (exactly 1 at the center)
  new file  a sampler given another file (Change sample, a drop on its row, a Library sound on
            its header) loses its edits with the old file, and its slices go off in the same
            step ("cut_itself" kept): the document drops back to the version it then needs
  time      s(t) = t * 60 * rate * 1000 // (mbpm * ppq): 250 frames a tick at 120 BPM, 48 kHz
  ticks     the tick a frame f lands on is the last t with s(t) <= f: t = ceil((f + 1) M / K)
            - 1, K = 60 rate 1000, M = mbpm ppq (s(t) <= f <=> t K < (f + 1) M)
  format    "slices":"keys" or "slices":"to_end" in the channel's sound settings, after
            "cut_itself", written only when on, and a project holding one is format version 14
            (wins over every other); a project without one keeps its version and bytes. A
            build of version 13 refuses such a file by its version ("refused_by_13"); this build
            refuses 15 ("refused_15"). Refused by name: slices on any channel but a sampler
            ("slices"), with reverse ("reverse") or a start ("start"); a mode it does not know
  Slice to keys  one transaction, its undo step named "Slice to keys": a new sampler channel
            (the next ID) "<name> slices" of the same file, with the source's edit list whole
            (ops, source, both marker lists), its volume and pan, sound settings "cut_itself"
            and "slices":"keys"; a new pattern (the next ID) "<name> slices" with one note per
            slice i < N on key 60 + i at velocity 1, at the tick slice i's first frame lands on
            (the rule above, at the project's tempo, the sound at speed 1 whatever a clip's
            stretch), each as long as to the next note's tick, the last as long as to the tick
            the sound's end lands on, at least one step (24 ticks); the pattern the whole bars
            holding the notes' ends. Opened from an audio clip, one clip of the pattern (as
            long as it) at that clip's start on the first track below the clip's with no clip
            over that span, else on a new track ("Track N", the next ID). The source channel is
            untouched. Refused: a sound with no slice marker ("Slice to keys needs slice
            markers; this sound has none") and one of more than 64 slices ("Slice to keys
            takes 64 slices; this sound has N")

  p43_sound/stairs.wav  4 x 4800 frames at 0.25, 0.5, 0.75 and 1.0 (mono, 32-bit float, 48 kHz)
  p43_<case>.json       each render case's project
  p43_stk_*.json        Slice to keys' documents before and after
  p43_expected.json     "rules", "renders" (frames, SHA-256 of f32 little-endian left then
                        right, sounding frames, peak, probes, the zones), "slice_to_keys",
                        "format", "new_file" (p43_keys.json given another file: the document)

Run:
  python3 -I gen_p43_expected.py              print the known answers
  python3 -I gen_p43_expected.py --write DIR  also write the files above into DIR
  python3 -I gen_p43_expected.py --check DIR  exit 1 unless the files in DIR are what --write
                                              writes
"""
import copy, hashlib, importlib.util, json, math, os, struct, sys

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
f32, op = P30.f32, P30.op
RATE, MBPM, PPQ = 48000, 120000, 96
STEP, BAR = PPQ // 4, 4 * PPQ
D = P38.declick(RATE)                                # 96: the fade out's length
C = math.floor(0.002 * RATE + 0.5)                   # 96: a cut voice's fall
KEYS, FIRST_KEY = 64, 60
SLICES_VERSION = 14
SAMPLE = "p43_sound/stairs.wav"
SIDE = 4800
STAIRS = [f32(0.25 * (1 + k // SIDE)) for k in range(4 * SIDE)]
N = len(STAIRS)
MARKERS = [4800, 9600, 14400]


def J(d): return json.dumps(d, separators=(",", ":"), ensure_ascii=False)


def s(t, mbpm=MBPM, rate=RATE): return t * 60 * rate * 1000 // (mbpm * PPQ)


def tick_of(f, mbpm=MBPM, rate=RATE):
    """The last tick t with s(t) <= f (the rule above)."""
    k, m = 60 * rate * 1000, mbpm * PPQ
    return ((f + 1) * m + k - 1) // k - 1


# ---------- the documents ----------
DEFAULT_SOUND = {"semitones": 0, "cents": 0, "velocity": 1.0, "attack": 0.0, "release": 0.0,
                 "reverse": False, "start": 0.0, "filter": False, "cutoff": 20000.0,
                 "resonance": 0.0}


def sound_json(slices=None, cut=False, **more):
    d = dict(DEFAULT_SOUND)
    d.update(more)
    if cut: d["cut_itself"] = True
    if slices: d["slices"] = slices
    return d


def edits_json(ops=(), source=None, markers=(), found=None):
    d = {"ops": list(ops)}
    if source: d["source"] = source
    if markers: d["markers"] = list(markers)
    if found is not None: d["found_hits"] = {"sensitivity": found[0], "frames": list(found[1])}
    return d


def channel(i, name, kind="sampler", volume=1.0, pan=0.0, sound=None, edits=None):
    c = {"id": i, "name": name, "kind": kind, "sample": SAMPLE, "volume": volume, "pan": pan,
         "mute": False}
    if sound is not None and sound != DEFAULT_SOUND: c["sound"] = sound
    if edits is not None: c["edits"] = edits
    return c


def note(ch, tick, length, key, v=1.0):
    n = {"channel": ch, "tick": tick, "length": length, "velocity": v}
    if key != 60: n["key"] = key
    return n


def version_of(doc):
    """The oldest version that holds `doc`, slices making it 14."""
    chans = doc["channels"]
    if any("slices" in c.get("sound", {}) for c in chans): return SLICES_VERSION
    if doc.get("playlist", {}).get("warps"): return 13
    if any(c.get("edits") for c in chans): return 8
    if any(c.get("sound") for c in chans): return 5
    return 2


def project(channels, patterns, mbpm=MBPM, playlist=None):
    d = {"format_version": 0, "sample_rate": RATE, "tempo_mbpm": mbpm, "ppq": PPQ,
         "next_channel_id": max(c["id"] for c in channels) + 1, "channels": channels,
         "patterns": patterns}
    if playlist: d["playlist"] = playlist
    d["format_version"] = version_of(d)
    return d


def pattern(i, name, notes, bars=1):
    return {"id": i, "name": name, "length_bars": bars,
            "notes": sorted(notes, key=lambda n: (n["tick"], n["channel"], n.get("key", 60)))}


def keyed_doc(notes, markers=MARKERS, mode="keys", cut=True, ops=(), source=None, found=None,
              hand=True):
    edits = edits_json(ops, source, markers if hand else (), found)
    ch = channel(1, "Stairs", sound=sound_json(mode, cut), edits=edits)
    return project([ch], [pattern(1, "Pattern 1", [note(1, *n) for n in notes])])


# ---------- the slices and their zones, by the rules ----------
def boundaries(doc, ch_id=1):
    """b_0 = 0 and the sound's slice markers inside it, and the sound's frames."""
    c = next(c for c in doc["channels"] if c["id"] == ch_id)
    e = c.get("edits", {})
    frames = [[x] for x in STAIRS]
    frames = P30.apply(frames, e.get("ops", []))
    n = len(frames)
    marks = set(e.get("markers", [])) | set(e.get("found_hits", {}).get("frames", []))
    return [0] + sorted(m for m in marks if 0 < m < n), [f[0] for f in frames]


def zones(doc):
    """(key, first, last, fade length) of every slice that plays on a key."""
    c = doc["channels"][0]
    mode = c["sound"]["slices"]
    starts, sound = boundaries(doc, c["id"])
    n = len(sound)
    out = []
    for i, b in enumerate(starts[:KEYS]):
        e = n if mode == "to_end" or i + 1 == len(starts) else starts[i + 1]
        out.append((FIRST_KEY + i, b, e - 1, min(D, e - b)))
    return out, sound


class Voice:
    def __init__(self, zone, start, slot, gain=1.0):
        self.key, self.first, self.last, self.fade = zone
        self.start, self.slot, self.cut, self.gain = start, slot, None, gain

    def at(self, t, sound):
        """(value, level) `t` frames in, or None once it has ended."""
        p = self.first + t
        if p > self.last: return None
        level = 1.0
        if self.cut is not None and t >= self.cut:
            r = t - self.cut
            if r >= C: return None
            level = (C - r) / C
        left = self.last + 1 - p
        if left < self.fade: level = level * (left / self.fade)
        return sound[p], level


P11 = module("gen_p11_expected")


def velocity_gain(sound, v):
    """A slice's gain at velocity v: the plain sampler's rule (the velocity rule above)."""
    w, v = f32(sound["velocity"]), f32(v)
    return v if w == 1.0 else f32(1.0 - f32(w * f32(1.0 - v)))


def render(doc, frames=None):
    """One bar of the doc's first pattern on its first channel: left, right and the voices."""
    zs, sound = zones(doc)
    by_key = {z[0]: z for z in zs}
    ch = doc["channels"][0]
    cuts = "cut_itself" in ch["sound"]
    volume, sides = f32(ch["volume"]), P11.pan_gains(f32(ch["pan"]))
    mbpm = doc["tempo_mbpm"]
    frames = frames or s(BAR, mbpm)
    notes = doc["patterns"][0]["notes"]
    voices, slots = [], []
    for n in notes:
        start = s(n["tick"], mbpm)
        key = n.get("key", 60)
        if cuts:
            for v in voices:
                if v.start < start and v.cut is None: v.cut = start - v.start
        if key not in by_key: continue
        free = [i for i, v in enumerate(slots) if v is None or v.at(start - v.start, sound) is None]
        slot = free[0] if free else len(slots)
        if slot == len(slots): slots.append(None)
        voice = Voice(by_key[key], start, slot, velocity_gain(ch["sound"], n["velocity"]))
        slots[slot] = voice
        voices.append(voice)
    out = [[0.0] * frames, [0.0] * frames]
    for v in sorted(voices, key=lambda v: (v.slot, v.start)):
        t = 0
        while v.start + t < frames:
            got = v.at(t, sound)
            if got is None: break
            value, level = got
            k = v.start + t
            for side in (0, 1):
                amp = f32(f32(f32(v.gain * f32(level)) * volume) * sides[side])
                out[side][k] = f32(out[side][k] + f32(value * amp))
            t += 1
    return out[0], out[1], voices


def sha256_of(left, right):
    data = struct.pack("<%df" % (2 * len(left)), *[x for pair in zip(left, right) for x in pair])
    return hashlib.sha256(data).hexdigest()


def probes(left, voices):
    at = set(range(0, len(left), 1000)) | {len(left) - 1}
    for v in voices:
        end = v.start + (v.last - v.first)
        marks = [v.start, end, end - v.fade + 1, end + 1]
        if v.cut is not None: marks += [v.start + v.cut, v.start + v.cut + C]
        for m in marks: at |= {m - 1, m, m + 1}
    return sorted(k for k in at if 0 <= k < len(left))


def answer(doc, **more):
    left, right, voices = render(doc)
    zs, _ = zones(doc)
    return dict(more, frames=len(left), bars=1, sha256=sha256_of(left, right),
                sounding=sum(1 for l, r in zip(left, right) if l != 0.0 or r != 0.0),
                peak=max(max(abs(x) for x in left), max(abs(x) for x in right)),
                zones=[list(z) for z in zs], voices=[[v.key, v.start, v.cut] for v in voices],
                probes=[[k, left[k], right[k]] for k in probes(left, voices)])


def render_case(name, doc): return answer(doc, fixture="p43_%s.json" % name)


# ---------- the cases ----------
# Notes (tick, length, key). A tick is 250 frames: 24 ticks (6000 frames) lets a 4800-frame
# slice end before the next note.
SHUFFLED = [(0, 24, 62), (24, 24, 60), (48, 24, 63), (72, 24, 61), (120, 24, 64), (144, 24, 59)]
IN_ORDER = [(0, 24, 61), (24, 24, 62), (48, 24, 63)]
CROP = op("crop", 1000, N)
SOURCE = {"frames": N, "rate": RATE}
CROPPED_MARKERS = P41.remap(MARKERS, CROP, N)          # 3800, 8600, 13400
MOVED_MARKERS = [4800, 8000, 14400]
CASES = {
    # each key alone, out of order; keys 64 and 59 hold no slice
    "keys": keyed_doc(SHUFFLED),
    # key 60 at 0, key 61 at frame 2000: the first falls by the cut from 2000
    "choke": keyed_doc([(0, 24, 60), (8, 24, 61)]),
    # Play to end: every slice to the sound's end, no cut, so both sound together
    "to_end": keyed_doc([(0, 24, 60), (8, 24, 61)], mode="to_end", cut=False),
    # the markers as placed, then 9600 moved to 8000 (one step), then a crop in front
    "marked": keyed_doc(IN_ORDER),
    "moved": keyed_doc(IN_ORDER, markers=MOVED_MARKERS),
    "cropped": keyed_doc(IN_ORDER, markers=CROPPED_MARKERS, ops=[CROP], source=SOURCE),
    # the same frames found by Find hits alone, no hand marker
    "found": keyed_doc(IN_ORDER, found=(50, MARKERS), hand=False),
    # a slice of 50 frames, shorter than D: its fade spans all of it
    "short": keyed_doc([(0, 24, 61), (24, 24, 62)], markers=[4800, 4850, 9600, 14400]),
    # velocities 0.5 and 0.25: each slice at v times its level, as a plain sampler plays
    "soft": keyed_doc([(0, 24, 62, 0.5), (24, 24, 63, 0.25)]),
}
NEW_FILE = "p39_sound/short.wav"


def new_file(doc):
    """`doc` (one keyed sampler) given the file NEW_FILE: the "new file" rule above."""
    after = copy.deepcopy(doc)
    c = after["channels"][0]
    c["sample"] = NEW_FILE
    c.pop("edits", None)
    c["sound"].pop("slices")
    after["format_version"] = version_of(after)
    return after


# ---------- Slice to keys, by hand ----------
def slice_to_keys(doc, ch_id, frames, clip_id=None):
    """The document after Slice to keys on channel `ch_id` (its sound `frames` long), opened
    from clip `clip_id` or none; or the refusal's words."""
    src = next(c for c in doc["channels"] if c["id"] == ch_id)
    e = src.get("edits", {})
    marks = set(e.get("markers", [])) | set(e.get("found_hits", {}).get("frames", []))
    starts = [0] + sorted(m for m in marks if 0 < m < frames)
    if len(starts) == 1: return "Slice to keys needs slice markers; this sound has none"
    if len(starts) > KEYS:
        return "Slice to keys takes 64 slices; this sound has %d" % len(starts)
    after = copy.deepcopy(doc)
    new = after["next_channel_id"]
    after["next_channel_id"] = new + 1
    name = src["name"] + " slices"
    after["channels"].append(channel(new, name, volume=src["volume"], pan=src["pan"],
                                     sound=sound_json("keys", cut=True),
                                     edits=copy.deepcopy(src["edits"])))
    mbpm = doc["tempo_mbpm"]
    ticks = [tick_of(b, mbpm) for b in starts]
    lengths = [ticks[i + 1] - ticks[i] for i in range(len(ticks) - 1)]
    lengths.append(max(STEP, tick_of(frames, mbpm) - ticks[-1]))
    notes = [note(new, t, l, FIRST_KEY + i) for i, (t, l) in enumerate(zip(ticks, lengths))]
    end = max(t + l for t, l in zip(ticks, lengths))
    bars = max(1, -(-end // BAR))
    pid = max(p["id"] for p in doc["patterns"]) + 1
    after["patterns"].append(pattern(pid, name, notes, bars))
    if clip_id is not None:
        pl = after["playlist"]
        clip = next(c for c in pl["clips"] if c["id"] == clip_id)
        start, length = clip["start"], bars * BAR
        ids = [t["id"] for t in pl["tracks"]]
        below = ids[ids.index(clip["track"]) + 1:]
        def room(track):
            return not any(c["track"] == track and c["start"] < start + length
                           and c["start"] + c["length"] > start for c in pl["clips"])
        track = next((t for t in below if room(t)), None)
        if track is None:
            track = pl["next_track_id"]
            pl["tracks"].append({"id": track, "name": "Track %d" % track, "mute": False})
            pl["next_track_id"] = track + 1
        pl["clips"].append({"id": pl["next_clip_id"], "track": track, "start": start,
                            "length": length, "kind": "pattern", "pattern": pid})
        pl["next_clip_id"] += 1
    after["format_version"] = version_of(after)
    return after


def tracks(n): return [{"id": i, "name": "Track %d" % i, "mute": False} for i in range(1, n + 1)]


EMPTY = [pattern(1, "Pattern 1", [])]
# A sampler with a marker of each list, its volume and pan its own.
STK_SAMPLER = project([channel(1, "Stairs", volume=0.8, pan=-0.25,
                               edits=edits_json(markers=[4800, 14400], found=(50, [9600])))],
                      EMPTY)
# An audio channel of the sound cropped (its markers carried), one clip of it on track 2 at
# tick 192, and a pattern clip on track 3 over the same span: the slices' clip goes to track 4.
# At 174.5 BPM, so the ticks round.
FAST = 174500
STK_CLIP = project([channel(1, "Stairs", kind="audio",
                            edits=edits_json([CROP], SOURCE, CROPPED_MARKERS))], EMPTY, mbpm=FAST,
                   playlist={"next_track_id": 5, "next_clip_id": 3, "tracks": tracks(4),
                             "clips": [{"id": 1, "track": 2, "start": 192, "length": 96,
                                        "kind": "audio", "channel": 1},
                                       {"id": 2, "track": 3, "start": 0, "length": 384,
                                        "kind": "pattern", "pattern": 1}]})
# Every track below the clip's taken over its span: a track is added for the slices' clip.
STK_FULL = copy.deepcopy(STK_CLIP)
STK_FULL["playlist"]["clips"].append({"id": 3, "track": 4, "start": 0, "length": 384,
                                      "kind": "pattern", "pattern": 1})
STK_FULL["playlist"]["next_clip_id"] = 4
STK_65 = project([channel(1, "Stairs", edits=edits_json(markers=[200 * k for k in range(1, 65)]))],
                 EMPTY)
STK_NONE = project([channel(1, "Stairs")], EMPTY)
STK = {
    "sampler": (STK_SAMPLER, 1, N, None),
    "clip": (STK_CLIP, 1, N - 1000, 1),
    "full": (STK_FULL, 1, N - 1000, 1),
    "too_many": (STK_65, 1, N, None),
    "none": (STK_NONE, 1, N, None),
}


def stk_cases():
    out = {}
    for name, (doc, ch, frames, clip) in STK.items():
        after = slice_to_keys(doc, ch, frames, clip)
        case = {"before": "p43_stk_%s.json" % name, "channel": ch, "frames": frames, "clip": clip}
        if isinstance(after, str): case["refused"] = after
        else:
            case["after"] = "p43_stk_%s_after.json" % name
            case["name"] = "Slice to keys"
        out[name] = case
    return out


# The pattern Slice to keys wrote, played: the loop again, each slice cut by the next.
def stk_render():
    after = slice_to_keys(STK_SAMPLER, 1, N)
    played = copy.deepcopy(after)
    played["channels"] = [played["channels"][1]]
    played["patterns"] = [played["patterns"][1]]
    return answer(played, fixture="p43_stk_sampler_after.json", pattern="Stairs slices")


# ---------- the format ----------
REFUSED_BY_13 = P39.REFUSED_14
REFUSED_15 = ("format_version 15 is not supported (this build reads versions 1, 2, 4, 5, 6, 7, "
              "8, 9, 10, 11, 12, 13 and 14)")


def broken(name, kind="sampler", **more):
    sound = sound_json(more.pop("slices", "keys"), cut=True, **more)
    c = channel(1, "Stairs", kind=kind, sound=sound, edits=edits_json(markers=MARKERS))
    if kind == "instrument":
        c = {"id": 1, "name": "Stairs", "kind": "instrument", "instrument": "p43_sound/stairs.sfz",
             "volume": 1.0, "pan": 0.0, "mute": False, "sound": sound}
    d = project([c], EMPTY)
    return J(d)


def setting_error(setting):
    return ("channel 'Stairs': its sound setting %s is out of range or not one its kind takes"
            % setting)


BROKEN = {
    "on_a_set": (broken("on_a_set", kind="instrument"), setting_error("slices")),
    "on_audio": (broken("on_audio", kind="audio"), setting_error("slices")),
    "reverse": (broken("reverse", reverse=True), setting_error("reverse")),
    "start": (broken("start", start=0.5), setting_error("start")),
    "unknown_mode": (broken("unknown_mode", slices="loop"), "unknown variant `loop`"),
}


def expected():
    return {
        "rules": {"fade": D, "cut_fall": C, "keys": KEYS, "first_key": FIRST_KEY,
                  "version": SLICES_VERSION, "frames": N, "markers": MARKERS,
                  "cropped_markers": CROPPED_MARKERS, "moved_markers": MOVED_MARKERS},
        "renders": {name: render_case(name, doc) for name, doc in CASES.items()},
        "stk_render": stk_render(),
        "slice_to_keys": stk_cases(),
        "format": {"version_13_file": "p39_warp3.json", "refused_by_13": REFUSED_BY_13,
                   "refused_15": REFUSED_15,
                   "broken": {name: {"document": text, "error": error}
                              for name, (text, error) in BROKEN.items()}},
        "new_file": {"before": "p43_keys.json", "sample": NEW_FILE,
                     "after": J(new_file(CASES["keys"]))},
    }


def sanity():
    """What the cases are there to show, checked on the answers themselves."""
    r = {name: render(doc)[0] for name, doc in CASES.items()}
    assert r["cropped"] == r["marked"], "a crop in front plays the same slices"
    assert r["found"] == r["marked"], "found markers slice as the hand's"
    assert r["moved"] != r["marked"]
    keys = r["keys"]
    # key 62 at 0 is slice 2 (0.75), each slice's last 96 frames falling to 1/96 of it.
    assert keys[0] == 0.75 and keys[4703] == 0.75 and keys[4799] == f32(0.75 * f32(1 / 96))
    assert keys[4800] == 0.0 and keys[6000] == 0.25 and keys[12000] == 1.0
    assert all(x == 0.0 for x in keys[30000:])          # keys 64 and 59 play nothing
    choke = r["choke"]
    assert choke[1999] == 0.25 and choke[2000] == f32(0.25 + 0.5)
    assert choke[2095] == f32(f32(0.25 * f32(1 / 96)) + 0.5) and choke[2096] == 0.5
    to_end = r["to_end"]
    # key 61 from 2000 reads 4800..19199 and ends at 16399; key 60 reads on to 19199.
    assert to_end[19199] == f32(1 / 96) and to_end[19200] == 0.0
    assert to_end[16399] == f32(1.0 + f32(1 / 96)) and to_end[16400] == 1.0
    soft = r["soft"]
    # slice 2 (0.75) at 0.5, slice 3 (1.0) at 0.25 from frame 6000: v times the level, linear
    assert soft[0] == 0.375 and soft[4799] == f32(0.375 * f32(1 / 96)) and soft[6000] == 0.25
    after = new_file(CASES["keys"])
    assert after["format_version"] == 5 and "slices" not in after["channels"][0]["sound"]
    assert after["channels"][0]["sound"]["cut_itself"] is True
    short = r["short"]
    assert short[0] == 0.5 and short[49] == f32(0.5 * f32(1 / 50)) and short[50] == 0.0
    for f in [0, 249, 250, 4800, 14399, 19200]:
        for mbpm in (MBPM, FAST):
            t = tick_of(f, mbpm)
            assert s(t, mbpm) <= f < s(t + 1, mbpm), (f, mbpm)
    for name, (doc, ch, frames, clip) in STK.items():
        after = slice_to_keys(doc, ch, frames, clip)
        if isinstance(after, str): continue
        assert after["channels"][0] == doc["channels"][0], "the source channel is untouched"


def files():
    """Every file --write makes, by its path under DIR, as bytes."""
    out = {SAMPLE: P38.wav_bytes(RATE, STAIRS)}
    for name, doc in CASES.items():
        out["p43_%s.json" % name] = (J(doc) + "\n").encode()
    for name, (doc, ch, frames, clip) in STK.items():
        out["p43_stk_%s.json" % name] = (J(doc) + "\n").encode()
        after = slice_to_keys(doc, ch, frames, clip)
        if not isinstance(after, str):
            out["p43_stk_%s_after.json" % name] = (J(after) + "\n").encode()
    out["p43_expected.json"] = (J(expected()) + "\n").encode()
    return out


def main():
    sanity()
    args = sys.argv[1:]
    if len(args) == 2 and args[0] in ("--write", "--check"):
        made = files()
        stale = []
        for path, content in sorted(made.items()):
            target = os.path.join(args[1], path)
            if args[0] == "--write":
                os.makedirs(os.path.dirname(target), exist_ok=True)
                with open(target, "wb") as f: f.write(content)
            else:
                try:
                    with open(target, "rb") as f: same = f.read() == content
                except OSError: same = False
                if not same: stale.append(path)
        if stale: sys.exit("not what gen_p43_expected.py writes: " + ", ".join(stale))
        if args[0] == "--check": return
    elif args: sys.exit(__doc__)
    answers = expected()
    for name, r in answers["renders"].items():
        print("%-8s %6d sounding, peak %.6f, zones %s, voices %s" % (
            name, r["sounding"], r["peak"], [tuple(z) for z in r["zones"]][:4], r["voices"]))
    for name, case in answers["slice_to_keys"].items():
        print("slice to keys %-9s %s" % (name, case.get("refused", case.get("after"))))


if __name__ == "__main__":
    main()
