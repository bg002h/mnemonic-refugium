"""DRAFT (M15): Jade route for the signet rehearsal (HWI 3.2.0 cannot register).

Run with /scratch/venvs/jade-client/bin/python (jade_client 1.0.41, from the
Blockstream/Jade tag 1.0.41, with the `requests` extra for the pinserver).

  Set EXPECTED_JADE_FP to eight hex digits for register, address and sign.
  jade.py register NAME POLICY_FILE   # POLICY_FILE: `mr member --as policy` output
  jade.py list
  jade.py address NAME BRANCH INDEX   # BRANCH 0 receive, 1 change (the <M;N> index)
  jade.py sign PSBT_IN PSBT_OUT       # base64 in and out

Exit status: 0 ok; 1 the Jade (or the input) refused; 2 no Jade, not unlocked or
pinserver unreachable, so the Jade never saw the request; 64 usage. run.sh records
1 as `refused` and the others as `error`. It uses the first Jade serial port it
finds (create_serial), so connect one Jade at a time.

Jade has no 'signet' network: signet uses 'testnet' (tb1 addresses), and the
unit must be set up to allow test networks. auth_user reaches Blockstream's
pinserver over the network. API: jadepy/jade.py L842 auth_user, L1080
get_registered_descriptors, L1116 register_descriptor, L1147
get_receive_address (descriptor_name, L1215), L1980 sign_psbt.
"""
import base64
import hashlib
import os
import json
import re
import sys

import logging

logging.getLogger('jadepy').setLevel(logging.ERROR)  # optional-BLE warning stays off stdout
try:
    from jadepy import JadeAPI  # noqa: E402
except ImportError as e:  # wrong venv: the Jade never saw the request
    print(f'jade.py: jadepy not importable ({e}); use the jade-client venv', file=sys.stderr)
    sys.exit(2)

NETWORK = 'testnet'
ARGS = {'register': 2, 'list': 0, 'address': 3, 'sign': 2}   # command: argument count
READY = False   # set once the Jade is connected and unlocked


def policy(path):
    """The template and `@i` key records from `mr member --as policy` output."""
    tmpl, keys = None, {}
    for line in open(path):
        if m := re.match(r'\s*policy template: (\S+)', line):
            tmpl = m.group(1)
        elif m := re.match(r'\s*policy key (@\d+): (\S+)', line):
            keys[m.group(1)] = m.group(2)
    if not tmpl or not keys:
        sys.exit(f'jade.py: no policy template/keys in {path}')
    return tmpl, keys


def master_fingerprint(jade):
    """BIP32 master fingerprint from the unlocked testnet account."""
    text = jade.get_xpub(NETWORK, [])
    if not isinstance(text, str) or len(text) != 111 or not text.startswith('tpub'):
        raise ValueError('expected a testnet master extended public key')
    value = 0
    for char in text:
        value = value * 58 + '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'.index(char)
    raw = value.to_bytes(82, 'big')
    digest = hashlib.sha256(raw[:78]).digest()
    if (hashlib.sha256(digest).digest()[:4] != raw[78:] or
            raw[:13] != bytes.fromhex('043587cf') + bytes(9) or raw[45] not in (2, 3)):
        raise ValueError('invalid testnet master extended public key')
    return hashlib.new('ripemd160', hashlib.sha256(raw[45:78]).digest()).hexdigest()[:8]


def main(argv):
    global READY
    cmd, args = argv[1], argv[2:]
    if cmd not in ARGS or len(args) != ARGS[cmd]:   # before any PIN entry
        print(f'jade.py: bad command or arguments: {" ".join(argv[1:])}', file=sys.stderr)
        sys.exit(64)
    expected = os.environ.get('EXPECTED_JADE_FP', '').lower()
    if cmd != 'list' and not re.fullmatch('[0-9a-f]{8}', expected):
        print('jade.py: set EXPECTED_JADE_FP to eight hex digits', file=sys.stderr)
        sys.exit(64)
    with JadeAPI.create_serial() as jade:
        if not jade.auth_user(NETWORK):
            print('jade.py: Jade not unlocked for ' + NETWORK, file=sys.stderr)
            sys.exit(2)
        if cmd != 'list' and master_fingerprint(jade) != expected:
            print('jade.py: fingerprint mismatch, check the connected Jade and active wallet', file=sys.stderr)
            sys.exit(2)
        READY = True
        if cmd == 'register':
            tmpl, keys = policy(args[1])
            print(json.dumps(jade.register_descriptor(NETWORK, args[0], tmpl, keys)))
        elif cmd == 'list':
            print(json.dumps(jade.get_registered_descriptors()))
        elif cmd == 'address':
            print(jade.get_receive_address(NETWORK, int(args[1]), int(args[2]),
                                           descriptor_name=args[0]))
        elif cmd == 'sign':
            raw = base64.b64decode(open(args[0]).read().strip())
            out = jade.sign_psbt(NETWORK, raw)
            if out == raw:  # nothing signed: firmware returns the PSBT unchanged
                sys.exit('jade.py: signed nothing')
            open(args[1], 'w').write(base64.b64encode(out).decode())


if __name__ == '__main__':
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    try:
        main(sys.argv)
    except SystemExit:
        raise
    except Exception as e:  # a refusal is data: run.sh records it
        print(f'jade.py: {type(e).__name__}: {e}', file=sys.stderr)
        sys.exit(1 if READY else 2)   # before READY the Jade never saw the request
