#!/usr/bin/env bash
# The project's check, run by CI and before every commit: licenses, dependencies, format, lint,
# tests. Exits non-zero on any failure.
# `--quick`: the per-turn tier, which the verify gate runs. It keeps what catches a turn's
# breakage (names, format, clippy, the newest known answers, the engine's, media's and command
# line's tests) and skips the licence and notices checks, the help pictures, cargo deny, the
# fetch and install scripts' tests, the app's and plugin hosts' tests, the install check, and
# most of the older generators. Why: the full check outgrew the gate's time limit (219-234 s
# warm against its 240 s); it stays as it is and runs before every commit.
set -euo pipefail

case "$*" in
    "") quick=false ;;
    --quick) quick=true ;;
    *)
        echo "usage: scripts/check.sh [--quick]" >&2
        exit 2
        ;;
esac

# Test folders go under the target dir, never /tmp, which is often memory (once some 2900
# stale dawsome-* test folders held 14 GB of it), so runs with separate target dirs keep
# apart; folders a day old are removed first. An absolute path: rustc runs in each dependency's
# own folder, where a relative one (CI's, with no CARGO_TARGET_DIR) names no folder at all.
cd -- "$(dirname -- "$(realpath -- "${BASH_SOURCE[0]}")")/.."
export TMPDIR="${TMPDIR:-$(scripts/target-dir.sh)/tmp}"
mkdir -p "$TMPDIR"
find "$TMPDIR" -mindepth 1 -maxdepth 1 -name 'dawsome-*' -mmin +1440 -exec rm -rf {} + 2>/dev/null || true

# Every stage runs through `stage` or `full_only`, so the quick tier can count what it ran and
# what it skipped. Without --quick both simply run the command.
ran=0
skipped=0
stage() {
    ran=$((ran + 1))
    "$@"
}
full_only() {
    if $quick; then
        skipped=$((skipped + 1))
    else
        stage "$@"
    fi
}

