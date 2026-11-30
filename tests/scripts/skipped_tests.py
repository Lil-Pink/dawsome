#!/usr/bin/env python3
"""The tests that skipped in scripts/check.sh's full tier, listed, and the ones that should not have.

Usage: skipped_tests.py FILE [NEED...]
       skipped_tests.py --self-test

FILE holds one line per test that could not run, `SKIPPED <test> [<need>]: <reason>`, as
tests/support/test_plugins.rs's `skipped` appends them (no file: none skipped). Each NEED is
something on disk a skipping test may lack: a fetched plugin's folder under the target dir
(`surge/linux-x86_64`, `vst3-test/dexed`), as the fetch scripts' --if-fetched print them, or a
path of the system's (`/usr/lib/vst3/lsp-plugins.vst3`). Prints how many tests skipped and each
line; exits 1 when a test skipped for a need that is on disk, or a line is not of that shape.
A need no NEED names (nothing fetched, no ALSA sequencer, root) is listed and passes.
--self-test runs the check on lines of its own with those faults planted.

Why: cargo shows no passing test's output, so a test that skips passes unseen, and so would
every one of them; a plugin that is fetched while its tests skip is a broken lookup.
"""

import os
import re
import sys
import tempfile

LINE = re.compile(r"SKIPPED (\S+) \[([^\]]+)\]: (.+)")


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
    print(f"skipped_tests self-test: {len(cases)} cases pass")
    return 0


def main(args):
    if args == ["--self-test"]:
        return self_test()
    if not args or args[0].startswith("-"):
        print(__doc__, file=sys.stderr)
        return 2
    return check(args[0], args[1:])


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
