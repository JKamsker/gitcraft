#!/usr/bin/env python3
"""Parked merges (#205) on filesystems a Windows machine rarely has: FAT32, exFAT and ReFS.

    python ci/windows_volumes.py       # Windows, as an administrator

Makes a virtual disk of its own for each (diskpart), points the temp folder at it and runs the
recovery harness's `volume` test there. On ReFS a merge is put aside and brought back whole, and
the real kill/restart tests run there too. FAT32 and exFAT give files no lasting identity, so
there it is refused with nothing changed. `DURABILITY-AUDIT.md` says the same: change both. A
Windows that can't format ReFS is reported (in CI it fails); anything else that keeps a
filesystem from being checked fails. The disk is detached and its file removed at the end.
"""

import os
import string
import subprocess
import sys
import tempfile
from pathlib import Path

MANIFEST = "src/resolver/park/checks/Cargo.toml"
# In MiB. An expandable file: only what is written takes space.
SIZES = {"fat32": 512, "exfat": 512, "refs": 8192}
REFUSED = "outcome: refused, nothing changed: "
REFUSING = ("fat32", "exfat")
VOLUME = "resolver::park::recording_volume::a_merge_is_put_aside_whole_or_refused_untouched"
KILL = "resolver::park::recording_kill::a_real_kill_at_each_key_boundary_restarts_byte_exact_and_idempotently"


def script(disk, *lines):
    """A diskpart script that starts by selecting the virtual disk `disk`."""
    return "\n".join([f'select vdisk file="{disk}"', *lines, ""])


def run(command, limit, **options):
    """The exit code and output. Into a file: a grandchild left behind by the limit would keep
    a pipe open."""
    with tempfile.TemporaryFile() as output:
        try:
            code = subprocess.run(command, stdout=output, stderr=subprocess.STDOUT, timeout=limit, **options).returncode
        except subprocess.TimeoutExpired:
            code = f"stopped after {limit} s"
        output.seek(0)
        said = output.read().decode("utf-8", errors="replace")
    return code, said + (f"\n{code}" if code else "")


def diskpart(text):
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "script.txt"
        path.write_text(text, encoding="ascii")
        return run(["diskpart", "/s", str(path)], 90)


def free_letter():
    return next(letter for letter in reversed(string.ascii_uppercase) if not Path(f"{letter}:\\").exists())


def harness(name, temp, *options):
    env = {**os.environ, "RUSTFLAGS": "--cfg recovery_recording", "TEMP": temp, "TMP": temp}
    command = ["cargo", "test", "--locked", "--manifest-path", MANIFEST, "--", "--exact", name, "--nocapture", *options]
    code, output = run(command, 150, env=env)
    return code == 0 and "test result: ok. 1 passed" in output, output


def said(output, *starts):
    lines = (line[line.index(start):] for line in output.splitlines() for start in starts if start in line)
    return "; ".join(lines)


def check(filesystem, folder):
    """Whether parking does on `filesystem` what is documented, and what happened."""
    disk = Path(folder) / f"{filesystem}.vhdx"
    letter = free_letter()
    code, output = diskpart(f'create vdisk file="{disk}" maximum={SIZES[filesystem]} type=expandable\n')
    if code:
        return False, f"no virtual disk: {output}"
    try:
        passed, what = on_disk(filesystem, disk, letter)
    finally:
        code, output = diskpart(script(disk, "detach vdisk"))
    return (False, f"{what}; still attached: {output}") if code else (passed, what)


def on_disk(filesystem, disk, letter):
    code, output = diskpart(script(disk, "attach vdisk", "create partition primary", f"assign letter={letter}"))
    if code:
        return False, f"no volume: {output}"
    code, output = diskpart(script(disk, f"select volume {letter}", f"format fs={filesystem} quick"))
    if code:
        # Not every Windows has ReFS. CI's does: not checking it there must not go unseen.
        passed = filesystem == "refs" and "GITHUB_ACTIONS" not in os.environ
        return passed, f"not formatted, so not checked: {output}"
    temp = f"{letter}:\\"
    passed, output = harness(VOLUME, temp, "--ignored")
    if not passed:
        return False, output
    outcome = said(output, "outcome: ", "directory flushes ")
    if (REFUSED in output) != (filesystem in REFUSING):
        return False, f"not what is documented: {outcome}"
    if filesystem in REFUSING:
        return "no lasting identity" in outcome, outcome
    passed, output = harness(KILL, temp)
    return passed, f"{outcome}; {said(output, 'real kills: ') if passed else output}"


def main():
    if sys.platform != "win32":
        raise SystemExit("diskpart: Windows only")
    failed = False
    with tempfile.TemporaryDirectory(prefix="gitcraft-volumes-", ignore_cleanup_errors=True) as folder:
        for filesystem in SIZES:
            passed, what = check(filesystem, folder)
            failed |= not passed
            print(f"{'ok    ' if passed else 'FAILED'} {filesystem}: {what}", flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
