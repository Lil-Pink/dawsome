"""`dawsome render --report` against a reading of its own file by tests/fixtures/
gen_p40_expected.py --measure: the same text (ITU-R BS.1770-5, EBU Tech 3341 and 3342)
implemented again in Python, reading the 32-bit float WAV the render wrote with a RIFF reader of
its own. Two projects: F1 (a click on every beat) and p24_gain12 (a chord raised 12 dB into the
master's Limiter, which holds it at its ceiling, so the true peak lies above the sample peak).
Each report's four numbers lie within 0.01 of the script's, its frames are the file's, and a
render of the same project at another --block writes the same report bytes.

Every run gets per-user folders of its own under $TMPDIR (else the system's temp folder).

Run: python3 -I -B tests/scripts/loudness_report_test.py <path of the dawsome program>
"""
import json, os, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
FIXTURES = os.path.join(ROOT, "tests", "fixtures")
GENERATOR = os.path.join(FIXTURES, "gen_p40_expected.py")
PROJECTS = ("f1_four_on_floor.json", "p24_gain12.json")
BARS = "4"
TOLERANCE = 0.01
NUMBERS = ("integrated_lufs", "loudness_range_lu", "true_peak_dbtp", "sample_peak_dbfs")


def render(program, project, out, report, block, home):
    env = dict(os.environ)
    for name in ("DATA", "CACHE", "CONFIG", "STATE"):
        env["DAWSOME_%s_HOME" % name] = os.path.join(home, name.lower())
    subprocess.run([program, "render", os.path.join(FIXTURES, project), out, "--bits", "32f",
                    "--bars", BARS, "--block", block, "--report", report],
                   cwd=ROOT, env=env, check=True, stdout=subprocess.DEVNULL)
    with open(report, "rb") as f:
        return f.read()


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    program = os.path.abspath(sys.argv[1])
    failures = []
    with tempfile.TemporaryDirectory(prefix="dawsome-loudness-") as home:
        for project in PROJECTS:
            out = os.path.join(home, project + ".wav")
            text = render(program, project, out, out + ".json", "512", home)
            again = render(program, project, out + ".b.wav", out + ".b.json", "509", home)
            if again != text:
                failures.append("%s: --block 509 wrote another report" % project)
            ours = json.loads(text)
            theirs = json.loads(subprocess.run(
                [sys.executable, "-I", GENERATOR, "--measure", out], check=True,
                capture_output=True, text=True).stdout)
            if ours["frames"] != theirs["frames"] or ours["sample_rate"] != theirs["sample_rate"]:
                failures.append("%s: frames %s at %s, the file %s at %s" % (
                    project, ours["frames"], ours["sample_rate"], theirs["frames"],
                    theirs["sample_rate"]))
            for key in NUMBERS:
                a, b = ours[key], theirs[key]
                if (a is None) != (b is None) or (a is not None and abs(a - b) > TOLERANCE):
                    failures.append("%s: %s %s, the script reads %s" % (project, key, a, b))
            if ours["non_finite_samples"] != theirs["non_finite_samples"]:
                failures.append("%s: %s samples not numbers, the script counts %s" % (
                    project, ours["non_finite_samples"], theirs["non_finite_samples"]))
            print("%s: %s" % (project, " ".join("%s %s" % (k, ours[k]) for k in NUMBERS)))
    if failures:
        sys.exit("loudness report:\n  " + "\n  ".join(failures))


if __name__ == "__main__":
    main()
