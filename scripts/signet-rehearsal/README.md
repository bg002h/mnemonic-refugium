# Signet rehearsal (M15) — DRAFT

> **Not version 1 yet.** This software has not reached v1 and has not been
> formally released. Backward compatibility and availability are not guaranteed.

Spec §7a's recipes on hardware signers, on signet: Coldcard Q (1.5.3Q, 6.6.1QX
EDGE), Coldcard Mk5 (5.6.3, 6.6.1X EDGE) and Jade 1.0.41 no-radio. One stage
per TRACE M15 row; results close or narrow Q4, Q5 and Q13.

- Node: Core 31.1, `bitcoin-cli -datadir=/scratch/bitcoin-signet` (the conf
  sets `signet=1`). Every stage first refuses a non-signet chain or a node in IBD.
- Keys: seat j at `m/270028'/1'/j'` (the purpose number `PURPOSE_NUMBER`, Q35 closed by spec PR 35), read from
  the devices with `hwi getxpub`. `mr create` prints one `mk encode` call per
  seat; the card stage runs them, because `member`, `address` and policy
  output take only mk1 plates, not xpub records.
- Files: each case (`CASE`, default `main`) keeps keys, card, plates, import
  JSON, registration files and PSBTs in `$WORK/$CASE` (`WORK` default
  `/scratch/m15-work`), so stages can run in separate invocations. Results go
  to `$WORK/results.tsv`, one row per observation.
- Not covered: mainnet, seeds (none are typed or stored), udev setup (sudo).

## Running it

`bash run.sh` runs the default stages, which stop at funding:
`xpubs card addresses watch register display fund`. The later stages run by
name once members are funded: `spend`, `spend_control`, `migrate`, `heir_card`,
`heir_early`, `heir_final`, `q13`; `mine` is for the private signet.

