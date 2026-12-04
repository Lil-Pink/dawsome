#!/usr/bin/env bash
# The parameter window's Presets page, through the window's own door (--open-presets,
# --load-preset, --preset-filter, --dump-presets), shot alone (--screenshot-window params) into
# OUT_DIR. On the test plugin's presets copy (crates/test-plugin/src/presets.rs) with
# p47_sine.json: Basses/Low loaded, marked, one undo step; "mess" and "zzz" filtered; Later
# loaded while stopped and silent (no step, the "has not loaded yet" notice); each page dump the
# one gen_p47_expected.py writes (p47_expected.json "page"). The marked page's layout dumped and
# checked by tests/scripts/layout_bounds.py in Graphite at the window's first size, at its least
# (420 x 240, from a settings file of the run's own) and at 200 %, and the same byte for byte in
# Slate. A plugin with no presets says so. The VST3 test gain's .vstpreset files from gen_p47's
# folders (--vst3-preset-path, never the standard ones) on p47_vst3_gain.json: Half loaded and
# marked (page_vst3), "loud" typed and its count (page_filter_count), and the VST3 sine with
# only the second folder: none, and where they go (page_vst3_none). Surge XT, when fetched: its list with
# Leads/µcomputer loaded, and filtered by "pad". Every run has a temp HOME, XDG_* and DAWSOME_*
# folders, --cache, --cache-dir and --plugin-path; its windows the class dawsome-test.
# Usage: tests/scripts/presets_page.sh OUT_DIR (scripts/ui-check.sh runs it as its stage 18b)
set -euo pipefail
out=${1:?usage: presets_page.sh OUT_DIR}
mkdir -p "$out"
cd "$(dirname "$0")/../.."
target_dir=${CARGO_TARGET_DIR:-$PWD/target}
# Under the target dir: /tmp is RAM on some machines (scripts/check.sh sets TMPDIR likewise).
mkdir -p "$target_dir/tmp"
work=$(mktemp -d "${TMPDIR:-$target_dir/tmp}/dawsome-presets-page.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
cargo build -q -p dawsome-app -p dawsome
app="$target_dir/debug/dawsome-app"
plugins="$work/plugins"
mkdir -p "$plugins"
cp "$target_dir/test-plugins/dawsome_test_plugin.clap" "$plugins/dawsome_test_presets.clap"
cp -r tests/fixtures/p47/presets "$plugins/dawsome_test_presets"
plain="$work/plain"
mkdir -p "$plain"
cp "$target_dir/test-plugins/dawsome_test_plugin.clap" "$plain/"
vst3="$work/vst3"
mkdir -p "$vst3"
cp -r "$target_dir/test-plugins-vst3/Dawsome Test VST3.vst3" "$vst3/"

# Each plugin folder's catalogue, scanned before the windows open (a window's own scan comes
# after its first frames, its plugins missing until then).
for dir in "$plugins" "$plain" "$vst3"; do
    "$target_dir/debug/dawsome" scan --plugin-path "$dir" --cache "$dir.catalogue.json" >/dev/null
done

# run NAME PROJECT PLUGIN_DIR SHOT_AFTER_MS [ARGS...]: one window run, its folders under $work/NAME.
run() {
    local name=$1 project=$2 plugin_dir=$3 after=$4
    shift 4
    local home="$work/$name/home"
    mkdir -p "$home"
    if [ -n "${PARAMS_PLACE:-}" ]; then
        # The settings file: $DAWSOME_CONFIG_HOME/dawsome/settings.json.
        mkdir -p "$work/$name/config/dawsome"
        printf '{"params_window":%s}\n' "$PARAMS_PLACE" >"$work/$name/config/dawsome/settings.json"
    fi
    env HOME="$home" XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" \
        XDG_CACHE_HOME="$home/cache" DAWSOME_CACHE_HOME="$work/$name/cache" \
        DAWSOME_CONFIG_HOME="$work/$name/config" DAWSOME_DATA_HOME="$work/$name/data" \
        DAWSOME_APP_ID=dawsome-test \
        "$app" --load "tests/fixtures/$project" --plugin-path "$plugin_dir" \
        --cache "$plugin_dir.catalogue.json" --cache-dir "$work/$name/cache-dir" \
        --null-output --midi-ports none --screenshot-window params \
        --screenshot "$out/$name.png" --screenshot-after "$after" \
        --quit-after $((after + 1500)) --dump-presets "$work/$name.txt" "$@" >/dev/null 2>&1
}

# same NAME KEY: the page dump NAME wrote is p47_expected.json's page[KEY].
same() {
    python3 -I - "$work/$1.txt" "$2" <<'PY'
import json, sys
want = json.load(open("tests/fixtures/p47_expected.json", encoding="utf-8"))["page"][sys.argv[2]]
got = open(sys.argv[1], encoding="utf-8").read()
if got != want:
    sys.exit(f"presets page: {sys.argv[1]} is\n{got}\nnot\n{want}")
PY
}

low=(--open-presets channel:1 --load-preset channel:1:Basses/Low)
run page_test_marked p47_sine.json "$plugins" 2500 --theme graphite "${low[@]}" \
    --dump-layout "$work/marked-graphite.json"
same page_test_marked dump_low
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$work/marked-graphite.json"
run marked_slate p47_sine.json "$plugins" 2500 --theme slate "${low[@]}" \
    --dump-layout "$work/marked-slate.json"
cmp "$work/marked-graphite.json" "$work/marked-slate.json"
PARAMS_PLACE='{"width":420,"height":240}' run page_least p47_sine.json "$plugins" 2500 \
    --theme graphite "${low[@]}" --dump-layout "$work/least.json"
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$work/least.json"
# The window the least-size dump was taken in: the settings file's 420 x 240, which is
# param_window::WINDOW_MIN, in the logical pixels the dump writes ("window",
# crates/app/src/app/layout_dump.rs).
python3 -I - "$work/least.json" <<'PY'
import json, sys
window = json.load(open(sys.argv[1], encoding="utf-8")).get("window")
if window != {"width": 420, "height": 240}:
    sys.exit(f"presets page: the least-size dump's window is {window}, not 420 x 240")
PY
run page_zoom200 p47_sine.json "$plugins" 2500 --theme graphite --zoom 200 "${low[@]}" \
    --dump-layout "$work/zoom200.json"
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$work/zoom200.json"
run page_test_mess p47_sine.json "$plugins" 2500 "${low[@]}" --preset-filter mess
same page_test_mess dump_mess
run page_test_zzz p47_sine.json "$plugins" 2500 --open-presets channel:1 --preset-filter zzz
same page_test_zzz dump_zzz
run page_test_later p47_sine.json "$plugins" 2500 --open-presets channel:1 \
    --load-preset channel:1:Built-in/Later
same page_test_later dump_later
run page_none p47_sine.json "$plain" 2500 --open-presets channel:1
head -n 1 "$work/page_none.txt" | grep -Fx "No presets for Dawsome Test Sine." >/dev/null

# same_vst3 NAME KEY [ROOT]: as `same`, against p47_expected.json's vst3.page[KEY], $ROOT
# standing for ROOT.
same_vst3() {
    python3 -I - "$work/$1.txt" "$2" "${3:-}" <<'PY'
import json, sys
answers = json.load(open("tests/fixtures/p47_expected.json", encoding="utf-8"))
want = answers["vst3"]["page"][sys.argv[2]].replace("$ROOT", sys.argv[3])
got = open(sys.argv[1], encoding="utf-8").read()
if got != want:
    sys.exit(f"presets page: {sys.argv[1]} is\n{got}\nnot\n{want}")
PY
}
roots=(--vst3-preset-path "$PWD/tests/fixtures/p47/vst3"
       --vst3-preset-path "$PWD/tests/fixtures/p47/vst3_more")
half=(--open-presets effect:1 --load-preset effect:1:/Half)
run page_vst3 p47_vst3_gain.json "$vst3" 2500 --theme graphite "${roots[@]}" "${half[@]}" \
    --dump-layout "$work/vst3.json"
same_vst3 page_vst3 dump_half
scripts/python.sh -I -B tests/scripts/layout_bounds.py "$work/vst3.json"
run page_filter_count p47_vst3_gain.json "$vst3" 2500 "${roots[@]}" --open-presets effect:1 \
    --preset-filter loud
same_vst3 page_filter_count dump_loud
run page_vst3_none p47_vst3_sine.json "$vst3" 2500 \
    --vst3-preset-path "$PWD/tests/fixtures/p47/vst3_more" --open-presets channel:1
same_vst3 page_vst3_none dump_none "$PWD/tests/fixtures/p47/vst3_more"

surge="$target_dir/surge/linux-x86_64"
if [ -f "$surge/Surge XT.clap" ]; then
    # A copy, so its catalogue sits beside it inside the run's own folder.
    surge="$work/surge"
    mkdir -p "$surge"
    cp -r "$target_dir/surge/linux-x86_64/." "$surge/"
    "$target_dir/debug/dawsome" scan --plugin-path "$surge" --cache "$surge.catalogue.json" \
        >/dev/null
    run page_surge p47_surge.json "$surge" 5000 --open-presets channel:1 \
        --load-preset "channel:1:Leads/µcomputer" --dump-layout "$work/surge.json"
    grep -Fx "marked: Leads/µcomputer" "$work/page_surge.txt" >/dev/null
    grep -Fx "undo: 1" "$work/page_surge.txt" >/dev/null
    scripts/python.sh -I -B tests/scripts/layout_bounds.py "$work/surge.json"
    run page_surge_filter p47_surge.json "$surge" 5000 --open-presets channel:1 \
        --preset-filter pad
    grep -Fx "Pads" "$work/page_surge_filter.txt" >/dev/null
else
    echo "presets page: Surge XT is not fetched (scripts/fetch-surge.sh): its pages are skipped"
fi
for name in "$work"/*.txt; do cp "$name" "$out/"; done
echo "presets page: pictures and page dumps in $out"
