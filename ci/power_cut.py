#!/usr/bin/env python3
"""Simulated power cuts for the parked merges (#205), on Linux, with real Git and filesystems.

    python3 ci/power_cut.py            # needs root or passwordless sudo, for the loop mounts
    python3 ci/power_cut.py --fs xfs   # another filesystem; ext4 by default

`src/resolver/park/tests/power_cut.rs` says what is simulated and what is checked. This
builds the unit tests, mounts a new disk image, has `cut` copy it at each kind of boundary,
then mounts each copy where the image was and runs `restart` on it. Each mount is made in a
mount namespace of its own, which only this script's child is in: nothing else on the machine
sees it, and it goes with that child.
"""

import argparse
import concurrent.futures
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

TESTS = "resolver::park::tests::power_cut::"
# How each is made, in MiB, and mounted. The kernel's own timers must not flush what nothing
# else did: they are put off where that can be asked for, and all of `cut` takes seconds.
FILESYSTEMS = {
    "ext4": (["mkfs.ext4", "-q", "-F"], 48, "loop,commit=600"),
    "xfs": (["mkfs.xfs", "-q", "-f"], 300, "loop,nouuid"),
    "btrfs": (["mkfs.btrfs", "-q", "-f"], 128, "loop,commit=600"),
}
# In the namespace: mount the image, then go on as the user who runs this script.
MOUNTED = ('mount -o "$1" "$2" "$3" && if [ "$4" != 0 ]; then chown "$4:$5" "$3"; fi && '
           'dir=$3 uid=$4 gid=$5 && shift 5 && '
           'exec setpriv --reuid "$uid" --regid "$gid" --clear-groups -- env TMPDIR="$dir" "$@"')


def test_binary():
    """The unit tests' executable, built if need be."""
    command = ["cargo", "test", "--locked", "-p", "gitcraft", "--lib", "--no-run", "--message-format=json"]
    built = subprocess.run(command, stdout=subprocess.PIPE, text=True, check=True).stdout
    for line in built.splitlines():
        message = json.loads(line) if line.startswith("{") else {}
        if message.get("executable") and message.get("profile", {}).get("test"):
            return message["executable"]
    raise SystemExit("cargo named no test executable")


def mounted(options, image, disk, command, env, limit):
    """`command` with `image` mounted on `disk` for it alone, as an argument list. The limit in
    seconds is on this side of sudo, which couldn't pass on that it was killed."""
    root = [] if os.geteuid() == 0 else ["sudo", "-n"]
    passed = [f"{key}={value}" for key, value in {**env, "HOME": os.environ.get("HOME", "/"),
                                                 "PATH": os.environ["PATH"]}.items()]
    return [*root, "unshare", "-m", "--", "timeout", "-k", "5", str(limit), "sh", "-c", MOUNTED, "power-cut", options, str(image), str(disk),
            str(os.getuid()), str(os.getgid()), *passed, *command]


def test(binary, name):
    return [binary, "--exact", TESTS + name, "--ignored", "--nocapture", "--test-threads=1"]


def run(command):
    done = subprocess.run(command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          text=True, errors="replace")
    ran = "test result: ok. 1 passed" in done.stdout
    late = "\nstopped: it took too long" if done.returncode in (124, 137) else ""
    return done.returncode == 0 and ran, done.stdout + late


def restart(options, binary, work, disk, image):
    action = image.stem.split("-")[0]
    boundaries = image.with_suffix(".passed")
    label = boundaries.read_text(encoding="utf-8").splitlines()[-1]
    env = {"GITCRAFT_POWER_CUT": work / f"{action}.json", "GITCRAFT_POWER_CUT_PASSED": boundaries}
    passed, output = run(mounted(options, image, disk, test(binary, "restart"), env, 60))
    # libtest prints its own "test … ..." in front of it.
    outcome = next((line.split("outcome: ", 1)[1] for line in output.splitlines() if "outcome: " in line), None)
    image.unlink()
    said = outcome if passed and outcome else output
    return passed, f"{image.stem} after {label[:70]}: {said}"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--fs", choices=FILESYSTEMS, default="ext4")
    make, size, options = FILESYSTEMS[parser.parse_args(argv).fs]
    if sys.platform != "linux":
        raise SystemExit("Loop mounts and mount namespaces: Linux only")
    binary = test_binary()
    with tempfile.TemporaryDirectory(prefix="gitcraft-power-cut-") as folder:
        work = Path(folder)
        disk = work / "disk"
        disk.mkdir()
        image = work / "disk.img"
        with open(image, "wb") as file:
            file.truncate(size * 1024 * 1024)
        subprocess.run([*make, str(image)], check=True)
        env = {"GITCRAFT_POWER_CUT": work}
        passed, output = run(mounted(options, image, disk, test(binary, "cut"), env, 150))
        if not passed:
            print(output)
            raise SystemExit("The run to cut the power in failed by itself")
        images = sorted(work.glob("*-*.img"))
        with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
            results = list(pool.map(lambda cut: restart(options, binary, work, disk, cut), images))
    for passed, line in results:
        print("ok    " if passed else "FAILED", line)
    failed = sum(not passed for passed, _ in results)
    print(f"{len(results)} power cuts, {failed} not recovered from")
    return 1 if failed or not results else 0


if __name__ == "__main__":
    sys.exit(main())