| Variable | Used by | Meaning |
|---|---|---|
| `FPS` | xpubs, register, display, sign, heir_card, q13 | device fingerprints in seat order (seat labels below); register, display and sign stop when it is unset, and register/display when none of them holds a seat in a member |
| `JADE_FPS` | register, display, sign | which fingerprints are Jades (jade.py route); see "Jade and Mk5 runs" |
| `CORE`, `DATADIR`, `MR`, `MK`, `HWI`, `JADE` | all | tool paths (defaults are this machine's); relative `CORE`, `DATADIR`, `MR`, `WORK`, `KEYS_FROM` are taken from the caller's directory (so `MR` must be a path, not a PATH lookup; `MK`, `HWI`, `JADE` are used as given) |
| `WORK`, `CASE`, `WALLET` | all | results/work directory, case name (default `main`), watch-only wallet name (default `m15-$CASE`) |
| `KEYS_FROM` | xpubs | copy a keys file instead of asking the devices (q13 clears it: its cases need their own keys, `FPS_<case>`) |
| `TEMPLATE`, `LABELS`, `ROLESPEC` | card | explicit template, seed labels in seat order, and `--role` list, overriding the preset's |
| `PRESET` | all | owner-heir (default), 2of3-heir, 3of5-2heirs, or a `-tr` variant |
| `MEMBERS` | addresses, watch, register, display | members as `E:S`, e.g. `"0:0 1:0"`; epochs ≥ 1 get `--beyond-horizon` |
| `SLOTS` | card | slot table, default `--preset classic` (3of5 adds `--reorder-slot`) |
| `CREATE_ARGS`, `HAND_ARGS` | card; member calls | extra flags, e.g. `--lockup-slot` |
| `COIN` | xpubs | 1 (default) or 0 for the `m/Pr'/0'/k'` export; each writes its own keys file |
| `SPEND_MEMBER`, `DEST`, `AMOUNT` | spend, spend_control | member other than 0:0; destination |
| `SIGNERS`, `CONTROL_FPS` | spend_control (SIGNERS: any signing stage) | fingerprints asked to sign (default: all of `FPS`); fingerprints whose keys must have signed for an `ok` control (default: every key fingerprint in the PSBT) |
| `SEQUENCE` | spend | input nSequence for a path with `older(N)` (Q13 addwait: `3`; the UTXO needs N confirmations). Without it the finalizer refuses an `older()` path (`PSBT incomplete`). once the PSBT finalizes, `spend` records a `spend` row (`ok` or `FAIL`); an unfinalizable PSBT stops it with no row |
| `CC_PY`, `CC_WALLET` | register, spend, migrate, heir_early | `CC_PY`: the Python with hwilib that runs `cc_named_sign.py` (default: the uv `hwi` tool's). `CC_WALLET`: one Coldcard wallet name for a single member (heir card, a Q13 case); refused when `MEMBERS` lists several, and unless it is 1-30 characters of letters, digits, `-`, `_`. Unset, each member is `m15-<case hash>-e<E>s<S>` |
| `MIGRATE_FROM`, `MIGRATE_TO` | migrate | `E:S` and a member of epoch E+1 |
| `HEIR_FP`, `HEIR_BLOCKS`, `DEST` | heir_* | heir device; lock = tip + HEIR_BLOCKS (default 20 blocks, about 200 minutes). That window has to cover a genesis rescan of the new wallet, register and display on the devices, the faucet and one confirmation: raise it if the rescan is slow |
| `Q13_CASES`, `FPS_pruned`, `FPS_addwait`, `FPS_twoseat` | q13 | cases to run and their fingerprints |

Checks that stop the run: chain or IBD, a failed `getxpub`, an `mr` refusal,
`importdescriptors` not succeeding for every descriptor, `mr` and Core
disagreeing on an address, a Jade showing a different address, no signature
at all, an incomplete PSBT, and the heir halves below. A signer refusal is
recorded, not fatal, because refusals are the data Q4, Q5 and Q13 measure
(except in `spend_control`, below, where a refusal means the control proves nothing).
Results are `ok`, `refused` (the device said no), `mismatch`, `n.a.` (the device
holds no seat in the member, or its Jade registration did not succeed) and
`error` (jade.py never reached an unlocked Jade with the expected fingerprint:
no port, PIN not entered, pinserver down, another unit or wallet). An `error` is not an answer: `register` writes its rows, then stops; fix the
connection and rerun it (the unregistered Jade shows as `n.a.` in `display`). In `q13` and `heir_card` the stop skips the rest of that case and later q13 cases: rerun with `Q13_CASES=<remaining cases>` (or `heir_card` again), not the whole `q13`, which would repeat finished cases and append duplicate rows.
`heir_early` also skips the broadcast, and stops, when the tip reaches L while
the device is signing (`n.a.` row); run `heir_card` again.

`bash selftest.sh` runs the offline checks (stubbed Core, `mr` and Jade): no
node, no device.

**Heir test.** The presets' heir lock is `after(1260000)`, out of reach on
signet (tip ≈ 324,700). So `heir_card` makes its own owner-heir card with
`after(tip + HEIR_BLOCKS)`: `--preset none --delta-blocks 16384
--small-delta`, `--accept-deadline` on member calls, keys reused from the
main case. `heir_early` builds and signs the heir spend with nLockTime L and
requires Core to refuse it with `non-final`. `heir_final`, at tip ≥ L, sends
the same transaction and requires it to be accepted.

**Q13.** Each case is its own card; the tested member is slot 1 (slot 0 is
implicit, so the rows file holds only slot 1's row):
pruned `keep off`; addwait `add-wait:3 keep` with `--lockup-slot` (spending
needs nSequence 3); twoseat is 2of3-heir with bacon in seats @0 and @1
(accounts 0 and 1, `--same-seed`), so `FPS_twoseat` has four entries.

The addwait spend needs `SEQUENCE=3`, and a refusal with fewer than 3
confirmations is BIP 68 acting on the sequence itself, not evidence that the
card's script requires it. The evidence is the control: `bash run.sh
spend_control` (same `SPEND_MEMBER`, `DEST`, funded UTXO) builds the same spend
without `SEQUENCE` and expects the finalizer to leave it incomplete; it
records a `control:spend` row and broadcasts nothing. The row is `ok` only if
the finalizer left the PSBT incomplete **and** every signer signed. It is
`FAIL` if (a) the PSBT finalized (the script does not enforce `older()`),
(b) a signer refused or produced no PSBT (or none did), (c) the key(s) of a
fingerprint did not sign (every key of that fingerprint on the input must have
a signature; a `tr()` internal key is nobody's signer), (d) an input carries no
signature, (e) `decodepsbt` failed, (f) a `CONTROL_FPS` entry is malformed (not
8 hex digits; case and commas are normalized) or has no signing key in the
PSBT, or (g) the set of fingerprints to check is empty, unreadable or holds a
malformed entry: in (b) to (g) an incomplete PSBT proves nothing. The fingerprints come from the wallet's own PSBT, whether or not they
are in `SIGNERS`, so a heir-only signature cannot pass. To accept the older()
key holder's signature alone (say the heir seat is on a firmware that refuses
miniscript), set `CONTROL_FPS=<that fingerprint>` with `SIGNERS` to match; the
`ok` row's note then says only those keys were required. `CONTROL_FPS` must
name the holder of the key on the `older()` branch (the owner on owner-heir
addwait): the script only checks that each named fingerprint has a key in the
PSBT and signed, not that it is the right one, so naming the heir there would
record `ok` without proving `older()` binds the owner's path.

Checked offline (fake tpubs, no devices, no wallets): xpubs (from a file),
card and addresses for owner-heir, owner-heir-tr, 2of3-heir, 3of5-2heirs, the
three Q13 cases and the heir card; register and display with the Coldcard
prompts answered and a stubbed Jade (reviews r3, r4). The node-wallet half
(watch, fund, spend, migrate, the heir halves) has run on the private signet
(see below); nothing has run on a device yet.

Not covered by any stage: the Jade 16-registration limit (m15_signet_liana_key_label,
second half); the `-tr` internal-key check beyond the register prompt's wording;
the `m/Pr'/0'/k'` signer test beyond the xpub export (`COIN=0`); and non-English
seeds (n/a: all seeds here are English).

## Signer routes (sources checked 2026-10-02)

| Device / firmware | Miniscript / BIP 388 | Route | Source |
|---|---|---|---|
| Coldcard Q 1.5.3Q, Mk5 5.6.3 | none in release notes | expect refusal; record it | Coldcard/firmware master `releases/ChangeLog.md`, `History-Q.md`, `History-Mk.md` (no "miniscript") |
| Coldcard 6.6.1QX, 6.6.1X (EDGE) | yes since 6.4.0X: BIP 388 import, named-wallet signing | SD/QR import, Settings → Multisig/Miniscript | Coldcard/firmware `new_edge` `releases/History-Edge.md` L119–135 |
| Jade 1.0.41 | yes: `register_descriptor`, BIP 388 miniscript, max 16 | jadepy or a companion app (not HWI) | Blockstream/Jade `docs/index.rst` L603–638; registered descriptors since 1.0.24 (`CHANGELOG.md` L328) |
| HWI 3.2.0 | no `register`; displayaddress takes single-key or sortedmulti only; signtx passes the PSBT to the device | xpubs and signing only | hwilib `devices/coldcard.py` L136–142, 279–299; `devices/jade.py` L373–453 |

Unconfirmed: taproot (`-tr`) miniscript on Jade (doc examples are `wsh` only),
and whether Coldcard EDGE accepts multipath beyond `<0;1>` (Q4).

## Coldcard named signing (`cc_named_sign.py`)

A Coldcard EDGE (6.6.1X or later) matches a PSBT input to the first enrolled
wallet whose key origins match, ignoring `<M;N>`, so every later member of the
card is refused with "spk mismatch" unless the wallet is named in the signing
request. HWI 3.2.0 sends no name, so for a Coldcard that `hwi enumerate` lists
the spend, migrate and heir stages call `cc_named_sign.py` (HWI's own client,
one extra byte in `stxn`) with the member's wallet name, `m15-<case hash>-e<E>s<S>`
(`CC_WALLET` overrides it for one member). The rows say which route signed:
`cc-named:<name>` for the named route, and `hwi (...)` with the reason when it
fell back: the name is not on the device (`Miniscript wallet not found`),
`cc_named_sign.py` printed no JSON (a missing or broken `CC_PY`; its stderr is
in `psbt/<stage>-<fp>.cc.err`), or the fingerprint is not enumerated as a
Coldcard (`hwi enumerate` failed, or the device is not a Coldcard). A refusal
by the device is recorded, not retried through hwi.

Registering the wallet under that name:

- **SD import only.** The device names an SD-imported wallet by the file name
  up to the first dot, which is why the name has no dot and `register` writes
  `reg/<name>.txt`. A QR import names the wallet by its descriptor checksum, so
  signing by name will not find it.
- **Delete earlier enrollments first.** The device refuses a wallet whose name
  or policy it already holds ("already exists" / "Duplicate wallet"), whatever
  the old name. Before the pause, `register` lists the wallets on a listed
  Coldcard (`cc_named_sign.py --list`) and warns when this name is among them.
  A re-run of `heir_card` makes a new policy (a new `after(L)`) under the same
  name `m15-<hash>-e0s0`: delete the old heir wallet from the device first, or
  named signing meets the old policy.
- `cc_named_sign.py` takes names of up to 30 characters (the firmware's import
  limit). It skips HWI's `check_mitm()` and `convert_to_v0()`, and waits for the
  device's approval with no overall timeout, as HWI does. Its offline tests are
  `test_cc_named_sign.py` (a fake device, run by `selftest.sh`).

## Jade route (`jade.py`)

`/scratch/venvs/jade-client/bin/python jade.py register|list|address|sign …`,
using `jade_client` 1.0.41 installed from the Blockstream/Jade tag `1.0.41`
(with its `requests` extra). The PyPI project named `jadepy` is unrelated (a
Kivy app); do not use it. Jade has no `signet` network: it uses `testnet`, so
the unit must be set up to allow test networks. Unlocking (`auth_user`) talks
to Blockstream's pinserver, so it needs network access. In `run.sh`, list the
Jade fingerprints in `JADE_FPS`. The runner passes the selected fingerprint as
`EXPECTED_JADE_FP`. Set it yourself for direct register, address or sign calls
(eight hex digits). A mismatch stops the request before it reaches the signer.
A fingerprint helps catch a wrong device or wallet. Check the full policy and
transaction on the device as well. Coldcards stay on the SD/QR route.

jade.py takes the first Jade serial port it finds and stops when the unit's
fingerprint is not `EXPECTED_JADE_FP`: connect one Jade at a time, and read the
fingerprint in the pause prompt. `xpubs` reads a Jade through HWI, which in its uv environment
lacks `requests`: unlock the Jade first (a locked Jade has no fingerprint to
enumerate and `xpubs` stops with "Could not find device").

**Jade and Mk5 runs.** Devices are identified by fingerprint only, and every
partition seed also sits on a Mk5. A fingerprint in `JADE_FPS` therefore sends
every device holding that seed down the jade.py route. To cover both the Jade
and the Mk5 for a seed, run twice: once with `JADE_FPS=<fp>`, once with it unset
(the Mk5 then goes through the SD/QR and hwi prompts). Rows from jade.py carry
`jade.py` in the note, hwi signing carries `hwi`, and the rest are typed by
the operator: use the note to tell the routes apart.

## Seed partition (owner ruling 2026-10-03)

Seven public single-word 24-word BIP-39 seeds (each word ×24; signet only,
never mainnet). Each seed's letter (spec §5c L5295: the top 4 bits of word 1)
names it on the card, so all seven letters are distinct. Seats are nested,
so each smaller preset is a subset of the seats in 3of5-2heirs (preset order
checked in `corpus_m3.rs`: @5 is the `older(65535)` heir, @6 the deadline heir).

| Seed | Letter (word index) | Role | owner-heir | 2of3-heir | 3of5-2heirs | Device (Mk5) |
|---|---|---|---|---|---|---|
| bacon | B (138) | owner (also hot-wallet parent) | @0 | @0 | @0 | A main |
| flag | F (705) | owner key 2 | – | @1 | @1 | A temporary |
| gas | G (768) | owner key 3 | – | @2 | @2 | A temporary |
| slice | M (1627) | co-signer 4 (outside party) | – | – | @3 | B temporary |
| summer | N (1737) | co-signer 5 (outside party) | – | – | @4 | B temporary |
| they | O (1796) | heir 1, `older(65535)` path | – | – | @5 | B temporary |
| zebra | P (2044) | heir 2 / default heir, deadline path | @1 | @3 | @6 | B main |

- Spares: great (G), solution (M), trade (O), trap (O). Each shares a letter
  with a seed in use, so it can only replace the seed with that letter.
- Firmware is free to choose (owner can flash either Mk5 at any time). Plan:
  both on 6.6.1X EDGE for the rehearsal. Once, before that, one Mk5 on 5.6.3
  for a single `register` attempt, to record the expected miniscript refusal.
- owner-heir runs first and needs no seed switching. The Q13 two-seat case
  reuses bacon in both seats (`--same-seed`).
- The owner holds 3 of 5 in 3of5-2heirs, so they can spend alone.
- Coldcard probably keeps registrations per active seed (not checked):
  register each member once per temporary seed and record what happens (Q5).
- No seed words appear in any file or command. The first xpub export records
  each label's fingerprint in `results.tsv`, and later runs compare against it.

## Private signet (`PRIV=1`)

A second Core 31.1 node at `/scratch/bitcoin-privsignet` (RPC 38432, p2p
38433), set up 2026-10-03: `signetchallenge=51` (OP_TRUE, so
`generatetoaddress` mines with no block signature), `listen=0`, `connect=0`,
no seeds, `fallbackfee=0.0002`. It is a rehearsal of this stack, not of
public-network relay; the devices cannot tell the difference (they sign
testnet-format transactions and never see the chain).

- `guard` tells the two apart by `signet_challenge`: `PRIV=1` requires `51`
  and zero peers; otherwise the public signet's challenge is required.
- `bash run.sh mine` (`MINE_BLOCKS`, default 1) mines on the private signet
  only. `fund` sends `FUND_AMOUNT` (default 0.001) from `FUND_WALLET`
  (default `m15-fund`) to each member and mines a block; on the public signet
  it still pauses for a faucet. `heir_final` mines up to the heir's lock, after
  checking that the signed heir transaction and a `heir-early` `ok` row for
  this L exist (nothing is mined otherwise). `fund`, `mine` and `heir_final`
  stop on a failed send or an unreachable node instead of reporting success.
- `m15-fund` holds bacon's BIP86 key (`m/86'/1'/0'`), away from every seat
  path; the same wallet exists on both nodes.
