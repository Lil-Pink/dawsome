"""Known answers for the piano roll's note helpers: Chord (each selected note made the root of a
chord, in the key or as a fixed shape), Arpeggiate (each chord played as a run of notes), Strum
(each chord's notes started one after another) and the scale step (each note moved one step of
the scale up or down); each Apply one undo step.

Expected values come from the rules written out below (music theory restated here, the scales as
steps of whole and half tones, the shapes as intervals by name, SplitMix64 from its published
constants, swing from the pattern swing rule as the swing spec states it), never from engine
code. Every input is authored here: the projects, the selections, the scales and the forms.

The rules (every helper):
  acted      the selection, taken as given; with nothing selected, every note of the roll's
             channel that STARTS inside the pattern (tick < its length in ticks, `end`: bars
             times the bar of its signature, its own or the project's). Notes kept past a
             shortened pattern's end stay exactly as they are, and so does the pattern's length:
             the edit is a ReplaceNotes alone, never a length change
  invariant  a helper never changes the pattern's length, never puts a note START at or after
             `end` unless its source note already started there, and never removes or replaces a
             note that starts at or after `end` unless that note was acted on
  landing    a note of the channel at an added note's tick and key is replaced (taken out),
             unless it starts at or after `end` and was not acted on: then the added note is
             dropped and the note there stays (the invariant; before 0.1.9 it was replaced)

The Chord rules:
  group      the notes acted on, on the roll's channel alone, by start tick. Each start's lowest
             note is its root; the others at that start are replaced by the chord. A note of
             another channel among them is left as it is and counted nowhere (the roll never
             selects one, so this only guards the engine's input)
  in key     the scale (root pitch class R, ascending steps s[0..n) above R, n its length: 7, 6
             for the blues scale, 5 for a pentatonic): the root's pitch class (k - R) mod 12 is
             s[i], else the root is outside the key: its whole start is left as it is and counted
             ("left"). A start any of whose chord notes would land on a note of the channel that
             starts at or after `end` and was not acted on is left as it is too, counted apart
             ("blocked"; 0.1.9's ruling: no acted note is lost, the root included; before, the
             chord notes there were dropped and the root taken out, so a root could vanish) deg(x) = s[x mod n] + 12 * (x div n); the chord's offsets from the root are
             deg(i + d) - deg(i) for the stack's degrees d:
               Triad 0 2 4, Seventh 0 2 4 6, Sus2 0 1 4, Sus4 0 3 4, Add9 0 2 4 8, Sixth 0 2 4 5
             (a stack counts the scale's own steps, so in a pentatonic every chord note is in it
             too; the draft's deg used s[x mod 7], which reads past a scale of 5 or 6 steps)
  shape      fixed offsets in semitones: Major 0 4 7, Minor 0 3 7, Dim 0 3 6, Aug 0 4 8,
             Sus2 0 2 7, Sus4 0 5 7, Maj7 0 4 7 11, 7 0 4 7 10, m7 0 3 7 10, Power 0 7 12,
             Octave 0 12
  voicing    keys = sorted(root + offsets), m = their count; inversion v, at most m - 1: the
             lowest v keys an octave up, sorted again; open: keys[1] and (when m >= 4) keys[3] an
             octave up, sorted again; then every key above 127 down an octave until it is not,
             and keys met twice kept once (so a chord can lose a note at the top: m counts
             before)
  notes      every chord note copies the root's channel, start, length (a step hit's 0 too) and
             velocity
  landing    as every helper's (above), which after "blocked" drops no chord note; the pattern
             holds one note per channel, tick and key
  cap        more than 20000 notes added by one Apply: refused, nothing changed
  edit       one ReplaceNotes: remove = every note of each chorded start and every note landed
             on, add = the chord notes, both in the pattern's order (tick, channel, key); its
             inverse swaps the two; remove equal to add is no edit at all. Chord notes end where
             their root ended (a root already past the end included), and the pattern's length
             is never changed

The Arpeggiate rules (PPQ 96):
  chord      the acted notes of the channel sharing a start s, the step hits (length 0) among
             them left out; 2 or more of them make a chord. Every other acted note (a lone note,
             a step hit) is left as it is and counted ("left"). span = the latest end among the
             chord's notes less s; K = its keys ascending
  ladder     L = the keys k + 12*o for k in K and o < octaves (1-4) that are at most 127,
             ascending, each key once; a key reached twice plays the source note of the lower o
             (its own note when it is in K)
  rate       r ticks: 1/4 96, 1/8 48, 1/8T 32, 1/16 24, 1/16T 16, 1/32 12 (fixed, not the snap)
  steps      i = 0 .. ceil((stop - s) / r) - 1 at t_i = s + i*r, stop = min(s + span, end) for
             a chord starting inside the pattern (no step starts at or past its end), else
             s + span (a chord past the end, reached only through a selection, runs over its own
             span); length min(max(1, (r*gate + 50) div 100), s + span - t_i): the last step is
             cut at the chord's end, never past it (which may lie past the pattern's end, as a
             held note's may). Gate 5-100 %
  pattern    n = |L| (2 or more: a chord's keys are distinct and at most 127)
             up       L[i mod n]
             down     L[n - 1 - (i mod n)]
             up-down  period P = 2n - 2, j = i mod P, L[j] for j < n else L[P - j] (the top and
                      the bottom once each); n = 2 gives L[0], L[1] as up; n = 1 (unreachable)
                      plays L[0]
             down-up  up-down's index mirrored: L[n - 1 - index]
             chord    every key of K on every step (octaves do not change it)
             random   cycle c = i div n is a Fisher-Yates shuffle of L from the top: for m = n-1
                      down to 1, j = splitmix64(x) mod (m + 1), swap m and j, where
                      x = (seed << 32) ^ (c << 16) ^ m ^ (o * G mod 2^64), o the chord's ordinal
                      (0, 1, 2 ... in start order among the chords played) and G =
                      0x9E3779B97F4A7C15 (SplitMix64's own increment); step i plays the
                      shuffle's (i mod n)th. The seed is 32 bits. o = 0 adds nothing, so a lone
                      chord draws as before 0.1.9; two chords of one size no longer draw alike
  short      a chord whose steps (above, so a run cut at the pattern's end counts as cut) are
             fewer than its distinct keys (K's, before the octaves) is short: its run cannot
             play each key once. Counted ("short"); never for the chord pattern, which plays
             every key on every step. It is arpeggiated all the same: no note changes
  notes      each step note copies the channel and velocity of the source note whose key (less
             the octaves added) it plays. Each chord restarts its pattern (random too: c
             counts from 0 per chord)
  overlap    a chord starting before another ends is arpeggiated over its own span all the
             same; step notes that would share a tick and key keep one: the longest, then the
             loudest, then the first made (chords in start order, steps in order)
  landing    as every helper's (above)
  cap        more than 20000 step notes made by one Apply (before landing): refused
  edit       one ReplaceNotes: remove = each chord's notes and every note landed on, add = the
             step notes, both in the pattern's order; the run never passes its chord's end, so
             the pattern's length is never changed

The Strum rules (PPQ 96):
  chord      as Arpeggiate's: 2 or more sounding acted notes sharing a start s; step hits and
             lone notes left and counted. Ordered by key ascending (low to high), descending
             (high to low), or alternate: the chord's ordinal o even low to high, odd high to low
  offset     the j-th of m notes (j from 0), delay d ticks (1-48), curve c (-100..100):
               off_j = (2*num + den) div (2*den), num = d*(100*j*(m-1) + c*j*(m-1-j)),
               den = 100*(m-1)
             num(j+1) - num(j) = d*(100*(m-1) + c*(m-2-2j)) > 0 since |m-2-2j| < m-1, so the
             offsets never go back (checked below for every m <= 128 and c); off_0 = 0 and
             off_(m-1) = d*(m-1) whatever the curve
  play       P = swung(s), where the chord plays: the pattern's swing moves a note on the second
             16th of an 8th pair (s mod 48 = 24) to s - 24 + (48*swing) div 1000; any other
             tick plays where it is
  start      note 0 stays at s; note j >= 1 goes to t = P + off_j, then t = min(t, L_j): own_k
             = P + len_k - 1 with Keep ends, and at most end - 1 for a chord starting inside the
             pattern (a start never reaches its end), and L_j = min(own_k for k >= j), the
             running minimum from the strum's last note (0.1.9's ruling: a strum keeps its order
             always; before, own_j alone let a short note later in the strum start ahead of the
             notes before it); then, when swing would move t (swung(t) != t: an odd 16th on a
             swung pattern), t + 1 if that is within L_j, else t - 1. So every note j >= 1 plays
             where it is stored, at or after the chord's own play tick, and in order, stored and
             played (checked below over a sweep): two share a start only where L_j forces it,
             where their rounded offsets are equal, or where stepping off a swung 16th meets a
             neighbour a tick away; the strum survives swing exactly but for that one tick
  length     Keep ends (default on): P + len_j - t, so it ends where the chord played to; off:
             its own (it ends later, past the pattern's end too, as any long note may)
  notes      channel, key and velocity kept; landing as every helper's; settled as Arpeggiate's
  edit       one ReplaceNotes: remove = each chord's notes and every note landed on, add = the
             chord's notes moved (note 0 among them, unmoved); nothing moved is no edit

The scale step rules:
  scale      root R and steps s (the roll's Scale, else the project's key); its keys K = every
             key k (any integer) with (k - R) mod 12 in s, ascending
  in key     k in K moves to the next key of K up (or down): B to C crosses the octave
  outside    k not in K moves by as many semitones as b, the greatest key of K below k, moves
  refused    when any acted note would go below 0 or above 127 nothing moves
  notes      tick, length, velocity kept; landing as every helper's; settled as Arpeggiate's

  p46_chord_shot.json   the scripted window's project: C major, single notes on one channel
  p46_arp_shot.json     the Arpeggiate window's project: a C major chord a bar long
  p46_strum_shot.json   the Strum window's project: two chords, C major and F major, C major
  p46_expected.json     "cases" (each: the document before, the selection, the scale, the form,
                        the document after or null, the inverse's lists, left, added), "table"
                        (every stack x every scale the roll offers, on each of its degrees
                        from C4), "inversions", "folds" and "cap" (the counts at and past it);
                        "arpeggios" (each: the document before, the selection, the form, the
                        document after or null, the inverse, left, chords, short, added), "gates" (the
                        first step's length for every rate at 5, 33, 50 and 100 %), "arp_cap"
                        (the counts at and past it) and "splitmix64" (its first outputs);
                        "strums" (each: the document before, the selection, the form, the
                        document after or null, the inverse, left, chords, added) and
                        "strum_offsets" (off_j for a few m, d, c); "scale_steps" (each: the
                        document before, the selection, the scale, up or down, the document
                        after or null, the inverse, or "refused") and "scale_table" (every
                        degree of every scale the roll offers, from C4, up and down)

Run:
  python3 -I gen_p46_expected.py              print the known answers
  python3 -I gen_p46_expected.py --write DIR  also write the files above into DIR
  python3 -I gen_p46_expected.py --check DIR  exit 1 unless the files in DIR are what --write
                                              writes
"""
import json, os, sys

