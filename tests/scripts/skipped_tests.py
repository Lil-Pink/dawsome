#!/usr/bin/env python3
"""The tests that skipped in scripts/check.sh's full tier, listed, and the ones that should not have.

Usage: skipped_tests.py --there TARGET
       skipped_tests.py FILE [NEED...]
       skipped_tests.py --self-test

--there prints, one a line, the needs a skipping test may lack that are on disk now: each folder
of FETCHED under the target dir TARGET that holds the file the tests look for in it
(`surge/linux-x86_64`, `vst3-test/dexed`), and each path of INSTALLED that holds its file
(`/usr/lib/vst3/lsp-plugins.vst3`). It only looks: nothing is made, fetched or extracted.
scripts/check.sh takes it BEFORE the tests run and hands it to the check after them.

FILE holds one line per test that could not run, `SKIPPED <test> [<need>]: <reason>`, as
tests/support/test_plugins.rs's `skipped` appends them (no file: none skipped). Each NEED is
one --there printed. Prints how many tests skipped and each line; exits 1 when a test skipped
for a need that is on disk, or a line is not of that shape. A need no NEED names (nothing
fetched, no ALSA sequencer, root) is listed and passes. --self-test runs the check on lines of
its own with those faults planted, and --there on target dirs of its own.

Why: cargo shows no passing test's output, so a test that skips passes unseen, and so would
every one of them; a plugin that is fetched while its tests skip is a broken lookup. Why the
snapshot before the tests, by looking only: the fetch scripts' --if-fetched make a folder from
the downloads when they are there (CI caches Surge's downloads but fetches only its CLAP
folder), so asked after the tests they answered another question than the tests had: the
VST3 folder was made by the check itself and the tests' correct skips failed it (2026-11-30).
"""

import os
import re
import sys
import tempfile

LINE = re.compile(r"SKIPPED (\S+) \[([^\]]+)\]: (.+)")

# What each fetched need's tests look for: the folder under the target dir, and the file in it
# whose presence they take as "fetched", the pairs their calls of tests/support/test_plugins.rs's
# `fetched(folder, file)` name (crates/cli/tests/vst3_real_plugins.rs, crates/host-vst3/tests/
# real_plugins.rs and real_windows.rs, crates/host-clap/tests/real_windows.rs; for
# surge/linux-x86_64 also crates/app/src/app/export.rs's `surge_xt`; for kit, the instrument sets,
# crates/app/src/jam_sounds.rs). A test that looks for
# another file, or a new fetched plugin, changes both.
FETCHED = {
    "surge/linux-x86_64": "Surge XT.clap",
    "surge/linux-x86_64-vst3": "Surge XT.vst3/Contents/x86_64-linux/Surge XT.so",
    "vst3-test/dexed": "Dexed.vst3/Contents/x86_64-linux/Dexed.so",
    "vst3-test/js80p": "js80p.vst3/Contents/x86_64-linux/js80p.so",
    "vst3-test/dpf": "3BandEQ.vst3/Contents/x86_64-linux/3BandEQ.so",
    "kit": "MANIFEST.json",
}
# The system's plugins the tests look for, by the same rule (crates/cli/tests/
# vst3_real_plugins.rs and crates/host-vst3/tests/real_windows.rs look in /usr/lib/vst3).
INSTALLED = {
    "/usr/lib/vst3/lsp-plugins.vst3": "Contents/x86_64-linux/lsp-plugins.so",
}


def there(target, installed=INSTALLED):
    """The needs on disk now, as the tests decide it: a folder holding its file. Looks only."""
    found = [folder for folder, file in FETCHED.items()
             if os.path.isfile(os.path.join(target, folder, file))]
    found += [path for path, file in installed.items() if os.path.isfile(os.path.join(path, file))]
    return found


def faults(lines, needs):
    out = []
    for line in lines:
        match = LINE.fullmatch(line)
        if not match:
            out.append(f"not a skip line: {line!r}")
        elif match.group(2) in needs:
            out.append(f"{match.group(1)} skipped, but {match.group(2)} is there")
    return out


def check(path, needs, out=sys.stdout, err=sys.stderr):
    try:
        with open(path, encoding="utf-8") as f:
            lines = sorted(line for line in f.read().split("\n") if line)
    except FileNotFoundError:
        lines = []
    there = ", ".join(sorted(needs)) or "none"
    # One line per need a test lacked: a test of two plugins can skip twice.
    print(f"check: {len(lines)} test skips (fetched or installed for them: {there})", file=out)
    for line in lines:
        print(f"  {line}", file=out)
    found = faults(lines, set(needs))
    out.flush()
    for fault in found:
        print(f"check: {fault}", file=err)
    return 1 if found else 0