# The quick tier's numbered known-answer generators: the three newest, where work is under way,
# and two of the older ones picked by the day of the year, so each older one is checked at least
# once in about two weeks. Picked by sorting, so a new generator joins by itself. Only those
# with a --check mode count (gen_p2 to gen_p10 have none).
picked=()
if $quick; then
    mapfile -t generators < <(grep -l -e '--check' tests/fixtures/gen_p*_expected.py | sort -V)
    if [ "${#generators[@]}" -le 5 ]; then
        picked=("${generators[@]}")
    else
        older=("${generators[@]:0:${#generators[@]}-3}")
        day=$((10#$(date +%j)))
        picked=("${generators[@]: -3}"
            "${older[(2 * day) % ${#older[@]}]}"
            "${older[(2 * day + 1) % ${#older[@]}]}")
    fi
    names=("${picked[@]##*/}")
    echo "check: quick tier; skips the licence and notices checks, the help pictures, cargo deny," \
        "the fetch and install scripts' tests, the app's and plugin hosts' tests, the install check," \
        "and the numbered generators but ${names[*]%_expected.py}"
fi
# A numbered generator's --check; the quick tier runs only the ones picked above.
check_generator() {
    if $quick && [[ " ${picked[*]} " != *" $1 "* ]]; then
        skipped=$((skipped + 1))
    else
        stage scripts/python.sh -I "$1" --check tests/fixtures
    fi
}

stage scripts/lint-names.sh
# licenses/THIRD_PARTY.md and licenses/NOTICE against the crates the programs are built from, on every target.
full_only scripts/license-check.sh
# licenses/NOTICES.txt, the license and notice texts of every crate and C library built in, against what
# scripts/notices.py writes from Cargo.lock and the crates' own files (offline): a changed lock
# needs the file written again.
full_only scripts/python.sh -I scripts/notices.py --check
# The instrument sets the programs ship, at locks/kit.lock's commit (each file against the kit's
# manifest), and licenses/SOUNDS.md against every shipped sound's manifest: all CC0-1.0, each source
# listed.
check_sound_licenses() {
    local kit
    kit="$(scripts/fetch-kit.sh)"
    scripts/license-check.sh --sounds "$kit"
}
full_only check_sound_licenses
# The Windows app's icon is made from the icon's PNGs; a changed PNG needs a new .ico.
stage scripts/python.sh -I scripts/make-ico.py --check
# The starter kit's drums and the electronic instrument sets are what assets/sounds/kit.json
# states: SHA-256, WAV header, frames and peak, and each set's .sfz and set.json as check.py
# writes them. The sounds are committed with their hashes, and check.py checks them.
stage scripts/python.sh -I assets/sounds/check.py --check
# The instrument test sets, their projects and their known answers are what their generator
# writes, byte for byte: the tests read the answers from those files.
check_generator tests/fixtures/gen_p11_expected.py
# The electronic instrument sets' known answers, from the sets as committed.
check_generator tests/fixtures/gen_p12_expected.py
# The sound settings' known answers, their projects and their sounds are what their generator
# writes, byte for byte.
check_generator tests/fixtures/gen_p13_expected.py
# The metronome's known answers and their projects are what their generator writes.
check_generator tests/fixtures/gen_p14_expected.py
# A sound dropped on a channel's header: the documents each drop gives, as their generator
# writes them.
check_generator tests/fixtures/gen_p15_expected.py
# The external input channel's known answers, its projects and its feed file are what their
# generator writes, byte for byte.
check_generator tests/fixtures/gen_p16_expected.py
# Recording v2's known answers (takes of notes in pattern and song mode, audio takes, Capture):
# the projects, MIDI events and the documents each case leaves are what their generator writes.
check_generator tests/fixtures/gen_p17_expected.py
# Interchange export's known answers (the song as MIDI, stems, DAWproject, their reports): the
# projects, the hand-written MIDI bytes and project.xml files are what their generator writes.
check_generator tests/fixtures/gen_p18_expected.py
# MIDI out's known answers (the note on and off bytes an input channel with a MIDI out sends, and
# the output frame of each): the projects and the messages are what their generator writes.
check_generator tests/fixtures/gen_p19_expected.py
# The sustain pedal's, pitch bend's and the mod wheel's known answers: the sine set, the projects,
# the MIDI messages and the renders, takes and MIDI-out messages they give.
check_generator tests/fixtures/gen_p22_expected.py
# Input latency compensation's known answers: the click burst, the input feeds the measurement
# finds it in, and the documents a take of the line in leaves once a latency is kept.
check_generator tests/fixtures/gen_p23_expected.py
# The master limiter's known answers (and the two loop fixes found beside it): the sounds, sets and
# projects, and the renders the Limiter gives, frame by frame, as its generator writes them.
check_generator tests/fixtures/gen_p24_expected.py
# The sampler's interpolation and the export's dither: the sounds, sets and projects, the frames
# the 4-point Hermite read gives, and the 16-bit values the dither writes, as their generator
# writes them.
check_generator tests/fixtures/gen_p25_expected.py
# Cut itself: the sine and its sets, the projects and MIDI messages, and the renders a note's cut
# of the notes before it gives (pattern notes, live notes, under the pedal), as their generator
# writes them.
check_generator tests/fixtures/gen_p26_expected.py
# The VST3 host's known answers: the test plugins' projects, a catalogue of both formats, and the
# renders, presets, scan records and latency the VST3 test plugins' formulas give.
check_generator tests/fixtures/gen_p27_expected.py
# VST3 in the app: the one list over both formats and its twin rule, the dumps and Library rows
# of the test plugins, the scan child's output, pitch bend and the mod wheel through a plugin's
# MIDI mapping, stepped and mapped parameters, restarts and the latency texts.
check_generator tests/fixtures/gen_p28_expected.py
# VST3 plugin windows: the editor's calls the host makes in each case (opening, a plugin's and a
# user's resize, the frame's run loop, focus, the ways a window closes), the XEmbed messages and
# the X11 requests every plugin window opens with, and the View class's project and render.
check_generator tests/fixtures/gen_p29_expected.py
# A sound's edit list (the sample editor's crop, delete, silence, fades, gain, normalize and
# reverse): the sounds and projects, the frames each list gives, the renders, the clips' moved
# offsets, every op's undo step and the zero-crossing search, as their generator writes them.
check_generator tests/fixtures/gen_p30_expected.py
# Swing: the sounds and projects, the renders a pattern's swing gives (the second 16th of each
# pair late, the note's end with it, a swung note passing a hand-placed one, a song clip's
# window on the swung ticks), as their generator writes them.
check_generator tests/fixtures/gen_p31_expected.py
# The native effects (filter, distortion, gate, stereo width, chorus, flanger, phaser): the input
# sounds and projects, each effect's parameters, and the renders their formulas give.
check_generator tests/fixtures/gen_p32_expected.py
# Dawsome Synth: its projects and MIDI messages, its 37 parameters, and the renders its
# formulas give (the voice pool, oscillator 1's sine, the amp envelope, the pedal and the bend).
check_generator tests/fixtures/gen_p33_expected.py
# Time signatures other than 4/4: the beat and the bar each makes, the metronome's and the
# count-in's clicks, the render lengths, the project file, the edit's growth, the MIDI and
# DAWproject files, a plugin's bar, the position readout and the step grid, as their generator
# writes them.
check_generator tests/fixtures/gen_p34_expected.py
# Time signatures per pattern and along the song: a pattern's own signature (its renders, MIDI
# file, edit, step grid, and the metronome, count-in, readout and plugin bar while it plays
# alone) and the song's meter map (its bars, readouts, snaps, metronome, count-ins, plugin bars,
# MIDI and DAWproject files, --bars, the stems' end, the change edits and their settle rule), as
# their generator writes them.
check_generator tests/fixtures/gen_p35_expected.py
# Jam: the requests, projects and sets, and the pattern each request writes (the PRNG, every
# genre's table, the draw order, the harmony), as their generator writes them.
check_generator tests/fixtures/gen_p36_expected.py
# Slip and split: the sounds, the projects before and after each split, the documents each slip
# leaves and the renders a split must not change, as their generator writes them.
check_generator tests/fixtures/gen_p37_expected.py
# An audio clip's fades and edge declick: the sounds, the projects, the renders, the version-12
# document, the fade edit's clamp and undo bytes and a faded clip's split.
check_generator tests/fixtures/gen_p38_expected.py
# Warp markers and transients: the map's table, the sounds, the projects, the resampled renders
# through the markers, the version-13 document and the broken ones, every marker edit's document
# and undo bytes, the refused edits and the onsets each sound holds.
check_generator tests/fixtures/gen_p39_expected.py
# The loudness measurer: the EBU Tech 3341 and 3342 cases and those beyond them (silence, a
# full-scale square, tones under the gate, shorter than a block or a record, 44.1 kHz, left and
# right apart), each signal's description, the documents' expected readings and tolerances, the
# script's own readings by the same text (about 20 s), and the input-channel projects the
# command line renders them through.
check_generator tests/fixtures/gen_p40_expected.py
# Slice markers and Chop at the snap: each op's carry of the markers and the revert's, the marker
# edits and their refusals, the lists no sound holds, a list of markers alone, and the chops (the
# meter map's lines, the pieces' offsets, fades and warp markers, the caps) with the projects the
# command line renders before and after them.
check_generator tests/fixtures/gen_p41_expected.py
# Find hits: the sensitivity's rise, each sound's hits (frames and strengths) and slice markers at
# 0, 25, 50, 75 and 100 (gen_p39's onsets at 50), the found rule (the merge, the hand's reach, the
# cap), the documents, each edit's and op's carry and undo bytes, the broken files, the drums'
# pictures' projects and Find hits then Split at markers.
check_generator tests/fixtures/gen_p42_expected.py
# Keyed slices: the staircase sound, each slice's zone (its frames, its fade out over the last
# 2 ms or the whole of a shorter slice), the renders of each key alone, a choke, Play to end, a
# moved marker, a crop in front, found markers and a short slice, Slice to keys' documents
# before and after and its refusals, and the version-14 file's broken values and refusals.
check_generator tests/fixtures/gen_p43_expected.py
# Tempo detection: the ten cases' sounds (built from + - * / and a seeded generator, 16-bit),
# each one's reading (milli-BPM, level, source, ticks) by the rule restated after gen_p39's
# onsets, held within its tolerance of the tempo it was built at, and the documents Fit to song
# and Use as song tempo leave on p44_clip_*.json.
check_generator tests/fixtures/gen_p44_expected.py
# Compressed sounds: FLAC sources (16- and 24-bit, mono and stereo, 44.1 and 48 kHz) and a
# lossy source, the FLAC, Vorbis and MP3 files encoded from them once (held to their SHA-256),
# each FLAC's values, the untrimmed Vorbis and MP3 lengths read from the files' own structure,
# the lossy tolerance and the projects that play each file and its source.
check_generator tests/fixtures/gen_p45_expected.py
# The piano roll's Chord helper: each case's project before, selection, scale and form, the
# document after and the inverse edit, the roots left outside the key, the table of every stack
# on every degree of every scale the roll offers, a 4-note chord's inversions, the folds past
# 127 and the cap of 20,000 notes, worked out from interval tables written in the generator.
check_generator tests/fixtures/gen_p46_expected.py
# The plugin preset index: the test provider's preset files and the preset child's exact lines
# for them, the index file's bytes, its name and walk fingerprint (FNV-1a 64), the lists
# `dawsome presets` prints (sorted by lowercase, never by case folding), the cap of 20,000, a
# provider that hangs, the shell children's limits and Surge XT's factory patches per folder.
check_generator tests/fixtures/gen_p47_expected.py
# The piano roll's player: the sounds, projects and their references (every other channel muted)
# a channel's render alone must equal byte for byte, the frames worked out by hand, and the
# lengths of a pass played once and of two passes looped.
stage scripts/python.sh -I tests/fixtures/gen_roll_player.py --check tests/fixtures
# The UI's bundled font (crates/app/assets/fonts): each file against fonts.lock's size, SHA-256
# and version string, and the widths the app's tests hold it to ("Notes" at 12 px, the readouts')
# as worked out from the font's own tables.
stage scripts/python.sh -I tests/fixtures/gen_u1_expected.py --check tests/fixtures
# The type scale: every text size comes from crates/app/src/ui/fonts.rs's `size` (TINY, DENSE,
# LABEL, BODY, PANEL_TITLE, TITLE, and OCTAVE_NAME, the typing keyboard's octave alone). A literal size (`.size(12)`, `.text_size(12)`, a canvas text's
# `size: 12.0.into()`) or a text-size constant of a file's own (`const NAME_SIZE: f32 = ...`)
# anywhere else fails; the *_SIZE constants named here size a control, not text. Why: about ten
# sizes a pixel apart read as noise, and a size of a file's own drifts off the scale unseen.
check_type_scale() {
    local type_scale
    type_scale="$(grep -rnE '\.(text_)?size\([0-9]|size: *\(?[0-9.]+\)?\.into\(\)|const [A-Z_]*_SIZE: f32 = ' \
        crates/app/src --include='*.rs' |
        grep -v '^crates/app/src/ui/fonts\.rs:' |
        grep -vE 'const (CONTROL|KNOB|PAN|SEND|REMOVE|TICK)_SIZE: f32 = ' || true)"
    if [ -n "$type_scale" ]; then
        echo "check: text sizes outside the type scale (crates/app/src/ui/fonts.rs's size):" >&2
        echo "$type_scale" >&2
        exit 1
    fi
}
stage check_type_scale
# The colour themes: each theme's contrast, rule by rule, from the design's colours and the WCAG
# formula; the app's palettes are held to its colours and ratios.
stage scripts/python.sh -I tests/fixtures/gen_ui_contrast.py --check tests/fixtures
# The accent of the user's own: HSV and RGB, the colour wheel's geometry, the contrast note's
# threshold and the slider fill's law, from their formulas; the app's wheel and palette are held
# to them.
stage scripts/python.sh -I tests/fixtures/gen_accent_expected.py --check tests/fixtures
# The Help window's pictures against what they are made from (scripts/help-shots.sh remakes them).
full_only scripts/python.sh -I scripts/help_shots.py check
# The DAWproject schema checker finds the faults planted in its own documents, and the known
# answers' project.xml files follow the published schema (tests/fixtures/dawproject/); xmllint,
# when installed, validates them too, as a second, independent reader of the schema.
stage scripts/python.sh -I -B tests/scripts/dawproject_check.py --self-test
stage scripts/python.sh -I -B tests/scripts/dawproject_check.py tests/fixtures/p18_daw_*.project.xml tests/fixtures/p34_daw_*.project.xml tests/fixtures/p35_meter.project.xml
if command -v xmllint >/dev/null; then
    stage xmllint --noout --schema tests/fixtures/dawproject/Project.xsd tests/fixtures/p18_daw_*.project.xml tests/fixtures/p34_daw_*.project.xml tests/fixtures/p35_meter.project.xml
else
    echo "xmllint not installed: second schema validation skipped"
fi
# The layout bounds check (scripts/ui-check.sh runs it on the app's dumps at four zooms) finds the
# overlap and the cut label planted in a dump of its own, each named, and passes the clean one.
stage scripts/python.sh -I -B tests/scripts/layout_bounds.py --self-test
# The check that the toolbar's time signature stands right of the tempo in a layout dump
# (scripts/ui-check.sh runs it on the zoom's dumps and on F1 in 6/8) finds its planted faults.
stage scripts/python.sh -I -B tests/scripts/signature_readout.py --self-test
# The list of skipped tests after the full tier's tests (below) fails a skip whose plugin is
# fetched and passes the rest, on lines of its own.
stage scripts/python.sh -I -B tests/scripts/skipped_tests.py --self-test
# The fetch of the instrument sets lands the kit at its commit, and fetches a kit folder whose .git
# is no repository again without touching the repository around it (repositories of its own).
full_only scripts/python.sh -I -B tests/scripts/fetch_kit_test.py
# The fetch of the bundled plugin keeps only the files locks/surge.lock pins and takes only the plugin
# and its factory data, from archives of the tests' own (no network).
full_only scripts/python.sh -I -B tests/scripts/fetch_surge_test.py
# The fetch of the real VST3 plugins the VST3 host's tests load (test inputs, never shipped) keeps
# only what locks/vst3-test.lock pins and takes only the plugins named, from archives of its own.
full_only scripts/python.sh -I -B tests/scripts/fetch_vst3_test_plugins_test.py
# The install touches only the files its manifest names, and a refused plugin fails it: stand-in
# programs and plugin installed into temporary prefixes under the target dir.
full_only scripts/python.sh -I -B tests/scripts/install_test.py
# The memory cap starts one scope, never a scope inside a scope (a stand-in systemd-run).
stage scripts/python.sh -I -B tests/scripts/capped_test.py
# The measurement marks a run whose window updated far off its scenario's rate, for
# scripts/measure.sh to run it again (made-up runs, no app started).
stage scripts/python.sh -I -B tests/scripts/measure_test.py
# The plugin host's tests load Dawsome's own test plugins from the target dir.
stage scripts/build-test-plugins.sh
# The test plugins are the host's oracles, so they must be valid CLAP plugins themselves.
if command -v clap-validator >/dev/null; then
    target_dir="$(scripts/target-dir.sh)"
    stage clap-validator validate --only-failed "$target_dir/test-plugins/dawsome_test_plugin.clap"
else
    echo "clap-validator not installed: test plugin validation skipped"
fi
# The dependency graph of both release targets (deny.toml): licenses, advisories, sources.
# Offline, the advisory database last fetched is used. Errors only: the warnings (duplicate
# versions inside the dependencies' own trees, the LAME crates' deprecated license identifier)
# fail nothing, and `cargo deny check` lists them.
audit_dependencies() {
    if cargo deny --version >/dev/null 2>&1; then
        cargo deny fetch db >/dev/null 2>&1 ||
            echo "cargo-deny: the advisory database was not refreshed; checking against the last copy"
        cargo deny --offline --log-level error check
    else
        echo "cargo-deny not installed: dependency audit skipped"
    fi
}
full_only audit_dependencies
stage cargo fmt --all -- --check
# Both run inside a memory-capped cgroup when systemd offers one (scripts/capped.sh): a runaway
# test can then only kill itself, not the editor session that started the check.
stage scripts/capped.sh -- cargo clippy --workspace --all-targets -q -- -D warnings
if $quick; then
    # The engine's, media's and command line's tests: the known-answer renders through the real
    # program. The app's and the plugin hosts' tests wait for the full check.
    stage scripts/capped.sh -- cargo test -q -p dawsome-engine -p dawsome-media -p dawsome
else
    # A test that cannot run here (a plugin not fetched, no ALSA sequencer, root) appends its
    # line to this file (tests/support/test_plugins.rs's `skipped`), listed after the tests.
    skipped_tests="$(scripts/target-dir.sh)/skipped-tests.txt"
    rm -f -- "$skipped_tests"
    # What a skipping test may lack that is on disk, taken BEFORE the tests and by looking only
    # (skipped_tests.py --there: each folder holding the file the tests look for, by the pairs
    # tests/support/test_plugins.rs's `fetched` is called with). Why not the fetch scripts'
    # --if-fetched: it makes a folder from cached downloads, so asked after the tests it found a
    # folder the tests had not seen (CI: Surge's VST3 folder, made by the check itself).
    skip_needs_text="$(scripts/python.sh -I -B tests/scripts/skipped_tests.py --there "$(scripts/target-dir.sh)")"
    skip_needs=()
    if [ -n "$skip_needs_text" ]; then
        mapfile -t skip_needs <<<"$skip_needs_text"
    fi
    DAWSOME_SKIPPED_TESTS="$skipped_tests" stage scripts/capped.sh -- cargo test --workspace -q
fi
# The tests that skipped, each named with what it lacked; one that skipped while what it needs
# was on disk when the tests started fails (the snapshot above). A clone with nothing fetched
# lists its skips and passes. Why: cargo shows no passing test's output, so a plugin lookup that
# broke would skip every test of that plugin and pass unseen.
check_skipped_tests() {
    scripts/python.sh -I -B tests/scripts/skipped_tests.py "$skipped_tests" "${skip_needs[@]}"
}
full_only check_skipped_tests
# `dawsome render --report` (the program the tests just built) against the generator's own
# reading of each file it wrote: F1, and a chord the master's Limiter holds at its ceiling.
stage scripts/python.sh -I -B tests/scripts/loudness_report_test.py "$(scripts/target-dir.sh)/debug/dawsome"
# Tempo detection's field set (gen_p44_field.py: 70 sounds and 18 jittered 3-minute click files
# built apart from gen_p44_expected.py's cases, made one at a time in a temporary folder) through
# the debug binary at a song of 120: no reading sure and wrong, none sure at a third. Not held
# out: the rule was fixed against it. Full tier only: about 2 minutes.
full_only scripts/python.sh -I -B tests/fixtures/gen_p44_field.py --check "$(scripts/target-dir.sh)/debug/dawsome"
# The install, headless: the programs the tests just built and the instrument sets installed into
# a temporary prefix, the installed app's listing against what ships, the bundled plugin found
# and scanned when scripts/fetch-surge.sh has fetched it, then the uninstall.
full_only scripts/install-check.sh
if $quick; then
    echo "quick check passed: $ran of $((ran + skipped)) stages run; run scripts/check.sh for all"
fi
