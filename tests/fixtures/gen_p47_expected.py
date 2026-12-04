"""Known answers for the plugin preset index (slice P1 of the preset browser): what the preset
child prints for the test plugin's preset copies, what the parent keeps of it, the index file it
saves, its file name and walk fingerprint, and the lists `dawsome presets` prints.

Expected values come from the rules written out below, never from engine or host code. Every
input is authored here: the preset files, their bytes and modification time, the test
provider's built-in presets, and the shell children's lines.

The test provider (crates/test-plugin/src/presets.rs follows these rules, chosen by file name):
  dawsome_test_presets.clap       plugins: the sine and the gain. One provider,
                                  `org.dawsome.test.presets`, file type "Dawsome test preset"
                                  (extension `otp`), and two locations, in this order: FILE
                                  "Dawsome Test Presets" = `<folder of the .clap>/
                                  dawsome_test_presets`, then PLUGIN "Built-in"; both flagged
                                  factory content (1)
  dawsome_test_many_presets.clap  plugin: the sine. PLUGIN "Built-in": 20,001 presets
                                  "Preset 00001" .. "Preset 20001", load keys "00001" .. "20001"
  dawsome_test_stuck_presets.clap plugin: the sine. PLUGIN "Built-in": "Stuck 01" .. "Stuck 60"
                                  (keys "01" .. "60"), then it sleeps for ever inside the call
  a file      exactly 12 bytes, `OTP1` + the gain as a little-endian f64 in 0..=1; anything else
              reports "not a test preset" (code 0) and lists nothing. It is listed with no name
              and no load key (CLAP allows both for a file holding one preset), so the host
              names it by its file name without the extension. Plugin: the gain under `Gain/`,
              else the sine. Creator "Dawsome", feature "test"; flags not set (its location's)
  built-ins   in this order (key, name, gain, plugins): init Init 1.0 sine+gain; half Half 0.5
              sine; silent Silent 0.0 sine, its flags set to factory + favourite (9); later
              Later 0.3125 sine; shared Shared 0.75 none (so every plugin of the file).
              Creator "Dawsome", feature "test"

The host's rules (crates/host-common/src/presets.rs, crates/host-clap/src/presets.rs):
  walk       a folder location's files whose extension is a declared one (ASCII case ignored),
             sorted by their path below the folder (`/` between names) as bytes; a name that is
             not UTF-8 is left out and counted as skipped
  order      locations in the order declared; a folder's files in walk order; each call's
             presets in the order begun
  batch      a preset is complete when the next one begins or the call returns; complete ones
             go out 25 to a `dawsome-preset-batch ` line, the rest after the last call; then one
             `dawsome-preset-result ` line. JSON as serde writes it: no spaces, UTF-8 as is
  category   a file preset's folder below its location (`Leads/Sub`), its location's name at
             the top; a plugin preset's location's name. Shown with ` › ` for `/`
  name       the name given, else the file's name without its extension
  flags      the preset's own, else its location's
  errors     each call that reported an error counts once ("failed"); the first 20 are kept
             with the file and the first message
  kept       the parent keeps the first 20,000 presets and counts the rest ("more")
  filter     plugin P's list: presets naming `clap:P`, and presets naming no plugin
  sort       category, then name, then path, each by str.lower() (Rust's to_lowercase), never
             casefold(): casefold turns the micro sign into Greek mu and Rust does not
  footer     parts joined by " · ": "N presets" ("1 preset", "No presets"; past the cap "N presets
             listed" and "M more not listed"), "N preset file(s) could not be read", "N preset
             file(s) skipped: the name is not UTF-8", "the list stopped: <reason>"; numbers with
             a comma between each three digits; while a filter keeps M of them, "M of N presets"
  index      `<cache-dir>/presets/<16 hex>.json`, the hex FNV-1a 64 of the plugin path's UTF-8;
             the JSON below plus a newline. A folder location's `walk` is FNV-1a 64 (16 hex) of
             `relpath\\tsize\\tmtime_ns\\n` per walked file, in walk order. Current while the
             plugin file's size and mtime and every walk are as saved; another version is ignored

VST3 preset files (design 2.9, 3.7; host-vst3/src/presets.rs follows these rules): the folders
p47/vst3 and p47/vst3_more stand in for the standard ones (`--vst3-preset-path`, in that order),
each holding `<vendor>/<plugin name>/`. A file is listed when its name ends in `.vstpreset` (any
case) and its first 48 bytes are `VST3`, int32 1 and the plugin's class id as 32 ASCII hex
digits (any case); its category is its folder below the plugin's (`""` at the top: first, under
no heading) and its name the file name without the extension. A load reads the whole file:
the header, the list at its offset (`List`, int32 count, per chunk its id, int64 offset and
size, every chunk inside the file) and a `Comp` chunk, else "its preset file is broken"; a
class id that is not the plugin's: "its preset file is for another plugin". The document then
holds `write(class, Comp, Cont)` in base64, the class as the plugin's id text (upper case), the
`Info` chunk left out: one `SetProcessorState` step.

The tests set every preset file's modification time to MTIME_NS (std's File::set_modified), so
the walk fingerprint is fixed; the plugin file's size and mtime ($SIZE, $MTIME), the folders
($PLUGIN, $PRESETS) and the count of names skipped ($SKIPPED: 1 on Linux, where the test makes
`Pads/<byte 0xFF>.otp` in its copy, else 0; git cannot hold that name) are filled in by the test.

Usage:
  python3 -I gen_p47_expected.py               print a summary
  python3 -I gen_p47_expected.py --write DIR  write p47/presets/ and p47_expected.json into DIR
  python3 -I gen_p47_expected.py --check DIR  exit 1 unless the files in DIR are what --write
                                              writes
"""

