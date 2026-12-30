#!/usr/bin/env python3
"""The targets of one part of the test suite, as arguments of `cargo nextest run`.

    tools/ci/shard.py 2/3        the arguments of the second of three parts
    tools/ci/shard.py --check 3  every target with tests falls in one of the three parts

Each part compiles and runs only its own test files, so the parts can go to machines of their own.
The files are dealt out in turn by name, and a new one falls in a part by itself. The tests inside
the libraries and the binaries go to the first and the second part.
"""

import json
import subprocess
import sys


def targets():
    out = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return [t for p in json.loads(out)["packages"] for t in p["targets"] if t["test"]]


def part(all_targets, k, n):
    # Two crates may name a test file alike: `--test` takes both.
    names = sorted({t["name"] for t in all_targets if t["kind"] == ["test"]})
    args = ["--lib"] if k == 1 else []
    args += ["--bins"] if k == min(2, n) else []
    return args + [a for name in names[k - 1 :: n] for a in ("--test", name)]


def check(all_targets, n):
    parts = [part(all_targets, k, n) for k in range(1, n + 1)]
    flags = {"lib": "--lib", "rlib": "--lib", "bin": "--bins"}
    for t in all_targets:
        kind = t["kind"][0]
        if kind == "test":
            holds = sum(t["name"] in p for p in parts)
        else:
            holds = sum(flags.get(kind, "") in p for p in parts)
        if holds != 1:
            sys.exit(f"{kind} {t['name']}: in {holds} parts of the tests, not in one")
    print(f"{len(all_targets)} targets in {n} parts: {[len(p) for p in parts]} arguments")


if __name__ == "__main__":
    # On Windows the shell would keep the carriage return in the last argument.
    sys.stdout.reconfigure(newline="\n")
    if sys.argv[1] == "--check":
        check(targets(), int(sys.argv[2]))
    else:
        k, n = map(int, sys.argv[1].split("/"))
        print(" ".join(["--workspace", *part(targets(), k, n)]))
