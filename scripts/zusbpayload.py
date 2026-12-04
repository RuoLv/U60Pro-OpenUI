#!/usr/bin/env python3
r"""zusbpayload.py — re-inject a USB-debug payload into a B31 config backup.

Use this when `zunlock.py` refuses with "rc.local already contains the
payload" but ADB is still missing. That happens when the stock boot sequence
overwrites the USB mode back to `user` after `usb_op` was set; the payload
then only disables flash protection and never mounts `ffs.adb`.

This script reuses zunlock.py's crypto and packaging, replaces the existing
payload line with PAYLOAD below, and uploads + restores the backup.

Usage:
  ROUTER_PW=... ZTE_BACKUP_SUFFIX=... python3 scripts/zusbpayload.py [--dry-run]

Requires the stock web UI at http://<gw>/ubus/ (Wi-Fi or a working RNDIS link).
When only ADB is available, the payload can be edited directly instead:

  adb shell 'sed -i "/^echo 1 > .*usb_op$/d" /etc/rc.local'
  adb shell 'sed -i "/^#!\/bin\/sh$/a echo 1 > /sys/class/android_usb/android0/usb_op\n(sleep 25; uci set zwrt_bsp_usb.mode.mode=factory; uci commit zwrt_bsp_usb) &" /etc/rc.local'
  adb shell 'sh -n /etc/rc.local'
  adb reboot

Never pass secrets on the command line if the shell history is shared.
"""
import argparse
import getpass
import hashlib
import io
import json
import os
import shutil
import sys
import tarfile
import time
import uuid

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import zunlock  # noqa: E402

# usb_op=1 releases the BSP flash protection; the delayed uci write makes the
# USB mode stick after the stock services have initialised.
PAYLOAD = [
    "echo 1 > /sys/class/android_usb/android0/usb_op",
    "(sleep 25; uci set zwrt_bsp_usb.mode.mode=factory; uci commit zwrt_bsp_usb) &",
]

FLASH_PROTECT = "/*add by bsp for user mode flash protect begin*/"


def patch_rc(text, log=print):
    lines = text.splitlines()
    kept = [l for l in lines
            if not (l.strip().startswith("echo ") and "usb_op" in l)]
    for i, line in enumerate(kept):
        if line.strip() == "#!/bin/sh":
            kept[i + 1:i + 1] = PAYLOAD
            break
    else:
        kept[0:0] = PAYLOAD
    out = "\n".join(kept) + "\n"
    if FLASH_PROTECT not in out:
        raise SystemExit("refusing: the stock flash-protect block would be lost")
    log("[+] payload after shebang:")
    for p in PAYLOAD:
        log("    " + p)
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--gw", default="192.168.0.1")
    ap.add_argument("--pw", help="router admin password (or ROUTER_PW)")
    ap.add_argument("--suffix", help="backup-key suffix (or ZTE_BACKUP_SUFFIX)")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--work", default="/tmp/zusbpayload")
    args = ap.parse_args()

    pw = args.pw or os.environ.get("ROUTER_PW") or \
        getpass.getpass("Router admin password: ")
    suffix = args.suffix or os.environ.get("ZTE_BACKUP_SUFFIX") or \
        getpass.getpass("Backup-key suffix: ")

    os.makedirs(args.work, mode=0o700, exist_ok=True)
    r = zunlock.Router(args.gw, pw)
    r.login()
    info = r.call("zwrt_web", "device_info", {})[0]["result"][1]
    imei = info["imei"]
    print(f"[+] device IMEI: {imei[:6]}*********")

    res = r.call("zwrt_mc.device.manager", "device_backup_proc",
                 {"procType": "web"})
    if res[0]["result"][0] != 0:
        raise SystemExit(f"backup_proc failed: {res}")
    time.sleep(2)
    enc_orig = os.path.join(args.work, "back_parameter.orig")
    with open(enc_orig, "wb") as f:
        f.write(r.get("/backup/back_parameter"))
    print(f"[+] backup: {os.path.getsize(enc_orig)} bytes")

    rec = os.path.expanduser(
        "~/.local/share/open-u60-pro/recovery/" + str(uuid.uuid4()))
    os.makedirs(rec, mode=0o700)
    shutil.copyfile(enc_orig, os.path.join(rec, "back_parameter.orig"))
    print(f"[+] recovery copy: {rec}")

    password = imei + suffix
    outer = os.path.join(args.work, "outer.tgz")
    try:
        zunlock.openssl("d", enc_orig, outer, password)
    except Exception:
        raise SystemExit("decryption failed — wrong suffix for this device")
    print("[+] decrypted")

    _, members = zunlock.read_outer(outer)
    out, rc = [], None
    for m, data in members:
        if m.name == zunlock.RC_LOCAL and m.isfile():
            rc = (m, data)
            continue
        out.append((m, data))
    if rc is None:
        raise SystemExit("etc/rc.local missing from backup")
    m, data = rc
    new_text = patch_rc(data.decode("utf-8", "replace"))
    m.size = len(new_text.encode())
    out.append((m, new_text.encode()))

    ibuf = io.BytesIO()
    with tarfile.open(fileobj=ibuf, mode="w:gz") as t:
        for mi, d in out:
            t.addfile(mi, io.BytesIO(d) if d is not None else None)
    inner = ibuf.getvalue()
    digest = hashlib.md5(inner).hexdigest()

    def meta(name, size):
        mi = tarfile.TarInfo(name)
        mi.mode, mi.uid, mi.gid, mi.uname, mi.gname = 0o644, 0, 0, "root", "root"
        mi.size = size
        return mi

    patched = os.path.join(args.work, "outer.patched.tgz")
    with tarfile.open(patched, "w:gz") as t:
        t.addfile(meta(zunlock.INNER, len(inner)), io.BytesIO(inner))
        md5f = (digest + "\n").encode()
        t.addfile(meta(zunlock.MD5, len(md5f)), io.BytesIO(md5f))

    enc_new = os.path.join(args.work, "back_parameter.patched")
    zunlock.openssl("e", patched, enc_new, password)
    data = open(enc_new, "rb").read()
    sha = hashlib.sha256(data).hexdigest()
    print(f"[+] patched package: {len(data)} bytes, sha256 {sha[:16]}...")

    if args.dry_run:
        print(f"[*] dry-run: stopping before upload. Artifacts in {args.work}")
        return

    resp = r.upload(data)
    print(f"[+] upload: {resp}")
    if resp.get("sha256sum") != sha:
        raise SystemExit("sha256 mismatch after upload — aborting before restore")
    res = r.call("zwrt_mc.device.manager", "device_restore_proc",
                 {"procType": "web"})
    if res[0]["result"][0] != 0:
        raise SystemExit(f"restore trigger failed: {res}")
    print("[+] restore triggered; the device is rebooting (~90s)")


if __name__ == "__main__":
    main()