import base64
import hashlib
import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from gen_p27_expected import sine as sine_formula  # noqa: E402  the test sine's formula

SINE = "clap:org.dawsome.test.sine"
GAIN = "clap:org.dawsome.test.gain"
PROVIDER = "org.dawsome.test.presets"
FACTORY, FAVOURITE = 1, 8
BATCH = 25
MAX_PRESETS = 20_000
ERRORS_KEPT = 20
OUTPUT_LIMIT = 32 << 20
VERSION = 1
# 2023-11-14 22:13:20.1234567 UTC: whole hundreds of nanoseconds, so Windows keeps it exactly.
MTIME_NS = 1_700_000_000_123_456_700

BATCH_PREFIX = "dawsome-preset-batch "
RESULT_PREFIX = "dawsome-preset-result "


def otp(gain):
    return b"OTP1" + struct.pack("<d", gain)


# The preset files: path below the folder -> bytes. Gains are exact binary fractions.
PRESET_FILES = {
    "Basses/Low.otp": otp(0.25),
    "Basses/Lower.otp": otp(0.125),
    "Leads/Bright.otp": otp(0.75),
    "Leads/Messy.otp": otp(0.625),
    "Leads/Sub/Deep.otp": otp(0.375),
    "Pads/Messy.otp": otp(0.5),
    "Pads/µ Pad.otp": otp(0.875),
    "Pads/Broken.otp": b"OTP1x",
    "Pads/notes.txt": b"Not a preset: the extension is not one the provider declares.\n",
    "Gain/Minus 6 dB.otp": otp(0.5),
}

BUILT_INS = [  # key, name, gain, plugins, flags (None: the location's)
    ("init", "Init", 1.0, [SINE, GAIN], None),
    ("half", "Half", 0.5, [SINE], None),
    ("silent", "Silent", 0.0, [SINE], FACTORY | FAVOURITE),
    ("later", "Later", 0.3125, [SINE], None),
    ("shared", "Shared", 0.75, [], None),
]


def dumps(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False)


