"""Sign a PSBT on a Coldcard (EDGE 6.6.1X or later) as a NAMED miniscript wallet.

The device matches a PSBT input to the FIRST enrolled wallet whose key origins
match, ignoring the <M;N> pair (wallet.py:321-364 at tag 2026-08-31T1606-v6.6.1X),
so a later member of the same card fails with "spk mismatch" unless the wallet
is named. The firmware takes an optional name after the 'stxn' arguments
(usb.py:581-590: <4sII32s> then one length byte and 1-32 ASCII characters);
HWI 3.2.0 never sends it, so this helper does, with HWI's own ckcc client.

  cc_named_sign.py --fingerprint FP --name NAME PSBT   -> {"psbt": ..., "signed": bool}
  cc_named_sign.py --fingerprint FP --list            -> {"wallets": [...]}

Errors print {"error": ...} and exit 0, as hwi does. Run with the Python that
has hwilib (e.g. ~/.local/share/uv/tools/hwi/bin/python). Only a PSBT and a
wallet name cross the wire; no seed or key material.

Differences from HWI, accepted for a signet rehearsal: no check_mitm() (the
device's anti-MITM pairing check), no convert_to_v0() before upload (Core emits
v0 PSBTs), and no overall timeout while waiting for the user to approve on the
device (HWI has none either). Wallet names are at most 30 characters: the
firmware's import limit (MAX_NAME_LEN), tighter than stxn's own 32.
"""
import base64
import json
import re
import struct
import sys
import time


MAX_NAME_LEN = 30   # the firmware's import limit for a wallet name


def check(fp, name):
    if not re.fullmatch(r"[0-9a-f]{8}", fp or ""):
        return "fingerprint must be 8 lowercase hex digits"
    if name is not None and not (1 <= len(name) <= MAX_NAME_LEN and all(32 <= ord(ch) < 127 for ch in name)):
        return f"wallet name must be 1-{MAX_NAME_LEN} printable ASCII characters"
    return None


def open_device(fp):
    """The attached Coldcard whose master fingerprint is fp (several may be attached).

    Each device is tried on its own: one that is busy or wedged is recorded and
    skipped, and one without a serial number is never opened (ColdcardDevice
    treats an empty serial as "the first device", which would reopen it).
    """
    import hid
    from hwilib.devices.ckcc.client import ColdcardDevice, COINKITE_VID, CKCC_PID
    seen = []
    for info in hid.enumerate(COINKITE_VID, CKCC_PID):
        sn = info.get("serial_number") or ""
        if not sn:
            seen.append("(a device without a serial number)")
            continue
        dev = None
        try:
            dev = ColdcardDevice(sn=sn)
            got = struct.pack("<I", dev.master_fingerprint).hex()
        except Exception as e:
            seen.append(f"{sn}: {type(e).__name__}: {e}")
            if dev is not None:
                dev.close()
            continue
        if got == fp:
            return dev
        seen.append(got)
        dev.close()
    raise RuntimeError(f"no attached Coldcard has fingerprint {fp} (attached: {', '.join(seen) or 'none'})")


def sign(dev, psbt_b64, name):
    from hwilib.devices.ckcc.protocol import CCProtocolPacker
    data = base64.b64decode(psbt_b64)
    length, sha = dev.upload_file(data)
    nb = name.encode("ascii")
    req = struct.pack("<4sII32s", b"stxn", length, 0, sha) + bytes([len(nb)]) + nb
    ok = dev.send_recv(req, timeout=None)
    assert ok is None, f"unexpected reply to stxn: {ok!r}"
    print("Waiting for OK on the Coldcard...", file=sys.stderr)
    while True:
        time.sleep(0.25)
        done = dev.send_recv(CCProtocolPacker.get_signed_txn(), timeout=None)
        if done is not None:
            break
    out_len, out_sha = done
    out = dev.download_file(out_len, out_sha, file_number=1)
    out_b64 = base64.b64encode(out).decode()
    return {"psbt": out_b64, "signed": out_b64 != psbt_b64}


def main(argv):
    fp = name = None
    listing = False
    rest = []
    it = iter(argv)
    for a in it:
        if a == "--fingerprint":
            fp = next(it, "").lower()
        elif a == "--name":
            name = next(it, "")
        elif a == "--list":
            listing = True
        else:
            rest.append(a)
    err = check(fp, None if listing else name)
    if err:
        return {"error": err}
    if not listing and len(rest) != 1:
        return {"error": "usage: cc_named_sign.py --fingerprint FP --name NAME PSBT | --fingerprint FP --list"}
    dev = open_device(fp)
    try:
        if listing:
            names = dev.send_recv(b"msls", timeout=None)  # the device sends JSON text
            return {"wallets": json.loads(names) if isinstance(names, str) else names}
        return sign(dev, rest[0], name)
    finally:
        dev.close()


if __name__ == "__main__":
    try:
        print(json.dumps(main(sys.argv[1:])))
    except Exception as e:  # hwi's contract: errors as JSON, exit 0
        print(json.dumps({"error": f"{type(e).__name__}: {e}"}))
