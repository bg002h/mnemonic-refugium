# SPEC: the mr-sitting kit day and writer (S3; a delta over W1 and W1T)

Erratum 2026-12-13 (minimal owner+heir, draft): K3's order does not apply to an approval with `preset owner-heir`; that route runs refugium-wallet `design/SPEC_minimal_owner_heir.md` §3.2 (`SPEC_mr_sitting.md` E-SIT-73). Steel copies chosen at its form question (B7) run K7 unchanged.

Status: draft 5, 2026-11-22, pre-R0 (draft 2 folds Brian's STOP rulings, draft 3 his STOP-4 ruling, draft 4 review r1 and the I-2 ruling, then review r2's I-1 and N-1, draft 5 Brian's ruling on review r2's M-3; drafts 2 and 3 and draft 4's review r1 fold by Claude Opus 5.5, claude-opus-5-5; draft 4's review r2 fold and draft 5 by Claude Haiku 5.5, claude-haiku-5-5); built by mr#225; amended after the build by the kit-day FOLLOWUPS fix, 2026-11-24 (`design/FIX_kitday_followups.md`). Author: Claude Opus 5.5 (claude-opus-5-5), spec S3 of goal 2 (engrave whole
Refugium kits). Branch `spec/sitting-kit-day`, base mr master a62727247. Normative for the build that changes
`mr-sitting` and `mr_codec::sitting` for the SeedHammer. Sonnet-proof: every new or changed holder text is in K11 by
id, every refusal has its exit code (K12), every TRACE row (K13) has its expected output; the product points this
spec could not decide were STOP-1 … STOP-4 (K19), all four ruled by Brian 2026-11-22 (STOP-1 as recommended;
STOP-2: practice runs the steel step against the SeedHammer emulator; STOP-3: going back is allowed, erase first;
plus a stuck-device escape), folded in draft 2 (K7.6, K7.8, K7.9); STOP-4 (a SeedHammer out of custody holding the
payload: the seeds stand while the plates password paper is in the holder's custody, else exposed) folded in draft 3
(K7.9, K8, K11); draft 4 folds review r1's I-1 (K4.4, K13) and Brian's ruling on its I-2 (the practice emulator
served by mr-sitting: K7.8, K11, K13, K18 item 13 (e)); draft 5 folds Brian's ruling on review r2's M-3 (a
practice that serves no emulator refuses Enter at ST-SH-30; the emulator file lives in the RAM folder and is wiped
with it: K7.8, K11, K13, K14, E-KD-8 withdrawn, K17, K19). Machine gate:
`scripts/spec-gate-sitting-kit-day.sh` (what it checks and does not check: its header and K20).

Sources and cites. "Base" = `design/SPEC_mr_sitting.md@a62727247`; "W1T" = `design/SPEC_w1t_mr_sitting_tui.md@a62727247`;
a cite `FILE@REV:Lnnn[-mmm]` is in this repository unless prefixed: `me:` mnemonic-engrave (S1b = `me:design/SPEC_encrypted_payload_delivery.md@f7c98cbf`
§14, the GREEN head; S1 = `me:design/SPEC_systemwide_payloads.md@c4737e8b` §14, the GREEN head; "EPD" = the same
file as S1b), `rw:` refugium-wallet (S4 = `rw:design/SPEC_create_6_engrave.md@1dff02e8`), `C:` the coordinator at
e14f3fe2a, `sh:` the SeedHammer fork (at be00ef885, on its `main`, for the emulator `cmd/emu`). Quoted text is in rows Q-n (K16); the gate checks each against its cite. Base and
W1T text ids (ST-…) keep their meaning; K11 lists every id this spec adds or replaces. TRACE rows are `ms_kit_…`
names (K13). "Plate" is base §11's: a seed's words and ms1 string under a title, on paper or steel.

---

## K0. Scope, and what this delta replaces

Brian put whole-kit engraving in v1 and ruled how secrets travel: in the wiping container, Sealed Payload, extended
(MNEMBLOB v2, S1b), one payload per sitting, and (round 2) "the mr-sitting session STAYS OPEN until its seed plates
are cut, read back and the device flash region erased" (Q-1). This spec decides what `mr-sitting` does for that:

1. **The kit day inside `sit`** (K3, K6, K7): the paper plates stay where base §11 puts them; after the wallet check, a
   `Plates password` row (moved from W1T §T5.1's place) and a new `Steel plates` row write one MNEMBLOB v2 payload per
   sitting (more than one only when the titles do not fit, K4.2) to the SeedHammer, take each steel plate back from
   the holder, and erase the device region before the session can end (or, when the device cannot be erased, take
   the holder's typed acknowledgement that the payload may stay on it, K7.9). Going back to an earlier row erases the
   device first (K7.6).
2. **I3 rewritten** (K4): the plates file is no longer one MNEMSYSW payload per plate (W1T §T19.6) but the region image
   of a MNEMBLOB v2 payload holding every seed plate of the sitting, with S1b §14.4's titles record.
3. **The writer** (K5): `picotool`, run by `mr-sitting` with fixed arguments. A Rust PICOBOOT writer is rejected for v1.
4. **Three new subcommands** (K9) for the public kit payload of S4 and for a stopped sitting: `kit-write`, `kit-wipe`,
   `erase-sealed`.
5. **U1** (seeds held across Mint) decided (K10).
6. **Practice** (K7.8): `mr-sitting practice` runs both rows; the steel step writes, reads back and erases a practice
   file the holder loads into the SeedHammer emulator (`sh:cmd/emu`), never a SeedHammer.

Not in this spec: the SeedHammer's screens and refusals (S1, S1b, S2); mr-gui's step 6 (S4; K15 names the one
conflict); the device's on-plate read-back (post-v1, F4); packing a card onto plates (the device's, S1 §14e);
F-124 (S1b R-6, owned by S2's plan).

## K1. Rulings applied, and the spec text each affects

| Ruling (Brian 2026-11-22 unless named) | This spec | Base / W1T text affected |
|---|---|---|
| Q1: secrets ride Sealed Payload, extended | K4 | W1T §T19.6 (the MNEMSYSW plates file): replaced by K4 (erratum E-KD-1) |
| Q2: ms1 plates from sealed files written by mr-sitting, typing kept as fallback | K7 (`none`, `skip`) | base ST-PL-01, ST-PL-01b (E-KD-3) |
| Q5 as re-ruled by the architect (one payload per sitting; Q-3) | K4.1, K4.2 | base §6's "Exactly one plate block" (Q-15): replaced (E-KD-2) |
| Q12: host read-back in v1 | K7.3 (typed back from steel) | none (base §12 `verify` unchanged) |
| Q13 as re-ruled (6 to 12 words, default 6, 600,000) | K4.3 (`pw_form` n, 600,000) | none (W1T §T9.2 steps 1-7 keep the words, count and KDF) |
| Round 2 (1): the session stays open until the seed plates are cut, read back and the region erased | K7.5, K8 | base §8.1 (E-KD-4), W1T §T5.1 (E-KD-5) |
| Round 2: mr1/mk1 stay out of Sealed Payload in v1 | K9 (the kit payload is systemwide, unsealed), K10 | none |
| Architect §3: "the steel cuts come after the last draw (paper at each plate step stays)" (Q-2) | K3 | W1T §T9.2's I3 write at each plate (E-KD-3) |
| S1b STOP-1 (titles record optional) and §14.4 "The writer of a Refugium sitting (spec S3) always writes the record" (Q-4) | K4.3 | none |
| S1b §14.3 "The writer splits … (spec S3 decides how)" (Q-5) | K4.2 | none |
| S1b §14.8: erasing the region is the host's job (Q-6) | K5, K7.5 | none |
| B10 (2026-11-15): SeedHammer delivery is a BOOTSEL blob | K5 | none |
| STOP-1 (b): steel cuts after the wallet check, before End | K3 | base §8.1 (E-KD-4); S4 E6-2's sentence (K15a) |
| STOP-2: practice runs the steel step against the SeedHammer firmware emulator, not a real board | K6, K7.1, K7.8, K18 item 13 | W1T §T12.2, §T12.5, ST-PF-11 (E-KD-9; E-KD-8 withdrawn) |
| STOP-2's delivery (review r1 I-2): the emulator's files ship on the stick with mr-sitting; practice serves them on 127.0.0.1 and prints the address the holder opens | K7.8, ST-SH-30, ST-SH-37, K18 item 13 (e) | none |
| STOP-2's not-served case (review r2 M-3): Enter refused when no emulator is served; the emulator file in the RAM folder, wiped as the plates file is | K7.8, ST-SH-30, ST-SH-36, ST-SH-38, K13, K17 | none (E-KD-8 withdrawn) |
| STOP-3: going back is allowed during the steel work, the device erased first | K7.6 | W1T §T5.2's rows stay selectable (no new lock) |
| Stuck-device escape: the holder is never trapped by an erase that cannot complete | K7.9, K8 | none |
| STOP-4: a SeedHammer out of custody holding the sealed payload leaves the seeds standing while the plates password paper is in the holder's custody; if that paper may also be lost, the seeds are exposed (STOP-A: a brought seed with a new plate here is not brought again; STOP-B: no more deposits, funds moved to the new plan's wallet) | K7.9, K8, K11 (ST-SH-22, ST-Q-02, ST-END-04, ST-END-02) | none |

## K2. The kit-day walk (agent journey walk; the source of K7's refusals and warnings)

One holder, the creator, at the offline computer (the `mr-sitting-stick` at v1) with the SeedHammer, its PD power
supply and blank plates. Plan: the architect's measured 2of3-heir (C:agent-reports/kit-engrave-arch-sealed-extend.md@e14f3fe2a:L28-36):
four seed plates. Each step: what the holder does, what `mr-sitting` does, and every other thing the holder might do,
classified **R** refusal, **W** warning, **D** default, **N** not our concern, **Doc** documentation, with where it is
decided.

| # | Holder | mr-sitting | Divergence (class: where) |
|---|---|---|---|
| J1 | mr-gui spawns `mr-sitting sit` | Start screen as W1T §T9.1 | picotool missing or older than 2.0 while the steel rows are listed (W: ST-SH-20 on the Start screen, K7.1) |
| J2 | draws, passphrases, phone wallet seed | unchanged (base §8.2-§8.5) | none new |
| J3 | each plate: writes the words and ms1 string on paper, types it back | base §11.2 with no I3 write (K3); ST-PL-01 says the steel comes later | holder engraves steel now by typing on the SeedHammer (D: allowed, ST-PL-01's "or") |
| J4 | Hand-back, Mint in mr-gui, wallet check | unchanged (W1T §T9.3-§T10) | wallet check fails or is skipped (D: the steel rows still follow, K3) |
| J5 | `Plates password`: count, source, writes the words down, check | W1T §T9.2 steps 1-7 at the new place (K6) | loses the paper later (D: going back to the row shows the words again, W1T §T9.2 step 7; going back to it never erases the device, K7.6) |
| J6 | `Steel plates`: reads the order of plates (ST-SH-01) | builds the payload(s) (K4) | none |
| J7 | plugs the SeedHammer into the computer in BOOTSEL, presses Enter | writes the plates file, runs `picotool load --verify` (K5) | no SeedHammer here, or wants no steel now (D: `none`, ST-SH-03 `y`; the plates keep their paper copy, Q2's typing fallback); picotool unusable (R: ST-SH-05, then ST-SH-02 again); not in BOOTSEL, unplugged, two boards (R: ST-SH-07 with picotool's line, Enter retries); another RP-series board plugged in by mistake (Doc: ST-SH-02 says "unplug every other board"; picotool refuses two boards; a lone wrong board cannot be told apart, K17 `s3-wrong-board`) |
| J8 | moves the cable to the PD supply, opens Sealed Payload, types the n words, waits ~80 s, cuts plate 1 (~21 min) | waits at ST-SH-08 | wrong password typed on the device (N: S1b §14.5 item 4); device idle wipe at 3:30 (Doc: ST-SH-10's "open the payload again and skip to it"); device refuses the titles, T-1/T-2 (N: a writer defect; K13 `ms_kit_blob_refuses_what_open_refuses` keeps it out of `seal`); "This record does not fit any plate size." (D: `skip`, ST-SH-13) |
| J9 | types plate 1's ms1 string from the steel | compares with plate 1 (K7.3) | mistyped or mis-cut (R: ST-SH-10, again); typed another plate (R: ST-SH-12); typed the words (R: ST-SH-09: the steel holds no words); plate not cut (D: `skip`, ST-SH-13 `y`) |
| J10 | plates 2-4 as J8-J9 | | finds an error and wants to go back to an earlier row now (D: allowed, erase first: ST-SH-21 asks, `y` runs K7.5's erase and then opens the row, `n` stays, K7.6, STOP-3 as ruled); then changes a seed (D: the plates already cut from it must be cut again; `Steel plates` writes a fresh payload of the owed plates only, K7.6); the erase for going back cannot complete (D: the escape, K7.9) |
| J11 | (only with more than one payload) as J7-J9 | K7.4 | none new |
| J12 | plugs the SeedHammer back in BOOTSEL, presses Enter | `picotool erase`, then `picotool save` and a blank check (K7.5) | erase or read-back fails (R: ST-SH-17, Enter retries); region not blank (R: ST-SH-18); wants to keep the payload to cut more copies later (R: there is no way past ST-SH-15 but the erase, round 2 (1); cut extra copies before the erase); cannot erase at all, device lost or broken (D: after one failed try, ST-SH-15 offers the escape: typing `leave the payload on the SeedHammer` takes the holder on without the erase, ST-SH-22 says what to do with the device and the plates password paper, and the session can go back or reach End, K7.9; quitting stays a way out, ST-Q-02 and ST-END-04 name `mr-sitting erase-sealed`, K8; each of these texts says what a SeedHammer out of custody means for the seeds, K19 STOP-4) |
| J13 | End | W1T §T9.5, ST-END-02 says to destroy the plates password paper (K8) | deposits before the steel is done (N: the paper plates are checked backups) |
| J14 | after the sitting, in mr-gui step 6: saves the kit payload plan, runs `mr-sitting kit-write --kit <file>` with the SeedHammer in BOOTSEL | K9.1 | plan edited by hand (R: ST-KIT-02/ST-KIT-03, exit 2); not in BOOTSEL (R: ST-KIT-07, exit 1, run again); wants a sealed kit payload (N: S4 E6-5 item 4 writes no sealing choice; the kit payload is unsealed) |
| J15 | cuts the cards through the kit door, then runs `mr-sitting kit-wipe` | K9.2 | forgets the wipe (N: S4 Part 4 records the choice) |
| J16 | a sitting stopped with the payload on the device, or ended after the escape (K7.9); later | `mr-sitting erase-sealed` (K9.3) | none new |
| J17 | a practice (`mr-sitting practice <case>`), with the SeedHammer emulator open in a browser on the same computer at the address ST-SH-30 prints (`http://127.0.0.1:<port>/`: mr-sitting serves the emulator's files from the stick, K7.8) | both rows after the wallet check (K7.8): writes the practice payload to the emulator file and reads it back; no picotool run | loads the file into the emulator, opens Sealed Payload with the practice plates password, cuts a simulated plate and types its ms1 string from the emulator's drawing (D: no pre-fill at ST-SH-08, K7.8); has no browser or emulator (D: `none`, `y` at ST-SH-03, as in a sitting); the emulator cannot be served (D: ST-SH-37 once, then ST-SH-30's not-served form, which refuses Enter with ST-SH-38: `none`, then `y` at ST-SH-03, K7.8); forgets the emulator's erase button (N: ST-SH-33 asks for it; the emulator's browser tab keeps the practice payload, sealed from the published seeds unless the run was changed (W1T §T12.4), until the tab is closed: ST-SH-39 says to close it) |

## K3. The order of a kit day in `sit` (replaces base §8.1's list; STOP-1 written to (b))

1. Start (base §3.3), ST-START-06.
2. Brought seeds first (base §8.1 step 2, unchanged).
3. Roots. 4. Keys. 5. Phone wallet seed (base §8.1 steps 3-5, unchanged).
6. **Plates**, one at a time (base §11), **on paper**: base §11.2 with no I3 write (K7 replaces base §11.2 step 1's
   "with a RAM folder: I3 now holds this plate" and W1T §T9.2's "Every I3 write … each time a plate's words screen
   opens"): the words screen shows ST-PL-01 (K11) when the `Steel plates` row is listed, else ST-PL-01b (K11). No
   ST-PL-21 is shown anywhere (K11, withdrawn).
7. Write I2 (base §8.1 step 7). 8. The wallet check (W1T §T10), whatever its result or a Skip.
9. **Plates password** (W1T §T9.2 steps 1-7, K6), when listed.
10. **Steel plates** (K7), when listed.
11. End (W1T §T9.5; K8).

Nothing is written outside the RAM folder before step 7 (base, unchanged). **Why after the wallet check (STOP-1):**
a stop during the hours of steel work (a quit, Ctrl-C, a crash, a power cut) then keeps the hand-back, the minted
card and the checked paper plates; before the hand-back it would end the session with ST-END-03 ("The seeds it made
are never used"), losing every draw of the day. Both places put the cuts after the last draw (Q-2).

## K4. I3, the sealed seed payload (replaces base §6's container and W1T §T19.6's; S1b §14 governs its bytes)

### K4.1 Which plates, in which order (the steel set)

The **steel set** is every plate of base §11.1 that has a payload: each root (`KEEP; DO NOT LOAD`), each drawn and
non-creator grown key (`SEED <L>`), each brought key whose ST-PL-12 answer is `y` (`SEED <L>`), and the phone wallet
seed's plate when `hot-plate yes` (`HOT SEED <C>`), whatever its paper check's result (checked or skipped). A creator's
grown key and a brought key checked from its own backup are not in it (base §11.1). **Steel order** (S4's Part 1
order, Q-12): the `SEED <L>` plates by letter A to P, then the `KEEP; DO NOT LOAD` plates by root number, then the
`HOT SEED <C>` plate. Each plate's ms1 string and title are base §6's (`entropy_plate_string` of its entropy; title
rule unchanged).

### K4.2 The split rule (S1b §14.3)

A payload's titles block costs `18 + Σ (7 + len(T))` bytes and may be at most 253; a payload holds at most 23 seed
records (S1b §14.3). The steel set is cut into payloads **in steel order, greedily**: a payload takes the next plate
while both limits hold; the first plate that would break either starts the next payload. So y = 1 for every plate set
of 18 or fewer `SEED` titles alone and for the measured 2of3-heir and 3of5-2heirs sittings; 16 `SEED` plates, one
root and a phone wallet seed give payload 1 = the 16 seeds and the root (250 bytes), payload 2 = the `HOT SEED`
plate alone (17 more would make 267). The 23-record limit cannot bind before the byte limit (the cheapest title,
`SEED <L>`, allows 18), and both are checked. Payloads are numbered 1 to y in that order.

### K4.3 The bytes

Payload x is the MNEMBLOB v2 blob of S1b §14 with: `version` 0x02; `kdf_id` and `aead_id` as v1; offset 11 `pw_form`
= n, the plates password's word count (6 to 12); `iterations` 600,000 (`PLATES_ITERATIONS`); `salt` the session's
(W1T §T9.2 step 6, drawn once); `iv` 12 bytes drawn fresh (`getrandom::fill`, the test seam of W1T §T9.2) **each time
the plates file is written** (K7.2); `pub_len` 0 (no public section); the encrypted section: payload x's ms1 strings
in steel order, then the titles record last, `text:` and the lower-case hex of the titles block
(`refugium-plates 2`, then one `title <T>` line per ms1, in the same order). The key is `plates_key(P, salt,
600_000)` (`crates/mr-codec/src/sitting/sealed.rs@a62727247:L116`, the normalisation S1b §14.5 pins to it), made
once at W1T §T9.2 step 6 and kept as today's `PlatesKey`. The titles record is always written (Q-4). The bytes equal
mnemonic-engrave's `seal_v2` for the same inputs (row `ms_kit_blob_vectors`).

**The plates file** `plates` (RAM folder, mode 0600, atomic write and wipe as base §3.5, unchanged) holds the **region
image** of the payload being written: the blob, then `0xFF` bytes to exactly 65,536 bytes (the NOR erased state, as
S1's `--region` image; the device reads only the bytes the header declares, S1b §14.8). The file holds ciphertext
only; it is the only file of a seed (W1T ST-W-01c stays true).

### K4.4 mr-codec surface (`mr_codec::sitting`)

- **New module `sitting::blob`** (MNEMBLOB v2, the Rust port beside the Go port; replaces the MNEMSYSW plates
  container): `pub const REGION_LEN: usize = 65_536`; `pub struct SealPlate { pub title: String, pub ms1:
  Zeroizing<String> }`; `pub fn seal(plates: &[SealPlate], key: &[u8; 32], salt: &[u8; 16], iv: &[u8; 12], pw_form:
  u8) -> Result<Vec<u8>, BlobError>` (iterations fixed at 600,000; refuses, before returning anything, S1b
  §14.3's two limits first, as `BlobError::Budget { records: usize, block_len: usize }`, Display `<records> seed
  records with a <block_len>-byte titles block do not fit one payload (at most 23 and 253)`, then what S1b §14.4
  checks 6-10 refuse, with `BlobError::Titles(TitlesError)` carrying S1b §14.4's variant
  and Display (`Count` is unreachable from `seal`: one title per plate by type; `open` still returns it, row
  `ms_kit_blob_open_refusals` may add N-count's blob if S1b's generator emits it), and `pw_form` outside 6 ..= 12 as `BlobError::PwForm(u8)` with S1b §14.2's Display); `pub fn open(bytes:
  &[u8], words: &str) -> Result<Opened, BlobError>` (tests only: S1b §14.2's header checks in its order, §14.5's word
  count and list checks before the KDF, the tag, §14.4's checks; `Opened { pw_form: u8, secret: Zeroizing<Vec<String>>,
  titles: Option<Vec<String>> }`; a `version` 1 blob is `BlobError::Version(1)`, Display `unsupported format version
  1`: `sit` never writes v1); `pub fn split(titles: &[&str]) -> Vec<std::ops::Range<usize>>` (K4.2); `pub fn
  titles_block_len(titles: &[&str]) -> usize`; `pub fn region_image(blob: &[u8]) -> Vec<u8>` (panics if `blob.len() >
  REGION_LEN`, which no blob of these limits reaches: 16,450 bytes at most, S1b §14.8).
- **`sitting::sealed` keeps** `PLATES_ITERATIONS`, `words_from_bits`, `check_positions`, `plates_key`,
  `public_data_hash`, `format_hash` (S4 calls the last two by these paths, S4 E6-6) and **gains** `pub fn
  pack_public(records: &[&str]) -> Result<Vec<u8>, SealedError>` (the unsealed systemwide container of S1 §5, byte
  for byte as `me sysw pack --no-passphrase`) and `pub fn open_public(bytes: &[u8]) -> Result<Vec<String>,
  SealedError>` (reads a padded image too). It **loses** `seal`, `open` and `plate_digest` (MNEMSYSW plates, W1T
  §T19.6, §T19.8) and any `SealedError` variant only they return.
- `sitting::payload` (base §6's text form and title rule) is unchanged; `sit` no longer writes its text to disk.

## K5. The writer: picotool (decided; build cost and safety)

**Decision: `mr-sitting` runs `picotool`, the Raspberry Pi tool, with the fixed arguments of K5.2.** Reasons:
(1) it is the transport EPD measured on this SeedHammer II (`picotool load --verify`, read back byte-identical,
`picotool erase -r` back to all-`0xFF`, firmware untouched; me:design/SPEC_encrypted_payload_delivery.md@f7c98cbf:L410-439)
and the one S1b §14.8 names for the erase (Q-6); (2) build cost: a process with fixed argv, its exit code and its
output, testable with a fake `picotool` on `PATH` (K13); (3) safety: no new flash-writing code, so no new way to
write outside the two regions, and nothing secret crosses the process boundary (the plates file is ciphertext; the
kit image is public). **Rejected: a Rust PICOBOOT writer** over usbfs (libc ioctls, no new crate): 400-600 lines of
new USB and flash-protocol code (device discovery, interface claim, bulk transfers, EXCLUSIVE_ACCESS, FLASH_ERASE on
4 KiB, WRITE on 256-byte pages, READ) whose only test of record is hardware, an own flash writer where a bug can
erase the firmware, and an RP2350 datasheet protocol reading to review; it buys only freedom from installing picotool,
which W3's stick ships (K18 item 9). Revisit after v1 with B10's runtime channel.

### K5.1 Finding picotool

Before every write, erase or read, and once at the Start screen (K7.1), `mr-sitting` runs `picotool version` (found
on `PATH` by `std::process::Command`). **Usable** iff it starts, exits 0, and the first line of its stdout is
`picotool v<M>.<rest>` with `<M>` a decimal number at least 2 (RP2350 support; measured 2026-11-22 on the fork
devshell: `picotool v2.2.0-a4 (Linux, GNU-15.2.0, Release)`). Otherwise the `<why>` of ST-SH-05, ST-SH-20 and
ST-KIT-09 is, in this order of test: `no program named picotool is on this computer's PATH` (the spawn's error is
`NotFound`); `it is version <V>, and the SeedHammer needs 2.0 or later` (`<V>` the word after `picotool ` with its
leading `v` cut); `picotool version failed (<detail>)` for anything else (`<detail>`: `exit <code>: <last>`, or the
spawn's OS error).

### K5.2 The commands (exactly; nothing else is ever run)

| Use | argv | Success |
|---|---|---|
| version | `picotool version` | K5.1 |
| write the sealed payload | `picotool load --verify <RAM folder>/plates -t bin -o 0x10E00000` | exit 0 |
| erase the sealed region | `picotool erase -r 0x10E00000 0x10E10000` | exit 0 |
| read the sealed region back | `picotool save -r 0x10E00000 0x10E10000 <RAM folder>/erase-check -t bin` | exit 0, then the blank check (K7.5) |
| write the kit image (K9.1, K9.2) | `picotool load --verify <file> -t bin -o 0x10D00000` | exit 0 |
| erase-sealed (K9.3) | the erase and read-back rows, with `<file>` in place of `<RAM folder>/erase-check` | as above |

The file comes before `-t` and `-o`: picotool 2.2.0-a4 refuses `load --verify -t bin -o 0x10D00000 payload.bin` with
`ERROR: unexpected option: -o`, exit 255 (run 2026-11-22; the gate re-runs it; K18 item 10 for S1's text, Q-7).
Every run: stdin `/dev/null`, stdout and stderr captured (shown only through `<last>`), no timeout, the environment
inherited. `<last>` is the last non-empty line of its stdout, else of its stderr, trailing spaces cut, else `no
output` (picotool writes its errors to stdout: measured, `No accessible RP-series devices in BOOTSEL mode were
found.`, exit 249). Never run: `-f`/`-F`, `-x`, `reboot`, `erase` without `-r`, any other address or verb.

## K6. The `Plates password` row (moved; W1T §T9.2 steps 1-7 otherwise unchanged)

Its place in W1T §T5.1 becomes "immediately after `Wallet check`, before `Steel plates`" (replacing Q-14). It is
listed exactly when `Steel plates` is (K7.1). ST-PW-01 and ST-PW-09 are replaced (K11) because they named the plates
file of W1T §T19.6. Its words are `P`; the session keeps P (`Zeroizing`) and the key as W1T says. In practice
(STOP-2, ruled by Brian 2026-11-22) the row stays, at its new place, with its practice pre-fills and footers
unchanged, and `Steel plates` follows it (K7.8).

## K7. The `Steel plates` row

### K7.1 When it is listed

Listed, with `Plates password`, iff the RAM folder is usable (base §3.5, no ST-RAM-01) and base §11.1 lists at least
one `Plate …` row, decided at start (W1T §T5.1's rule for `Plates password`, unchanged in substance), in a sitting
and in a practice alike (STOP-2 as ruled: practice's steel step is K7.8's). ST-T-20 gains the label `Steel plates`.
On the Start screen (W1T §T9.1) of a sitting (never of a practice: practice runs no picotool, K7.8), when the rows
are listed and K5.1 finds picotool not usable: ST-SH-20, then an empty line, directly before ST-START-06 (line mode:
on stderr at the same place). No answer is asked for it.

### K7.2 Writing payload x

If, when the row opens, the steel set is empty (every brought key answered `n` and no
other plate exists): ST-SH-19 with `no plate of this sitting goes to the SeedHammer`, ST-UI-01, and the row is done;
ST-SH-01 is not shown. Otherwise the row opens with ST-SH-01 and works on the **owed plates** (K7.6; at the row's first entry, the whole steel set), split by K4.2
into payloads 1 to y, and for x = 1 to y:

1. ST-SH-02 (its `<none>` fill: K11). Answers (ASCII case folded, spaces and tabs at the ends cut): empty: go to
   step 2; `none`: ST-SH-03 naming the plates not yet done (K7.3); anything else: ST-SH-04, then ST-SH-02 again. At
   ST-SH-03 (base's y/n reading, ST-UI-02 for any other answer and ST-SH-03 again): `y`: every plate not yet done is
   done as "no steel copy", and the row goes to K7.5 when the device may hold the payload (step 4) and is not left
   holding it (K7.9), else to its end (K7.6); `n`: ST-SH-02 again.
2. K5.1; not usable: ST-SH-05, then step 1.
3. The plates file is written (K4.3, a fresh iv). A failure (the iv draw or the write, base §3.5's paths, ST-LINK-01
   included): ST-HARD-03 (K11) with its `<os error>`, then step 1.
4. `picotool load --verify <RAM folder>/plates -t bin -o 0x10E00000`. **From the moment this starts, the device "may
   hold the payload" until an erase reads back blank (K7.5); a device left holding the payload (K7.9) stops being
   left at this moment.** Exit not 0: ST-SH-07, then step 1. Exit 0: ST-SH-06, then K7.3.

### K7.3 Cutting and reading back

For each plate of payload x, in steel order, k = 1 to m (m = the payload's plates): ST-SH-08, then the holder's
lines up to an empty line (TUI: a multi-line input as base §11.2 step 3's; line mode: lines to an empty line). The
input, its lines joined by one space, is read:

1. ASCII case folded and trimmed, it is exactly `skip`: ST-SH-13; `y`: the plate is done as "no steel copy"; `n`:
   ST-SH-08 again; any other answer: ST-UI-02, then ST-SH-13 again.
2. Otherwise every ASCII space and tab is removed and ASCII upper case is folded to lower. If the result is made
   only of the letters `a`-`z` and the input held 12 or 24 space-separated words: ST-SH-09, then ST-SH-08 again.
3. Otherwise it is read as base §8.2 reads a typed ms1 string (ms-codec; the same reader as base §11.2 step 3). It
   does not read as a 12- or 24-word seed: ST-SH-10 with reason (a), then ST-SH-08 again. Its entropy equals this
   plate's: ST-SH-11, the plate is done as "checked on steel". Equals another plate of the steel set: ST-SH-12, then
   ST-SH-08 again. Neither: ST-SH-10 with reason (b), then ST-SH-08 again.

No passphrase is asked: the paper check already compared the keys (base §11.2 step 4), and the steel plate's words
are the paper plate's when its entropy is. No limit on tries. A typed string is a secret buffer (`Zeroizing`) and is
dropped once compared.

### K7.4 The next payload

When every plate of payload x is done and x < y: ST-SH-14, then K7.2 step 1 for x + 1 (writing payload x + 1
replaces the whole region, so no erase is needed between payloads). When x = y: K7.5.

### K7.5 The erase (round 2 (1): the row is not done without it, or without K7.9's escape)

Run only when a write has started since the last blank erase and the device is not left holding the payload (K7.9),
at the row's end (K7.4's x = y, or K7.2 step 1's `y`) and for going back (K7.6). ST-SH-15 (its `<escape>` fill:
K11; non-empty once an erase try has failed since the last write, K7.2 step 4: ST-SH-05, ST-SH-17 or ST-SH-18 printed
by a try); TUI: an input line, Enter on it; line mode: one line. The answer, ASCII case folded, spaces and tabs at
the ends cut and every inner run of spaces and tabs read as one space: empty: the erase try below; exactly `leave the
payload on the seedhammer` while `<escape>` is not empty: K7.9; anything else: ST-SH-15 again. The try: K5.1 (not
usable: ST-SH-05, then ST-SH-15 again); any entry at `<RAM folder>/erase-check` is removed first as base §3.5's atomic write removes one at `<path>.tmp` (a link:
ST-LINK-01); `picotool erase -r 0x10E00000 0x10E10000` (exit not 0: ST-SH-17 with `<why>` (a)); `picotool save -r
0x10E00000 0x10E10000 <RAM folder>/erase-check -t bin` (exit not 0: ST-SH-17 (a)); the file is opened with
`O_NOFOLLOW` and read (an error, or a length other than 65,536: ST-SH-17 (b)); `<b>` = the number of its bytes that
are not `0xFF`: `<b>` > 0: ST-SH-18; `<b>` = 0: ST-SH-16, the device no longer may hold the payload, and K7.6 goes
on (the row's end, or the going back the holder asked for). The file is then wiped (base §3.5's one-file wipe; a failure, ST-HARD-02) whatever the result. After ST-SH-17 or ST-SH-18:
ST-SH-15 again (now with `<escape>`). There is no `none` and no skip here: the ways on are the erase and, after a
failed try, the escape (K7.9); the ways out are quitting (TUI Ctrl-Q, W1T §T8) or the end of input in line mode, each
a stop (K8). In the TUI, Esc opens the step list as on any screen (W1T §T4); going back from there is K7.6's.

### K7.6 The row's end, going back, and what a change does

**The row's end.** After K7.5's ST-SH-16 at the row's end, after K7.9's escape at the row's end, or when no write
ran: ST-SH-19 with the plates "checked on steel" and those with "no steel copy" (K11 fills; its `<left>` part when the
device is left holding the payload, K7.9), then ST-UI-01; the row is done. Entered again when done: ST-SH-19 again
and ST-UI-01; nothing is written.

**Current and owed.** A plate's steel copy is **current** when its read-back matched (ST-SH-11) the plate's entropy
as the session holds it now. A plate is **owed** when it is in the steel set, its steel copy is not current, and it is
not marked "no steel copy" since its last change. Each entry of the row that writes works on the owed plates only
(K7.2): plates whose steel copy is current are never cut again.

**Going back while the device may hold the payload (STOP-3, ruled by Brian 2026-11-22: allowed, the device erased
first).** While the device may hold the payload and is not left holding it (K7.2 step 4 until K7.5's ST-SH-16 or
K7.9's escape), the rows before `Steel plates` keep W1T §T5.2's marks and stay selectable: there is no lock. Enter in
the step list on any of them but `Plates password` shows ST-SH-21 (`<row>` that row's label) as an overlay (W1T §T3.3
item 7, a box titled `Erase first`; the key line ST-T-09):

- `n` or Esc: the overlay closes; the list keeps its focus; nothing is erased and nothing else changes.
- `y`: the overlay closes and the `Steel plates` screen shows K7.5 from ST-SH-15, with the **going back to that row
  pending**. On ST-SH-16: ST-UI-01, then that row's screen opens (W1T §T6). On K7.9's escape: ST-SH-22, ST-UI-01, then
  that row's screen opens. Until then, Esc opens the step list (W1T §T4): Esc again goes back to ST-SH-15 with the
  going back still pending; Enter on another row but `Plates password` and `Steel plates` shows ST-SH-21 for it (`y`
  makes it the pending row, `n` keeps the pending one); Enter on `Steel plates` drops the going back (below).

`Plates password` needs no erase: Enter on it opens its screen with no overlay (going back there only shows the words
again, W1T §T9.2 step 7), and the device still may hold the payload; it drops a pending going back. Enter on `Steel plates` while its work is under
way (a write has run and the row is not done) and no going back is pending, or to drop a pending one, shows the prompt
the row was at before the holder left it or before the overlay (K7.2 step 1's ST-SH-02, K7.3's ST-SH-08 for the plate
it was at, ST-SH-13, or K7.5's ST-SH-15), its input empty (W1T §T6). `End` is selectable only once `Steel plates` is
done (W1T §T5.2's order rule, unchanged). After K7.9's escape, until the next write, going back asks nothing (there is
nothing left to erase that mr-sitting can erase).

**After the going back's erase (or escape).** The plates done so far stay done ("checked on steel" while current, "no
steel copy"); the payload the device held is gone (or left, K7.9). The row is done when no plate is owed (ST-SH-19
then shows at its next entry); otherwise it is not done, with W1T §T5.2's mark for a row not done, and its next entry
starts K7.2 at ST-SH-01 with the owed plates: a fresh payload (K4.2's split made anew, payloads numbered from 1, a
fresh iv at each write, K4.3).

**Changes.** A change (W1T §T7.2) that changes a steel-set plate's entropy (a root's or a drawn seed's `random bits`,
a brought seed's `words`, the phone wallet seed) makes that plate's steel copy not current and its "no steel copy" mark
void, so the plate is owed again; an ST-PL-12 answer changed `n` to `y` adds an owed plate to the steel set. Either
marks `Steel plates` `!` when it is done (W1T §T7.2's table's last row, E-KD-7); a row not done stays not done. A
passphrase change does not (the words do not change, W1T §T7.3). Entered again when `!` or not done: K7.2 from
ST-SH-01 with the owed plates, in a fresh payload; plates already cut from a seed that changed are among the plates
ST-BK-02 already tells the holder to destroy ("its plate"), and ST-SH-21 told the holder before the erase that they
must be cut again. The cost table (W1T §T7.3) is unchanged: the steel work is not a cost of its own.

### K7.7 Line mode

Every text above prints on stderr at its place; one line per answer, a read-back to its empty line. The end of input
at any prompt of the two rows is a stop (K8). No overlay (line mode never goes back, W1T §T14); K7.9's escape is
typed at ST-SH-15 as in the TUI.

### K7.8 Practice: the steel step against the SeedHammer emulator (STOP-2, ruled by Brian 2026-11-22)

In `mr-sitting practice` (W1T §T12) both rows are listed (K7.1) and run as K7.2 to K7.7 say, with the **SeedHammer
emulator** (the fork's `sh:cmd/emu`, a page that mr-sitting serves on `127.0.0.1` and the holder opens in a browser on
the same computer, below; K18 item 13 is what it must gain) in the device's place. No real device is touched: a practice never runs picotool, not even `picotool version` (no
ST-SH-20, ST-SH-05, ST-SH-07, ST-SH-17 or ST-SH-18 is ever shown in practice). The practice payload is K4.3's, sealed
from the case's published seeds under the published practice plates password (W1T §T12.3), every input published but
the iv; it holds no secret unless the run is changed (W1T §T12.4: a value the holder typed in place of a
pre-fill, such as a seed's words or the plates password's source, is then sealed in it), so the emulator file is kept and
wiped as the plates file is (below).

- **The emulator file** `<RAM folder>/refugium-emulator-<plan-id>.bin` (the RAM folder of base §3.5, beside the
  plates file; every text prints it as its absolute path, e.g.
  `/run/user/1000/refugium-sitting/refugium-emulator-70000007.bin`; mode 0600; base §3.5's atomic write) stands for
  the sealed region. It is not a practice file: the practice folder (W1T §T12.1) never holds it and ST-PR-05 does not
  look for it (E-KD-8 withdrawn). K7.1 lists the rows only with a usable RAM folder, so it always has one. When it is
  written, erased and wiped: K7.2 and K7.5 below, and **Ends**.
- **The emulator page** (Brian 2026-11-22: served by mr-sitting; K18 item 13 (e)). The emulator's three built files,
  `index.html`, `wasm_exec.js` and `emu.wasm` (`sh:cmd/emu/build.sh`'s output), are in the folder
  `/usr/share/mr-sitting/emulator/` (W3's stick puts them there; no flag or environment variable names another
  folder). When the practice's `Steel plates` row first shows ST-SH-30 (K7.2 step 1 of its first payload), and only
  then, mr-sitting reads the three files whole into memory, in that order, and listens on `127.0.0.1` port 8270, or,
  if that bind fails for any reason, on `127.0.0.1:0` (a port the OS chooses). It serves each connection on a thread of its own, at most 8 at once (a ninth is closed at once with no response), and prints nothing: a request head (request line and headers, to the empty line) not read whole within 5 seconds of the accept, or longer than 8,192 bytes, closes the connection with no response; a response write that makes no progress for 5 seconds closes the connection; `GET /` and `GET /index.html` give `index.html` with
  `Content-Type: text/html; charset=utf-8`; `GET /wasm_exec.js` gives `wasm_exec.js` with `Content-Type:
  text/javascript; charset=utf-8`; `GET /emu.wasm` gives `emu.wasm` with `Content-Type: application/wasm` (the page's
  `WebAssembly.instantiateStreaming` refuses any other type); each `HTTP/1.1 200 OK` with `Content-Length`,
  `Cache-Control: no-store` and `Connection: close`, the body the file's bytes; any other request (another method or
  path): `HTTP/1.1 404 Not Found` with `Content-Length: 0` and `Connection: close`. ST-SH-30's `<open>` then names
  `http://127.0.0.1:<port>/`, `<port>` the one it listens on, in decimal. If a file cannot be read, or neither bind
  succeeds, nothing is served: ST-SH-37 is shown once, just before that first ST-SH-30, with `<detail>` `<path>: <OS
  error>` for the first file in that order that cannot be read, or `127.0.0.1:0: <OS error>` (the second bind's);
  every ST-SH-30 of the practice then has its **not-served form** (K11: its `<open>` is ST-SH-38's text and its
  `<none>` is empty), and there is no second try. At the not-served form Enter is refused (Brian 2026-11-22, review r2
  M-3): an empty answer, and any answer but `none` (in place of ST-SH-04), shows ST-SH-38, then ST-SH-30 again (TUI:
  ST-SH-38 stays above the prompt until the next answer is taken, W1T §T9.2's refusal rule; line mode: ST-SH-38 on
  stderr, then ST-SH-30 again, K7.7). `none` is K7.2 step 1's: ST-SH-03; `y`: every owed plate is done as "no steel
  copy" and, no write having run, the row ends (K7.6: ST-SH-19, ST-UI-01) with no erase; `n`: ST-SH-30 again. So a
  practice that serves nothing never runs K7.2 steps 3 and 4: neither the plates file nor the emulator file is
  written. Going back (K7.6: no write ran, so no overlay) and the end of input (a stop, K7.7) are as at the served
  form; ST-SH-30 has no `skip` (that is ST-SH-08's, K7.3, never reached here). The server stops when the practice session ends, by any
  end (End, a quit, a stop), before mr-sitting exits; from then on a connect to its port is refused, and a connection still open is closed within 5 seconds. It serves those
  three public files only: the emulator file is never served (the holder loads it with the page's `Load sealed
  region`, K18 item 13 (b)). The folder and the first port are a test seam (in the unit test, not in the binary's
  flags, as W1T §T9.2's RNG seam).
- **K7.2** in practice: step 1 shows ST-SH-30 in place of ST-SH-02 (its answers and `<none>` fills as ST-SH-02's,
  with K11's practice wording, but at its not-served form, above); step 2 is skipped; step 3 writes the plates file as in a sitting (K4.3, a fresh iv);
  step 4: the emulator file is written with the plates file's 65,536 bytes, then opened with `O_NOFOLLOW` and read
  back and compared byte for byte. **From the moment the write starts, the device (here the emulator file) "may hold
  the payload"**, as in a sitting. A failure (the write, the read, a length other than 65,536, or a byte that
  differs): ST-SH-31, then step 1. Success: ST-SH-32, then K7.3.
- **K7.3** in practice: unchanged, and ST-SH-08 has **no pre-fill**: the holder types each plate's ms1 string from
  the emulator's drawing of the cut plate. No prompt of the `Steel plates` row has a pre-fill (an exception to W1T
  §T12.2 item 2, E-KD-9; line mode: no ST-PR-09 on their lines); ST-SH-30's (served form) and ST-SH-33's empty answer already mean go on.
- **K7.5** in practice: ST-SH-33 in place of ST-SH-15 (its `<escape>` fill and answers as ST-SH-15's); the try: any
  entry at `<RAM folder>/erase-check` is removed as in a sitting, then the emulator file is written with 65,536 `0xFF`
  bytes (base §3.5's atomic write), opened with `O_NOFOLLOW` and read back; a failure of the write or the read, or a
  length other than 65,536: ST-SH-34 with `<detail>` the OS error or `it read back <len> bytes, not 65536`; `<b>` > 0
  bytes not `0xFF`: ST-SH-34 with `<detail>` `<b> of 65536 bytes are not erased`; `<b>` = 0: ST-SH-35, and the device
  no longer may hold the payload. After ST-SH-34: ST-SH-33 again, now with `<escape>`.
- **K7.6** in practice: as in a sitting; ST-SH-21's `<how>` is its practice fill (K11).
- **K7.9** in practice: the same phrase; ST-SH-36 in place of ST-SH-22; the emulator file keeps whatever it holds
  until the wipe at the session's end (**Ends** below).
- **Ends** in practice: ST-SH-39 (the emulator's tab) is printed as a final line, before ST-END-02, ST-END-03 or ST-END-04, whenever the page was served and the emulator file was written (not for the not-served form, nor a run with no write); the signal fallback prints no new text. ST-Q-02's and ST-END-04's `<device>` and ST-END-02's `<left>` are always empty (the practice
  payload is published; K8). The plates file and the emulator file, both in the RAM folder, are wiped with it by base
  §3.5's wipe at every end and stop (End, a TUI quit, the end of input in line mode, SIGINT, SIGTERM, SIGHUP, a panic):
  each overwritten in place with zero bytes of its length, `fsync`ed and unlinked, then the folder removed, whatever the
  file held (a payload, or the `0xFF` bytes of an erase). A `none` at a later payload's ST-SH-30 (a write has run):
  ST-SH-03, `y`, then K7.5's ST-SH-33 erases the file to `0xFF` (ST-SH-35); going back erases it the same way first
  (K7.6); no erase deletes it: the wipe at the end does. After a kill (SIGKILL) or a crash that skips the wipe, the
  next `sit` or `practice` start's stale wipe (base §3.5, ST-START-01) wipes it the same way before any input file is
  read; a power loss loses it with the RAM. Nothing of the steel step is ever in the practice folder.
- **Footer** (W1T §T12.5): every screen of the `Steel plates` row shows ST-PF-28 (`<case tags>` `steel plates`); the
  words screens show ST-PF-11 as K11 replaces it.

### K7.9 The stuck-device escape (Brian 2026-11-22: "add stuck device escape")

The holder is never trapped by an erase that cannot complete (the SeedHammer lost or broken, picotool failing, the
region not reading back blank). After one failed erase try since the last write (ST-SH-05, ST-SH-17 or ST-SH-18;
practice: ST-SH-34), whether the try was for the row's end or for going back,
ST-SH-15 (practice: ST-SH-33) shows its `<escape>` fill, and the typed acknowledgement `leave the payload on the
SeedHammer` (read as K7.5 says: case, the ends and inner runs of spaces do not matter) takes the holder on without the
erase. There is no retry count: Enter tries again as often as the holder likes, and the phrase is refused (ST-SH-15
again) before the first failed try. On the phrase:

1. ST-SH-22 (practice: ST-SH-36), then ST-UI-01. Nothing is run on the device. `<RAM folder>/erase-check` is absent
   (each try wipes it).
2. The device is **left holding the payload**: it still may hold the payload for K8's texts (ST-Q-02, ST-END-04) and
   ST-END-02's `<left>`, but K7.5 is not run for it again and going back asks nothing (K7.6) until the next write
   (K7.2 step 4); that write's own K7.5 then runs again, with its own escape. K8's texts and ST-END-02's `<left>` keep naming the device for the rest of the sitting, even after a later erase reads back blank (it may have been another SeedHammer).
3. Then, when the K7.5 was the row's end: K7.6's row end (ST-SH-19 with its `<left>` part); `End` is then selectable
   (W1T §T5.2), and End shows ST-END-02 with `<left>` (K8). When it was for going back: the pending row's screen opens
   (K7.6), and the row's owed plates are as K7.6 says.

What the holder is told (ST-SH-22, and again at End or a stop): keep the SeedHammer in their custody; before it leaves
their custody, connect it in BOOTSEL and run `mr-sitting erase-sealed` (K9.3) until it reports the region blank; then
destroy the plates password paper (the order of ST-Q-02 and ST-END-04, unchanged); if the SeedHammer is already out
of their custody, destroy the paper when the sitting ends. The paper plates and every steel plate checked on steel
stay good: the escape changes no seed. A SeedHammer out of their custody while it may hold the sealed payload (K19
STOP-4, ruled by Brian 2026-11-22): the seeds stand while the plates password paper is in their custody (destroying it
counts as keeping it); if that paper may also be lost, the seeds on the payload are exposed: the holder runs the plan
again, does not bring again a seed they brought and made a new plate for here (they bring a different seed and move
any other funds that seed holds), deposits nothing more to this wallet and, once the new plan's wallet exists, moves
all funds in this wallet to it. ST-SH-22, ST-Q-02, ST-END-04 and ST-END-02's `<left>` each say so (K11); practice's
texts (ST-SH-36, and the empty `<device>` and `<left>`, K7.8) say nothing of it.

## K8. Ends and stops

- **Normal end.** W1T §T9.5 unchanged but ST-END-02, which gains `<pw>` and `<left>` (K11): the holder destroys the
  plates password paper once the session is over (round 2: "password never outlives the sitting"); when the device
  is left holding the payload (K7.9), `<left>` follows the paper's destruction with the order to run `mr-sitting erase-sealed` before the
  SeedHammer leaves their custody (practice: `<left>` empty).
- **A stop while the device may hold the payload** (K7.2 step 4 to ST-SH-16, a device left holding it included,
  K7.9): the wipe of base §3.5 runs as for any
  stop; ST-Q-02 (TUI quit question), ST-END-04 (the stop text after the hand-back) and ST-END-17 (base §3.5's 5 second fallback in place of ST-END-04, E-SIT-62) gain `<device>` (K11), naming
  `mr-sitting erase-sealed` and what a SeedHammer out of custody means for the seeds (K19 STOP-4; in practice
  `<device>` is empty: no device is touched, K7.8). Under K3's order no such stop can come before the hand-back, so ST-Q-01, ST-END-03
  and ST-END-16 are unchanged. On the approval -2 route steel comes before the hand-back: SPEC_backup_workflow 3.2 sets the quit question and the stop texts there. ST-END-18 is unchanged too: it prints only after the session's own ST-END-03 or ST-END-04, and the device
  may hold the payload from the moment K7.2 step 4's `picotool load` starts, so an ST-END-04 printed from then on already carries `<device>`.
- No new exit code: a stop is exit 1 (base §3.2).

## K9. New subcommands (Linux only, as every subcommand; none reads a secret)

Each runs base §3.3 step 1 (arguments) and then only its own steps: no lock, hardening, stick detection, network test,
logging-terminal check or mode (they read no secret; the sealed region holds ciphertext). Each needs a usable
`$XDG_RUNTIME_DIR` (base §3.5's tmpfs or ramfs test, without E-SIT-45's check of `refugium-sitting`, a folder these commands never use; ST-KIT-05, exit 2) for the one file picotool reads or writes,
`$XDG_RUNTIME_DIR/refugium-device-<pid>.bin`, created `O_CREAT | O_EXCL`, mode 0600 (any failure: ST-KIT-13, exit 2),
and unlinked before the exit whatever the result. Each catches SIGINT, SIGTERM and SIGHUP from its start with a handler that only notes the signal (picotool, started with `exec`, keeps their default action, so a terminal's Ctrl-C still ends it). A signal noted when the RAM folder and K5.1 have passed and before the file is made gives ST-KIT-14, exit 1, and no device step runs; a signal during a device step lets that picotool run end, and the command reports its result as it would without the signal; a signal noted after the file is made and outside a picotool run is not acted on either. Either way the file is overwritten with zeros and unlinked before the exit. K5.1 runs before any device step (not usable: ST-KIT-09, exit 2).

### K9.1 `mr-sitting kit-write --kit <FILE>`

Writes S4's kit payload plan (S4 E6-5) to the SeedHammer's kit region, exactly as S4 E6-10 item 6 asks (Q-11), in
this order: read the file (ST-KIT-01); the grammar (below; ST-KIT-02); the digest (ST-KIT-03); pack and read back
(ST-KIT-04); the RAM folder (ST-KIT-05); K5.1 (ST-KIT-09); write the image (the packed container, `0xFF` to 65,536
bytes) to the file (ST-KIT-13); `picotool load --verify <file> -t bin -o 0x10D00000` (exit not 0: ST-KIT-07 with
`written`, exit 1; exit 0: ST-KIT-06, exit 0).

**The grammar** (S4 E6-5 item 2, read strictly; the first failure is reported, `<n>` its 1-based line): every byte is
`0x0A` or `0x20`-`0x7E` and the file ends with `0x0A` and holds no empty line (reason r1, at the first offending line,
or the last line for a missing final LF); line 1 is exactly `refugium-kit-payload 1` (r2); line 2 is `set ` and 16
characters of `0-9a-f` (r3); line 3 is `payload <x> of <y>`, decimals with no leading zero, 1 ≤ x ≤ y (r4); line 4 is
`digest ` and 8 groups of 4 characters of `0-9a-f` joined by one space (r5); line 5 is `records <R>`, a decimal with
no leading zero, 1 ≤ R ≤ 255 (r6); then, from line 6, one or more cards, each `card <k> <kind>` with k = 1 for the
first and one more for each next, `<kind>` one of `mr1`, `mk1`, `md1` (r7 at a line where a card line is due and the
line is not one), followed by one or more `record <string>` lines (r8 when a card line is followed directly by a card
line or `end`, at the card line), each `<string>` starting with its card's `<kind>` and then holding only characters of
`qpzry9x8gf2tvdw0s3jn54khce6mua7l`, at least one (r9); after the last card's last record, exactly `end` (r10 at the
line that is neither a `record`, a `card` nor `end`, or at the last line when `end` is missing); nothing after `end`
(r11, at the first line after it). Then the record lines counted: not R: r12 at line 5; the records joined by one LF
longer than 32,734 bytes: r13 at line 5. The `set` value is not compared with the records (the digest binds them),
and `payload <x> of <y>` is echoed in ST-KIT-06 only. The plan is not decoded as cards (S1 §14j STOP-1 ruled
framing only; S1 §14i's "must satisfy §14c and §14d", Q-13, is met by mr-gui writing mr's own strings, and the
SeedHammer's admission refuses at load before any cut).

**The digest.** `format_hash(&public_data_hash(&records, false))` over the record strings in order (S4 E6-6); not
equal to line 4's value: ST-KIT-03.

**Pack and read back.** `pack_public(&records)`; then `open_public` of the packed bytes must return the same records
in the same order, and `public_data_hash` of them must equal line 4's; otherwise ST-KIT-04 with `<why>` the first
difference (`the packer refused them: <error>`, `record <i> differs`, `<got> records, not <R>`, `the digest of the records read back differs`; `<error>` is mr-codec's `SealedError` as Rust's `{:?}` prints it, e.g. `BadRecord(0)`; `<i>` counts from 0, as `BadRecord`'s does), exit 2 (a defect,
never the holder's).

### K9.2 `mr-sitting kit-wipe`

S4's "wipe payload" (Q-11): a full-region image of 65,536 random bytes (`getrandom::fill`; S1 §5.5's default fill,
random, Q-8), written with `picotool load --verify <file> -t bin -o 0x10D00000`. Exit 0: ST-KIT-08, exit 0;
otherwise ST-KIT-07 with `written`, exit 1. The random bytes are not secret and are not kept. It never reads or erases
the sealed payload region at 0x10E00000: what is there may be a payload the holder still needs. ST-KIT-08 says so and names
`mr-sitting erase-sealed` (K9.3). `kit-write` (K9.1) does not touch that region either and prints no line about it.

### K9.3 `mr-sitting erase-sealed`

For a sitting that stopped with its payload on the device (K8): K7.5's erase and blank check, with the file of K9:
`picotool erase -r 0x10E00000 0x10E10000` (exit not 0: ST-KIT-07 with `erased`, exit 1); `picotool save -r
0x10E00000 0x10E10000 <file> -t bin` (exit not 0: ST-KIT-07 with `erased`, exit 1); the read (ST-KIT-12, exit 1);
`<b>` > 0: ST-KIT-11, exit 1; `<b>` = 0: ST-KIT-10, exit 0. The file is overwritten with zeros and unlinked before the
exit (it may hold ciphertext).

### K9.4 `--help`

Clap's, with these doc lines (top line extended): the top line reads "`mr-sitting`: the plan-driven sitting, `verify`,
`root`, `child`, `practice`, `glossary`, `kit-write`, `kit-wipe`, `erase-sealed`"; `kit-write`: "Write a kit payload plan from
mr-gui to the SeedHammer (in BOOTSEL)"; its `--kit <FILE>`: "The kit payload plan file mr-gui saved"; `kit-wipe`:
"Overwrite the SeedHammer's kit payload with random bytes (in BOOTSEL)"; `erase-sealed`: "Erase a sitting's sealed
payload from the SeedHammer (in BOOTSEL)".

## K10. U1 decided: seeds across Mint

The session already holds its seeds across Mint: the wallet check (W1T §T10) runs after mr-gui mints from the
hand-back. S3 uses that span only for the wallet check and the steel plates (K3). It does **not** add the public kit
strings to the sitting's payload (round 2: mr1 and mk1 stay out of Sealed Payload in v1; S1b §14.1) and `sit` never
writes the kit payload: `kit-write` (K9.1) does, after the sitting, holding no seed. So U1 (Q-16) is answered: yes,
and no combined seed-and-public payload exists in v1.

## K11. Printed texts (new, replaced or withdrawn; every new text PROPOSED for WORDING_REVIEW)

Channels as base §15 (T the TUI screen, line mode stderr; E stderr). `<PLATE>` is base's form (`root <n>'s plate "KEEP;
DO NOT LOAD"`, `seed <L>'s plate "SEED <L>"`, `the phone wallet seed's plate "HOT SEED <C>"`). `<list>` is a list of
plates, each `"<TITLE>"`, in steel order, joined by `, `.

| Id | Ch | Text |
|---|---|---|
| ST-PL-01 | T | replaces the base and W1T texts: `make plate "<TITLE>" now: write these words and the ms1 string on paper under the title "<TITLE>", or engrave them on steel by typing them on the SeedHammer. After the wallet check, this sitting's steel plates step can have the SeedHammer cut this plate on steel from a sealed payload. Press Enter when the plate is done` (K3 step 6: when `Steel plates` is listed) |
| ST-PL-01b | T | replaces the base text: `make plate "<TITLE>" now: write these words and the ms1 string on paper, or engrave them on steel by typing them on the SeedHammer, under the title "<TITLE>". This sitting has no steel plates step: this computer has no RAM-only folder for the plates file. Press Enter when the plate is done` (K3 step 6: when `Steel plates` is not listed) |
| ST-PL-21 | T | withdrawn: a secrets-only MNEMBLOB has no Payload Digest (EPD §6.6, S1b §14.1) |
| ST-HARD-03 | T | replaces the base text: `warning: the plates file could not be written (<os error>): the SeedHammer was not written` (K7.2 step 3; then ST-SH-02) |
| ST-PW-01 | T | replaces the W1T text: `plates password. The SeedHammer cuts this sitting's seed plates on steel from a sealed payload, encrypted with this password: you type its words on the SeedHammer to open it. The password is words from the BIP-39 English list, drawn at random: you do not choose them, and you will write them down. It is not a seed passphrase and goes on no plate. mr-sitting erases the payload from the SeedHammer before the sitting ends; then destroy the paper. How many words, from 6 to 12? More words are stronger. Press Enter for 6, or type 6 to 12:` |
| ST-PW-09 | T | replaces the W1T text: `plates password set: the sealed payload for the SeedHammer is encrypted with it` |
| ST-SH-01 | T | `steel plates: the SeedHammer can cut <list> on steel from <payloads>. For each payload, mr-sitting writes it to the SeedHammer; you open it there with the plates password (about 80 seconds) and cut its plates (about 21 minutes each); then you type each steel plate here to check it. Last, mr-sitting erases the payload from the SeedHammer: the sitting cannot end before that.` (`<payloads>`: `one sealed payload` when y = 1, else `<y> sealed payloads, one after another`) |
| ST-SH-02 | T | `payload <x> of <y>: connect the SeedHammer to this computer in BOOTSEL: unplug every other board from this computer, then hold the SeedHammer's BOOTSEL button while you plug its USB cable into this computer, and let go. Press Enter when it is connected<none>` (`<none>`: `, or type none to cut no steel plate in this sitting` when no write has run in the session; `, or type none to cut no more steel plates (mr-sitting then erases the SeedHammer)` while the device may hold the payload and is not left holding it (K7.2 step 4, K7.9: where ST-SH-03's `y` goes to K7.5); `, or type none to cut no more steel plates in this sitting` otherwise (an erase read back blank, or the device is left holding the payload)) |
| ST-SH-03 | T | `cut no more steel plates in this sitting? <list> then keep only their paper copy: you can type their words on the SeedHammer later. (y/n)` (`<list>`: the plates not yet done) |
| ST-SH-04 | T | `press Enter, or type none` |
| ST-SH-05 | T | `picotool, the program that writes the SeedHammer, cannot be used: <why>. Install picotool 2.0 or later to write the SeedHammer from this computer` (`<why>`: K5.1) |
| ST-SH-06 | T | `payload <x> of <y> is written to the SeedHammer and read back the same. Now unplug it from this computer, connect it to its power supply, open Sealed Payload and type the <n> words of the plates password; it then works for about 80 seconds. Cut the plates it offers, in this order: <list>. Type each plate here once it is cut.` (`<list>`: payload x's plates) |
| ST-SH-07 | T | `the SeedHammer was not written (picotool exit <code>: <last>): check that it is the only board plugged into this computer and that it is in BOOTSEL` |
| ST-SH-08 | T | `steel plate <k> of <m>, <PLATE>: once the SeedHammer has cut it, type its ms1 string from the steel (spaces and capitals do not matter), then an empty line. If it was not cut, type skip` |
| ST-SH-09 | T | `those are words: the steel plate holds the ms1 string, not the words; type the ms1 string` |
| ST-SH-10 | T | `<PLATE> on steel does not match: <reason>. Type it again from the steel; if it fails again, cut it again (on the SeedHammer: open the payload again and skip to it), then type it` (`<reason>`: (a) `the ms1 string does not read as a seed: a character is mistyped or mis-cut`; (b) `this reads as a different seed. Check the plate label and the record`) |
| ST-SH-11 | T | `<PLATE> on steel is checked: it matches` |
| ST-SH-12 | T | `this is <OTHER>, not <PLATE>: type <PLATE>` (`<OTHER>` in `<PLATE>`'s form) |
| ST-SH-13 | T | `leave <PLATE> without a steel copy from this sitting? It keeps only its paper copy; you can type its words on the SeedHammer later. (y/n)` |
| ST-SH-14 | T | `payload <x> of <y> is done; payload <x+1> holds <list>.` (`<list>`: payload x + 1's plates) |
| ST-SH-15 | T | `erase the sealed payload from the SeedHammer now: connect it to this computer in BOOTSEL (unplug every other board, then hold the SeedHammer's BOOTSEL button while you plug its USB cable into this computer, and let go). Press Enter when it is connected<escape>` (`<escape>`: `; the sitting cannot end before this is done` until an erase try has failed since the last write; then `. If it cannot be erased (it is lost or broken, or this keeps failing), type leave the payload on the SeedHammer to go on without erasing it`, K7.9) |
| ST-SH-16 | T | `the SeedHammer's sealed payload region is erased and reads back blank: no payload of this sitting is left on it` |
| ST-SH-17 | T | `the SeedHammer was not erased (<why>): check that it is the only board plugged into this computer and that it is in BOOTSEL` (`<why>`: (a) `picotool exit <code>: <last>`; (b) `its region could not be read back: <detail>`, `<detail>` the OS error or `it read back <len> bytes, not 65536`) |
| ST-SH-18 | T | `the SeedHammer's sealed payload region did not read back blank (<b> of 65536 bytes are not erased): erase it again` |
| ST-SH-19 | T | `steel plates: <done>` (`<done>`: `checked on steel: <list>` and `no steel copy: <list>`, each only when its list is not empty, then the `<left>` part when the device is left holding the payload (K7.9): `the SeedHammer was not erased: run mr-sitting erase-sealed before it leaves your custody` (practice: `the emulator file was not erased`), all joined by `; `; or `no plate of this sitting goes to the SeedHammer`) |
| ST-SH-20 | T | `warning: picotool, the program that writes the SeedHammer, cannot be used: <why>. The steel plates step after the wallet check needs it: install picotool 2.0 or later before then, or make the steel plates by typing their words on the SeedHammer` (K7.1) |
| ST-SH-21 | T | replaces draft 1's lock text: `go back to <row>? First mr-sitting erases this sitting's sealed payload from <device>, which may still hold it: <how>. A plate already cut on steel from a seed you then change must be cut again. Erase it and go back?` (K7.6; an overlay titled `Erase first`, key line ST-T-09; `<row>` the row's label; `<device>`: `the SeedHammer`, practice `the SeedHammer emulator file`; `<how>`: `connect the SeedHammer to this computer in BOOTSEL when asked`, practice `press the emulator's Erase sealed region button when asked`) |
| ST-SH-22 | T | `the SeedHammer was not erased and may still hold this sitting's sealed payload; mr-sitting goes on without erasing it. Keep the SeedHammer in your custody: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed until it says the region reads back blank. If the SeedHammer is already out of your custody, your seeds stand while the plates password paper is in your custody: destroy it when this sitting ends. If that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it. Your paper plates and the steel plates checked here stay good while the plates password paper is in your custody.` (K7.9, K19 STOP-4) |
| ST-SH-30 | T | `payload <x> of <y>: practice writes it to a file for the SeedHammer emulator, never to a SeedHammer. <open><none>` (K7.8, in place of ST-SH-02; `<open>`: `Open http://127.0.0.1:<port>/ in a browser on this computer: mr-sitting serves the SeedHammer emulator there until this practice ends. Press Enter when it is open` while K7.8's server runs; ST-SH-38's text when ST-SH-37 was shown (the not-served form; K7.8: Enter refused); `<none>`: empty in the not-served form; otherwise `, or type none to cut no steel plate in this practice` when no write has run in the session; `, or type none to cut no more steel plates (mr-sitting then erases the emulator file)` while the emulator file may hold the payload and is not left holding it (K7.8, K7.9); `, or type none to cut no more steel plates in this practice` otherwise) |
| ST-SH-31 | T | `warning: the emulator file <path> was not written (<detail>)` (K7.8; `<detail>`: the OS error, `it read back <len> bytes, not 65536`, or `it read back different bytes`; then ST-SH-30) |
| ST-SH-32 | T | `payload <x> of <y> is written to the emulator file <path> and read back the same. In the SeedHammer emulator, load that file with Load sealed region. If asked to load a systemwide payload after restart, choose SKIP. Open Sealed Payload and type the <n> words of the plates password; it then works for about 80 seconds. Cut the plates it offers, in this order: <list>; the emulator draws each plate beside its screen. Type each plate here from that drawing once it is cut.` (K7.8, in place of ST-SH-06; `<list>`: payload x's plates) |
| ST-SH-33 | T | `erase the practice payload: press the SeedHammer emulator's Erase sealed region button, then press Enter here; mr-sitting then erases the emulator file <path><escape>` (K7.8, in place of ST-SH-15; `<escape>`: `; the practice cannot end before this is done` until an erase try has failed since the last write; then `. If it cannot be erased, type leave the payload on the SeedHammer to go on without erasing it`) |
| ST-SH-34 | T | `the emulator file <path> was not erased (<detail>)` (K7.8; `<detail>`: the OS error, `it read back <len> bytes, not 65536`, or `<b> of 65536 bytes are not erased`; then ST-SH-33) |
| ST-SH-35 | T | `the emulator file <path> is erased and reads back blank: no practice payload is left in it` (K7.8, in place of ST-SH-16) |
| ST-SH-36 | T | `the emulator file <path> was not erased and may still hold the practice payload; mr-sitting goes on without erasing it and wipes the file when this practice ends. In a real sitting this step tells you how to keep the SeedHammer and erase it later.` (K7.9 in practice, in place of ST-SH-22) |
| ST-SH-37 | T | `warning: mr-sitting cannot serve the SeedHammer emulator on this computer (<detail>). You can type none at the next prompt to cut no steel plate in this practice` (K7.8; shown once, just before the practice's first ST-SH-30; `<detail>`: `<path>: <OS error>` for the first emulator file that cannot be read, or `127.0.0.1:0: <OS error>`) |
| ST-SH-38 | T | `mr-sitting cannot serve the SeedHammer emulator here. Type none to cut no steel plate in this practice` (K7.8; at ST-SH-30's not-served form, for an empty answer and any answer but `none`, in place of ST-SH-04 and of going on to K7.2 step 3; then ST-SH-30 again) |
| ST-SH-39 | T | `Close the emulator's browser tab now: it keeps this practice's payload until it is closed.` (K7.8; a final line of a practice at its end, a TUI quit and the end of input, before ST-END-02, ST-END-03 or ST-END-04, once when the page was served and the emulator file was written; none for the not-served form or a run with no write; R13) |
| ST-T-20 | T | W1T's labels plus `Steel plates` (its place: K3, after `Plates password`) |
| ST-Q-02 | T | W1T's text with `<device>` added at its end: ` The SeedHammer may still hold this sitting's sealed payload: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed. If the SeedHammer leaves your custody before that, your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it.` (K19 STOP-4) while the device may hold the payload (K7.2 step 4 to ST-SH-16, a device left holding it included, K7.9), else empty; always empty in practice (K7.8) |
| ST-END-04 | E | W1T's text with `<device>` after `<check>`: `; the SeedHammer may still hold this sitting's sealed payload: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed. If the SeedHammer leaves your custody before that, your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it` (K19 STOP-4) under the same condition, else empty; always empty in practice (K7.8) |
| ST-END-17 | E | base §15's text with `<device>` at its end, after its wallet check clause (none when the check passed; E-SIT-62): ST-END-04's `<device>` text (the row above, the same words) under the same condition, else empty; always empty in practice (K7.8) (K8) |
| ST-END-02 | E | W1T's text with `<pw>` after `<wait>`: `; (4) destroy the paper with the plates password<left>` when the `Plates password` row's words were drawn, else empty (`<left>`: `; then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed: it may still hold this sitting's sealed payload (if it leaves your custody before that, your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it)` (K19 STOP-4) when the device is left holding the payload, or was left holding it earlier in the sitting (K7.9); else, and always in practice, empty) |
| ST-PF-11 | T | replaces the W1T text: `Shown: practice words, which are published: engrave or keep none of them; this practice's steel plates step cuts them only in the SeedHammer emulator. A real holder writes or engraves them now, seen by no one. Case: <case tags>` (every words screen; K7.8) |
| ST-PF-28 | T | `Practice: the steel plates step writes a file for the SeedHammer emulator and never a SeedHammer; nothing is filled in. A real holder writes the SeedHammer in BOOTSEL, cuts each plate on steel and types it here from the steel. Case: <case tags>` (every screen of the `Steel plates` row in practice, `<case tags>` `steel plates`; W1T §T12.5's ST-PF-21 no longer covers them; K7.8) |
| ST-G-E15 | O | replaces the W1T text: `plates-file: the plates file is the sealed payload mr-sitting writes to the SeedHammer for the steel plates, encrypted with the plates password. On this computer it is kept only in RAM and wiped when the sitting ends; the copy written to the SeedHammer stays in it until it is erased (the Steel plates step erases it, or mr-sitting erase-sealed).` |
| ST-G-E22 | O | `bootsel: BOOTSEL is the SeedHammer's mode for being written by a computer: hold its BOOTSEL button while you plug its USB cable into the computer, then let go. mr-sitting writes and erases the sealed payload only in this mode.` (W1T §T13.2's list gains `bootsel` after `practice`; §T13.3's word for it is "BOOTSEL") |
| ST-KIT-01 | E | `mr-sitting: the kit payload plan <path> cannot be read: <os error>` (exit 2) |
| ST-KIT-02 | E | `mr-sitting: kit payload plan <path> line <n>: <reason>` (exit 2; `<reason>`: r1 `the plan is ASCII text, each line ended by one line feed, with no empty line`; r2 `line 1 must be refugium-kit-payload 1`; r3 `expected set and 16 lower-case hex digits`; r4 `expected payload <x> of <y>, with 1 <= x <= y`; r5 `expected digest and 8 groups of 4 lower-case hex digits`; r6 `expected records and a number from 1 to 255`; r7 `expected card <k> mr1, card <k> mk1 or card <k> md1` with `<k>` the number due; r8 `card <k> holds no record`; r9 `a record of an <kind> card starts <kind> and then holds only the characters qpzry9x8gf2tvdw0s3jn54khce6mua7l`; r10 `expected a record line, the next card or end`; r11 `nothing may follow end`; r12 `records says <R> but the plan holds <r> record lines`; r13 `the records joined by line feeds are <b> bytes; a kit payload holds at most 32734`) |
| ST-KIT-03 | E | `mr-sitting: kit payload plan <path>: its digest line says <given>, but its records give <computed>: the plan changed after mr-gui wrote it; save it again from mr-gui` (exit 2) |
| ST-KIT-04 | E | `mr-sitting: the packed kit payload did not read back as the plan's records (<why>): nothing was written` (exit 2) |
| ST-KIT-05 | E | `mr-sitting: no RAM-only folder was found (XDG_RUNTIME_DIR <is not set, or is not on tmpfs or ramfs>): this command needs one for the file picotool reads` (exit 2; an empty `XDG_RUNTIME_DIR` reads `is not set`) |
| ST-KIT-06 | E | `kit payload <x> of <y> (<R> records, Payload Digest <digest>) is written to the SeedHammer and read back the same. Unplug it, connect it to its power supply, and compare the Payload Digest it shows with this one, all 8 groups, before you engrave` (exit 0) |
| ST-KIT-07 | E | `mr-sitting: the SeedHammer was not <done> (picotool exit <code>: <last>): check that it is the only board plugged into this computer and that it is in BOOTSEL, then run this command again` (`<done>`: `written` or `erased`; exit 1) |
| ST-KIT-08 | E | `the SeedHammer's kit payload region is overwritten with random bytes and read back the same: the kit payload is gone from it. This does not touch the sealed payload region: if a sitting stopped or ended with its payload on this SeedHammer, run mr-sitting erase-sealed too` (exit 0) |
| ST-KIT-09 | E | `mr-sitting: picotool, the program that writes the SeedHammer, cannot be used: <why>` (K5.1; exit 2) |
| ST-KIT-10 | E | `the SeedHammer's sealed payload region is erased and reads back blank` (exit 0) |
| ST-KIT-11 | E | `mr-sitting: the SeedHammer's sealed payload region did not read back blank (<b> of 65536 bytes are not erased): run this command again` (exit 1) |
| ST-KIT-12 | E | `mr-sitting: the SeedHammer's sealed payload region could not be read back: <detail>` (`<detail>` as ST-SH-17 (b); exit 1) |
| ST-KIT-13 | E | `mr-sitting: the file <path> cannot be written: <os error>` (exit 2) |
| ST-KIT-14 | E | `mr-sitting: stopped by a signal before changing the device: the SeedHammer was not <done>. Check the connected device and repeat the intended command.` (`<done>`: `written` for kit-write and kit-wipe, `erased` for erase-sealed, as ST-KIT-07's; K9; ends by signal, E105) |
| ST-KIT-16 | E | `mr-sitting: <path> is a Refugium public kit, not a kit payload plan: kit-write writes only the plan mr-gui saves on its Engrave step (Save the kit payload plan…)` (exit 2; in place of ST-KIT-02, for a file whose line 1 is `# Refugium public kit v1`; `kit-view` reads that file, W1T §T19.9 item Kv) |
| ST-KIT-17 | E | `mr-sitting: --kit needs a regular file of at most 262144 bytes. Export the kit again from Refugium Wallet.` (kit-view and kit-write, exit 8. Check the open file and limit the read to 262145 bytes before parsing.) |

## K12. Exit codes (base §3.2's closed scheme, extended)

`sit`: unchanged (a stop in the new rows is 1). `kit-write`, `kit-wipe`, `erase-sealed`: **0** the device was written
(or erased) and read back as K9 says; **1** the device step failed (ST-KIT-07, ST-KIT-11, ST-KIT-12), or a signal came before it (ST-KIT-14); **2** usage
(clap), the plan file (ST-KIT-01 … ST-KIT-04), the RAM folder (ST-KIT-05), picotool not usable (ST-KIT-09), the file
(ST-KIT-13): always before any picotool run but `version`.

## K12a. Test seam: the fake picotool

`crates/mr-sitting/tests/fixtures/fake-picotool/picotool` (POSIX sh, executable), put first on `PATH` by the tests
that drive a device step (no flag in the binary; the binary finds picotool on `PATH` as K5.1 says; the in-process rows set the runner's unit
seam (program path and `FAKE_PICOTOOL_*` environment) instead). Environment:
`FAKE_PICOTOOL_DIR` (a folder holding `log`, one line per call: its argv joined by one space, and the regions
`10E00000.bin`, `10D00000.bin`, each 65,536 bytes, created all `0xFF` when absent); `FAKE_PICOTOOL_FAIL` (a list
`<call number>:<exit code>` comma-separated: that call prints `No accessible RP-series devices in BOOTSEL mode were
found.` on stdout and exits with that code); `FAKE_PICOTOOL_VERSION` (the version line, default `picotool v2.2.0-a4
(Linux, GNU-15.2.0, Release)`); `FAKE_PICOTOOL_DIRTY` (`<call number>:<byte offset>`: that `erase` call leaves the byte at that offset `0x00`); `FAKE_PICOTOOL_SHORT` (`<call number>:<n>`: that `save` call writes only the first `<n>` bytes of the region to its file, a short read-back); `FAKE_PICOTOOL_SIGNAL` (`<call number>:<SIG>`: that call first sends SIG, a signal name such as `TERM`, to its parent, mr-sitting, waits 0.2 s, then goes on as usual). Verbs: `version`
prints the line; `load --verify F -t bin -o A` copies F into region A at offset 0 (its length) and exits 0; `erase -r
A B` fills region A with `0xFF`; `save -r A B F -t bin` copies region A to F; any other argv prints `ERROR: unexpected
option` and exits 255. The harness puts it first on `PATH` for every `sit` and subcommand run; only the rows that test its absence run with a `PATH` of one empty folder of the test's instead, never the inherited
`PATH` with the fake's folder removed (K5.1 then finds none), so no other row's Start screen gains ST-SH-20.

## K13. TRACE rows (new; the test function carries the row name; RED state at a62727247)

TRACE rows: the Rule (Expected) cell is binding. "Line mode" runs are `mr-sitting sit` on the named base fixture
(base §18.1) with the fake picotool, in the base rows' harness; the C answers are base row `ms_sit_drawn_coins`'s.
Every row is RED today: no `kit-write`/`kit-wipe`/`erase-sealed` (run 2026-11-22: `mr-sitting kit-write` →
`error: unrecognized subcommand 'kit-write'`, exit 2; the same for the other two), no `sitting::blob`, no `Steel
plates` row, and six rows K14 rewrites or deletes (`ms_payload_one_block`, `ms_w1t_plates_file_sealed`, `ms_w1t_plates_digest_line`,
`ms_w1t_plates_sealed_vectors`, `ms_w1t_line_plates_password`, `ms_sit_engrave_no_resends`) pass today with today's
I3 (run 2026-11-22, `cargo nextest run --locked`: 6 passed).

| Row | Covers | Run | Expected | Catches |
|---|---|---|---|---|
| ms_kit_blob_vectors | K4.3, K4.4 | `blob::seal` with S1b §14.9's V2-A inputs (records `A16`, `P`; titles `SEED A`, `KEEP; DO NOT LOAD`; key `plates_key("beef"×6, feed×8, 600000)`; iv `face`×6; pw_form 6) and V2-B's (`A`…`G`; `zoo`×12; salt `deaf`×8; iv `fade`×6; pw_form 12); then `blob::open` of each | blob lengths 310 and 831; sha256 `0e0dc8706b48d1522aaca3a90af983954e6d287284035977181029f94cbac8b2` and `9b060a4492ce7df8c22db42b9e5c62e66564b0222825b118d47a61399fe6f4ca`; `open` returns the secrets and titles in order | the titles record not last; hex upper case; iterations not 600,000 |
| ms_kit_blob_refuses_what_open_refuses | K4.4 | `blob::seal` with N-letter's and N-hot-letter's inputs (S1b §14.9); N-count cannot be built (`SealPlate` pairs one title with one ms1, so `seal` never returns `Count`) | `BlobError::Titles(Letter { index: 0, title: "SEED C", letter: 'B' })`, `BlobError::Titles(Letter { index: 0, title: "HOT SEED F", letter: 'G' })`, each with S1b §14.4's Display; nothing returned | a writer that emits what the device refuses (T-1/T-2) |
| ms_kit_blob_open_refusals | K4.4 | `blob::open` of V2-A with: offset 8 = 3; offset 11 = 5; offset 12-15 = 599,999 (`00 09 27 bf`); password `beef`×5; `beef`×5 `beff`; `beef`×5 `bacon` | `unsupported format version 3`; `password form byte must be 0 or 6 to 12, got 5`; `iteration count 599999 out of range [600000, 2000000] for a 6 to 12 word password`; `the password has 5 words; this payload's password has 6`; `password word 6 is not on the BIP-39 English list`; `wrong password, or this payload has been altered`; the first five each in under 200 ms (no KDF) | a KDF before the count check |
| ms_kit_split | K4.2 | `blob::split` on: the 2of3-heir titles (`SEED A`, `SEED H`, `SEED I`, `SEED P`); `SEED A` … `SEED P`, `KEEP; DO NOT LOAD`, `HOT SEED A` (16 SEED, 1 KEEP, 1 HOT SEED); 10 × `KEEP; DO NOT LOAD` | `[0..4]`; `[0..17, 17..18]`; `[0..9, 9..10]`; `titles_block_len` 250 for the first 17 of case 2 | a split by record count only (one payload of 18) |
| ms_kit_region_image | K4.3 | `region_image` of V2-A's blob | 65,536 bytes; the first 310 the blob; the rest `0xFF` | zero padding |
| ms_kit_public_pack_vectors | K4.4, K9.1 | `pack_public` of S1's unsealed vectors S-A, S-G, S-I, S-J's records (`me:crates/me-cli/testdata/sysw_vectors.json`, copied with its ME commit) | each equals the vector's `blob`; `open_public` returns its records; `format_hash(public_data_hash(records, false))` its `digest` grouped | a sealed-flag header on an unsealed pack |
| ms_kit_order_steel_after_wallet_check | K3, K6, K7.1 | line mode, `plan-c.txt`, the C answers, `skip` at ST-W-L1, then the password answers of `ms_w1t_line_plates_password`, then an empty line at ST-SH-02, C's ms1 at ST-SH-08, an empty line at ST-SH-15, Enter at the end | stderr in order: ST-PL-01 (K11's text) for `SEED C`; ST-HB-W1; ST-W-L1; ST-PW-01 (K11's text); ST-PW-09; ST-SH-01 naming `"SEED C"` and `one sealed payload`; ST-SH-02; ST-SH-06; ST-SH-08; ST-SH-11; ST-SH-15; ST-SH-16; ST-SH-19 `steel plates: checked on steel: "SEED C"`; ST-END-01; ST-END-02 holding `(4) destroy the paper with the plates password`; exit 0; the fake log is, in order: `version` (the Start screen), `version`, `load --verify <ram>/plates -t bin -o 0x10E00000`, `version`, `erase -r 0x10E00000 0x10E10000`, `save -r 0x10E00000 0x10E10000 <ram>/erase-check -t bin` (calls 1 to 6) | the old order (password before the plates); a missing erase |
| ms_kit_no_payload_at_paper_step | K3 step 6 | as above, stopped by SIGTERM while plate `SEED C`'s words screen shows | the RAM folder holds no `plates` entry while that screen shows, and the fake log holds only the Start screen's `version`; ST-END-03; exit 1 | an I3 write left at the paper step |
| ms_kit_payload_holds_the_steel_set | K4.1, K4.3 | unit (`crates/mr-sitting/src/`): the steel-set function on the plate records `build_plates` makes for `plan-full.txt` (root 1, keys B, D, C, a brought key read as K with ST-PL-12 `y`, `hot B 12` with `hot-plate yes`), then `blob::seal` with the `ms_kit_blob_vectors` V2-A key, salt and iv and `blob::open` | titles in K4.1's order: every `SEED <L>` title of those records by letter, then `KEEP; DO NOT LOAD`, then the `HOT SEED <C>` title; `open` gives each record's `entropy_plate_string` in that order; byte 11 = the `pw_form` given | plan order in place of steel order |
| ms_kit_readback | K7.3 | as `ms_kit_order_steel_after_wallet_check`, at ST-SH-08: C's ms1 upper-cased in groups of 4; then (second run) another plate's ms1 (fixture plan with two plates); C's ms1 with one character changed; `abc`; C's 24 words | ST-SH-11; ST-SH-12 naming the other plate, ST-SH-08 again; ST-SH-10 (b); ST-SH-10 (a); ST-SH-09; each but ST-SH-11 followed by ST-SH-08 again | a compare by string, not entropy; words accepted from paper |
| ms_kit_readback_skip | K7.3 step 1, ST-SH-19 | at ST-SH-08 `skip`, then `x`, then `y` | ST-SH-13, ST-UI-02, ST-SH-13, then ST-SH-15 (a write ran); ST-SH-19 `steel plates: no steel copy: "SEED C"` | a skip that also skips the erase |
| ms_kit_decline_before_write | K7.2 step 1 | at ST-SH-02 `none`, then `y` | ST-SH-03 holding `"SEED C"`; no ST-SH-15; ST-SH-19 `no steel copy: "SEED C"`; the fake log holds only the Start screen's `version`; ST-SH-02 printed once, with `, or type none to cut no steel plate in this sitting` | a decline that still writes or erases |
| ms_kit_write_failure | K7.2 step 4, ST-SH-07 | as `ms_kit_order_steel_after_wallet_check` with `FAKE_PICOTOOL_FAIL=3:249` (its first `load`); at ST-SH-02 an empty line twice | ST-SH-07 `the SeedHammer was not written (picotool exit 249: No accessible RP-series devices in BOOTSEL mode were found.)…`, ST-SH-02 again holding `, or type none to cut no more steel plates (mr-sitting then erases the SeedHammer)`; the retry writes; the plates file was written twice with different bytes 32-43 (iv) and equal bytes 16-31 (salt) | a retry that re-uses the iv with new content; a failed write treated as nothing on the device |
| ms_kit_picotool_unusable | K5.1, ST-SH-05, ST-SH-20 | (1) `PATH` without picotool; (2) `FAKE_PICOTOOL_VERSION='picotool v1.1.2 (Linux, GNU-12, Release)'`; (3) `FAKE_PICOTOOL_FAIL=1:3,2:3` (both `version` calls); each: at ST-SH-02 an empty line, then `none`, `y` | the Start screen's ST-SH-20 and ST-SH-05 with `<why>` (1) `no program named picotool is on this computer's PATH`, (2) `it is version 1.1.2, and the SeedHammer needs 2.0 or later`, (3) `picotool version failed (exit 3: No accessible RP-series devices in BOOTSEL mode were found.)`; no `load` in the log | a version test by substring `2.` |
| ms_kit_erase_not_blank | K7.5 | as `ms_kit_order_steel_after_wallet_check` with `FAKE_PICOTOOL_DIRTY=5:4096` (its erase, call 5); empty lines at ST-SH-15 twice | ST-SH-18 `(1 of 65536 bytes are not erased)`, ST-SH-15 again (ending with its `<escape>` clause `type leave the payload on the SeedHammer to go on without erasing it`), ST-SH-16; `erase-check` absent at the end | trusting picotool's exit 0 alone |
| ms_kit_erase_short_read | K7.5, ST-SH-17 (b), K12a (FOLLOWUPS kitday-sit-erase-read-seam) | as `ms_kit_erase_not_blank` with `FAKE_PICOTOOL_SHORT=6:100` (its save, call 6) | a line beginning `the SeedHammer was not erased (its region could not be read back: it read back 100 bytes, not 65536): `; any line saying the region is erased and reads back blank comes after it | a short read-back taken as blank |
| ms_kit_erase_failure | K7.5, ST-SH-17 | as `ms_kit_order_steel_after_wallet_check` with `FAKE_PICOTOOL_FAIL=5:249` (its erase); an empty line at ST-SH-15 twice | ST-SH-17 (a) with `exit 249`, ST-SH-15 again (with its `<escape>` clause), ST-SH-16 | an erase failure that ends the row |
| ms_kit_stop_names_erase_sealed | K8, ST-END-04 | end of input at ST-SH-08 (after the write); then the test runs the printed `mr-sitting erase-sealed` with the same fake | ST-END-04 holding `run mr-sitting erase-sealed, then destroy the plates password paper. If the SeedHammer leaves your custody before that, your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it` (its `<device>` whole, K11); exit 1; the RAM folder wiped; the printed command exits 0 with ST-KIT-10 | a stop text that drops the device clause or its custody clause (K19 STOP-4) |
| ms_kit_stop_after_erase_no_device_clause | K8 | end of input at ST-SH-19's ST-UI-01 (after ST-SH-16) | ST-END-04 with no `erase-sealed` and no `exposed` | a clause keyed on "a write ever ran" |
| ms_kit_back_erases_first | K7.6 (TUI unit, W1T's frame seam), ST-SH-21 | frame: `plan-c.txt` as `ms_kit_order_steel_after_wallet_check` to ST-SH-08 for `SEED C`; Esc, Enter on `Seed C`; `n`; Enter on `Plates password`; Esc, Enter on `Steel plates`; Esc, Enter on `Seed C`, `y`; Enter at ST-SH-15; Enter at ST-UI-01; Esc, Enter on `Steel plates` | ST-SH-21 as an overlay titled `Erase first`, starting `go back to Seed C? First mr-sitting erases this sitting's sealed payload from the SeedHammer`, key line ST-T-09; after `n` the list unchanged and the fake log unchanged (calls 1-3); the password row opens with no overlay (ST-PW-10 and the words); `Steel plates` shows ST-SH-08 for `SEED C` again, its input empty; after `y` ST-SH-15 on the `Steel plates` screen, then calls 4-6 `version`, `erase -r 0x10E00000 0x10E10000`, `save -r 0x10E00000 0x10E10000 <ram>/erase-check -t bin`, ST-SH-16, ST-UI-01, `Seed C`'s screen; `End` not selectable; `Steel plates` then shows ST-SH-01 naming `"SEED C"`, and after an empty line at ST-SH-02 its write's bytes 32-43 (iv) differ from the first write's | a lock in place of the overlay; going back with no erase; a going back that marks the row done |
| ms_kit_back_change_recut | K7.6 (owed plates; TUI unit) | frame: `plan-root.txt` (steel set `"SEED D"`, `"KEEP; DO NOT LOAD"`), its draws and answers as base row `ms_sit_transcript_root`'s, through the wallet check (Skip) and the password, an empty line at ST-SH-02, `SEED D`'s ms1 at ST-SH-08; at ST-SH-08 for `KEEP; DO NOT LOAD`: (leg 1) Esc, Enter on `Root 1`, `y`, Enter at ST-SH-15, Enter at ST-UI-01, no change, Esc, Enter on `Steel plates`; (leg 2, a new run to the same point) the same, but on `Root 1` new random bits and `y` at ST-BK-01, then Esc, Enter on `Steel plates` | leg 1: ST-SH-01 naming only `"KEEP; DO NOT LOAD"`; leg 2: ST-BK-01 with ST-BK-02 (a) for root 1 and seed D, then ST-SH-01 naming `"SEED D", "KEEP; DO NOT LOAD"` | re-cutting a plate whose steel copy is current; keeping a plate whose seed changed |
| ms_kit_stuck_escape_end | K7.5, K7.9, K8, ST-SH-15, ST-SH-22, ST-END-02 | line mode as `ms_kit_order_steel_after_wallet_check` with `FAKE_PICOTOOL_FAIL=5:249` (its erase); at ST-SH-15: `leave the payload on the SeedHammer`, an empty line, `leave it`, `  Leave  the payload ON the SeedHammer `; an empty line at each ST-UI-01; Enter at the end | ST-SH-15 ending `; the sitting cannot end before this is done`; ST-SH-15 again (the phrase refused before a failed try); ST-SH-17 (a) with `exit 249`; ST-SH-15 ending `type leave the payload on the SeedHammer to go on without erasing it`; ST-SH-15 again after `leave it`; ST-SH-22 as K11 gives it, holding `If the SeedHammer is already out of your custody, your seeds stand while the plates password paper is in your custody: destroy it when this sitting ends. If that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it. Your paper plates and the steel plates checked here stay good while the plates password paper is in your custody.`; ST-UI-01; ST-SH-19 `steel plates: checked on steel: "SEED C"; the SeedHammer was not erased: run mr-sitting erase-sealed before it leaves your custody`; ST-END-01; ST-END-02 holding `(4) destroy the paper with the plates password; then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed: it may still hold this sitting's sealed payload (if it leaves your custody before that, your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it)`; exit 0; the fake log holds calls 1-5 only (no `save`); no `erase-check` in the RAM folder | a holder trapped at ST-SH-15; an escape offered before any try; an End that drops the device clause; an escape or End that drops the custody clause (K19 STOP-4) |
| ms_kit_stuck_escape_back | K7.6, K7.9 (TUI unit) | frame: `plan-c.txt` as `ms_kit_back_erases_first` with `FAKE_PICOTOOL_FAIL=5:249`; at ST-SH-08: Esc, Enter on `Seed C`, `y`, Enter at ST-SH-15 (fails), `leave the payload on the SeedHammer`, Enter at ST-UI-01; Esc, Enter on `Wallet check`; Esc, Enter on `Steel plates`; `none` at ST-SH-02, `y` at ST-SH-03; Enter at ST-UI-01; Enter at `End` | ST-SH-17, ST-SH-15 with its `<escape>` clause, ST-SH-22, `Seed C`'s screen; `Wallet check` opens with no overlay; ST-SH-03 holding `"SEED C"`, then no ST-SH-15 and ST-SH-19 `steel plates: no steel copy: "SEED C"; the SeedHammer was not erased: run mr-sitting erase-sealed before it leaves your custody`; `End` selectable and ST-END-02 with the `<left>` clause; exit 0; the fake log calls 1-5 only | an escape that cannot reach End; an overlay asking to erase a device left holding the payload |
| ms_kit_none_fill_after_write | K7.2 step 1, K11 ST-SH-02 (TUI unit) | frame: `plan-c.txt` as `ms_kit_stuck_escape_back` up to Esc, Enter on `Steel plates` (the device left holding the payload); then a second run as `ms_kit_back_erases_first`'s `y` path: at ST-SH-08 Esc, Enter on `Seed C`, `y`, Enter at ST-SH-15, Enter at ST-UI-01, Esc, Enter on `Steel plates` (the erase read back blank) | both times ST-SH-01 naming `"SEED C"` and ST-SH-02 ending `Press Enter when it is connected, or type none to cut no more steel plates in this sitting`, with neither `(mr-sitting then erases the SeedHammer)` nor `cut no steel plate in this sitting` on the screen | a `<none>` fill keyed on "a write has run" alone |
| ms_sig_term_stuck_worker_falls_back_device | K8, K11 ST-END-17 (unit, re-exec, as base `ms_sig_term_stuck_worker_falls_back_handback`) | the inner test with a hand-back registered, `Check::Passed` and `wipe::register_device(true)`; then with `Check::NotRun`, then with `Check::Failed`, each with `wipe::register_device(true)` | exit 1; the last stderr line is ST-END-17 ending `anything else; the SeedHammer may still hold this sitting's sealed payload: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed.` and the rest of ST-END-04's `<device>`; with `Check::NotRun` and `Check::Failed`, ST-END-17's check clause (`; the phone wallet check was not run: …` and `; the wallet check failed: …`) comes after `anything else` and before `<device>` | an ST-END-17 with no `<device>` |
| ms_kit_quit_names_custody | K8, ST-Q-02, K19 STOP-4 (TUI unit, W1T's frame seam) | frame: `plan-c.txt` as `ms_kit_order_steel_after_wallet_check` to ST-SH-08 for `SEED C` (after the write); Ctrl-Q; `n` | the quit overlay shows ST-Q-02 ending with its `<device>` whole: ` The SeedHammer may still hold this sitting's sealed payload: destroy the plates password paper when this sitting ends, then, before the SeedHammer leaves your custody, connect it in BOOTSEL and run mr-sitting erase-sealed. If the SeedHammer leaves your custody before that, your seeds stand while the plates password paper is in your custody; if that paper may also be lost, treat this sitting's seeds as exposed and run the plan again (new draws make new seeds); a seed you brought and made a new plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed holds; deposit nothing more to this wallet, and once the new plan's wallet exists, move all funds in this wallet to it.`; after `n` ST-SH-08 for `SEED C` again and the fake log unchanged (calls 1-3) | a quit question that drops the device clause or its custody clause |
| ms_kit_change_marks_steel | K7.6 (TUI unit) | after the row is done: change `Seed C`'s random bits (`y` at ST-BK-01) | `Steel plates` marked `!`; entering it: ST-SH-01 naming only `"SEED C"`; a plate whose passphrase alone changed is not named | re-cutting every plate; a passphrase change marking steel |
| ms_kit_ram_none_no_steel | K7.1, ST-PL-01b | `XDG_RUNTIME_DIR` unset, `plan-c.txt` | ST-RAM-01; ST-PL-01b (K11's text); no ST-PW-01, ST-SH-01; the fake log empty; exit 0 | steel rows without a RAM folder |
| ms_kit_practice_emulator | K6, K7.1, K7.8, STOP-2 | seam, line mode, in-process (unit, `crates/mr-sitting/src/`): `practice one-seed --dir <an empty folder>`, the seam folder and first port of `ms_kit_practice_emulator_served`, the fake picotool set by the runner's unit seam (K12a); an empty line at every prompt but ST-SH-08, where the case's plate's ms1 string is typed (`entropy_plate_string` of its practice value, W1T §T12.3) | no ST-SH-20; after ST-W-L1's answer: ST-PW-01 … ST-PW-09 (pre-filled, PW6), ST-SH-01, ST-SH-30 in its served form (whole, as `ms_kit_practice_emulator_served` reads it), no ST-SH-37, ST-SH-32 naming `<RAM folder>/refugium-emulator-<plan-id>.bin` (`<RAM folder>` the run's RAM folder, base §3.5, as an absolute path), ST-SH-08 with no ` [practice:` suffix, ST-SH-11, ST-SH-33 ending `; the practice cannot end before this is done`, ST-SH-35, ST-SH-19 `steel plates: checked on steel: …`, ST-END-02 with no `erase-sealed` and no `exposed`; exit 0; the fake log empty (no picotool call); while ST-SH-08 waits, the emulator file is 65,536 bytes and `blob::open` of it with PW6 gives the case's plate's ms1 string and title; while ST-SH-19's ST-UI-01 waits it is 65,536 `0xFF` bytes; after the run returns no entry is at its path, the RAM folder is gone, and `<dir>` holds no entry whose name starts `refugium-emulator-` | a practice that runs picotool; a practice with no `Steel plates` row; a pre-filled read-back; an emulator file left behind |
| ms_kit_practice_emulator_file_errors | K7.8, ST-SH-31, ST-SH-34, K7.9 | seam, line mode, in-process (unit, `crates/mr-sitting/src/`): `ms_kit_practice_emulator`'s case, seam and answers; (leg 1, the write) while the first ST-SH-30 waits, the test makes a folder at `<RAM folder>/refugium-emulator-70000007.bin.tmp`, then an empty line at ST-SH-30; the test removes the folder while the next ST-SH-30 waits and goes on to ST-SH-08; (leg 2, the erase) a new run to ST-SH-33, where the test makes the same folder while ST-SH-33 waits, an empty line, then `leave the payload on the SeedHammer`; the test removes the folder while ST-SH-36's ST-UI-01 waits, then every later prompt is an empty line | leg 1: ST-SH-31 reading, whole, `warning: the emulator file <path> was not written (<path>.tmp is a folder)` (`<path>` the absolute emulator file path, ST-SH-31's two `<path>` being it and the detail its `.tmp` form), then ST-SH-30 again, ending `, or type none to cut no more steel plates (mr-sitting then erases the emulator file)`, no ST-SH-32 until the retry; the retry writes (ST-SH-32); leg 2: ST-SH-34 with the same detail, ST-SH-33 with its `<escape>` clause, then ST-SH-36 reading, whole, `the emulator file <path> was not erased and may still hold the practice payload; mr-sitting goes on without erasing it and wipes the file when this practice ends. In a real sitting this step tells you how to keep the SeedHammer and erase it later.` (`<path>` the file's absolute path in the RAM folder), then ST-SH-19 reading, whole, `steel plates: checked on steel: "SEED C"; the emulator file was not erased`, with no `exposed`; the run ends exit 0 and the RAM folder is gone | a practice write failure treated as success |
| ms_kit_practice_emulator_served | K7.8, ST-SH-30, K18 item 13 (e) | seam, line mode (unit, `crates/mr-sitting/src/`): `ms_kit_practice_emulator`'s case and answers; the seam folder holds `index.html` (the 10 bytes `<p>emu</p>`), `wasm_exec.js` (`//js`) and `emu.wasm` (`00 61 73 6d 01 00 00 00`); the seam port P is one the test took from a bind of `127.0.0.1:0` and closed (a run whose ST-SH-30 names another port, P having been taken first, is answered to its end and run again, at most 3 runs; 3 such runs fail the row); while ST-SH-30 waits, the test sends `GET /`, `GET /index.html`, `GET /wasm_exec.js`, `GET /emu.wasm`, `GET /refugium-emulator-<plan-id>.bin`, `GET /../index.html`, `GET /emu.wasm/`, `GET /x`, `GET /?a=1`, `HEAD /` and `POST /` to `127.0.0.1:P`, one connection each | ST-SH-30 reads, whole, `payload 1 of 1: practice writes it to a file for the SeedHammer emulator, never to a SeedHammer. Open http://127.0.0.1:P/ in a browser on this computer: mr-sitting serves the SeedHammer emulator there until this practice ends. Press Enter when it is open, or type none to cut no steel plate in this practice` (P in decimal); no ST-SH-37; `GET /` and `GET /index.html`: `HTTP/1.1 200 OK`, `Content-Type: text/html; charset=utf-8`, `Content-Length: 10`, `Cache-Control: no-store`, `Connection: close`, body `<p>emu</p>`; `GET /wasm_exec.js`: 200, `Content-Type: text/javascript; charset=utf-8`, body `//js`; `GET /emu.wasm`: 200, `Content-Type: application/wasm`, the 8 bytes; the other seven: `HTTP/1.1 404 Not Found`, `Content-Length: 0`, empty body; the session's output holds no line from the server; the rest as `ms_kit_practice_emulator`; the two values the seam replaces default, in the binary, to the folder `/usr/share/mr-sitting/emulator/` and the port 8270 (a unit assert on the defaults) | a hard-coded port; a wasm served without `application/wasm`; a server that serves the practice folder or walks `..` |
| ms_kit_practice_emulator_port_busy | K7.8 | as `ms_kit_practice_emulator_served`, but the test holds a listener on `127.0.0.1:P` for the whole session (P the port of the test's own bind of `127.0.0.1:0`, held from that bind) and sends only `GET /`, to the port ST-SH-30 names | ST-SH-30 in its served form naming `http://127.0.0.1:Q/` with Q not P; `GET /` on Q: 200, body `<p>emu</p>`; no ST-SH-37; the test's listener on P has no connection waiting (a non-blocking accept gives `WouldBlock`) | a busy port 8270 taken for no server; a refusal where another port serves |
| ms_kit_practice_emulator_server_stops | K7.8 | as `ms_kit_practice_emulator_served`, legs: (1) the answers run to End; (2) end of input at ST-SH-08 (after the write) | in each leg, Q the port the first ST-SH-30 names, a `GET /` on Q while ST-SH-08 waits gives 200 with body `<p>emu</p>`; after the session's run returns (leg 1 through End, leg 2 through ST-END-04), a TCP connect to `127.0.0.1:Q` fails with `ConnectionRefused` | a server left listening after the practice ends |
| ms_kit_practice_emulator_not_served | nextest only (process-wide socket check), K7.8, ST-SH-37, ST-SH-30, ST-SH-38 | as `ms_kit_practice_emulator_served`, legs: (1) the seam folder empty; (2) the seam folder holding `index.html` and `wasm_exec.js` only; in each, at the first ST-SH-30 the answers are an empty line, `x`, `none`, `y`, then an empty line at every prompt to End; (3) as leg 1 in the TUI (the harness of `ms_w1t_practice_e2e_tui`), Enter at the first ST-SH-30, then the test stops after the frame that follows the Enter (`x`, `none` and `y` are not typed) | ST-SH-37 once, just before the first ST-SH-30, reading, whole, `warning: mr-sitting cannot serve the SeedHammer emulator on this computer (<folder>/index.html: No such file or directory (os error 2)). You can type none at the next prompt to cut no steel plate in this practice` (leg 2: `<folder>/emu.wasm`), `<folder>` the seam folder's path; every ST-SH-30 reads, whole, `payload 1 of 1: practice writes it to a file for the SeedHammer emulator, never to a SeedHammer. mr-sitting cannot serve the SeedHammer emulator here. Type none to cut no steel plate in this practice`; after the empty line and after `x`: a line reading, whole, `mr-sitting cannot serve the SeedHammer emulator here. Type none to cut no steel plate in this practice` (ST-SH-38), then ST-SH-30 again; no ST-SH-04, ST-SH-31, ST-SH-32 or ST-SH-33 in the run; after `none`: ST-SH-03 naming the case's plate; after `y`: ST-SH-19 `steel plates: no steel copy: …`; ST-END-02 with no `erase-sealed`; exit 0; while ST-SH-30 waits and after the run, no LISTEN row of `/proc/net/tcp` has the inode of a socket of the test's process (P itself may be another test's); at every ST-SH-30 and after the run, no `plates` and no `refugium-emulator-<plan-id>.bin` in the RAM folder and no `refugium-emulator-` entry in `<dir>`; leg 3: the screen's text (its rows joined, each run of spaces read as one) holds ST-SH-38's text once before the Enter and twice after it (the refusal above the prompt, and the prompt's `<open>`), and no emulator file exists | a missing emulator that stops the practice; a server started with a file missing; an Enter that writes a file no emulator can load (draft 4's form) |
| ms_kit_practice_emulator_wiped | K7.8 (Ends), base §3.5 | seam, line mode (unit, `crates/mr-sitting/src/`), `ms_kit_practice_emulator`'s case, seam and answers, legs: (1) the end of input at ST-SH-08 (after the write); while ST-SH-08 waits the test makes a hard link to the file ST-SH-32 names, `ms-kit-emu-link` in the RAM folder's parent folder (the same tmpfs); (2) the binary, `mr-sitting practice one-seed --dir <an empty folder>` with stdin closed and `XDG_RUNTIME_DIR` a tmpfs folder of the test's (the base rows' harness), after the test made `<XDG_RUNTIME_DIR>/refugium-sitting/` (mode 0700) holding `refugium-emulator-70000007.bin` (65,536 bytes `0x5A`, mode 0600) and a hard link to it at `<XDG_RUNTIME_DIR>/ms-kit-stale-link` (a killed practice's leftover) | leg 1: the run ends through ST-END-04; after it returns, no entry at the path ST-SH-32 named, no RAM folder, the link reads 65,536 `0x00` bytes (overwritten in place, then unlinked), and `<dir>` holds no entry whose name starts `refugium-emulator-`; leg 2: ST-START-01 on stderr; after exit, no `<XDG_RUNTIME_DIR>/refugium-sitting/` and the link reads 65,536 `0x00` bytes (leg 2 passes on today's base wipe; it guards the kill case) | an emulator file left on disk or in the practice folder; an unlink with no overwrite; a stop that skips the emulator file |
| ms_kit_write_ok | K9.1 | `mr-sitting kit-write --kit kit-two-cards.txt` (fixture: S4 E6-5's grammar, two cards, its digest computed by the test with `format_hash(public_data_hash(..., false))`) | exit 0; ST-KIT-06 with `kit payload 1 of 1 (<R> records, Payload Digest <digest>)`; the log `version`, `load --verify <file> -t bin -o 0x10D00000`; region `10D00000.bin` = `pack_public(records)` then `0xFF`; `<file>` gone | the image unpadded; a file left behind |
| ms_kit_write_refusals | K9.1 grammar, ST-KIT-01 … 03 | the fixture with one edit per case: r1 … r13 (a CR; line 1 `refugium-kit-payload 2`; `set ABC…`; `payload 2 of 1`; a digest group of 3; `records 0`; `card 2 mr1` first; a card with no record; a `record` of an mk1 card starting `mr1`; a stray line `foo`; a line after `end`; `records` one more; 256 long records); a missing file; one digest digit changed | each ST-KIT-02 with its line and reason, or ST-KIT-01, or ST-KIT-03; exit 2; no picotool call | a reader that skips a check (one mutant per reason) |
| ms_kit_write_device_failure | K9.1, ST-KIT-07 | `FAKE_PICOTOOL_FAIL=2:249` | ST-KIT-07 `written (picotool exit 249: No accessible RP-series devices in BOOTSEL mode were found.)`; exit 1; the file gone | |
| ms_kit_wipe | K9.2 | `mr-sitting kit-wipe` twice | exit 0, ST-KIT-08; `10D00000.bin` 65,536 bytes, neither all `0x00` nor all `0xFF`, and the two runs' images differ | a constant fill |
| ms_kit_erase_sealed | K9.3 | `mr-sitting erase-sealed`: clean; with `FAKE_PICOTOOL_DIRTY=2:0`; with `FAKE_PICOTOOL_FAIL=2:249`; with `XDG_RUNTIME_DIR` unset; with no picotool | ST-KIT-10, 0; ST-KIT-11 `(1 of 65536 …)`, 1; ST-KIT-07 `erased`, 1; ST-KIT-05, 2; ST-KIT-09, 2 | |
| ms_kit_erase_sealed_short_read | K9.3, ST-KIT-12, K12a (FOLLOWUPS kitday-erase-read-seam) | `mr-sitting erase-sealed` with the region all `0x5a` and `FAKE_PICOTOOL_SHORT=3:100` | stderr `mr-sitting: the SeedHammer's sealed payload region could not be read back: it read back 100 bytes, not 65536`; exit 1; never the erased line | a short read-back taken as blank |
| ms_kit_help | K9.4 | `mr-sitting --help`; `mr-sitting kit-write --help` | the K9.4 lines | |
| ms_kit_pl12_n_to_y_marks_steel | K7.6 (unit, `crates/mr-sitting/src/session/steel_tests.rs`) | `plan-full.txt`, a RAM folder set (so `Steel plates` is listed), made = brought key `K` (own, 32 bytes `0xaa`); plate `SEED K` with ST-PL-12 answered `n` (its own backup, not in the steel set), every other plate `Checked` on steel, `Steel plates` done; then plate `SEED K` again with the answer `y` | `SEED K` is in the steel set and owed, and `Steel plates` is marked `!` | an `n` to `y` change that leaves `Steel plates` done while a plate is owed |
| ms_kit_practice_emulator_connections | K7.8 | seam, line mode (unit, `crates/mr-sitting/src/`): `ms_kit_practice_emulator_served`'s case and seam; while the first ST-SH-30 waits, to the port Q it names: (1) one idle connection, then `GET /` on another; (2) 8 idle connections, then a ninth `GET /` (tried up to 10 times, 100 ms apart, while one is answered: the server had not yet taken all 8); (3) the 8 closed, then `GET /` | (1) `HTTP/1.1 200 OK` within 2 s; (2) the ninth reads no byte and is closed (end of input or a reset) within 2 s; (3) `HTTP/1.1 200 OK` within 2 s; the run ends exit 0 | one connection at a time (an idle browser connection stalls the page); no bound on connections |
| ms_kit_practice_emulator_head_trickle | K7.8 | as `ms_kit_practice_emulator_connections`, to Q: `GET / HTTP/1.1\r\nX: `, then 150 single bytes `a` 10 ms apart (`TCP_NODELAY`), then `\r\n\r\n` | the response starts `HTTP/1.1 200 OK` | a 5 s bound counted in reads (100 reads close a head sent in many small pieces after about 1 s) |
| ms_kit_practice_none_fill | K7.2 step 1, K11 ST-SH-30 (TUI unit) | frame: `practice one-seed`, the seam of `ms_kit_practice_emulator_served`; Enter until ST-SH-30, Enter (the write), Esc, Enter on `Seed C`, `y`, Enter at ST-SH-33 (the erase), Enter, Esc, Enter on `Steel plates` | the first ST-SH-30 ends `or type none to cut no steel plate in this practice`; after the erase, ST-SH-30 holds `Press Enter when it is open, or type none to cut no more steel plates in this practice`, with neither `(mr-sitting then erases the emulator file)` nor `cut no steel plate in this practice` on the screen (the second fill, while the file may hold the payload, is `ms_kit_practice_emulator_file_errors`'s leg 1) | a practice `<none>` fill keyed on "a write has run" alone |
| ms_kit_signal_unlinks_device_file | K9, K9.3, K11 ST-KIT-14, K12a | `mr-sitting erase-sealed` with the region all `0x5a` and `FAKE_PICOTOOL_SIGNAL=2:<SIG>`, for `TERM`, `INT` and `HUP`; then `FAKE_PICOTOOL_SIGNAL=1:TERM` for `erase-sealed` and for `kit-wipe` | first three: exit 0, ST-KIT-10, 3 fake calls; last two: exit 1, stderr exactly ST-KIT-14 with `erased` (erase-sealed) and `written` (kit-wipe), the fake log exactly `version`; every run leaves no `refugium-device-` file in `$XDG_RUNTIME_DIR` | a signal that ends the command with its device file left behind |
| ms_kit_foreign_folder_does_not_block | K9 (no E-SIT-45 check), ST-KIT-05 | `unshare -rm sh -c` making `$XDG_RUNTIME_DIR/refugium-sitting`, bind-mounting `/usr` on it (another user's folder inside the namespace; the run fails unless its owner then differs from the caller), then `exec` of `mr-sitting erase-sealed` | exit 0; stderr exactly ST-KIT-10; no `refugium-device-` file | a kit command blocked by a folder it never uses |
| ms_kit_empty_runtime_is_not_set | K11 ST-KIT-05 | `mr-sitting kit-wipe` with `XDG_RUNTIME_DIR` set to the empty string | exit 2; stderr exactly `mr-sitting: no RAM-only folder was found (XDG_RUNTIME_DIR is not set): this command needs one for the file picotool reads` | an empty value reported as `is not on tmpfs or ramfs` |

Rows added by the kit-day FOLLOWUPS fix (`design/FIX_kitday_followups.md`, 2026-11-24, after the build; RED state at be89efb3e): `ms_kit_pl12_n_to_y_marks_steel`, `ms_kit_practice_emulator_connections`, `ms_kit_practice_emulator_head_trickle`, `ms_kit_practice_none_fill`, `ms_kit_signal_unlinks_device_file`, `ms_kit_foreign_folder_does_not_block`, `ms_kit_empty_runtime_is_not_set`.

## K14. Tests and goldens that change (rule per row; files at a62727247)

Rule for all: rewritten in the RED commit of the build phase that changes the behaviour they pin; deleted only where a
named new row replaces them; their TRACE rows rewritten in the same commit.

- **Group A (I3 at the paper step, MNEMSYSW): deleted, replaced.** `ms_payload_one_block` → `ms_kit_no_payload_at_paper_step`
  and `ms_kit_payload_holds_the_steel_set`; `ms_w1t_plates_sealed_vectors`, `ms_w1t_plates_sealed_open` →
  `ms_kit_blob_vectors`, `ms_kit_blob_open_refusals`; `ms_w1t_plates_digest_vectors`, `ms_w1t_plates_digest_line`,
  `ms_w1t_line_plates_digest` → none (ST-PL-21 withdrawn; `public_data_hash`/`format_hash` stay covered by
  `ms_kit_public_pack_vectors`); `ms_w1t_plates_file_sealed` → `ms_kit_write_failure` (salt kept, iv fresh).
- **Group B (rewritten, same name; the expectation that changes).** `ms_sit_engrave_no_resends`: `n` at ST-PL-02 shows
  the words screen again and no plates file exists. `ms_sit_brought_12_yes`: the Steel row's payload holds a 16-byte
  ms1 for `SEED M` (via `blob::open`). `ms_sit_brought_plate_choice`: `y`: the steel set holds `SEED K`; `n`: no
  `SEED K` in it. `ms_sit_plates_write_failure`: the failing write is the Steel row's (ST-HARD-03, K11's text, then
  ST-SH-02); the paper step shows ST-PL-01. `ms_w1t_plates_rng_fail`: the iv failure is at K7.2 step 3 (ST-HARD-03,
  ST-SH-02), not at plate `SEED C`. `ms_w1t_plates_password_back`: "the next I3 written opens with PW6" becomes "the
  region `10E00000.bin` opens with PW6 by `blob::open`". `ms_w1t_practice_plates_password`: "the case's I3 opens with
  PW6" becomes "the case's emulator file (K7.8) opens with PW6 by `blob::open` once the Steel row has written it".
  `ms_w1t_practice_dirs`: one more leg, `--dir` a folder holding `refugium-emulator-70000007.bin` (the 3 bytes `abc`;
  not a practice file, K7.8, E-KD-8 withdrawn), stdin closed at the first prompt: no ST-PR-05, ST-PR-08 printed, and
  the file still holds `abc` after exit. `ms_w1t_wait_text_lock`, `ms_w1t_wait_text_swap`: a leg that expected
  ST-W-01c because the paper step wrote a plates file now expects ST-W-01 (memory locked) or ST-W-01b; one new leg
  reaches `Hand-back` again after a Steel write and expects ST-W-01c. `ms_ram_none_warns`: ST-PL-01b is K11's text.
  `ms_hard_wipe_failure_text`: unchanged text; its `plates` file is a region image.
- **Group C (transcripts and screens whose order or text changes).** `ms_sit_transcript_drawn`, `ms_sit_transcript_hot`,
  `ms_sit_transcript_root`, `ms_walk_root_plate_screen`, `ms_tui_dice_hand_bits_toggle`: ST-PL-01 is K11's text (no
  plates-file path); after ST-HB-W1 and the wallet check, ST-PW-01 … ST-PW-09 and the ST-SH texts of
  `ms_kit_order_steel_after_wallet_check` follow before ST-END-01. `ms_w1t_line_plates_password`: "before ST-PL-01"
  becomes "after ST-W-L1's answer". `ms_w1t_line_plates_password_eof`: the end of input after the hand-back is
  ST-END-04, not ST-END-03. `ms_w1t_step_marks`: `  Plates password` and `  Steel plates` stand after `  Wallet check`,
  before `  End`. `ms_sit_stop_at_end_prompt`: unchanged text unless a write ran (it does not in that row).
  `ms_sit_root_fp_screen_only`: the plates file is binary ciphertext; "no I3 line" becomes "the region image holds no
  fingerprint bytes in clear" (it holds none: only ciphertext and `0xFF`).
  `ms_w1t_practice_e2e`, `ms_w1t_practice_e2e_tui`: practice now runs both rows (K7.8): every prompt an empty line (TUI:
  Enter) but each ST-SH-08, where the test types the plate's ms1 string (`entropy_plate_string` of its practice value,
  W1T §T12.3); each run makes no picotool call, and after it no emulator file is left (none at its RAM-folder path,
  K7.8, and no `refugium-emulator-` entry in the practice folder).
  `ms_w1t_practice_prefill_line_mode`: `practice brought-phone-2`'s input becomes empty lines with the case's plates'
  ms1 strings at each ST-SH-08, then stdin closed; exit 0 as before (the count of empty lines follows the new rows).
  `ms_w1t_practice_footer_texts`: ST-PF-11 is K11's text, and every `Steel plates` screen's footer is ST-PF-28 with
  `Case: steel plates`, each at most 5 rows at W = 80. These rows run in-process with K13's seam: a folder holding the
  three files of `ms_kit_practice_emulator_served` and a first port taken from a closed bind of `127.0.0.1:0`;
  they assert ST-SH-30 only by its stable head `payload <x> of <y>: practice writes it to a file for the SeedHammer emulator, never to a SeedHammer.` and run with no ST-SH-37.
  `ms_w1t_plates_check`, `ms_w1t_plates_count`, `ms_w1t_plates_source_coins`, `ms_w1t_plates_source_os`,
  `ms_w1t_plates_source_pills`, `ms_w1t_back_words_shown_confirm`, `ms_w1t_x_bk03_brought_plate`: ST-PW-01 is K11's
  text, and the password answers follow the wallet check's answer (K3); their other texts and answers do not change.
  `ms_w1t_plates_password_no_ram`: the ST-PW-01 head it asserts absent is K11's (with no RAM folder the row is still
  not listed, K7.1). `ms_w1t_practice_plates_footers`: ST-PW-01 is K11's text and the row stands at its K3 place, in
  the phase that gives practice the steel step (K7.8). Every other existing test that waits on today's ST-PW-01,
  ST-PW-09, ST-PL-01 or ST-PL-21 text, or answers the `Plates password` prompts before the plate prompts, changes
  only that anchor or its walk, in the RED commit of the same phase; the plan names the ones known, and the build's
  whole-suite run at each GREEN finds the rest.
- **Goldens:** none of mr-cli; `crates/mr-sitting` holds no insta snapshot of these screens at a62727247 (the gate
  counts `.snap` files under it: 0).

## K15. Errata (applied on the plan branch by 67952df2d, each with its reason)

- **E-KD-1** W1T §T19.6 (L1953-2047): replaced by K4 (container MNEMBLOB v2, Q1); its "W6" paragraph is superseded by
  K5 and K7 (the device path) and S1b §14.4 (the titles).
- **E-KD-2** base §6 (L444-465): its first paragraph becomes "The plates file is the region image of one MNEMBLOB v2
  payload holding every steel-set plate (K4); `payload::write`/`parse` keep the plate's text form and title rule in
  the library only." Reason: Q5 as re-ruled (Q-3).
- **E-KD-3** base §11.2 step 1 and W1T §T9.2's paragraphs "Every I3 write …", "A failed I3 write in the TUI …" and
  "The Payload Digest …" (L581-602): the paper step writes no I3 (K3); ST-PL-21 withdrawn. Reason: Q-2.
- **E-KD-4** base §8.1 (L509-525): K3's list. Reason: round 2 (1) and STOP-1.
- **E-KD-5** W1T §T5.1 (L294): `Plates password`'s place (K6) and the `Steel plates` row (K7.1).
- **E-KD-6** W1T §T19.8 (L2080-2106): withdrawn with `plate_digest`.
- **E-KD-7** W1T §T7.2's table, last row: gains "`Steel plates` when a steel-set plate's copy stops being current (K7.6)".
- **E-KD-8** withdrawn (draft 5, Brian's ruling on review r2 M-3): the emulator file is in the RAM folder (K7.8), not
  the practice folder, so W1T §T12.1 (L881-907; its file list L892-894) keeps four practice files and ST-PR-05 is
  unchanged; `ms_w1t_practice_dirs` gains K14's leg.
- **E-KD-9** W1T §T12.2 (L908-922): item 2 gains "but the prompts of the `Steel plates` row (K7.8), which have
  no pre-fill"; item 3 reads "Plates: shown as the base shows them, with ST-PL-01 (K11)
  when `Steel plates` is listed; ST-PF-11 (K11) says not to engrave them by hand; the `Steel plates` row writes the
  practice payload to the emulator file (K7.8), never to a SeedHammer". W1T §T12.5 (L984) and ST-PF-11 (L1338):
  ST-PF-11 replaced and ST-PF-28 added (K11); ST-PF-21's "any other screen" (L1348) excludes the `Steel plates`
  row's screens. Reason: STOP-2 as ruled.

## K15a. S4 (the GUI caller): agreement and the one conflict

Agrees: the steel order is S4's Part 1 order (Q-12); `kit-write` does exactly S4 E6-10 item 6 (Q-11) on S4 E6-5's
grammar and E6-6's digest, with the module paths S4 calls kept (`sitting::sealed::public_data_hash`, `format_hash`);
`kit-wipe` is T-KE-29's "wipe payload" (S1 §5.5's random fill); mr-gui holds no seed, ms1 or plates password; the kit
payload is unsealed. **Conflict (STOP-1):** S4 E6-2 says a Build my own sitting's plates "were cut at the sitting before
Mint (round 2 (1))" (Q-10). Under K3 they are cut after Mint and the wallet check, before the sitting ends. STOP-1
was ruled (b) by Brian 2026-11-22, so the proposed S4 change stands (the coordinator carries it into S4): "were cut at
the sitting, after the wallet check and before it ended (round 2 (1))"; no S4 row or behaviour changes (its Part 1
rows are ticked in step 6 either way). Practice (K7.8) and going back (K7.6) touch no S4 text.

## K16. Quote rows (each must occur, whitespace-normalised, at its cite; the gate checks)

| Id | Cite | Text |
|---|---|---|
| Q-1 | C:memory/kit-engraving-rulings-2026-11-22.md@e14f3fe2a:L28-30 | the mr-sitting session STAYS OPEN until its seed plates are cut, read back and the device flash region erased (password never outlives the sitting) |
| Q-2 | C:agent-reports/kit-engrave-arch-sealed-extend.md@e14f3fe2a:L91-92 | Consequence for W1T: the steel cuts come after the last draw (paper at each plate step stays); I3 becomes the v2 payload, rewritten with a fresh salt/iv after each plate. |
| Q-3 | C:agent-reports/kit-engrave-arch-sealed-extend.md@e14f3fe2a:L83 | every ms1 and root plate made at one sitting goes in one v2 payload, in letter order (roots after seeds). |
| Q-4 | me:design/SPEC_encrypted_payload_delivery.md@f7c98cbf:L2439 | The writer of a Refugium sitting (spec S3) always writes the record. |
| Q-5 | me:design/SPEC_encrypted_payload_delivery.md@f7c98cbf:L2382-2383 | The writer splits a sitting whose plates do not fit into more than one payload (spec S3 decides how) |
| Q-6 | me:design/SPEC_encrypted_payload_delivery.md@f7c98cbf:L2559-2560 | Erasing the region after a sitting is the host's job (`picotool erase -r 0x10E00000 0x10E10000`, §9), which is why ruling R-5 binds mr-sitting, not the device. |
| Q-7 | me:design/SPEC_systemwide_payloads.md@c4737e8b:L958 | picotool load --verify -t bin -o 0x10D00000 payload.bin |
| Q-8 | me:design/SPEC_systemwide_payloads.md@c4737e8b:L893 | **Random is the DEFAULT** |
| Q-9 | me:design/SPEC_encrypted_payload_delivery.md@f7c98cbf:L472-473 | BOOTSEL does run on bus power. Load on the laptop, then move the cable to the PD supply to boot and engrave. |
| Q-10 | rw:design/SPEC_create_6_engrave.md@1dff02e8:L61-62 | plate were cut at the sitting before Mint (round 2 (1)) |
| Q-11 | rw:design/SPEC_create_6_engrave.md@1dff02e8:L210-213 | It reads E6-5's grammar, refuses any other line or any `record` string not of its card's kind, recomputes the digest and refuses a plan whose `digest` line differs, packs exactly the plan's records in order, unsealed, opens the packed blob and refuses it unless it holds those records in order, writes it, and later writes the wipe payload. |
| Q-12 | rw:design/SPEC_create_6_engrave.md@1dff02e8:L70-71 | Order: seeds by letter A to P (two kits naming one letter: kit order), then roots by number, then the phone wallet seed's plate. |
| Q-13 | me:design/SPEC_systemwide_payloads.md@c4737e8b:L2069 | the kit payload writer must satisfy §14c and |
| Q-14 | design/SPEC_w1t_mr_sitting_tui.md@a62727247:L294 | immediately before the first plate row |
| Q-15 | design/SPEC_mr_sitting.md@a62727247:L446-447 | **Exactly one plate block, the plate being engraved now** (W-walk-14: one payload per plate, re-sent on a "no") |
| Q-16 | C:agent-reports/kit-engrave-synthesis.md@e14f3fe2a:L171 | U1. Whether a seed sitting can hold its seeds across Mint. |
| Q-17 | design/SPEC_w1t_mr_sitting_tui.md@a62727247:L342-343 | after a pass too (W1T Q11: "after successful verification but before exit, allow user to go back and change entered data") |
| Q-18 | me:design/SPEC_encrypted_payload_delivery.md@f7c98cbf:L439 | Drag-and-drop MUST NOT be documented as supported until tested. |

## K17. The secret list (`C:status/secret-criticals.md`)

Closes none (rows close with builds). Keeps open and honours: `kitsealx-q5-multi-seed-residency` (K4.1 is the ruled
one-payload model; the device holds the not-yet-offered seeds during each cut) and `kitsealx-q13-six-word-plates-password`
(K4.3 writes `pw_form` n at 600,000); `kitarch-c-a3` (`mr-sitting` never runs `me`; it draws and seals itself);
`kitarch-a-s2`, `kitarch-b-s2`, `kitarch-c-a2`, `kitsynth-s1`: the sitting no longer routes any seed through a
systemwide container (K4 replaces W1T §T19.6's MNEMSYSW plates file), so with S2's device side these rows can close
for the kit path at the build; `kitarch-a-s1`, `kitarch-b-s1`, `kitarch-c-a1` stay (device-side; `kit-write` admits
only `mr1`/`mk1`/`md1` strings, so it cannot put a secret in a kit payload). New lines, in the report:
`s3-stop-leaves-sealed-payload` (M) and `s3-wrong-board` (N). Draft 2: K7.9's escape is a second way into the state
that row describes (a sitting that ends while the SeedHammer may still hold the sealed payload), now through a normal
End after a typed acknowledgement as well as through a stop; the same instructions (custody, then the plates password paper destroyed when the sitting ends, then `mr-sitting erase-sealed`
before the SeedHammer leaves custody; R14) are printed at ST-SH-22 and again at End (ST-END-02's `<left>`). Draft 3
folds Brian's STOP-4 ruling into those texts and ST-Q-02 and ST-END-04 (K7.9): the seeds stand while the plates
password paper is in the holder's custody; if it may also be lost, they are exposed and each text says what to do
(run the plan again, a brought seed with a new plate here not brought again, no more deposits, funds moved to the new
plan's wallet). The row's grade is the coordinator's. Practice (K7.8) touches no real device; its emulator file is in the RAM folder and
is wiped with the plates file (base §3.5) at every end and stop, and by the next start's stale wipe after a kill,
since a changed run (W1T §T12.4) can seal values the holder typed into it; its server (K7.8) serves only the emulator's three public files, on `127.0.0.1`, and never the emulator file.

## K18. Build impact (each a FOLLOWUPS `owed-to-build` line, closed by its GREEN commit; proposed in the report)

1. mr-codec `sitting::blob` (K4.4) and rows `ms_kit_blob_*`, `ms_kit_split`, `ms_kit_region_image`; pinned to S1b
   §14.9's literals now, and to ME's `crates/me-cli/testdata/seal_v2_vectors.json` (copied with its ME commit) once ME's
   v2 library lands (architect phase P2). Order: after ME's vectors file exists or with the literals alone.
2. mr-codec `sitting::sealed`: `pack_public`, `open_public`; remove `seal`, `open`, `plate_digest` (K4.4), with K14 group A.
3. `mr-sitting sit` and `practice`: K3, K6, K7 (rows, going back with the erase first, owed plates, the escape,
   practice against the emulator file, texts), K8; tests of K13 and K14; W1T erratum E-KD-9 (E-KD-8 withdrawn).
4. `mr-sitting` device runner (K5) and the fake picotool (K12a).
5. Subcommands `kit-write`, `kit-wipe`, `erase-sealed` (K9) and their rows.
6. Glossary: ST-G-E15 rewritten, ST-G-E22 `bootsel` (row `ms_w1t_glossary_*` lists gain it).
7. Toolkit manual lockstep: `mnemonic-toolkit` `docs/manual/src/40-cli-reference/46-mr-sitting.md` gains the three
   subcommands (synopsis, flags, exit codes, ST-KIT texts) and the changed `sit` texts (ST-PL-01, ST-PL-01b,
   ST-HARD-03, ST-PW-01, ST-PW-09, ST-END-02, ST-END-04, ST-Q-02, ST-SH-*, ST-PF-11, ST-PF-28), ST-PL-21 removed,
   and `practice`'s steel step against the emulator (its emulator file in the RAM folder, K7.8) (K7.8, the address it serves the
   emulator at and ST-SH-37 included); in the same release as the build.
8. Withdrawn (architect 2026-11-22, plan STOP-1): `scripts/trace-runs-check.py` reads `design/TRACE_mr_v0_1.md`
   only (its L246), so a `scripts/trace-runs-rows.txt` line for `ms_kit_stop_names_erase_sealed` would be a stale
   entry and fail CI's `trace` job (as W1T §T18 item 14 records); the row's own test runs the printed `mr-sitting
   erase-sealed` (K13).
9. W3 (the stick image) ships picotool 2.0 or later and a udev rule that lets the holder's user open the RP2350
   BOOTSEL device; until W3, the README's install line names picotool. Until W3, `README.md` "Install / update"
   gains, after the `mr-gui` lines, this paragraph (with `kit-write`): "`mr-sitting`, the sitting program, installs
   the same way: `cargo install --git https://github.com/bg002h/mnemonic-refugium --locked --force --config
   net.git-fetch-with-cli=true mr-sitting`. Its steel plates step and its `kit-write`, `kit-wipe` and `erase-sealed`
   commands run picotool 2.0 or later, found on `PATH`, and your user must be able to open the RP2350 in BOOTSEL
   mode (a udev rule). The stick image will ship both; until then, install picotool yourself and check it with
   `picotool version`." With practice's steel step (item 13 (e)) it gains a second paragraph: "`mr-sitting practice`
   serves the SeedHammer emulator from `/usr/share/mr-sitting/emulator/`: the files `index.html`, `wasm_exec.js` and
   `emu.wasm` that the seedhammer fork's `cmd/emu/build.sh` builds, readable by your user. The stick image will
   install them; until then, copy them there yourself, for example `sudo install -D -m 0644 -t
   /usr/share/mr-sitting/emulator/ index.html wasm_exec.js emu.wasm`. Without them, practice warns and lets you cut
   no steel plate."
10. ME: S1 §5.6's delivery line (Q-7) does not parse on picotool 2.2.0-a4 (exit 255); the file must precede `-t`/`-o`
    (an ME FOLLOWUPS line, not this build's).
11. Hardware row H-S3 (phase P5, SeedHammer II, signet, key 846aa289 build): `sit` on a two-plate fixture through
    `Steel plates`: write, unlock with the n words, cut one plate, read it back, go back to an earlier row (`y` at
    ST-SH-21: erase, blank), return, write again, `skip` the other, erase, blank; then
    `kit-write` of a two-card plan and `kit-wipe`; record the picotool version and each wall time.
12. FOLLOWUPS `w6-plates-device-path` and `w6-plates-title-device` close with this build (the device path is K7; the
    title is S1b's titles record).
13. **seedhammer (the fork), the emulator `cmd/emu`, for K7.8.** Today it cannot take this spec's payload: it is a
    browser-only build (`sh:cmd/emu/main.go@be00ef885:L1`, `//go:build js`), its sealed region is one embedded v1 test
    blob (`sh:cmd/emu/platform.go@be00ef885:L336-337`) with no file, flag or argv input (L290-299 of the same file),
    and its reader takes MNEMBLOB v1 only (`sh:seal/wire.go@be00ef885:L26`, `Version = 0x01`; L134 refuses any
    other). It must gain, beside its canvas (its plate panel's place, never on the 480x320 screen): (a) S1b's MNEMBLOB
    v2 open (S2's device-side reader, which the emulator compiles in through the fork's `seal` and `gui` packages);
    (b) a control labelled `Load sealed region` (a file chooser) that takes a file of exactly 65,536 bytes beginning
    `MNEMBLOB` and makes the sealed region serve it in place of the built-in test payload, so the start screen offers
    Sealed Payload for it; any other file: the page shows `This file is not a 65536-byte sealed region image; the
    sealed region is unchanged.` and nothing changes; (c) a control labelled `Erase sealed region` that leaves the
    region blank (a machine with an erased region: no Sealed Payload entry); (d) a status line beside them reading
    `Sealed region: built-in test payload`, `Sealed region: loaded <file name>` or `Sealed region: blank`. Its plate
    panel already draws the whole cut plate when the cut begins (`sh:cmd/emu/plate.go@be00ef885:L8-13`), which is
    what the holder types the ms1 string from. (e) Delivery (Brian 2026-11-22: served by mr-sitting): the build of (a)-(d),
    `cmd/emu/build.sh`'s `index.html`, `wasm_exec.js` and `emu.wasm` (its `wasm_exec.js` from the Go that built the
    wasm), ships on the stick with mr-sitting: W3's stick image installs the three files, readable by the holder's
    user, in `/usr/share/mr-sitting/emulator/` (until W3, the README's install line says how to put them there), its
    browser's file chooser can open a file in the RAM folder (`$XDG_RUNTIME_DIR/refugium-sitting/`, where `Load sealed
    region` finds the emulator file, K7.8), and `practice` serves them on `127.0.0.1` as K7.8 says. Order: K7.8's part of item 3 is released with or after
    (a)-(e), so no released practice tells the holder to open an address with no emulator behind it or to load a
    file the emulator cannot open; the rest of item 3 does not wait.

## K19. STOPs (product points; STOP-1 … STOP-4 ruled by Brian 2026-11-22)

- **STOP-1 Where the steel cuts sit in the session.** **Ruled by Brian 2026-11-22: (b), after the wallet check,
  before End** (as recommended). The options were: (a) after the last paper plate, before the hand-back (S4 E6-2's
  "before Mint"): a stop during the steel work ends the session with ST-END-03 and every draw is lost; (b) after the
  wallet check, before End: a stop keeps the hand-back, the card and the checked paper plates, and the steel can be
  made later by typing; costs: the sitting stays open through Mint, and S4 E6-2's sentence changes (K15a).
- **STOP-2 Practice and the SeedHammer.** **Ruled by Brian 2026-11-22: practice runs the steel step against the
  SeedHammer firmware emulator, not a real board** ("We have a seedhammer firmware simulator that we can use to create
  simulated plates for practice / dry run before real run"); folded as K7.8 (with K18 item 13 for what the emulator
  must gain). Its delivery (review r1 I-2) **ruled by Brian 2026-11-22: served by mr-sitting**: the emulator's
  files ship on the stick with mr-sitting, and practice serves them on 127.0.0.1 and prints the address the holder
  opens (rejected: a hosted public URL, which needs the internet; dropping the emulator); folded as K7.8's server,
  ST-SH-30's `<open>`, ST-SH-37 and K18 item 13 (e). Draft 1's options were: (a) practice writes and erases a real device with its published practice
  payload; (b) practice has no `Steel plates` row (draft 1's recommendation); (c) neither row in practice.
  Its not-served case (review r2 M-3) **ruled by Brian 2026-11-22**: "Refuse enter but what happens to emulator file
  after typing none? It should probably be overwritten and then deleted or something clever." ST-SH-30's not-served
  `<open>` is ST-SH-38's text and Enter is refused with ST-SH-38 (rejected: draft 4's warn-and-continue, whose Enter
  wrote a file no emulator could load). The file (architect, Opus 5.5, 2026-11-22): none is written when nothing is
  served; otherwise it lives in the RAM folder, and base §3.5's wipe (overwrite in place, `fsync`, unlink) removes it
  at every end and stop, and the next start's stale wipe after a kill (rejected: the practice folder with an overwrite
  and unlink at the end, which a journaling or flash file system does not make sure of and a kill skips; an unlink
  right after ST-SH-35, which the end's wipe makes needless). Folded as K7.8, ST-SH-30, ST-SH-36, ST-SH-38, K13's
  `_not_served` and `_wiped`, K14, E-KD-8 withdrawn, K17.
- **STOP-3 Going back while the SeedHammer may hold the payload.** **Ruled by Brian 2026-11-22: going back is allowed
  during the steel work, the device erased first** ("we need to be able to as an error might not be discovered
  instantly"); folded as K7.6 (ST-SH-21's overlay, the erase, then the row; owed plates; a fresh payload after any
  change). Draft 1's options were: (a) lock every row before `Steel plates` but `Plates password` until the erase
  reads back blank (draft 1's recommendation; W1T Q11's going back delayed, not removed, Q-17); (b) no lock.
- **Stuck-device escape.** **Brian 2026-11-22: "add stuck device escape"**; folded as K7.9.
- **STOP-4 (funds and safety).** **Ruled by Brian 2026-11-22: depends on the paper**: the seeds stand while the
  plates password paper is in the holder's custody; if that paper may also be lost, the holder treats the seeds as
  exposed and runs the plan again. Follow-ups ruled the same day: STOP-A, a seed the holder brought and made a new
  plate for here is exposed too: do not bring it again, bring a different seed, and move any other funds that seed
  holds; STOP-B, deposit nothing more to this wallet and, once the new plan's wallet exists, move all funds in it
  there. Destroying the paper counts as keeping it in custody. Folded as ST-SH-22, ST-Q-02, ST-END-04 and ST-END-02's
  `<left>` (K11; K7.9, K8), asserted by `ms_kit_stuck_escape_end`, `ms_kit_stop_names_erase_sealed` and
  `ms_kit_quit_names_custody` (K13). The question was: when the SeedHammer leaves the holder's custody
  while it may still hold the sealed payload (lost, stolen, or handed on unerased, after a stop or K7.9's escape), is
  the plates password (6 to 12 random BIP-39 words at 600,000 iterations) the whole protection, so the seeds stand, or
  must the holder treat the seeds on that payload as exposed and run the plan again? Draft 1 already had this case
  (J12, a lost device: quitting); the escape makes it reachable without a stop. Draft 2 printed no advice either way.

## K20. What the gate does not cover

The gate (`scripts/spec-gate-sitting-kit-day.sh`) checks the Q-rows against their cites, every `@a62727247:L` cite's
range, the text-id table (unique ids; every ST-SH/ST-KIT id used in K7/K9/K13 defined in K11), K4.2's arithmetic,
K5.2's argv against a real picotool 2.2.0-a4 with no board (exit 249, not 255) and Q-7's form (exit 255), and, with
`--red`, the RED state (the three subcommands unrecognised; the six group A rows passing today). It does not cover:
the device (no board: no write, erase or read ran; hardware row H-S3); the MNEMBLOB v2 bytes (pinned to S1b's
generator through `ms_kit_blob_vectors`, built later); the TUI behaviour (going back with the erase first, owed plates,
the escape); practice's steel step and the emulator itself (K7.8; the gate only checks, as anchors, the `sh:` lines
K18 item 13 cites for what the emulator lacks today); prose; the wording, which goes to WORDING_REVIEW; S4's texts.