def fnv1a_64(data):
    h = 0xCBF29CE484222325
    for byte in data:
        h = ((h ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def hex16(data):
    return "%016x" % fnv1a_64(data)


def preset(name, kind, path, key, plugins, category, flags):
    # The field order serde writes.
    return {"name": name, "kind": kind, "path": path, "key": key, "plugins": plugins,
            "category": category, "creators": ["Dawsome"], "features": ["test"], "flags": flags}


def walked(files, extensions):
    """The walk's files: those whose extension is declared, sorted by their path's bytes."""
    def matches(rel):
        name = rel.rsplit("/", 1)[-1]
        ext = name.rpartition(".")[2] if "." in name else ""
        # ASCII case only, as Rust's eq_ignore_ascii_case: the extensions here are ASCII.
        return any(e == "" or ext.lower() == e.lower() for e in extensions)
    return sorted((rel for rel in files if matches(rel)), key=lambda rel: rel.encode("utf-8"))


def presets_copy():
    """What the presets copy's child lists: the presets in order, the error, the locations."""
    listed, errors = [], []
    folder = {"provider": PROVIDER, "name": "Dawsome Test Presets", "kind": "file",
              "path": "$PRESETS", "flags": FACTORY, "extensions": ["otp"]}
    built_in = {"provider": PROVIDER, "name": "Built-in", "kind": "plugin", "path": None,
                "flags": FACTORY, "extensions": ["otp"]}
    for rel in walked(PRESET_FILES, ["otp"]):
        data = PRESET_FILES[rel]
        path = "$PRESETS/" + rel
        if len(data) != 12 or data[:4] != b"OTP1" or not 0 <= struct.unpack("<d", data[4:])[0] <= 1:
            errors.append({"path": path, "message": "not a test preset"})
            continue
        top, _, _ = rel.partition("/")
        folder_of = rel.rsplit("/", 1)[0] if "/" in rel else folder["name"]
        stem = rel.rsplit("/", 1)[-1].rpartition(".")[0]
        plugins = [GAIN] if top == "Gain" else [SINE]
        listed.append(preset(stem, "file", path, None, plugins, folder_of, folder["flags"]))
    for key, name, _gain, plugins, flags in BUILT_INS:
        listed.append(preset(name, "plugin", None, key, list(plugins), built_in["name"],
                             built_in["flags"] if flags is None else flags))
    return listed, errors, [folder, built_in]


def batch_lines(listed):
    return [BATCH_PREFIX + dumps(listed[i:i + BATCH]) for i in range(0, len(listed), BATCH)]


def fingerprint(files, extensions, mtime_ns):
    lines = "".join("%s\t%d\t%d\n" % (rel, len(files[rel]), mtime_ns)
                    for rel in walked(files, extensions))
    return hex16(lines.encode("utf-8"))


def lower_key(p):
    return (p["category"].lower(), p["name"].lower(), p["path"] or "", p["key"] or "")


def rows(listed, plugin):
    return sorted((p for p in listed if not p["plugins"] or plugin in p["plugins"]), key=lower_key)


def grouped(n):
    return "{:,}".format(n)


def counted(n, one, many):
    return "%s %s" % (grouped(n), one if n == 1 else many)


def footer(shown, more, failed, skipped, stopped=None, matched=None):
    count = counted(shown, "preset", "presets")
    if matched is not None:  # a filter on keeps `matched` of them
        count = "%s of %s" % (grouped(matched), count)
    if shown == 0 and more == 0:
        parts = ["No presets"]
    elif more == 0:
        parts = [count]
    else:
        parts = [count + " listed", grouped(more) + " more not listed"]
    if failed:
        parts.append(counted(failed, "preset file", "preset files") + " could not be read")
    if skipped:
        parts.append(counted(skipped, "preset file", "preset files") + " skipped: the name is not UTF-8")
    if stopped:
        parts.append("the list stopped: " + stopped)
    return " · ".join(parts)


def list_text(shown_rows, foot):
    text, heading = "", None
    for p in shown_rows:
        if p["category"] != heading:
            heading = p["category"]
            if heading:  # a VST3 file at the top of its plugin's folder has no heading
                text += heading.replace("/", " › ") + "\n"
        text += "  " + p["name"] + "\n"
    return text + foot + "\n"


def many_copy():
    listed = [preset("Preset %05d" % i, "plugin", None, "%05d" % i, [SINE], "Built-in", FACTORY)
              for i in range(1, MAX_PRESETS + 2)]
    lines = batch_lines(listed)
    kept, more = listed[:MAX_PRESETS], len(listed) - MAX_PRESETS
    shown = rows(kept, SINE)
    text = list_text(shown, footer(len(shown), more, 0, 0))
    return {
        "presets": len(listed),
        "batch_lines": len(lines),
        "last_batch": len(listed) - BATCH * (len(lines) - 1),
        "kept": len(kept),
        "more": more,
        "first_row": shown[0]["name"],
        "last_row": shown[-1]["name"],
        "list_lines": text.count("\n"),
        "footer": text.splitlines()[-1],
        "list_sha256": hashlib.sha256(text.encode("utf-8")).hexdigest(),
    }


def stuck_copy():
    begun = 60
    # Preset n is complete when n + 1 begins: 59 complete, batches at 25 and 50, 10 lost.
    complete = begun - 1
    printed = BATCH * (complete // BATCH)
    return {
        "quiet_s": 0.5,
        "cap_s": 2,
        "begun": begun,
        "kept": ["Stuck %02d" % i for i in range(1, printed + 1)],
        "status": "partial",
        "reason": "timed out after 0.5 s",
        "footer": footer(printed, 0, 0, 0, "timed out after 0.5 s"),
    }


def shell_cases():
    """The host-common unit tests' children, shell scripts printing these exact lines."""
    one = {"name": "S", "kind": "plugin", "path": None, "key": None, "plugins": [],
           "category": "Built-in", "creators": [], "features": [], "flags": 0}
    line = BATCH_PREFIX + dumps([one] * BATCH) + "\n"
    size = len(line.encode("utf-8"))
    printed = -(-(40 << 20) // size)  # 40 MiB of lines, rounded up
    whole = OUTPUT_LIMIT // size      # lines read whole before the limit
    return {
        "batch_line": line,
        "batch_line_bytes": size,
        "crash": {"batches": 1, "kept": 25, "status": "partial", "reason": "crashed: signal 11"},
        "at_cap": {"batches": MAX_PRESETS // BATCH, "kept": MAX_PRESETS, "more": 0, "status": "ok",
                   "footer": footer(MAX_PRESETS, 0, 0, 0)},
        "over_output": {"lines": printed, "lines_read": whole,
                        "kept": min(MAX_PRESETS, whole * BATCH),
                        "more": max(0, whole * BATCH - MAX_PRESETS), "status": "partial",
                        "reason": "its output passed 32 MiB"},
        "alive": {"batches": 120, "every_s": 0.1, "kept": 120 * BATCH, "status": "ok"},
        "noise": {"batches": 3, "kept": 3 * BATCH, "status": "ok"},
    }


def sort_case():
    names = ["ν", "µcomputer", "λ", "Zeta", "alpha", "Messy", "messy"]
    by_lower = sorted(names, key=str.lower)
    by_fold = sorted(names, key=str.casefold)
    assert by_lower != by_fold, "the case must tell lower() from casefold()"
    return {"names": names, "sorted": by_lower}


# The fetched Surge XT 1.3.4's factory patches: .fxp files per top folder of
# SurgeXTData/patches_factory, counted on disk (preset-browser design, 2.2). Each must be listed
# under its folder exactly once: what the first child is refused, the second reads.
SURGE_FOLDERS = {
    "Basses": 59, "Brass": 11, "Chords": 8, "FX": 26, "Keys": 16, "Leads": 131, "MPE": 9,
    "Pads": 65, "Percussion": 9, "Plucks": 111, "Polysynths": 104, "Sequences": 44,
    "Splits": 5, "Templates": 15, "Tutorials": 13, "Vocoder": 3, "Winds": 8,
}


# --- The parent's walk limits and the second child ---------------------------------
# Per open, across all of a plugin's folder locations: 40,000 entries looked at (twice the 20,000
# presets an index keeps) or 2 s, whichever comes first; past either, the location's fingerprint
# is the mark "too big" and an index holding it stays current on the plugin file alone. At most
# 64 folder locations are kept, a repeat (same path and file types) dropped first.
WALK_ENTRIES = 2 * MAX_PRESETS
WALK_TIME_S = 2
TOO_BIG = "too big"
MAX_FOLDERS = 64
ONLY_FLAG = "--only"
# dawsome_test_flaky_presets.clap: the presets copy's provider, but it refuses this file ("busy",
# code 0) unless it is the first preset file that provider is asked for. The first child walks
# every file, so it is refused; the second child is asked for the refused files alone, in walk
# order, so it comes first and is listed. Broken.otp is refused both times.
FLAKY = "dawsome_test_flaky_presets.clap"
FLAKY_FILE = "Leads/Bright.otp"


def flaky_copy():
    first = [{"path": "$PRESETS/" + FLAKY_FILE, "message": "busy"},
             {"path": "$PRESETS/Pads/Broken.otp", "message": "not a test preset"}]
    return {"file": FLAKY, "refused": FLAKY_FILE, "first_errors": first,
            "errors": first[1:], "failed": 1, "retry_args": [ONLY_FLAG, "$PRESETS/" + FLAKY_FILE,
                                                           ONLY_FLAG, "$PRESETS/Pads/Broken.otp"]}


# --- P2: loads (design 3.6) -----------------------------------------------------------------
# The test plugins' state is `OTP1` + the gain as a little-endian f64, kept as standard base64.
# Loading a file loads its gain; a built-in its table gain; `later` is applied at the
# processor's next block and reported after; `unheard` (0.0625, not listed) is applied at once
# and never reported; a file that cannot be read reports "cannot read <name>" and fails.
UNHEARD_GAIN = 0.0625
# `warned` (0.875, not listed) is applied at once, reported through on_error and the call
# returns true: the preset is loaded, with a problem the user is told of.
WARNED_GAIN = 0.875
WARNED_MESSAGE = "some samples are missing"
# What the user is told: a load the plugin neither reported nor showed in its state within 2 s
# (the plugin's own state compared with its state before the call; a document holding none
# stands for the plugin's initial state), and a preset loaded with a problem.
NOT_LOADED = "\u201c%s\u201d has not loaded yet: some plugins load a preset only while audio plays"
PROBLEM = "\u201c%s\u201d loaded with a problem: %s"
P47_SINE = {"format_version": 2, "sample_rate": 48000, "tempo_mbpm": 120000, "ppq": 96,
            "next_channel_id": 2,
            "channels": [{"id": 1, "name": "Dawsome Test Sine", "kind": "plugin",
                          "processor": {"id": "clap:org.dawsome.test.sine",
                                        "name": "Dawsome Test Sine"},
                          "volume": 1.0, "pan": 0.0, "mute": False}],
            "patterns": [{"id": 1, "name": "Pattern 1", "length_bars": 1,
                          "notes": [{"channel": 1, "tick": 24, "length": 96, "velocity": 1.0,
                                     "key": 69}]}]}


# p47_gain.json: the sine played through Insert 1, whose slot 1 holds the test gain with no
# state (its own 1.0); every fader at 0.8, unity by gen_p5's fader law, so the master hears
# the gain's output alone. 17
# inserts, as p7_fx.json has.
def p47_gain():
    project = p47_sine()
    project["channels"][0]["insert"] = 1
    inserts = [{"id": i, "name": "Master" if i == 0 else "Insert %d" % i, "fader": 0.8,
                "pan": 0.0, "mute": False, "routes": [] if i == 0 else [{"to": 0, "amount": 1.0}],
                "effects": []} for i in range(17)]
    inserts[1]["effects"] = [{"id": 1, "slot": 0, "processor": {
        "id": "clap:org.dawsome.test.gain", "name": "Dawsome Test Gain"}}]
    project["mixer"] = {"next_effect_id": 2, "solo": [], "inserts": inserts}
    return project


# p47_surge.json: the sine's song on Surge XT, the bundled plugin, with no state.
def p47_surge():
    project = p47_sine()
    project["channels"][0]["name"] = "Surge XT"
    project["channels"][0]["processor"] = {"id": "clap:org.surge-synth-team.surge-xt",
                                           "name": "Surge XT"}
    return project


def state(gain):
    return base64.b64encode(b"OTP1" + struct.pack("<d", gain)).decode("ascii")


def p47_sine(gain=None):
    """p7_sine.json's project: no state (the plugin's own, 1.0), or the gain's."""
    project = json.loads(json.dumps(P47_SINE))
    if gain is not None:
        project["channels"][0]["processor"]["state"] = state(gain)
    return project


# One bar at 120 BPM and 48 kHz is 384 ticks of 250 frames; the note sounds from tick 24 to 120.
BAR_FRAMES = 384 * 250
NOTE = (24 * 250, 120 * 250)
PROBES = [0, 5999, 6000, 6001, 6100, 12345, 29999, 30000, BAR_FRAMES - 1]


def render_probes(gain):
    """The sine's frames at PROBES, both sides alike: gen_p27's formula from the note-on."""
    return {str(n): (sine_formula(n - NOTE[0], gain) if NOTE[0] <= n < NOTE[1] else 0.0)
            for n in PROBES}


def loads():
    initial = None  # p47_sine.json holds no state: undo clears it, and the plugin plays 1.0
    case = lambda project, slot, steps, before, after, **more: dict(
        project=project, slot=slot, steps=steps, before=before, after=after, **more)
    return {
        "L1": case("p47_sine.json", "channel:1", [["Built-in", "Half"]], initial, [state(0.5)]),
        "L2": case("p47_sine.json", "channel:1", [["Basses", "Low"]], initial, [state(0.25)]),
        # Stopped, as the spec has it: no step and the notice at 2 s, one step once audio runs.
        "L3": case("p47_sine.json", "channel:1", [["Built-in", "Later"]], initial,
                   [state(0.3125)], late=True, notice=NOT_LOADED % "Later"),
        "L3_playing": case("p47_sine.json", "channel:1", [["Built-in", "Later"]], initial,
                           [state(0.3125)], late=True, playing=True),
        "L4": case("p47_sine_one.json", "channel:1", [["Built-in", "Init"]], state(1.0),
                   [state(1.0)]),
        "L5": case("p47_gain.json", "effect:1", [["Gain", "Minus 6 dB"]], initial, [state(0.5)]),
        "L6": case("p47_sine.json", "channel:1", [["Basses", "Low"]], initial, [initial],
                   deleted="Basses/Low.otp", notice="Could not load “Low”: cannot read Low"),
        "L10": case("p47_sine.json", "channel:1", [["Built-in", "Half"], ["Basses", "Low"]],
                    initial, [state(0.5), state(0.25)]),
        "playing": case("p47_sine.json", "channel:1", [["Built-in", "Half"]], initial,
                        [state(0.5)], playing=True),
        "effect": case("p7_fx.json", "effect:1", [["Built-in", "Init"]], state(0.5),
                       [state(1.0)]),
        "unheard": {"project": "p47_sine.json", "slot": "channel:1", "key": "unheard",
                    "before": initial, "after": state(UNHEARD_GAIN)},
        "warned": {"project": "p47_sine.json", "slot": "channel:1", "key": "warned",
                   "name": "Warned", "before": initial, "after": state(WARNED_GAIN),
                   "notice": PROBLEM % ("Warned", WARNED_MESSAGE)},
        "door": {"project": "p47_sine.json", "pick": "channel:1:Basses/Low",
                 "state": state(0.25), "frames": BAR_FRAMES, "probes": render_probes(0.25)},
        # L5's render: the sine at its own 1.0 through the gain at 0.5, y = f32(f64(x) * 0.5);
        # halving is exact in f32, so each probe is the sine's at 1.0 halved.
        "door_effect": {"project": "p47_gain.json", "pick": "effect:1:Gain/Minus 6 dB",
                        "state": state(0.5), "frames": BAR_FRAMES,
                        "probes": {n: v * 0.5 for n, v in render_probes(1.0).items()}},
        # Stopped and silent, Later never applies: the door warns and fails.
        "door_later": {"project": "p47_sine.json", "pick": "channel:1:Built-in/Later",
                       "warning": NOT_LOADED % "Later"},
    }


# --- P3: the Presets page (design 3.8) ---------------------------------------------------
# A filter keeps a preset when each of its words (split on white space) is found, lowercased
# with str.lower() (never casefold: see the sort), in its name, category, a maker or a tag.
def matches(p, words):
    fields = [f.lower() for f in [p["name"], p["category"]] + p["creators"] + p["features"]]
    return all(any(w in f for f in fields) for w in words.lower().split())


NO_MATCH = "No preset matches \u201c%s\u201d."


def rows_text(shown_rows):
    return list_text(shown_rows, "")[:-1]


def page(listed):
    sine = rows(listed, SINE)
    failed = len(presets_copy()[1])
    filters = {w: [[p["category"], p["name"]] for p in sine if matches(p, w)]
               for w in ["mess", "\u00b5", "BASS", "zzz", "leads sub", ""]}

    def dump(words, marked, undo, notice):
        kept = [p for p in sine if matches(p, words)]
        listed_text = rows_text(kept) if kept else NO_MATCH % words + "\n"
        # The count says how many the filter keeps while one is typed (P4's page item 1).
        foot = footer(len(sine), 0, failed, 0, matched=len(kept) if words.split() else None)
        return (listed_text + foot + "\n" + "marked: %s\nundo: %d\nnotice: %s\n"
                % (marked or "none", undo, notice or "none"))

    return {
        "filters": filters,
        "no_match": NO_MATCH % "zzz",
        # --open-presets channel:1 --load-preset channel:1:Basses/Low, and with "mess" typed.
        "dump_low": dump("", "Basses/Low", 1, None),
        "dump_mess": dump("mess", "Basses/Low", 1, None),
        "dump_zzz": dump("zzz", None, 0, None),
        # Later, stopped: no step and the notice, the mark already on it.
        "dump_later": dump("", "Built-in/Later", 0, NOT_LOADED % "Later"),
    }


# --- P4: VST3 preset files (design 2.9, 3.7) ---------------------------------------------
def class_text(name):
    """A class id as text: the 16 ASCII bytes of the test plugin's TUID as 32 hex digits."""
    return name.encode("ascii").hex().upper()


GAIN_CID = class_text("DawsomeTestGain1")
SINE_CID = class_text("DawsomeTestSine1")
OTC = b"OTC1\0\0\0\0"  # the sine's controller state; the gain is its own controller and has none
INFO_XML = (b'<?xml version="1.0" encoding="utf-8"?>\n<MetaInfo>\n\t<Attr id="MediaType" '
            b'value="VstPreset" type="string" flags="writeProtected"></Attr>\n</MetaInfo>\n')
VST3_ROOTS = ["p47/vst3", "p47/vst3_more"]
BROKEN = "its preset file is broken"
OTHER_PLUGIN = "its preset file is for another plugin"
PUT_HERE = "Put .vstpreset files in %s"


def vstpreset(cid, chunks):
    """The SDK's preset file (vstpresetfile.cpp): `VST3`, int32 1, the class id's 32 characters,
    int64 the list's offset; the chunks' bytes in order; `List`, int32 count, then per chunk its
    id, int64 offset and int64 size. Little-endian."""
    data, entries, at = b"", [], 48
    for cid4, body in chunks:
        entries.append(cid4 + struct.pack("<qq", at, len(body)))
        data += body
        at += len(body)
    return (b"VST3" + struct.pack("<i", 1) + cid.encode("ascii") + struct.pack("<q", 48 + len(data))
            + data + b"List" + struct.pack("<i", len(chunks)) + b"".join(entries))


def gain_file(gain, cid=GAIN_CID, info=False):
    return vstpreset(cid, [(b"Comp", otp(gain))] + ([(b"Info", INFO_XML)] if info else []))


def sine_file(gain):
    return vstpreset(SINE_CID, [(b"Comp", otp(gain)), (b"Cont", OTC)])


def far_file():
    """Half with its component chunk's offset at 10,000: past the file's end."""
    half = bytearray(gain_file(0.5))
    struct.pack_into("<q", half, 48 + 12 + 8 + 4, 10_000)
    return bytes(half)


GAIN_DIR = "p47/vst3/Dawsome/Dawsome Test Gain/"
SINE_DIR = "p47/vst3/Dawsome/Dawsome Test Sine/"
# path -> (bytes, class loaded as, the document's state as (component gain, Cont) or the refusal)
VST3_FILES = {
    GAIN_DIR + "Half.vstpreset": (gain_file(0.5), GAIN_CID, (0.5, None)),
    GAIN_DIR + "Loud/Full.vstpreset": (gain_file(1.0), GAIN_CID, (1.0, None)),
    GAIN_DIR + "Info.vstpreset": (gain_file(0.25, info=True), GAIN_CID, (0.25, None)),
    GAIN_DIR + "Soft.VSTPRESET": (gain_file(0.125), GAIN_CID, (0.125, None)),
    GAIN_DIR + "Quiet.vstpreset": (gain_file(0.375, cid=GAIN_CID.lower()), GAIN_CID, (0.375, None)),
    GAIN_DIR + "Pads/Two.Dots (copy).vstpreset": (gain_file(0.625), GAIN_CID, (0.625, None)),
    GAIN_DIR + "Pads/\u00dcn\u00efcode Pad.vstpreset": (gain_file(0.75), GAIN_CID, (0.75, None)),
    GAIN_DIR + "Wrong.vstpreset": (gain_file(0.5, cid=SINE_CID), GAIN_CID, OTHER_PLUGIN),
    GAIN_DIR + "Short.vstpreset": (gain_file(0.5)[:40], GAIN_CID, BROKEN),
    GAIN_DIR + "Cut.vstpreset": (gain_file(0.5)[:60], GAIN_CID, BROKEN),
    GAIN_DIR + "Far.vstpreset": (far_file(), GAIN_CID, BROKEN),
    GAIN_DIR + "notes.txt": (b"Not a preset: not a .vstpreset file.\n", None, None),
    "p47/vst3_more/Dawsome/Dawsome Test Gain/Loud/Full.vstpreset":
        (gain_file(0.875), GAIN_CID, (0.875, None)),
    SINE_DIR + "Bright/Lead.vstpreset": (sine_file(0.75), SINE_CID, (0.75, OTC)),
    SINE_DIR + "Bright/Pluck.vstpreset": (sine_file(0.5), SINE_CID, (0.5, OTC)),
    SINE_DIR + "Dark/Low.vstpreset": (sine_file(0.25), SINE_CID, (0.25, OTC)),
}


# A whole file of the gain's class that the test gain refuses: its component chunk is "XXXX" and a
# gain, where the plugin takes OTP1 and a gain (12 bytes) alone. In a root of its own, so the
# lists above stay as they are.
VST3_REFUSED = "p47/vst3_refused/Dawsome/Dawsome Test Gain/Bad.vstpreset"
REFUSED_BY_PLUGIN = vstpreset(GAIN_CID, [(b"Comp", b"XXXX" + struct.pack("<d", 0.25))])


def vst3_state(gain, cont, cid):
    chunks = [(b"Comp", otp(gain))] + ([(b"Cont", cont)] if cont is not None else [])
    data = vstpreset(cid, chunks)
    return base64.b64encode(data).decode("ascii"), len(data)


def vst3_listed(cid, plugin_dir):
    """The files a plugin lists, sorted as rows() sorts (category, name, path, by str.lower())."""
    out = []
    for path, (data, _, _) in VST3_FILES.items():
        root, _, rel = path.partition("/Dawsome/")
        name_dir, _, below = rel.partition("/")
        if name_dir != plugin_dir or not path.lower().endswith(".vstpreset") or len(data) < 48:
            continue
        if data[:4] != b"VST3" or data[8:40].decode("ascii").upper() != cid:
            continue
        folder, _, file = below.rpartition("/")
        out.append({"category": folder, "name": file.rsplit(".", 1)[0], "path": path})
    return sorted(out, key=lambda p: (p["category"].lower(), p["name"].lower(), p["path"]))


def vst3_project(processor, insert=False):
    project = p47_sine()
    sine = {"id": "vst3:" + SINE_CID, "name": "Dawsome Test Sine"}
    project["channels"][0]["processor"] = sine
    project["channels"][0]["name"] = "Dawsome Test Sine"
    if insert:
        project = dict(project, **{k: v for k, v in p47_gain().items() if k == "mixer"})
        project["channels"][0]["insert"] = 1
        project["mixer"]["inserts"][1]["effects"][0]["processor"] = processor
    return project


VST3_GAIN = {"id": "vst3:" + GAIN_CID, "name": "Dawsome Test Gain"}


def vst3():
    files = {}
    for path, (_, cid, outcome) in VST3_FILES.items():
        if cid is None:
            continue
        if isinstance(outcome, str):
            files[path] = {"class": cid, "refused": outcome}
        else:
            state, size = vst3_state(outcome[0], outcome[1], cid)
            files[path] = {"class": cid, "state": state, "bytes": size}
    lists = {}
    for name, cid in [("Dawsome Test Gain", GAIN_CID), ("Dawsome Test Sine", SINE_CID)]:
        shown = vst3_listed(cid, name)
        lists[name] = {"class": cid, "rows": [[p["category"], p["name"]] for p in shown],
                       "text": list_text(shown, footer(len(shown), 0, 0, 0))}
    state_of = lambda rel: files[rel]["state"]
    gain = lambda name: state_of(GAIN_DIR + name)
    case = lambda project, slot, steps, after, **more: dict(
        project=project, slot=slot, steps=steps, before=None, after=after, **more)
    loads = {
        "L7": case("p47_vst3_gain.json", "effect:1", [["", "Half"]], [gain("Half.vstpreset")]),
        "L8": case("p47_vst3_gain.json", "effect:1", [["", "Info"]], [gain("Info.vstpreset")]),
        "L9": case("p47_vst3_gain.json", "effect:1", [["", "Cut"]], [None],
                   notice="Could not load \u201cCut\u201d: " + BROKEN),
        "far": case("p47_vst3_gain.json", "effect:1", [["", "Far"]], [None],
                    notice="Could not load \u201cFar\u201d: " + BROKEN),
        "quiet": case("p47_vst3_gain.json", "effect:1", [["", "Quiet"]], [gain("Quiet.vstpreset")]),
        # The first of the two "Loud/Full" (p47/vst3 sorts before p47/vst3_more), then Half.
        "two": case("p47_vst3_gain.json", "effect:1", [["Loud", "Full"], ["", "Half"]],
                    [gain("Loud/Full.vstpreset"), gain("Half.vstpreset")]),
        "sine": case("p47_vst3_sine.json", "channel:1", [["Dark", "Low"]],
                     [state_of(SINE_DIR + "Dark/Low.vstpreset")]),
        "door_sine": {"project": "p47_vst3_sine.json", "pick": "channel:1:Dark/Low",
                      "state": state_of(SINE_DIR + "Dark/Low.vstpreset"), "frames": BAR_FRAMES,
                      "probes": render_probes(0.25)},
        # The VST3 sine at its own 1.0 through the VST3 gain at 0.5: each probe halved, exactly.
        "door_effect": {"project": "p47_vst3_gain.json", "pick": "effect:1:/Half",
                        "state": gain("Half.vstpreset"), "frames": BAR_FRAMES,
                        "probes": {n: v * 0.5 for n, v in render_probes(1.0).items()}},
        "door_cut": {"project": "p47_vst3_gain.json", "pick": "effect:1:/Cut", "refused": BROKEN},
    }
    gain_rows = vst3_listed(GAIN_CID, "Dawsome Test Gain")
    loud = [p for p in gain_rows if matches(dict(p, creators=[], features=[]), "loud")]
    tail = "marked: %s\nundo: %d\nnotice: %s\n"
    page = {
        # --open-presets effect:1 --load-preset effect:1:/Half on p47_vst3_gain.json.
        "dump_half": lists["Dawsome Test Gain"]["text"] + tail % ("/Half", 1, "none"),
        "dump_loud": (list_text(loud, footer(len(gain_rows), 0, 0, 0, matched=len(loud)))
                      + tail % ("none", 0, "none")),
        # The sine with only p47/vst3_more: none, and its first folder ($ROOT, the test's).
        "dump_none": ("No presets for Dawsome Test Sine.\n"
                      + PUT_HERE % "$ROOT/Dawsome/Dawsome Test Sine" + "\n"
                      + tail % ("none", 0, "none")),
    }
    # The folder-name rule: each of \*?/:<>| is _, and a name of nothing but dots and spaces
    # (none at all included) is _, so a vendor or plugin of ".", ".." or "" never names the
    # folder itself or the one above (Windows drops a name's last dots and spaces, ". ." is ".."
    # there). Other dots and spaces stay, as the SDK keeps them.
    names = [["Dawsome", "Dawsome"], ["Dawsome Test Gain", "Dawsome Test Gain"], ["A/B", "A_B"],
             ["C:D?", "C_D_"], ["x*y", "x_y"], ["<>|\\", "____"],
             ["\u00dcn\u00ef C\u00f4de", "\u00dcn\u00ef C\u00f4de"], ['"q" & co.', '"q" & co.'],
             ["..", "_"], [".", "_"], ["", "_"], [" ", "_"], [". .", "_"], ["... ", "_"],
             [".hidden", ".hidden"], ["Inc.", "Inc."], ["a ..", "a .."]]
    linux = [
        {"home": "/home/u", "program": "/opt/dawsome/bin",
         "folders": ["/home/u/.vst3/presets", "/usr/share/vst3/presets",
                     "/usr/local/share/vst3/presets", "/opt/dawsome/bin/vst3/presets"]},
        {"home": "/home/u/", "program": None,
         "folders": ["/home/u/.vst3/presets", "/usr/share/vst3/presets",
                     "/usr/local/share/vst3/presets"]},
        {"home": "", "program": None,
         "folders": ["/usr/share/vst3/presets", "/usr/local/share/vst3/presets"]},
    ]
    windows = [
        {"env": {"USERPROFILE": "C:\\Users\\u", "APPDATA": "C:\\Users\\u\\AppData\\Roaming",
                 "PROGRAMDATA": "C:\\ProgramData"},
         "program": "C:\\Program Files\\Dawsome",
         "folders": ["C:\\Users\\u\\Documents\\VST3 Presets",
                     "C:\\Users\\u\\AppData\\Roaming\\VST3 Presets",
                     "C:\\ProgramData\\VST3 Presets",
                     "C:\\Program Files\\Dawsome\\VST3 Presets"]},
        {"env": {"USERPROFILE": "D:\\Home\\", "APPDATA": ""}, "program": None,
         "folders": ["D:\\Home\\Documents\\VST3 Presets"]},
        {"env": {}, "program": None, "folders": []},
    ]
    return {"roots": VST3_ROOTS, "files": files, "lists": lists, "loads": loads, "page": page,
            "plugin_refused": {
                "root": VST3_REFUSED.split("/Dawsome/")[0], "name": "Bad",
                "before": gain("Half.vstpreset"),
                "notice": "Could not load \u201cBad\u201d: it refused the state it was given"},
            "put_here": PUT_HERE, "folder_names": names, "linux_folders": linux,
            "windows_folders": windows}


def expected():
    listed, errors, locations = presets_copy()
    walk = fingerprint(PRESET_FILES, ["otp"], MTIME_NS)
    lines = batch_lines(listed)
    result = {"skipped": "$SKIPPED", "failed": len(errors), "errors": errors[:ERRORS_KEPT],
              "locations": locations}
    index = {"version": VERSION, "file": "$PLUGIN", "size": "$SIZE", "mtime": "$MTIME",
             "status": "ok", "reason": None, "skipped": "$SKIPPED", "failed": len(errors),
             "errors": errors[:ERRORS_KEPT], "more": 0,
             "locations": [dict(loc, walk=walk) if loc["kind"] == "file" else loc
                           for loc in locations],
             "presets": listed}

    def numbers(text):
        # The placeholders stand for numbers: no quotes around them.
        for name in ("$SKIPPED", "$SIZE", "$MTIME"):
            text = text.replace('"%s"' % name, name)
        return text

    sine, gain = rows(listed, SINE), rows(listed, GAIN)
    failed = len(errors)
    return {
        "mtime_ns": MTIME_NS,
        "fnv": {s: hex16(s.encode("utf-8")) for s in ["", "a", "/a/b.clap", "µ"]},
        "walk": walk,
        "presets_child": {"lines": lines + [numbers(RESULT_PREFIX + dumps(result))]},
        "index_file": numbers(dumps(index)) + "\n",
        "lists": {
            "sine": list_text(sine, footer(len(sine), 0, failed, 0)),
            "sine_skipped": list_text(sine, footer(len(sine), 0, failed, 1)),
            "gain": list_text(gain, footer(len(gain), 0, failed, 0)),
            "gain_skipped": list_text(gain, footer(len(gain), 0, failed, 1)),
        },
        "json_rows": {"sine": [[p["category"], p["name"]] for p in sine]},
        "staleness": {
            "nothing changed": "current",
            "Basses/Low.otp touched": "stale",
            "Basses/New.otp added": "stale",
            "plugin file's mtime changed": "stale",
            "index of version 2": "ignored",
        },
        "many": many_copy(),
        "stuck": stuck_copy(),
        "shell": shell_cases(),
        "sort": sort_case(),
        "limits": {"walk_entries": WALK_ENTRIES, "walk_time_s": WALK_TIME_S, "too_big": TOO_BIG,
                   "max_folders": MAX_FOLDERS, "only_flag": ONLY_FLAG},
        "flaky": flaky_copy(),
        "loads": loads(),
        "surge": {"folders": SURGE_FOLDERS, "total": sum(SURGE_FOLDERS.values()),
                  "non_ascii": "Leads/µcomputer.fxp", "plugin": "clap:org.surge-synth-team.surge-xt",
                  # Its name as listed: Surge hands it in Latin-1 (0xB5), read as such.
                  "non_ascii_category": "Leads", "non_ascii_name": "µcomputer",
                  "project": "p47_surge.json"},
        "page": page(listed),
        "vst3": vst3(),
    }


def sanity():
    assert fnv1a_64(b"") == 0xCBF29CE484222325
    # FNV-1a 64 of "a", from the algorithm's published test vectors.
    assert fnv1a_64(b"a") == 0xAF63DC4C8601EC8C
    assert len(PRESET_FILES["Pads/Broken.otp"]) == 5
    assert all(len(v) == 12 for k, v in PRESET_FILES.items() if k.endswith(".otp") and "Broken" not in k)
    assert sum(SURGE_FOLDERS.values()) == 637
    assert "µ".casefold() == "μ" and "µ".lower() == "µ"
    assert state(0.5) == "T1RQMQAAAAAAAOA/" and state(1.0) == "T1RQMQAAAAAAAPA/"
    assert b"\xb5computer".decode("latin-1") == "\u00b5computer" == "µcomputer"
    # The design's class id texts, and preset.rs's hand-made 116-byte file of the sine at 0.5.
    assert GAIN_CID == "446177736F6D65546573744761696E31"
    assert SINE_CID == "446177736F6D655465737453696E6531"
    assert base64.b64encode(sine_file(0.5)).decode("ascii") == (
        "VlNUMwEAAAA0NDYxNzc3MzZGNkQ2NTU0NjU3Mzc0NTM2OTZFNjUzMUQAAAAAAAAAT1RQMQAAAAAAAOA/T1RDMQ"
        "AAAABMaXN0AgAAAENvbXAwAAAAAAAAAAwAAAAAAAAAQ29udDwAAAAAAAAACAAAAAAAAAA=")
    assert len(gain_file(0.5)) == 88 and len(gain_file(0.5)[:60]) == 60
    # The walk order the flaky case rests on: the refused file is not first in a full walk,
    # and first of the files it is asked for again.
    walk = walked(PRESET_FILES, ["otp"])
    assert walk.index(FLAKY_FILE) > 0 and sorted([FLAKY_FILE, "Pads/Broken.otp"])[0] == FLAKY_FILE


def files():
    out = {os.path.join("p47", "presets", *rel.split("/")): data for rel, data in PRESET_FILES.items()}
    out.update({os.path.join(*rel.split("/")): data for rel, (data, _, _) in VST3_FILES.items()})
    out[os.path.join(*VST3_REFUSED.split("/"))] = REFUSED_BY_PLUGIN
    projects = [("p47_vst3_sine.json", vst3_project(None)),
                ("p47_vst3_gain.json", vst3_project(VST3_GAIN, insert=True)), ("p47_sine.json", p47_sine()), ("p47_sine_one.json", p47_sine(1.0)),
                ("p47_gain.json", p47_gain()), ("p47_surge.json", p47_surge())]
    for name, project in projects:
        out[name] = (json.dumps(project, separators=(",", ":"), ensure_ascii=False)
                     + "\n").encode("utf-8")
    out["p47_expected.json"] = (json.dumps(expected(), indent=1, ensure_ascii=False, sort_keys=True)
                                + "\n").encode("utf-8")
    return out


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
        if stale: sys.exit("not what gen_p47_expected.py writes: " + ", ".join(stale))
        if args[0] == "--check": return
    elif args: sys.exit(__doc__)
    every = expected()
    print(every["lists"]["sine"], end="")
    print(every["lists"]["gain"], end="")
    print("walk", every["walk"], "many", every["many"]["footer"], "stuck", every["stuck"]["footer"])


if __name__ == "__main__":
    main()
