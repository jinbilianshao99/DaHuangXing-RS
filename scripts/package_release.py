#!/usr/bin/env python3
"""Assemble DaHuangXing-RS release packages (Windows NSIS installer + Linux installer/tarball).

Prerequisites (produced by scripts/build_release.ps1):
  dist/windows/DaHuangXing-RS.exe, dhx_godot.dll        (Godot export, Windows Desktop preset)
  dist/linux/DaHuangXing-RS.x86_64, libdhx_godot.so     (Godot export, Linux preset)
  tools/nsis/nsis-3.11/makensis.exe                      (portable NSIS)
"""
import hashlib
import os
import shutil
import subprocess
import sys
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"
STAGE = DIST / "stage"
RELEASE = DIST / "release"
VERSION = "0.10.0"
NSIS = ROOT / "tools" / "nsis" / "nsis-3.11" / "makensis.exe"


def copy_payload(src_dir: Path, dst_dir: Path, files: list[str]) -> None:
    if dst_dir.exists():
        shutil.rmtree(dst_dir)
    (dst_dir / "data").mkdir(parents=True)
    for name in files:
        shutil.copy2(src_dir / name, dst_dir / name)
    shutil.copy2(ROOT / "installers" / "README-release.txt", dst_dir / "README.txt")
    shutil.copy2(ROOT / "installers" / "THIRD_PARTY_NOTICES.txt", dst_dir / "THIRD_PARTY_NOTICES.txt")
    for toml in sorted((ROOT / "data").glob("*.toml")):
        shutil.copy2(toml, dst_dir / "data" / toml.name)


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fp:
        for chunk in iter(lambda: fp.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def main() -> int:
    win_src = DIST / "windows"
    lin_src = DIST / "linux"
    for need in [win_src / "DaHuangXing-RS.exe", win_src / "dhx_godot.dll",
                 lin_src / "DaHuangXing-RS.x86_64", lin_src / "libdhx_godot.so", NSIS]:
        if not need.exists():
            print(f"missing prerequisite: {need}", file=sys.stderr)
            return 2
    RELEASE.mkdir(parents=True, exist_ok=True)

    win_payload = STAGE / "windows"
    lin_payload = STAGE / "linux"
    copy_payload(win_src, win_payload, ["DaHuangXing-RS.exe", "dhx_godot.dll"])
    copy_payload(lin_src, lin_payload, ["DaHuangXing-RS.x86_64", "libdhx_godot.so"])

    # --- Windows NSIS installer (directory page lets the user choose install dir) ---
    win_out = RELEASE / f"DaHuangXing-RS-v{VERSION}-windows-x86_64-setup.exe"
    if win_out.exists():
        win_out.unlink()
    cmd = [str(NSIS), "/V2", f"/DPAYLOAD_DIR={win_payload}", f"/DOUTFILE={win_out}",
           str(ROOT / "installers" / "windows" / "DaHuangXing-RS.nsi")]
    print("== makensis ==")
    r = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    print(r.stdout[-2000:])
    if r.stderr:
        print(r.stderr[-2000:], file=sys.stderr)
    if r.returncode != 0 or not win_out.exists():
        print("NSIS build failed", file=sys.stderr)
        return 1

    # --- Linux portable tarball ---
    lin_tar = RELEASE / f"DaHuangXing-RS-v{VERSION}-linux-x86_64.tar.gz"
    with tarfile.open(lin_tar, "w:gz") as tf:
        for p in sorted(lin_payload.rglob("*")):
            if p.is_dir():
                continue
            arc = "DaHuangXing-RS/" + p.relative_to(lin_payload).as_posix()
            info = tf.gettarinfo(str(p), arcname=arc)
            info.uid = 0
            info.gid = 0
            info.uname = "root"
            info.gname = "root"
            if p.name in ("DaHuangXing-RS.x86_64", "libdhx_godot.so"):
                info.mode = 0o755
            else:
                info.mode = 0o644
            with p.open("rb") as fp:
                tf.addfile(info, fp)

    # --- Linux self-extracting installer (header + tarball payload) ---
    header = (ROOT / "installers" / "linux" / "installer_header.sh").read_text(encoding="utf-8")
    lin_inst = RELEASE / f"DaHuangXing-RS-v{VERSION}-linux-x86_64-installer.sh"
    with lin_inst.open("wb") as out:
        out.write(header.encode("utf-8"))
        out.write(lin_tar.read_bytes())
    os.chmod(lin_inst, 0o755)

    # --- checksums ---
    # Checksums cover only this version's artifacts (older releases keep their own).
    sums = []
    for p in sorted(RELEASE.iterdir()):
        if p.is_file() and p.name != "SHA256SUMS.txt" and f"v{VERSION}-" in p.name:
            sums.append(f"{sha256(p)}  {p.name}")
    (RELEASE / "SHA256SUMS.txt").write_text("\n".join(sums) + "\n", encoding="utf-8")

    print("== release artifacts ==")
    for p in sorted(RELEASE.iterdir()):
        if p.is_file():
            print(f"  {p.name}  {p.stat().st_size:,} bytes  sha256={sha256(p)[:16]}...")
    return 0


if __name__ == "__main__":
    sys.exit(main())