def self_test():
    clean = [
        "SKIPPED surge_xt_state_round_trips [surge/linux-x86_64-vst3]: Surge XT's VST3 is not fetched",
        "SKIPPED a_failed_copy_leaves_no_folder_behind [non-root]: this user reads it (root?)",
    ]
    cases = [
        # (lines, needs on disk, faults wanted)
        (None, [], 0),
        (clean, [], 0),
        (clean, ["surge/linux-x86_64", "vst3-test/dexed"], 0),
        (clean, ["surge/linux-x86_64-vst3"], 1),
        (clean + ["skipped: the old shape"], [], 1),
        (clean + ["SKIPPED no_need: a reason"], [], 1),
    ]
    with tempfile.TemporaryDirectory(prefix="dawsome-skipped-") as tmp:
        for number, (lines, needs, want) in enumerate(cases):
            path = os.path.join(tmp, f"{number}.txt")
            if lines is not None:
                with open(path, "w", encoding="utf-8") as f:
                    f.write("".join(line + "\n" for line in lines))
            with open(os.devnull, "w") as quiet:
                status = check(path, needs, out=quiet, err=quiet)
            got = len(faults(lines or [], set(needs)))
            if (status, got) != (1 if want else 0, want):
                print(f"skipped_tests self-test: case {number}: status {status}, {got} faults, "
                      f"wanted {want}", file=sys.stderr)
                return 1
        if there_faults(tmp):
            return 1
    print(f"skipped_tests self-test: {len(cases)} cases and --there's target dirs pass")
    return 0


def listing(top):
    return sorted(os.path.relpath(os.path.join(here, name), top)
                  for here, folders, files in os.walk(top) for name in folders + files)


def there_faults(tmp):
    """--there on target dirs of its own. The public CI's state first: Surge's downloads there,
    its CLAP folder fetched, no VST3 folder, so the VST3 tests skip: the check passes, and
    nothing is made under the target dir."""
    target = os.path.join(tmp, "target")
    for name in ("surge-xt-linux-1.3.4-pluginsonly.tar.gz",
                 "surge-xt-portable-content-1.3.4.tar.gz"):
        os.makedirs(os.path.join(target, "surge", "downloads", name))
        open(os.path.join(target, "surge", "downloads", name, name), "wb").close()
    clap = os.path.join(target, "surge", "linux-x86_64")
    os.makedirs(clap)
    open(os.path.join(clap, FETCHED["surge/linux-x86_64"]), "wb").close()
    # A VST3 test plugin's folder made without its binary: not fetched, as the tests see it.
    os.makedirs(os.path.join(target, "vst3-test", "dexed", "Dexed.vst3"))
    ci_lines = os.path.join(tmp, "ci.txt")
    with open(ci_lines, "w", encoding="utf-8") as f:
        f.write("SKIPPED surge_xt_is_listed_and_one_c4_bar_sounds [surge/linux-x86_64-vst3]: "
                "Surge XT's VST3 is not fetched\n"
                "SKIPPED dexed_renders [vst3-test/dexed]: dexed is not fetched\n")
    before = listing(target)
    needs = there(target, installed={})
    with open(os.devnull, "w") as quiet:
        status = check(ci_lines, needs, out=quiet, err=quiet)
    if (needs, status, listing(target)) != (["surge/linux-x86_64"], 0, before):
        print(f"skipped_tests self-test: the CI state: needs {needs}, status {status}, "
              f"{len(listing(target)) - len(before)} entries made", file=sys.stderr)
        return 1
    # The VST3 folder fetched (its binary there): the same skip now fails.
    binary = os.path.join(target, "surge", "linux-x86_64-vst3", FETCHED["surge/linux-x86_64-vst3"])
    os.makedirs(os.path.dirname(binary))
    open(binary, "wb").close()
    needs = there(target, installed={})
    with open(os.devnull, "w") as quiet:
        status = check(ci_lines, needs, out=quiet, err=quiet)
    if (sorted(needs), status) != (["surge/linux-x86_64", "surge/linux-x86_64-vst3"], 1):
        print(f"skipped_tests self-test: the VST3 folder fetched: needs {needs}, status {status}",
              file=sys.stderr)
        return 1
    # A system path counts only while it holds its file.
    system = os.path.join(tmp, "lsp-plugins.vst3")
    os.makedirs(os.path.join(system, "Contents"))
    if there(os.path.join(tmp, "none"), installed={system: "Contents/lsp-plugins.so"}):
        print("skipped_tests self-test: an installed path without its file counted", file=sys.stderr)
        return 1
    open(os.path.join(system, "Contents", "lsp-plugins.so"), "wb").close()
    if there(os.path.join(tmp, "none"), installed={system: "Contents/lsp-plugins.so"}) != [system]:
        print("skipped_tests self-test: an installed path with its file missed", file=sys.stderr)
        return 1
    return 0


def main(args):
    if args == ["--self-test"]:
        return self_test()
    if len(args) == 2 and args[0] == "--there":
        for need in there(args[1]):
            print(need)
        return 0
    if not args or args[0].startswith("-"):
        print(__doc__, file=sys.stderr)
        return 2
    return check(args[0], args[1:])


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