PPQ, SR, MBPM = 96, 48000, 120000
CAP = 20000


def J(d): return json.dumps(d, separators=(",", ":"), ensure_ascii=False)


# ---------- music theory, as data ----------
W, H, WH = 2, 1, 3                     # a whole tone, a half tone, a tone and a half


def steps_of(intervals):
    """Ascending steps above the root from the intervals between neighbours (the last back to
    the octave is left off; the intervals must add up to 12)."""
    assert sum(intervals) == 12, intervals
    out, at = [0], 0
    for i in intervals[:-1]:
        at += i
        out.append(at)
    return out


# The roll's Scale chooser's twelve scales (and the project key's seven among them), each by
# its intervals.
SCALES = {
    "major": steps_of([W, W, H, W, W, W, H]),
    "minor": steps_of([W, H, W, W, H, W, W]),
    "dorian": steps_of([W, H, W, W, W, H, W]),
    "phrygian": steps_of([H, W, W, W, H, W, W]),
    "lydian": steps_of([W, W, W, H, W, W, H]),
    "mixolydian": steps_of([W, W, H, W, W, H, W]),
    "locrian": steps_of([H, W, W, H, W, W, W]),
    "harmonic-minor": steps_of([W, H, W, W, H, WH, H]),
    "melodic-minor": steps_of([W, H, W, W, W, W, H]),
    "major-pentatonic": steps_of([W, W, WH, W, WH]),
    "minor-pentatonic": steps_of([WH, W, W, WH, W]),
    "blues": steps_of([WH, W, H, H, WH, W]),
}
STACKS = {"triad": [0, 2, 4], "seventh": [0, 2, 4, 6], "sus2": [0, 1, 4], "sus4": [0, 3, 4],
          "add9": [0, 2, 4, 8], "sixth": [0, 2, 4, 5]}
# Intervals by name: m3 a minor third (3 semitones), M3 major (4), P4 5, d5 6, P5 7, A5 8, M2 2,
# m7 10, M7 11, P8 12.
M2, m3, M3, P4, d5, P5, A5, m7, M7, P8 = 2, 3, 4, 5, 6, 7, 8, 10, 11, 12
SHAPES = {"major": [0, M3, P5], "minor": [0, m3, P5], "dim": [0, m3, d5], "aug": [0, M3, A5],
          "sus2": [0, M2, P5], "sus4": [0, P4, P5], "maj7": [0, M3, P5, M7],
          "7": [0, M3, P5, m7], "m7": [0, m3, P5, m7], "power": [0, P5, P8], "octave": [0, P8]}


