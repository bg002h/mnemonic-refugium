"""Offline tests for cc_named_sign.py: a fake hwilib/hid stands in for the device
(python3 -m unittest test_cc_named_sign, or via selftest.sh). No hardware, no hwilib."""
import base64
import hashlib
import io
import json
import os
import struct
import sys
import types
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))


def fp_int(hexfp):
    return struct.unpack("<I", bytes.fromhex(hexfp))[0]


class Dev:
    """Fake ColdcardDevice. Class attrs are set per test."""
    table = {}          # serial -> fingerprint hex, or an Exception to raise on open
    opened = []
    sent = []
    reply_stxn = None
    signed_out = b"SIGNED"
    msls = "[]"

    def __init__(self, sn=None, **k):
        Dev.opened.append(sn)
        v = Dev.table[sn]
        if isinstance(v, Exception):
            raise v
        self.sn = sn
        self.master_fingerprint = fp_int(v)
        self.closed = False

    def close(self):
        self.closed = True

    def upload_file(self, data):
        return len(data), hashlib.sha256(data).digest()

    def send_recv(self, req, timeout=None):
        Dev.sent.append(req)
        if req == b"msls":
            return Dev.msls
        if req == b"gst":
            return (len(Dev.signed_out), hashlib.sha256(Dev.signed_out).digest())
        return Dev.reply_stxn

    def download_file(self, length, sha, file_number=0):
        return Dev.signed_out


def install(table, serial_infos=None):
    Dev.table = table
    Dev.opened = []
    Dev.sent = []
    Dev.reply_stxn = None
    Dev.signed_out = b"SIGNED"
    Dev.msls = "[]"
    hid = types.ModuleType("hid")
    infos = serial_infos if serial_infos is not None else [{"serial_number": s} for s in table]
    hid.enumerate = lambda vid, pid: infos
    sys.modules["hid"] = hid
    client = types.ModuleType("hwilib.devices.ckcc.client")
    client.ColdcardDevice = Dev
    client.COINKITE_VID = 0xD13E
    client.CKCC_PID = 0xCC10
    proto = types.ModuleType("hwilib.devices.ckcc.protocol")
    proto.CCProtocolPacker = types.SimpleNamespace(get_signed_txn=lambda: b"gst")
    for m in ("hwilib", "hwilib.devices", "hwilib.devices.ckcc"):
        sys.modules.setdefault(m, types.ModuleType(m))
    sys.modules["hwilib.devices.ckcc.client"] = client
    sys.modules["hwilib.devices.ckcc.protocol"] = proto
    if "cc_named_sign" in sys.modules:
        del sys.modules["cc_named_sign"]
    import cc_named_sign
    return cc_named_sign


class OpenDevice(unittest.TestCase):
    def test_picks_fingerprint_and_closes_the_others(self):
        m = install({"A": "a0000000", "B": "5d388376", "C": "b0000000"})
        d = m.open_device("5d388376")
        self.assertEqual(d.sn, "B")
        # A (listed first) was opened to look and closed again; C is never reached
        self.assertEqual(Dev.opened, ["A", "B"])

    def test_non_matching_device_is_closed(self):
        m = install({"A": "a0000000", "B": "5d388376"})
        closed = []
        orig = Dev.close
        Dev.close = lambda self: (closed.append(self.sn), orig(self))[1]
        try:
            m.open_device("5d388376")
        finally:
            Dev.close = orig
        self.assertEqual(closed, ["A"])

    def test_absent_fingerprint_lists_what_is_attached(self):
        m = install({"A": "a0000000"})
        with self.assertRaises(RuntimeError) as c:
            m.open_device("deadbeef")
        self.assertIn("deadbeef", str(c.exception))
        self.assertIn("a0000000", str(c.exception))

    # r2 m1: a device that fails to open must not end the search
    def test_a_device_that_fails_to_open_does_not_stop_the_search(self):
        m = install({"A": OSError("busy"), "B": "5d388376"})
        d = m.open_device("5d388376")
        self.assertEqual(d.sn, "B")

    def test_open_failure_is_reported_when_nothing_matches(self):
        m = install({"A": OSError("busy")})
        with self.assertRaises(RuntimeError) as c:
            m.open_device("5d388376")
        self.assertIn("A", str(c.exception))
        self.assertIn("busy", str(c.exception))

    # r2 m1: an empty serial would make ColdcardDevice(sn="") reopen the first device
    def test_empty_serial_is_skipped_not_opened(self):
        m = install({"A": "a0000000", "B": "5d388376"},
                    serial_infos=[{"serial_number": ""}, {"serial_number": "B"}])
        d = m.open_device("5d388376")
        self.assertEqual(d.sn, "B")
        self.assertNotIn("", Dev.opened)
        self.assertNotIn(None, Dev.opened)

    def test_empty_serial_only_is_an_error(self):
        m = install({"A": "5d388376"}, serial_infos=[{"serial_number": ""}])
        with self.assertRaises(RuntimeError) as c:
            m.open_device("5d388376")
        self.assertIn("serial", str(c.exception))
        self.assertEqual(Dev.opened, [])


class Sign(unittest.TestCase):
    def test_stxn_bytes(self):
        m = install({"A": "5d388376"})
        dev = m.open_device("5d388376")
        psbt = base64.b64encode(b"psbt\xff-body").decode()
        out = m.sign(dev, psbt, "m15-abcd-e1s0")
        data = b"psbt\xff-body"
        want = struct.pack("<4sII32s", b"stxn", len(data), 0, hashlib.sha256(data).digest()) \
            + bytes([13]) + b"m15-abcd-e1s0"
        self.assertEqual(Dev.sent[0], want)
        self.assertEqual(out["signed"], True)
        self.assertEqual(base64.b64decode(out["psbt"]), b"SIGNED")

    def test_unchanged_psbt_is_not_signed(self):
        m = install({"A": "5d388376"})
        Dev.signed_out = b"same"
        dev = m.open_device("5d388376")
        out = m.sign(dev, base64.b64encode(b"same").decode(), "n")
        self.assertEqual(out["signed"], False)


class Main(unittest.TestCase):
    def test_list_returns_a_list_even_for_json_text(self):
        m = install({"A": "5d388376"})
        Dev.msls = '["w1", "w2"]'
        self.assertEqual(m.main(["--fingerprint", "5d388376", "--list"]), {"wallets": ["w1", "w2"]})

    def test_name_limit_is_the_devices_30(self):
        m = install({"A": "5d388376"})
        self.assertIsNone(m.check("5d388376", "x" * 30))
        self.assertIn("name", m.check("5d388376", "x" * 31))
        self.assertIn("name", m.check("5d388376", ""))
        self.assertIn("name", m.check("5d388376", "bad\x7fname"))
        self.assertIn("fingerprint", m.check("zz", "ok"))

    def test_main_refuses_bad_input_before_opening_a_device(self):
        m = install({"A": "5d388376"})
        r = m.main(["--fingerprint", "5d388376", "--name", "x" * 31, "cHNi"])
        self.assertIn("name", r["error"])
        self.assertEqual(Dev.opened, [])


if __name__ == "__main__":
    unittest.main()