def offsets(root, form, scale):
    """The chord's offsets above `root`, or None when the root is outside the key."""
    if form["kind"] == "shape":
        return list(SHAPES[form["name"]])
    if scale is None:
        return None
    s, n = scale["steps"], len(scale["steps"])
    pc = (root - scale["root"]) % 12
    if pc not in s:
        return None
    i = s.index(pc)
    deg = lambda x: s[x % n] + 12 * (x // n)
    return [deg(i + d) - deg(i) for d in STACKS[form["name"]]]


def chord_keys(root, form, scale):
    rel = offsets(root, form, scale)
    if rel is None:
        return None
    keys = sorted(root + r for r in rel)
    m = len(keys)
    v = min(form["inversion"], m - 1)
    keys = sorted([k + 12 for k in keys[:v]] + keys[v:])
    if form["open"]:
        for j in (1, 3):
            if j < m:
                keys[j] += 12
        keys = sorted(keys)
    folded = []
    for k in keys:
        while k > 127:
            k -= 12
        if k not in folded:
            folded.append(k)
    return sorted(folded)


# ---------- projects, in the file's field order ----------
def note(ch, tick, length, key, velocity):
    n = {"channel": ch, "tick": tick, "length": length, "velocity": velocity}
    if key != 60:
        n["key"] = key
    return n


def order(notes): return sorted(notes, key=lambda n: (n["tick"], n["channel"], n.get("key", 60)))


def channel(i, name):
    return {"id": i, "name": name, "kind": "sampler", "sample": "impulse.wav", "volume": 1.0,
            "pan": 0.0, "mute": False}


def project(notes, key=None, bars=1, channels=1, signature=None, swing=500):
    """A document of one pattern; `signature` (beats, unit) the pattern's own (format 10);
    `swing` its swing in tenths of a per cent (written only when not 500)."""
    version = 11 if key else (10 if signature else 2)
    doc = {"format_version": version, "sample_rate": SR, "tempo_mbpm": MBPM, "ppq": PPQ}
    if key:
        doc["key"] = {"root": key[0], "scale": key[1]}
    doc["next_channel_id"] = channels + 1
    doc["channels"] = [channel(i, "Keys %d" % i) for i in range(1, channels + 1)]
    pattern = {"id": 1, "name": "Pattern 1", "length_bars": bars}
    if signature:
        pattern["time_signature"] = {"beats": signature[0], "unit": signature[1]}
    if swing != 500:
        pattern["swing_tenths"] = swing
    pattern["notes"] = order(notes)
    doc["patterns"] = [pattern]
    return doc


def key_of(n): return (n["channel"], n["tick"], n.get("key", 60))


def pattern_end(doc):
    """Pattern 1's length in ticks: its bars times its bar (beats of PPQ*4/unit ticks)."""
    pattern = doc["patterns"][0]
    sig = pattern.get("time_signature", doc.get("time_signature", {"beats": 4, "unit": 4}))
    return pattern["length_bars"] * sig["beats"] * (PPQ * 4 // sig["unit"])


def acted_notes(doc, selection, ch=1):
    """(the channel's notes, the notes acted on): the selection as given, else the channel's
    notes that start inside the pattern."""
    notes = doc["patterns"][0]["notes"]
    mine = [n for n in notes if n["channel"] == ch]
    if selection is None:
        end = pattern_end(doc)
        return mine, [n for n in mine if n["tick"] < end]
    wanted = {tuple(s) for s in selection}
    return mine, [n for n in notes if key_of(n) in wanted and n["channel"] == ch]


# ---------- the helper, by the rule ----------
def chord(doc, selection, form, scale, ch=1):
    """(remove, add, left, blocked) for `doc`'s pattern 1, or ("refused", added)."""
    mine, acted = acted_notes(doc, selection, ch)
    end = pattern_end(doc)
    acted_keys = {key_of(n) for n in acted}
    hidden = {key_of(n) for n in mine if n["tick"] >= end and key_of(n) not in acted_keys}
    starts = {}
    for n in acted:
        starts.setdefault(n["tick"], []).append(n)
    remove, add, left, blocked = [], [], 0, 0
    for tick in sorted(starts):
        group = starts[tick]
        root = min(group, key=lambda n: n.get("key", 60))
        keys = chord_keys(root.get("key", 60), form, scale)
        if keys is None:
            left += 1
            continue
        if any((ch, tick, k) in hidden for k in keys):
            blocked += 1
            continue
        remove += group
        add += [note(ch, tick, root["length"], k, root["velocity"]) for k in keys]
    if len(add) > CAP:
        return ("refused", len(add))
    remove, add = land(mine, acted, remove, add, end)
    return (order(remove), order(add), left, blocked)


def land(mine, acted, remove, add, end):
    """(remove, add) after landing: a note of the channel at an added note's tick and key, not
    taken out already, is taken out, unless it starts at or after `end` and was not acted on:
    then every added note there is dropped and it stays."""
    taken = {key_of(n) for n in remove}
    acted_keys = {key_of(n) for n in acted}
    by_place = {key_of(n): n for n in mine}
    kept_out = set()
    for x in add:
        n = by_place.get(key_of(x))
        if n is None or key_of(n) in taken:
            continue
        if n["tick"] >= end and key_of(n) not in acted_keys:
            kept_out.add(key_of(n))
        else:
            taken.add(key_of(n))
            remove.append(n)
    return remove, [x for x in add if key_of(x) not in kept_out]


def land_moved(mine, acted, moves, end):
    """Strum's and the scale step's landing: `moves` pairs each acted note with where it goes.
    A move onto a note that starts at or after `end` and was not acted on keeps its source note
    exactly where it was (counted as left), so no note that was there before is lost; the other
    moves land as every helper's. Returns (remove, add, left, merged): left = the sources kept
    where they were, less those another move then lands on; merged = the acted notes that share
    a tick and key with another after the helper (settled away, or landed on), so that
    acted = left + kept moves + merged, counting the notes left by the helper itself apart."""
    acted_keys = {key_of(n) for n in acted}
    by_place = {key_of(n): n for n in mine}
    remove, add, kept = [], [], []
    for source, moved in moves:
        n = by_place.get(key_of(moved))
        if n is not None and n["tick"] >= end and key_of(n) not in acted_keys:
            kept.append(key_of(source))
        else:
            remove.append(source)
            add.append(moved)
    sources = {key_of(n) for n in remove}
    remove, add = land(mine, acted, remove, add, end)
    landed = [n for n in remove if key_of(n) in acted_keys and key_of(n) not in sources]
    kept_landed = sum(1 for n in landed if key_of(n) in kept)
    settled_add = settled(add)
    merged = len(add) - len(settled_add) + len(landed)
    return remove, settled_add, len(kept) - kept_landed, merged, len(landed) - kept_landed


def applied(doc, remove, add):
    out = json.loads(J(doc))
    gone = [key_of(n) for n in remove]
    kept = [n for n in out["patterns"][0]["notes"] if key_of(n) not in gone]
    out["patterns"][0]["notes"] = order(kept + add)
    return out


def scale_of(root, name): return {"root": root, "steps": SCALES[name], "name": name}


def form(kind, name, inversion=0, open_=False):
    return {"kind": kind, "name": name, "inversion": inversion, "open": open_}


# ---------- the cases ----------
V = 0.75                                     # 96/128
C_MAJOR, A_MINOR = (0, "major"), (9, "minor")
one = lambda k, tick=0, length=96, v=V: note(1, tick, length, k, v)


def messy():
    """200 notes on channel 1 from a seeded generator (overlaps, shared starts, step hits, keys
    up to 127), 2 of every 3 selected, and 20 on channel 2 at the same starts, unselected."""
    state = 46
    def rnd(n):
        nonlocal state
        state = (state * 6364136223846793005 + 1442695040888963407) % (1 << 64)
        return (state >> 33) % n
    notes, seen = [], set()
    while len(notes) < 200:
        tick = rnd(64) * 18 + (rnd(5) == 0) * rnd(11)
        key = 30 + rnd(98)
        length = 0 if rnd(9) == 0 else 1 + rnd(200)
        if (tick, key) in seen:
            continue
        seen.add((tick, key))
        notes.append(note(1, tick, length, key, (32 + rnd(96)) / 128))
    for j in range(20):
        notes.append(note(2, notes[j * 7]["tick"], 48, 40 + j, 1.0))
    selection = [list(key_of(n)) for j, n in enumerate(notes) if n["channel"] == 1 and j % 3 != 2]
    return project(notes, key=(2, "dorian"), bars=4, channels=2), selection


MESSY, MESSY_SELECTION = messy()
SHOT = project([one(60, 0, 192), one(65, 192, 96), one(67, 288, 96), one(69, 0, 96, 0.5)],
               key=C_MAJOR)

CASES = {
    # name: (document, selection or None for the whole channel, form, scale)
    "c1_c_triad": (project([one(60)], C_MAJOR), None, form("in_key", "triad"),
                   scale_of(0, "major")),
    "c2_d_triad": (project([one(62)], C_MAJOR), [[1, 0, 62]], form("in_key", "triad"),
                   scale_of(0, "major")),
    "c3_e_seventh_minor": (project([one(64)], A_MINOR), None, form("in_key", "seventh"),
                           scale_of(9, "minor")),
    "c3_e_seventh_harmonic": (project([one(64)], A_MINOR), None, form("in_key", "seventh"),
                              scale_of(9, "harmonic-minor")),
    "c4_major_on_127": (project([one(127)]), None, form("shape", "major"), None),
    "c5_minor_inversion_1": (project([one(57)]), None, form("shape", "minor", 1), None),
    "c5_minor_inversion_2": (project([one(57)]), None, form("shape", "minor", 2), None),
    "c6_rechord_as_minor": (project([one(60), one(64), one(67)]), None, form("shape", "minor"),
                            None),
    "c6_same_chord_again": (project([one(60), one(63), one(67)]), None, form("shape", "minor"),
                            None),
    "c7_outside_the_key": (project([one(61)], C_MAJOR), None, form("in_key", "triad"),
                           scale_of(0, "major")),
    "c8_lands_on_unselected": (project([one(60), one(64, 0, 24, 1.0), one(72, 96)], C_MAJOR),
                               [[1, 0, 60]], form("in_key", "triad"), scale_of(0, "major")),
    "c9_open_triad": (project([one(60)], C_MAJOR), None, form("in_key", "triad", 0, True),
                      scale_of(0, "major")),
    "c9_open_seventh": (project([one(60)], C_MAJOR), None, form("in_key", "seventh", 0, True),
                        scale_of(0, "major")),
    "c10_step_hit": (project([one(60, 96, 0)], C_MAJOR), None, form("in_key", "triad"),
                     scale_of(0, "major")),
    "two_roots_one_start": (project([one(64, 0, 48, 0.5), one(72, 0, 96, 1.0),
                                     note(2, 0, 96, 55, 1.0), one(67, 192)], C_MAJOR,
                                    channels=2),
                            [[1, 0, 64], [1, 0, 72], [2, 0, 55], [1, 192, 67]],
                            form("shape", "major"), None),
    "fold_power_on_122": (project([one(122)]), None, form("shape", "power"), None),
    "fold_octave_on_125_is_no_edit": (project([one(125)]), None, form("shape", "octave"), None),
    "fold_open_seventh_on_119": (project([one(119)], C_MAJOR), None,
                                 form("in_key", "seventh", 1, True), scale_of(0, "major")),
    "pentatonic_triad_on_d": (project([one(62)]), None, form("in_key", "triad"),
                              scale_of(0, "major-pentatonic")),
    "messy_dorian_seventh": (MESSY, MESSY_SELECTION, form("in_key", "seventh", 2, True),
                             scale_of(2, "dorian")),
    "messy_aug_whole_channel": (MESSY, None, form("shape", "aug", 1), None),
    "shot_whole_channel": (SHOT, None, form("in_key", "triad"), scale_of(0, "major")),
    # A 1-bar pattern holding a note at bar 2 (kept when the pattern was shortened) and one
    # running past the end: the first is left exactly as it is, the second chorded at its own
    # length; the pattern stays 1 bar.
    "c11_past_the_end_untouched": (project([one(60), one(64, 288, 192), one(62, 400, 10)],
                                           C_MAJOR), None, form("in_key", "triad"),
                                   scale_of(0, "major")),
    # 0.1.9's ruling: a selected root past the end whose
    # chord would land on hidden notes not selected. Before, every chord note was dropped there
    # and the root taken out: 60 vanished. Now the start is left as it is, counted as blocked.
    "c12_hidden_root_every_key_taken": (project([one(60, 384, 48, 0.9), one(64, 384, 24, 0.3),
                                                 one(67, 384, 24, 0.3), one(72, 384, 24, 0.3)]),
                                        [[1, 384, 60]], form("shape", "major", 1), None),
    # One chord note of three lands on a hidden note: the whole start stays (62, selected,
    # with it); the root inside the pattern is chorded as ever.
    "c12_hidden_root_one_key_taken": (project([one(48), one(60, 400, 48, 0.9),
                                               one(62, 400, 30, 0.6), one(67, 400, 24, 0.3)]),
                                      [[1, 0, 48], [1, 400, 60], [1, 400, 62]],
                                      form("shape", "major"), None),
}


def case(name):
    doc, selection, f, scale = CASES[name]
    remove, add, left, blocked = chord(doc, selection, f, scale)
    same = sorted(map(key_of, remove)) == sorted(map(key_of, add)) and \
        J(order(remove)) == J(order(add))
    return {"before": J(doc), "selection": selection, "form": f,
            "scale": {"root": scale["root"], "steps": scale["steps"]} if scale else None,
            "after": None if same else J(applied(doc, remove, add)),
            "inverse": None if same else {"remove": add, "add": remove},
            "left": left, "blocked": blocked, "added": len(add)}


def table():
    """Every in-key stack on every degree of every scale the roll offers, its root from C4."""
    rows = []
    for name, steps in SCALES.items():
        for stack in STACKS:
            for s in steps:
                rows.append({"scale": name, "stack": stack, "root": 60 + s,
                             "keys": chord_keys(60 + s, form("in_key", stack),
                                                scale_of(0, name))})
    return rows


def inversions():
    """A 4-note chord's inversions: C maj7 (shape) and C's Seventh in C major, 0 to 3, and 9
    asked of it (held to 3)."""
    out = []
    for f in (form("shape", "maj7"), form("in_key", "seventh")):
        for v in (0, 1, 2, 3, 9):
            g = dict(f, inversion=v)
            out.append({"form": g, "root": 60,
                        "keys": chord_keys(60, g, scale_of(0, "major"))})
    return out


def folds():
    out = []
    for root, f in [(127, form("shape", "major")), (122, form("shape", "power")),
                    (125, form("shape", "octave")), (120, form("shape", "maj7", 3)),
                    (119, form("in_key", "seventh", 1, True)), (127, form("shape", "7", 0, True))]:
        out.append({"form": f, "root": root, "keys": chord_keys(root, f, scale_of(0, "major"))})
    return out


def cap():
    """Roots at distinct starts, each a Seventh (4 notes): 5000 add 20000 (allowed), 5001 add
    20004 (refused)."""
    out = {}
    for roots in (5000, 5001):
        notes = [one(60, t, 1) for t in range(roots)]
        r = chord(project(notes, C_MAJOR, bars=14), None, form("in_key", "seventh"),
                  scale_of(0, "major"))
        out[str(roots)] = {"refused": r[0] == "refused", "added": r[1] if r[0] == "refused"
                           else len(r[1])}
    return {"cap": CAP, "roots": out}


# ---------- Arpeggiate, by the rule ----------
MASK = (1 << 64) - 1


def splitmix64(x):
    """SplitMix64's output for state x, from its published constants: add the golden ratio's 64
    bits, then xor-shift 30, multiply, xor-shift 27, multiply, xor-shift 31."""
    z = (x + 0x9E3779B97F4A7C15) & MASK
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & MASK
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & MASK
    return z ^ (z >> 31)


# A rate's ticks: a quarter note (PPQ) divided.
RATES = {"1/4": PPQ, "1/8": PPQ // 2, "1/8T": PPQ // 3, "1/16": PPQ // 4, "1/16T": PPQ // 6,
         "1/32": PPQ // 8}
GATES = (5, 33, 50, 100)


def arp(pattern, rate="1/16", gate=50, octaves=1, seed=0):
    return {"pattern": pattern, "rate": rate, "gate": gate, "octaves": octaves, "seed": seed}


GOLDEN = 0x9E3779B97F4A7C15             # SplitMix64's increment: 2^64 over the golden ratio


def shuffled(ladder, seed, c, o):
    """Cycle c of Random for the chord of ordinal o."""
    perm = list(ladder)
    for m in range(len(perm) - 1, 0, -1):
        j = splitmix64(((seed << 32) ^ (c << 16) ^ m ^ (o * GOLDEN)) & MASK) % (m + 1)
        perm[m], perm[j] = perm[j], perm[m]
    return perm


def played(i, ladder, keys, a, o):
    """The keys step i of the chord of ordinal o plays."""
    n, p = len(ladder), a["pattern"]
    if p == "chord":
        return list(keys)
    if p == "up":
        return [ladder[i % n]]
    if p == "down":
        return [ladder[n - 1 - i % n]]
    if p in ("up-down", "down-up"):
        if n == 1:
            index = 0
        else:
            period = 2 * n - 2
            j = i % period
            index = j if j < n else period - j
        return [ladder[index if p == "up-down" else n - 1 - index]]
    assert p == "random", p
    return [shuffled(ladder, a["seed"], i // n, o)[i % n]]


def settled(notes):
    """One note per channel, tick and key: the longest, then the loudest, then the first."""
    best = {}
    for index, n in enumerate(notes):
        rank = (n["length"], n["velocity"], -index)
        if key_of(n) not in best or rank > best[key_of(n)][0]:
            best[key_of(n)] = (rank, n)
    return order([n for _, n in best.values()])


def arpeggiate(doc, selection, a, ch=1):
    """(remove, add, left, chords, short) for `doc`'s pattern 1, or ("refused", added)."""
    mine, acted = acted_notes(doc, selection, ch)
    end = pattern_end(doc)
    starts = {}
    for n in acted:
        starts.setdefault(n["tick"], []).append(n)
    remove, add, left, chords, short = [], [], 0, 0, 0
    r = RATES[a["rate"]]
    base = max(1, (r * a["gate"] + 50) // 100)
    for s in sorted(starts):
        group = starts[s]
        sounding = sorted([n for n in group if n["length"] > 0], key=lambda n: n.get("key", 60))
        if len(sounding) < 2:
            left += len(group)
            continue
        left += len(group) - len(sounding)
        ordinal = chords
        chords += 1
        span = max(n["length"] for n in sounding)
        stop = min(s + span, end) if s < end else s + span
        source = {}
        for o in range(a["octaves"]):
            for n in sounding:
                k = n.get("key", 60) + 12 * o
                if k <= 127 and k not in source:
                    source[k] = n
        ladder = sorted(source)
        keys = [n.get("key", 60) for n in sounding]
        steps = -(-(stop - s) // r)
        if a["pattern"] != "chord" and steps < len(set(keys)):
            short += 1
        for i in range(steps):
            t = s + i * r
            length = min(base, s + span - t)
            add += [note(ch, t, length, k, source[k]["velocity"])
                    for k in played(i, ladder, keys, a, ordinal)]
        remove += sounding
    if len(add) > CAP:
        return ("refused", len(add))
    remove, add = land(mine, acted, remove, add, end)
    return (order(remove), settled(add), left, chords, short)


CHORD_C = [one(60, 0, 384), one(64, 0, 384), one(67, 0, 384)]
ARP_SHOT = project(CHORD_C, key=C_MAJOR)


def overlapping():
    """C major 0-192 and E/C' from 96 to 288, louder: at 96 both play 64; the louder stays."""
    return project([one(60, 0, 192), one(64, 0, 192), one(67, 0, 192),
                    one(64, 96, 192, 1.0), one(72, 96, 192, 1.0)])


ARPEGGIOS = {
    # name: (document, selection or None for the whole channel, form)
    "a1_up_16th": (ARP_SHOT, None, arp("up")),
    "a2_down": (ARP_SHOT, None, arp("down")),
    "a3_up_down": (ARP_SHOT, None, arp("up-down")),
    "a3_down_up": (ARP_SHOT, None, arp("down-up")),
    "a4_two_octaves": (ARP_SHOT, None, arp("up", octaves=2)),
    "a5_cut_at_the_end": (project([one(60, 0, 100), one(64, 0, 100), one(67, 0, 100)]), None,
                          arp("up", gate=100)),
    "a7_ladder_at_the_top": (project([one(120, 0, 96), one(124, 0, 96), one(127, 0, 96)]), None,
                             arp("up", octaves=2)),
    "ladder_top_of_range": (project([one(100, 0, 120), one(110, 0, 120)]), None,
                            arp("up", octaves=4)),
    "ladder_wider_than_an_octave": (project([one(60, 0, 96), one(72, 0, 96, 1.0)]), None,
                                    arp("up", octaves=2)),
    "a8_random_seed_0": (ARP_SHOT, None, arp("random", octaves=2, seed=0)),
    "a8_random_seed_1": (ARP_SHOT, None, arp("random", octaves=2, seed=1)),
    "a9_back_to_back": (project([one(60, 0, 96), one(64, 0, 96), one(67, 0, 96),
                                 one(62, 96, 96), one(65, 96, 96), one(69, 96, 96)]), None,
                        arp("up")),
    "a10_six_eight_bar_at_eighths": (project([one(60, 0, 288), one(64, 0, 288)],
                                             signature=(6, 8)), None, arp("up", rate="1/8")),
    "up_down_two_keys": (project([one(60, 0, 96), one(67, 0, 96)]), None, arp("up-down")),
    "chord_pattern": (ARP_SHOT, None, arp("chord", rate="1/8", gate=100, octaves=3)),
    "velocities_follow_the_source": (project([one(60, 0, 96, 0.25), one(64, 0, 96, 0.5),
                                              one(67, 0, 96, 1.0)]), None,
                                     arp("down", octaves=2)),
    "overlapping_chords": (overlapping(), None, arp("up")),
    "step_hits_left": (project([one(60, 0, 0), one(64, 0, 0), one(67, 0, 0)]), None, arp("up")),
    "lone_note_and_a_hit_left": (project([one(60, 0, 96), one(64, 96, 96), one(67, 96, 96),
                                          one(72, 96, 0)]), None, arp("up")),
    "lands_on_unselected": (project([one(60, 0, 96), one(64, 0, 96), one(67, 0, 96),
                                     one(64, 24, 10, 1.0)]),
                            [[1, 0, 60], [1, 0, 64], [1, 0, 67]], arp("up")),
    "past_the_end_untouched": (project([one(60, 288, 192), one(64, 288, 192),
                                        one(62, 400, 96), one(65, 400, 96)]), None, arp("up")),
    # A chord starting inside a 1-bar pattern and held past its end, with a note kept past the
    # end (hidden) on a step's tick and key: the run stops at the end and the note stays.
    "hidden_note_on_a_step": (project([one(60, 288, 192), one(64, 288, 192),
                                       one(60, 384, 24, 0.3)]), None, arp("up")),
    # The last step inside starts before the end and is cut at the chord's end, past it.
    "chord_across_the_end": (project([one(60, 352, 64), one(64, 352, 64)]), None,
                             arp("up", "1/8", 100)),
    # A chord past the end, selected, runs over its own span; a step on an unselected note
    # past the end is dropped, that note staying.
    "selected_hidden_chord": (project([one(60), one(62, 400, 96), one(65, 400, 96),
                                       one(65, 424, 10, 1.0)]),
                              [[1, 400, 62], [1, 400, 65]], arp("up")),
    # Random over two chords of one size: each draws its own order (the ordinal mixed in).
    "random_two_chords_one_size": (project([one(60, 0, 144), one(64, 0, 144), one(67, 0, 144),
                                            one(62, 192, 144), one(65, 192, 144),
                                            one(69, 192, 144)]), None,
                                   arp("random", octaves=2)),
    # Too short for the rate: a triad a 16th long (1 step, 3 keys) is short; one three 16ths
    # long (3 steps) is not; the chord pattern plays every key on its one step, never short; a
    # triad a beat long starting a 16th before the end steps once there, short though its own
    # span would not be. Each is arpeggiated as any chord.
    "short_triad_one_step": (project([one(60, 0, 24), one(64, 0, 24), one(67, 0, 24)]), None,
                             arp("up")),
    "triad_three_steps_not_short": (project([one(60, 0, 72), one(64, 0, 72), one(67, 0, 72)]),
                                    None, arp("up")),
    "chord_pattern_one_step_not_short": (project([one(60, 0, 24), one(64, 0, 24),
                                                  one(67, 0, 24)]), None, arp("chord")),
    "short_cut_by_the_end": (project([one(60, 360, 96), one(64, 360, 96), one(67, 360, 96)]),
                             None, arp("up")),
    "messy_random_selection": (MESSY, MESSY_SELECTION, arp("random", "1/16T", 33, 3, 7)),
    "messy_up_down_whole_channel": (MESSY, None, arp("up-down", "1/32", 5, 2)),
}


def arpeggio(name):
    doc, selection, a = ARPEGGIOS[name]
    remove, add, left, chords, short = arpeggiate(doc, selection, a)
    same = J(order(remove)) == J(order(add))
    return {"before": J(doc), "selection": selection, "form": a,
            "after": None if same else J(applied(doc, remove, add)),
            "inverse": None if same else {"remove": add, "add": remove},
            "left": left, "chords": chords, "short": short, "added": len(add)}


# ---------- Strum, by the rule ----------
STRAIGHT = 500
DIRECTIONS = ("low-to-high", "high-to-low", "alternate")


def strum_form(direction="low-to-high", delay=4, curve=0, keep_ends=True):
    return {"direction": direction, "delay": delay, "curve": curve, "keep_ends": keep_ends}


def strum_offset(j, m, d, c):
    num = d * (100 * j * (m - 1) + c * j * (m - 1 - j))
    den = 100 * (m - 1)
    return (2 * num + den) // (2 * den)


def swung(t, swing):
    """Where a note stored at t plays in a pattern swung by `swing`: the second 16th of an 8th
    pair (t mod 48 = 24) moves to t - 24 + (2*24*swing) div 1000; every other tick stays."""
    unit = PPQ // 4
    if t % (2 * unit) != unit:
        return t
    return t - unit + (2 * unit * swing) // 1000


def strum(doc, selection, f, ch=1, orders=None):
    """(remove, add, left, chords, merged) for `doc`'s pattern 1. `orders`, when given, gets
    each chord's notes in strum order as (t, off_j, L_j, stepped, P, len_j), note 0 first."""
    mine, acted = acted_notes(doc, selection, ch)
    end = pattern_end(doc)
    swing = doc["patterns"][0].get("swing_tenths", STRAIGHT)
    starts = {}
    for n in acted:
        starts.setdefault(n["tick"], []).append(n)
    moves, left, chords = [], 0, 0
    for s in sorted(starts):
        group = starts[s]
        sounding = sorted([n for n in group if n["length"] > 0], key=lambda n: n.get("key", 60))
        if len(sounding) < 2:
            left += len(group)
            continue
        left += len(group) - len(sounding)
        o = chords
        chords += 1
        up = f["direction"] == "low-to-high" or (f["direction"] == "alternate" and o % 2 == 0)
        ordered = sounding if up else list(reversed(sounding))
        m, play = len(ordered), swung(s, swing)
        INF = float("inf")
        own = [min(play + n["length"] - 1 if f["keep_ends"] else INF,
                   end - 1 if s < end else INF) for n in ordered]
        L = own[:]
        for j in range(m - 2, -1, -1):
            L[j] = min(L[j], L[j + 1])
        placed = []
        for j, n in enumerate(ordered):
            off = strum_offset(j, m, f["delay"], f["curve"])
            if j == 0:
                moves.append((n, dict(n)))
                placed.append((s, off, L[j], False, play, n["length"]))
                continue
            t = min(play + off, L[j])
            stepped = swung(t, swing) != t
            if stepped:
                t = t + 1 if t + 1 <= L[j] else t - 1
            length = play + n["length"] - t if f["keep_ends"] else n["length"]
            moves.append((n, note(ch, t, length, n.get("key", 60), n["velocity"])))
            placed.append((t, off, L[j], stepped, play, n["length"]))
        if orders is not None:
            orders.append(placed)
    remove, add, kept, merged, left_landed = land_moved(mine, acted, moves, end)
    return (order(remove), add, left - left_landed + kept, chords, merged)


def strum_chord(keys, tick=0, length=96, v=V):
    return [one(k, tick, length, v) for k in keys]


S1_KEYS = [48, 52, 55, 60, 64]
S1 = project(strum_chord(S1_KEYS, 96))
TRIAD = [60, 64, 67]
TWELVE = list(range(60, 72))
STRUM_SHOT = project(strum_chord([60, 64, 67, 72], 0, 192) + strum_chord([65, 69, 72], 192, 192),
                     key=C_MAJOR)

STRUMS = {
    # name: (document, selection or None for the whole channel, form)
    "s1_high_to_low_keep_ends": (S1, None, strum_form("high-to-low", 10)),
    "s2_ends_not_kept": (S1, None, strum_form("high-to-low", 10, keep_ends=False)),
    "s3_curve_plus_50": (S1, None, strum_form("low-to-high", 10, 50)),
    "s3_curve_minus_50": (S1, None, strum_form("low-to-high", 10, -50)),
    "curve_plus_100": (S1, None, strum_form("low-to-high", 10, 100)),
    "curve_minus_100": (S1, None, strum_form("low-to-high", 10, -100)),
    "curve_minus_37_twelve": (project(strum_chord(TWELVE, 0, 384)), None,
                              strum_form("low-to-high", 7, -37)),
    "m2_default": (project(strum_chord([60, 67])), None, strum_form()),
    "m12_high_to_low": (project(strum_chord(TWELVE, 0, 384)), None,
                        strum_form("high-to-low", 5)),
    "s4_alternate_two_chords": (project(strum_chord(TRIAD) + strum_chord(TRIAD, 192)), None,
                                strum_form("alternate", 10)),
    "alternate_three_chords": (project(strum_chord(TRIAD) + strum_chord([62, 65, 69], 96) +
                                       strum_chord([64, 67, 71], 192)), None,
                               strum_form("alternate", 6)),
    "s5_swing_750": (project(strum_chord(TRIAD, 24), swing=750), None,
                     strum_form("low-to-high", 10)),
    "s6_swing_667": (project(strum_chord(TRIAD, 24), swing=667), None,
                     strum_form("low-to-high", 20)),
    # A chord on an 8th, swung: its second note's tick 24 is a swung 16th, so it goes to 25.
    "swing_on_an_eighth_steps_off_the_16th": (project(strum_chord([60, 64], 0), swing=750), None,
                                              strum_form("low-to-high", 24)),
    # Keep ends and a 25-tick chord: the limit 24 is a swung 16th, so the note goes to 23.
    "swing_at_the_limit_steps_back": (project(strum_chord([60, 64], 0, 25), swing=750), None,
                                      strum_form("low-to-high", 24)),
    "s7_at_the_end_ends_off": (project(strum_chord(TRIAD, 368, 16)), None,
                               strum_form("low-to-high", 10, keep_ends=False)),
    "s8_at_the_end_ends_kept": (project(strum_chord(TRIAD, 368, 16)), None,
                                strum_form("low-to-high", 10)),
    "offsets_past_a_short_note": (project([one(60, 0, 96), one(64, 0, 5), one(67, 0, 2),
                                           one(72, 0, 96)]), None,
                                  strum_form("low-to-high", 12)),
    "step_hits_and_lone_notes_left": (project([one(60), one(64, 0, 0), one(67, 96),
                                               one(72, 192, 0), one(76, 192, 0),
                                               one(60, 288), one(64, 288)]), None,
                                      strum_form()),
    "lands_on_unselected": (project(strum_chord(TRIAD) + [one(67, 8, 10, 1.0)]),
                            [[1, 0, 60], [1, 0, 64], [1, 0, 67]], strum_form()),
    # Hidden notes: a chord past the end (unselected) stays; one inside lands nowhere past it.
    "past_the_end_untouched": (project(strum_chord(TRIAD, 0) + strum_chord([62, 65], 400)),
                               None, strum_form("low-to-high", 10)),
    # Selected past the end: strummed where it is; a note on an unselected one there is dropped.
    "selected_hidden_chord": (project(strum_chord([62, 65], 400) + [one(65, 410, 10, 1.0)]),
                              [[1, 400, 62], [1, 400, 65]], strum_form("low-to-high", 10)),
    # A moved note onto a hidden note: its source stays where it was, counted as left (0.1.9's
    # ruling: no note that was there before a helper ran is lost). 65 meets 65@410; 69 moves.
    "moved_onto_hidden_stays": (project(strum_chord([62, 65, 69], 400) + [one(65, 410, 10, 1.0)]),
                                [[1, 400, 62], [1, 400, 65], [1, 400, 69]],
                                strum_form("low-to-high", 10, keep_ends=False)),
    # Two chords' 64s both held at the end's last tick (383): one stays, counted as merged.
    "two_chords_merge_at_the_end": (project(strum_chord([60, 64], 360, 24) +
                                            strum_chord([62, 64], 370, 14)), None,
                                    strum_form("low-to-high", 48, keep_ends=False)),
    "messy_alternate_selection": (MESSY, MESSY_SELECTION, strum_form("alternate", 9, 40)),
    "messy_whole_channel_ends_off": (MESSY, None, strum_form("high-to-low", 48, -100, False)),
    "shot_low_to_high": (STRUM_SHOT, None, strum_form()),
}


def strummed(name, doc=None):
    base, selection, f = STRUMS[name]
    doc = base if doc is None else doc
    remove, add, left, chords, merged = strum(doc, selection, f)
    same = J(order(remove)) == J(order(add))
    return {"before": J(doc), "selection": selection, "form": f,
            "after": None if same else J(applied(doc, remove, add)),
            "inverse": None if same else {"remove": add, "add": remove},
            "left": left, "chords": chords, "added": len(add), "merged": merged}


def strum_offsets():
    """off_j for each j, for a few m, d and c (the design's S3 among them)."""
    return [{"m": m, "delay": d, "curve": c, "offsets": [strum_offset(j, m, d, c) for j in range(m)]}
            for m, d, c in [(2, 1, 0), (2, 48, 100), (3, 4, 0), (5, 10, 50), (5, 10, -50),
                            (5, 10, 0), (12, 5, 100), (12, 5, -100), (128, 1, 0), (128, 48, 37)]]


def check_offsets_never_go_back():
    """num(j+1) - num(j) = d*(100*(m-1) + c*(m-2-2j)) > 0 for every m <= 128, c and j, so the
    offsets never go back for any d > 0 (rounding keeps the order); and the rounded offsets
    themselves for m in 2, 3, 5, 12, 128 at every d and c."""
    for m in range(2, 129):
        for c in range(-100, 101):
            for j in range(m - 1):
                assert 100 * (m - 1) + c * (m - 2 - 2 * j) > 0, (m, c, j)
    for m in (2, 3, 5, 12, 128):
        for d in range(1, 49):
            for c in range(-100, 101):
                offs = [strum_offset(j, m, d, c) for j in range(m)]
                assert offs[0] == 0 and offs[-1] == d * (m - 1), (m, d, c)
                assert all(a <= b for a, b in zip(offs, offs[1:])), (m, d, c)


def check_strum_keeps_its_order():
    """0.1.9's ruling, over a sweep of single chords (m 2-7, lengths short and long, every
    direction, Keep ends on and off, delays 1-48, curves -100/0/100, swings 500/667/750, starts
    on and off the 16ths, inside, at and past a 1-bar pattern's end): in strum order every note
    starts, stored and played, at or after the one before it; two share a start only where L_j
    held the later one back, their rounded offsets are equal, or one of them was stepped off a
    swung 16th; every Keep ends length is at least 1. Returns the count of chords checked."""
    lengths = (1, 2, 5, 17, 25, 96, 200)
    count = 0
    for m in range(2, 8):
        for rot in range(len(lengths)):
            lens = [lengths[(rot + 3 * j) % len(lengths)] for j in range(m)]
            for s in (0, 24, 72, 360, 368, 383, 400):
                for swing in (500, 667, 750):
                    doc = project([one(60 + 2 * j, s, lens[j]) for j in range(m)], swing=swing)
                    for direction in DIRECTIONS:
                        for keep in (True, False):
                            for d in (1, 2, 4, 12, 48):
                                for c in (-100, 0, 100):
                                    orders = []
                                    r = strum(doc, None if s < 384 else [list(key_of(n)) for n in
                                              doc["patterns"][0]["notes"]],
                                              strum_form(direction, d, c, keep), orders=orders)
                                    assert len(orders) == 1, (m, s)
                                    placed = orders[0]
                                    count += 1
                                    played = [placed[0][4]] + [t for t, *_ in placed[1:]]
                                    for j in range(1, m):
                                        t, off, lim, stepped, play, length = placed[j]
                                        pt, poff, _, pstepped, _, _ = placed[j - 1]
                                        assert swung(t, swing) == t, (m, s, j)
                                        assert t >= pt and played[j] >= played[j - 1], \
                                            (lens, s, swing, direction, keep, d, c, placed)
                                        if t == pt:
                                            assert play + off > lim or off == poff or stepped \
                                                or pstepped, (lens, s, swing, d, c, placed)
                                        if keep:
                                            assert play + length - t >= 1, placed
                                    assert r[2] == 0 and r[4] == 0   # a lone chord: no landing
    return count


# ---------- Scale step, by the rule ----------
def scale_keys(scale):
    """Every key (past the keyboard too) of the scale, ascending."""
    return [k for k in range(-24, 152) if (k - scale["root"]) % 12 in scale["steps"]]


def stepped(k, scale, up):
    ks = scale_keys(scale)
    below = max(x for x in ks if x <= k)
    i = ks.index(below)
    return k + ks[i + 1 if up else i - 1] - below


def scale_step(doc, selection, scale, up, ch=1):
    """(remove, add) for `doc`'s pattern 1, or ("refused", the first key that would pass)."""
    mine, acted = acted_notes(doc, selection, ch)
    end = pattern_end(doc)
    moves = []
    for n in acted:
        k = stepped(n.get("key", 60), scale, up)
        if not 0 <= k <= 127:
            return ("refused", n.get("key", 60))
        moves.append((n, note(ch, n["tick"], n["length"], k, n["velocity"])))
    remove, add, left, merged, _ = land_moved(mine, acted, moves, end)
    return (order(remove), add, left, merged)


SCALE_STEPS = {
    # name: (document, selection or None, scale, up)
    "b_to_c_across_the_octave": (project([one(71)], C_MAJOR), None, scale_of(0, "major"), True),
    "c_to_b_down": (project([one(72)], C_MAJOR), None, scale_of(0, "major"), False),
    "c_sharp_up": (project([one(61)], C_MAJOR), None, scale_of(0, "major"), True),
    "c_sharp_down": (project([one(61)], C_MAJOR), None, scale_of(0, "major"), False),
    "a_sharp_up_meets_b": (project([one(70), one(71)], C_MAJOR), None, scale_of(0, "major"), True),
    "pentatonic_up": (project([one(64), one(66, 96), one(69, 192)]), None,
                      scale_of(0, "major-pentatonic"), True),
    "a_minor_down": (project([one(57), one(60, 96), one(68, 192)], A_MINOR), None,
                     scale_of(9, "minor"), False),
    "mixed_selection_lands": (project([one(60), one(62, 0, 48, 1.0), one(66, 96), one(67, 96),
                                       one(71, 192), one(72, 192, 12, 0.5), one(64, 288)],
                                      C_MAJOR),
                              [[1, 0, 60], [1, 96, 66], [1, 192, 71], [1, 288, 64]],
                              scale_of(0, "major"), True),
    "past_the_end_untouched": (project([one(60), one(64, 400)], C_MAJOR), None,
                               scale_of(0, "major"), True),
    "selected_past_the_end_meets_a_hidden_note": (project([one(60, 400), one(62, 400, 10, 1.0)],
                                                          C_MAJOR), [[1, 400, 60]],
                                                  scale_of(0, "major"), True),
    "messy_dorian_down": (MESSY, MESSY_SELECTION, scale_of(2, "dorian"), False),
    "messy_refused_up_at_127": (MESSY, MESSY_SELECTION, scale_of(2, "dorian"), True),
    "messy_blues_down": (MESSY, None, scale_of(4, "blues"), False),
    "refused_at_127": (project([one(60), one(127, 96)], C_MAJOR), None, scale_of(0, "major"),
                       True),
    "refused_at_0": (project([one(0), one(60, 96)], C_MAJOR), None, scale_of(0, "major"), False),
    "refused_out_of_key_near_0": (project([one(1)]), None, scale_of(0, "minor-pentatonic"),
                                  False),
    "allowed_at_the_bottom": (project([one(1)], C_MAJOR), None, scale_of(0, "major"), False),
    "allowed_at_the_top": (project([one(125)], C_MAJOR), None, scale_of(0, "major"), True),
    # The scripted windows' project, its whole channel, as the app's rows act on it.
    "shot_up": (SHOT, None, scale_of(0, "major"), True),
    "shot_down": (SHOT, None, scale_of(0, "major"), False),
}


def scale_stepped(name):
    doc, selection, scale, up = SCALE_STEPS[name]
    r = scale_step(doc, selection, scale, up)
    base = {"before": J(doc), "selection": selection,
            "scale": {"root": scale["root"], "steps": scale["steps"]}, "up": up}
    if r[0] == "refused":
        return dict(base, refused=r[1])
    remove, add, left, merged = r
    same = J(order(remove)) == J(order(add))
    return dict(base, refused=None, after=None if same else J(applied(doc, remove, add)),
                inverse=None if same else {"remove": add, "add": remove}, left=left,
                chords=None, added=len(add), merged=merged)


def scale_table():
    """Every degree of every scale the roll offers, from C4, one step up and one down."""
    return [{"scale": name, "key": 60 + s, "up": stepped(60 + s, scale_of(0, name), True),
             "down": stepped(60 + s, scale_of(0, name), False)}
            for name, steps in SCALES.items() for s in steps]


def gates():
    """The first step's length for every rate at each gate: a chord a bar long, so no cut."""
    doc = project([one(60, 0, 384), one(64, 0, 384)])
    return [{"rate": rate, "gate": g, "length": arpeggiate(doc, None, arp("up", rate, g))[1][0]
             ["length"]} for rate in RATES for g in GATES]


def arp_cap():
    """Two-note chords a bar long at 1/32 (32 steps each): 625 make 20000 (allowed), 626 make
    20032 (refused). Then whole-keyboard chords (128 keys) four bars long, Chord pattern at
    1/32 and 4 octaves (128 steps of 128 keys): one makes 16384, two 32768 (refused)."""
    rows = []
    for chords in (625, 626):
        notes = [one(k, 384 * c, 384) for c in range(chords) for k in (60, 64)]
        r = arpeggiate(project(notes, bars=chords), None, arp("up", "1/32"))
        rows.append({"chords": chords, "keys": 2, "bars": 1, "pattern": "up", "octaves": 1,
                     "refused": r[0] == "refused",
                     "added": r[1] if r[0] == "refused" else len(r[1])})
    for chords in (1, 2):
        notes = [one(k, 1536 * c, 1536) for c in range(chords) for k in range(128)]
        r = arpeggiate(project(notes, bars=4 * chords), None, arp("chord", "1/32", octaves=4))
        rows.append({"chords": chords, "keys": 128, "bars": 4, "pattern": "chord", "octaves": 4,
                     "refused": r[0] == "refused",
                     "added": r[1] if r[0] == "refused" else len(r[1])})
    return rows


def expected():
    return {"cases": {name: case(name) for name in CASES}, "table": table(),
            "inversions": inversions(), "folds": folds(), "cap": cap(),
            "arpeggios": {name: arpeggio(name) for name in ARPEGGIOS}, "gates": gates(),
            "arp_cap": arp_cap(), "splitmix64": [str(splitmix64(x)) for x in (0, 1, 46)],
            "strums": {name: strummed(name) for name in STRUMS},
            "strum_offsets": strum_offsets(),
            "scale_steps": {name: scale_stepped(name) for name in SCALE_STEPS},
            "scale_table": scale_table()}


def files():
    return {"p46_chord_shot.json": (J(SHOT) + "\n").encode(),
            "p46_arp_shot.json": (J(ARP_SHOT) + "\n").encode(),
            "p46_strum_shot.json": (J(STRUM_SHOT) + "\n").encode(),
            "p46_expected.json": (J(expected()) + "\n").encode()}


def sanity():
    """The design's cases by hand, so a rule restated wrong fails at once."""
    added = lambda name: [n.get("key", 60) for n in case(name)["inverse"]["remove"]]
    assert added("c1_c_triad") == [60, 64, 67]
    assert added("c2_d_triad") == [62, 65, 69]
    assert added("c3_e_seventh_minor") == [64, 67, 71, 74]
    assert added("c3_e_seventh_harmonic") == [64, 68, 71, 74]
    assert added("c4_major_on_127") == [119, 122, 127]
    assert added("c5_minor_inversion_1") == [60, 64, 69]
    assert added("c5_minor_inversion_2") == [64, 69, 72]
    c6 = case("c6_rechord_as_minor")["inverse"]
    assert [n.get("key", 60) for n in c6["add"]] == [60, 64, 67] and added(
        "c6_rechord_as_minor") == [60, 63, 67]
    assert case("c6_same_chord_again")["after"] is None
    c7 = case("c7_outside_the_key")
    assert c7["after"] is None and c7["left"] == 1 and c7["added"] == 0
    c8 = case("c8_lands_on_unselected")["inverse"]["add"]
    assert [(n["tick"], n.get("key", 60), n["length"]) for n in c8] == [(0, 60, 96), (0, 64, 24)]
    assert added("c9_open_triad") == [60, 67, 76]
    assert added("c9_open_seventh") == [60, 67, 76, 83]
    assert {n["length"] for n in case("c10_step_hit")["inverse"]["remove"]} == {0}
    two = case("two_roots_one_start")["inverse"]
    assert [(n["tick"], n.get("key", 60)) for n in two["add"]] == [(0, 64), (0, 72), (192, 67)]
    assert [(n["tick"], n.get("key", 60), n["velocity"]) for n in two["remove"]][:3] == [
        (0, 64, 0.5), (0, 68, 0.5), (0, 71, 0.5)]
    assert added("fold_power_on_122") == [117, 122]
    assert case("fold_octave_on_125_is_no_edit")["after"] is None
    assert added("pentatonic_triad_on_d") == [62, 67, 72]
    assert [r["keys"] for r in inversions()][:4] == [[60, 64, 67, 71], [64, 67, 71, 72],
                                                     [67, 71, 72, 76], [71, 72, 76, 79]]
    assert inversions()[4]["keys"] == [71, 72, 76, 79]
    assert cap()["roots"] == {"5000": {"refused": False, "added": 20000},
                              "5001": {"refused": True, "added": 20004}}
    assert all(len(s) in (5, 6, 7) and s == sorted(set(s)) for s in SCALES.values())
    assert SCALES["major"] == [0, 2, 4, 5, 7, 9, 11] and SCALES["blues"] == [0, 3, 5, 6, 7, 10]
    m = case("messy_dorian_seventh")
    assert m["left"] > 0 and m["added"] > 100 and m["after"] is not None
    every = case("c12_hidden_root_every_key_taken")
    assert every["after"] is None and (every["left"], every["blocked"], every["added"]) == (0, 1, 0)
    one_key = case("c12_hidden_root_one_key_taken")
    assert (one_key["left"], one_key["blocked"]) == (0, 1) and added(
        "c12_hidden_root_one_key_taken") == [48, 52, 55]
    assert [(n["tick"], n.get("key", 60)) for n in one_key["inverse"]["add"]] == [(0, 48)]
    assert all(case(name)["blocked"] == 0 for name in CASES if not name.startswith("c12_"))
    c11 = case("c11_past_the_end_untouched")
    assert [(n["tick"], n.get("key", 60), n["length"]) for n in c11["inverse"]["remove"]] == [
        (0, 60, 96), (0, 64, 96), (0, 67, 96), (288, 64, 192), (288, 67, 192), (288, 71, 192)]
    after = json.loads(c11["after"])["patterns"][0]
    assert after["length_bars"] == 1 and {"channel": 1, "tick": 400, "length": 10,
                                          "velocity": V, "key": 62} in after["notes"]
    # Arpeggiate, worked by hand from the design's table and the rules above.
    assert splitmix64(0) == 0xE220A8397B1DCDAF       # the published first output for seed 0
    run = lambda name: [(n["tick"], n.get("key", 60), n["length"])
                        for n in arpeggio(name)["inverse"]["remove"]]
    keys = lambda name: [k for _, k, _ in run(name)]
    assert run("a1_up_16th") == [(24 * i, [60, 64, 67][i % 3], 12) for i in range(16)]
    assert keys("a2_down") == [[67, 64, 60][i % 3] for i in range(16)]
    assert keys("a3_up_down") == [60, 64, 67, 64] * 4
    assert keys("a3_down_up") == [67, 64, 60, 64] * 4
    assert keys("a4_two_octaves")[:7] == [60, 64, 67, 72, 76, 79, 60]
    assert run("a5_cut_at_the_end") == [(0, 60, 24), (24, 64, 24), (48, 67, 24), (72, 60, 24),
                                        (96, 64, 4)]
    assert keys("a7_ladder_at_the_top") == [120, 124, 127, 120]
    assert keys("ladder_top_of_range") == [100, 110, 112, 122, 124]
    wide = arpeggio("ladder_wider_than_an_octave")["inverse"]["remove"]
    assert [(n.get("key", 60), n["velocity"]) for n in wide] == [(60, V), (72, 1.0), (84, 1.0),
                                                               (60, V)]
    assert keys("a9_back_to_back") == [60, 64, 67, 60, 62, 65, 69, 62]
    assert run("a10_six_eight_bar_at_eighths") == [(48 * i, [60, 64][i % 2], 24) for i in range(6)]
    assert keys("up_down_two_keys") == [60, 67, 60, 67]
    chorded = run("chord_pattern")
    assert len(chorded) == 24 and {k for _, k, _ in chorded} == {60, 64, 67} and \
        {length for _, _, length in chorded} == {48}
    loud = arpeggio("velocities_follow_the_source")["inverse"]["remove"]
    assert [(n.get("key", 60), n["velocity"]) for n in loud] == [(79, 1.0), (76, 0.5),
                                                               (72, 0.25), (67, 1.0)]
    o = arpeggio("overlapping_chords")
    at96 = [n for n in o["inverse"]["remove"] if n["tick"] == 96]
    assert o["added"] == 15 and [(n.get("key", 60), n["velocity"]) for n in at96] == [
        (64, 1.0)]
    hits = arpeggio("step_hits_left")
    assert hits["after"] is None and (hits["left"], hits["chords"]) == (3, 0)
    lone = arpeggio("lone_note_and_a_hit_left")
    assert (lone["left"], lone["chords"]) == (2, 1) and keys("lone_note_and_a_hit_left") == [
        64, 67, 64, 67]
    assert (24, 64, 10) in [(n["tick"], n.get("key", 60), n["length"])
                            for n in arpeggio("lands_on_unselected")["inverse"]["add"]]
    past = arpeggio("past_the_end_untouched")
    # 0.1.9: the run of the chord at 288 (to 480) stops at the end, 384: 4 steps, not 8.
    assert run("past_the_end_untouched") == [(288, 60, 12), (312, 64, 12), (336, 60, 12),
                                             (360, 64, 12)] and \
        json.loads(past["after"])["patterns"][0]["length_bars"] == 1 and past["left"] == 0
    assert all(n["tick"] < 384 for n in past["inverse"]["add"])
    hid = arpeggio("hidden_note_on_a_step")
    assert run("hidden_note_on_a_step") == [(288, 60, 12), (312, 64, 12), (336, 60, 12),
                                            (360, 64, 12)]
    assert {"channel": 1, "tick": 384, "length": 24, "velocity": 0.3} in \
        json.loads(hid["after"])["patterns"][0]["notes"]
    assert run("chord_across_the_end") == [(352, 60, 48)]
    # Too short for the rate, by hand: steps against distinct keys (the chord pattern never).
    shorts = {name: arpeggio(name)["short"] for name in (
        "short_triad_one_step", "triad_three_steps_not_short",
        "chord_pattern_one_step_not_short", "short_cut_by_the_end", "chord_across_the_end",
        "a1_up_16th", "a5_cut_at_the_end", "hidden_note_on_a_step")}
    assert shorts == {"short_triad_one_step": 1, "triad_three_steps_not_short": 0,
                      "chord_pattern_one_step_not_short": 0, "short_cut_by_the_end": 1,
                      "chord_across_the_end": 1, "a1_up_16th": 0, "a5_cut_at_the_end": 0,
                      "hidden_note_on_a_step": 0}, shorts
    assert run("short_triad_one_step") == [(0, 60, 12)]
    assert run("short_cut_by_the_end") == [(360, 60, 12)]
    assert arpeggio("chord_pattern_one_step_not_short")["added"] == 3
    sel = arpeggio("selected_hidden_chord")
    assert run("selected_hidden_chord") == [(400, 62, 12), (448, 62, 12), (472, 65, 12)]
    assert {"channel": 1, "tick": 424, "length": 10, "velocity": 1.0, "key": 65} in \
        json.loads(sel["after"])["patterns"][0]["notes"]
    # Random's ordinal: two chords of three keys over two octaves (6 steps a pass each), the
    # first drawn as before 0.1.9 (o = 0), the second in another order of its ladder.
    two = run("random_two_chords_one_size")
    ladder0, ladder1 = [60, 64, 67, 72, 76, 79], [62, 65, 69, 74, 77, 81]
    first = [ladder0.index(k) for _, k, _ in two[:6]]
    second = [ladder1.index(k) for _, k, _ in two[6:12]]
    assert sorted(first) == sorted(second) == list(range(6)) and first != second, (first, second)
    assert [k for _, k, _ in two[:6]] == [ladder0[i] for i in shuffled(list(range(6)), 0, 0, 0)]
    tops = {(o * GOLDEN & MASK) >> 32 for o in range(20001)}
    assert len(tops) == 20001       # every ordinal up to the cap's 20000 chords draws apart
    for seed in ("a8_random_seed_0", "a8_random_seed_1"):
        k = keys(seed)
        assert sorted(k[:6]) == sorted(k[6:12]) == [60, 64, 67, 72, 76, 79], k
    assert keys("a8_random_seed_0") != keys("a8_random_seed_1")
    by_hand = {(96, 5): 5, (96, 33): 32, (96, 50): 48, (96, 100): 96, (48, 5): 2, (48, 33): 16,
               (48, 50): 24, (48, 100): 48, (32, 5): 2, (32, 33): 11, (32, 50): 16,
               (32, 100): 32, (24, 5): 1, (24, 33): 8, (24, 50): 12, (24, 100): 24, (16, 5): 1,
               (16, 33): 5, (16, 50): 8, (16, 100): 16, (12, 5): 1, (12, 33): 4, (12, 50): 6,
               (12, 100): 12}
    assert {(RATES[g["rate"]], g["gate"]): g["length"] for g in gates()} == by_hand
    assert [(c["added"], c["refused"]) for c in arp_cap()] == [(20000, False), (20032, True),
                                                               (16384, False), (32768, True)]
    for name in ("messy_random_selection", "messy_up_down_whole_channel"):
        mess = arpeggio(name)
        assert mess["chords"] > 10 and mess["left"] > 0 and mess["after"] is not None, name
    # Strum, worked by hand from the design's table (S1-S8) and the rules above.
    check_offsets_never_go_back()
    placed = lambda name: [(n["tick"], n.get("key", 60), n["length"])
                           for n in strummed(name)["inverse"]["remove"]]
    by_key = lambda name: sorted(placed(name), key=lambda p: p[1])
    assert by_key("s1_high_to_low_keep_ends") == [(136, 48, 56), (126, 52, 66), (116, 55, 76),
                                                  (106, 60, 86), (96, 64, 96)]
    assert by_key("s2_ends_not_kept") == [(136, 48, 96), (126, 52, 96), (116, 55, 96),
                                          (106, 60, 96), (96, 64, 96)]
    assert [t - 96 for t, _, _ in by_key("s3_curve_plus_50")] == [0, 14, 25, 34, 40]
    assert [t - 96 for t, _, _ in by_key("s3_curve_minus_50")] == [0, 6, 15, 26, 40]
    assert [t - 96 for t, _, _ in by_key("curve_plus_100")] == [0, 18, 30, 38, 40]
    assert [t - 96 for t, _, _ in by_key("curve_minus_100")] == [0, 3, 10, 23, 40]
    assert [t for t, _, _ in by_key("m2_default")] == [0, 4]
    assert [t for t, _, _ in by_key("m12_high_to_low")] == [55 - 5 * j for j in range(12)]
    alt = by_key("s4_alternate_two_chords")
    assert sorted((t, k) for t, k, _ in alt) == [(0, 60), (10, 64), (20, 67), (192, 67),
                                                 (202, 64), (212, 60)]
    assert sorted((t, k) for t, k, _ in placed("alternate_three_chords")) == [
        (0, 60), (6, 64), (12, 67), (96, 69), (102, 65), (108, 62), (192, 64), (198, 67),
        (204, 71)]
    assert by_key("s5_swing_750") == [(24, 60, 96), (46, 64, 86), (56, 67, 76)]
    assert by_key("s6_swing_667") == [(24, 60, 96), (52, 64, 76), (73, 67, 55)]
    assert by_key("swing_on_an_eighth_steps_off_the_16th") == [(0, 60, 96), (25, 64, 71)]
    assert by_key("swing_at_the_limit_steps_back") == [(0, 60, 25), (23, 64, 2)]
    s7 = strummed("s7_at_the_end_ends_off")
    assert by_key("s7_at_the_end_ends_off") == [(368, 60, 16), (378, 64, 16), (383, 67, 16)]
    assert json.loads(s7["after"])["patterns"][0]["length_bars"] == 1
    assert by_key("s8_at_the_end_ends_kept") == [(368, 60, 16), (378, 64, 6), (383, 67, 1)]
    # 0.1.9's ruling: 64's limit is 4 but 67's (later in the strum) is 1, so 64 is held to 1
    # too (length 5 - 1 = 4) and both start at tick 1, 67 no longer ahead of 64 (was 64 at 4).
    assert by_key("offsets_past_a_short_note") == [(0, 60, 96), (1, 64, 4), (1, 67, 1),
                                                   (36, 72, 60)]
    assert check_strum_keeps_its_order() == 6 * 7 * 7 * 3 * 3 * 2 * 5 * 3
    hits = strummed("step_hits_and_lone_notes_left")
    assert (hits["chords"], hits["left"]) == (1, 5) and by_key(
        "step_hits_and_lone_notes_left") == [(288, 60, 96), (292, 64, 92)]
    assert (8, 67, 10) in [(n["tick"], n.get("key", 60), n["length"])
                           for n in strummed("lands_on_unselected")["inverse"]["add"]]
    past = strummed("past_the_end_untouched")
    assert all(n["tick"] < 384 for n in past["inverse"]["add"]) and past["chords"] == 1
    # 62 is the strum's first (unmoved); 65's move to 410 meets the hidden 65@410, so 65@400
    # stays where it was, counted as left: nothing changes at all.
    hidden = strummed("selected_hidden_chord")
    assert hidden["after"] is None and hidden["left"] == 1 and hidden["merged"] == 0
    # 62 stays; 65 (off 10) meets 65@410 and stays at 400 (left); 69 moves by off_2 = 20.
    onto = strummed("moved_onto_hidden_stays")
    notes_after = json.loads(onto["after"])["patterns"][0]["notes"]
    assert [(n["tick"], n.get("key", 60), n["length"]) for n in notes_after] == \
        [(400, 62, 96), (400, 65, 96), (410, 65, 10), (420, 69, 96)]
    assert onto["left"] == 1 and onto["merged"] == 0 and onto["chords"] == 1
    # Chord 1 at 360: 64 to min(360 + 48, 383) = 383; chord 2 at 370: 64 to 383 too, both
    # 64s at 383 with ends off (lengths 24 and 14): the longer stays, one counted as merged.
    merge = strummed("two_chords_merge_at_the_end")
    assert [(n["tick"], n.get("key", 60), n["length"]) for n in
            json.loads(merge["after"])["patterns"][0]["notes"]] == \
        [(360, 60, 24), (370, 62, 14), (383, 64, 24)]
    assert merge["merged"] == 1 and merge["left"] == 0 and merge["chords"] == 2
    again = strum(json.loads(strummed("s1_high_to_low_keep_ends")["after"]), None,
                  strum_form("high-to-low", 10))
    assert again[2:] == (5, 0, 0) and J(order(again[0])) == J(order(again[1]))  # nothing moves
    for name in ("messy_alternate_selection", "messy_whole_channel_ends_off"):
        mess = strummed(name)
        assert mess["chords"] > 10 and mess["left"] > 0 and mess["after"] is not None, name
    # Scale step, by hand.
    stepped_keys = lambda name: [n.get("key", 60) for n in scale_stepped(name)["inverse"]["remove"]]
    assert stepped_keys("b_to_c_across_the_octave") == [72]
    assert stepped_keys("c_to_b_down") == [71]
    assert stepped_keys("c_sharp_up") == [63] and stepped_keys("c_sharp_down") == [60]
    assert stepped_keys("a_sharp_up_meets_b") == [72]      # A# (by A, +2) and B (+1) meet on C
    assert scale_stepped("a_sharp_up_meets_b")["merged"] == 1   # one of the two, counted
    # 60@400 up to 62 meets the hidden 62@400: 60 stays where it was, counted as left.
    meets = scale_stepped("selected_past_the_end_meets_a_hidden_note")
    assert meets["after"] is None and meets["left"] == 1 and meets["merged"] == 0
    assert stepped_keys("pentatonic_up") == [67, 69, 72]   # E->G, F# (by E) +3, A->C
    assert stepped_keys("a_minor_down") == [55, 59, 66]    # A->G, C->B, G# (by G) -2
    assert scale_stepped("refused_at_127")["refused"] == 127
    assert scale_stepped("messy_refused_up_at_127")["refused"] == 127
    assert scale_stepped("messy_dorian_down")["added"] > 100
    assert scale_stepped("refused_at_0")["refused"] == 0
    assert scale_stepped("refused_out_of_key_near_0")["refused"] == 1   # C# by C, C down -2
    assert stepped_keys("allowed_at_the_bottom") == [0]    # C# by C, C down to B: -1
    assert stepped_keys("shot_up") == [62, 71, 67, 69]     # C, A at 0; F at 192; G at 288
    assert stepped_keys("shot_down") == [59, 67, 64, 65]
    assert stepped_keys("allowed_at_the_top") == [127]     # F (125) to G (127)
    table = {(r["scale"], r["key"]): (r["up"], r["down"]) for r in scale_table()}
    assert table[("major", 71)] == (72, 69) and table[("major", 60)] == (62, 59)
    assert table[("blues", 66)] == (67, 65) and table[("minor-pentatonic", 70)] == (72, 67)
    assert len(table) == 9 * 7 + 6 + 2 * 5
    for name, steps in SCALES.items():          # up then down returns every key of the scale
        sc = scale_of(0, name)
        for k in range(12, 116):
            if (k % 12) in steps:
                assert stepped(stepped(k, sc, True), sc, False) == k, (name, k)
    assert stepped(stepped(70, scale_of(0, "major"), True), scale_of(0, "major"), False) == 71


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
        if stale: sys.exit("not what gen_p46_expected.py writes: " + ", ".join(stale))
        if args[0] == "--check": return
    elif args: sys.exit(__doc__)
    every = expected()
    for name, c in list(every["cases"].items()) + list(every["arpeggios"].items()) + \
            list(every["strums"].items()) + [(n, c) for n, c in every["scale_steps"].items()
                                             if c["refused"] is None]:
        print("%-32s added %5d left %3d %s" % (name, c["added"], c["left"],
                                               "no edit" if c["after"] is None else ""))


if __name__ == "__main__":
    main()
