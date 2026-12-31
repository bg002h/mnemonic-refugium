# Open bugs

> [!CAUTION]
> **Unfinished alpha software. Do not use.** **You can lose all your bitcoin.**
>
> This is unfinished alpha software that makes seeds and backup cards. It has not been audited, it has known, unfixed defects, some of them in how it
> handles secrets, and more that nobody has found yet.

As of 2026-12-31.

Grades:

- Critical: a wrong result, lost data, a security hole, or a guarantee that is not met.
- Important: a real defect, a missing case, or an assumption that does not hold.
- Minor: a smaller fault that is worth mending.
- Nit: wording or polish.

Bugs shown here: Critical 0, Important 1, Minor 37, Nit 28 (total 66).

Bugs that touch security and are not fixed yet are not listed here.
So this list is not complete. Notes on tests, documents and tooling that no user of the program would notice are left out too.

## Important

| id | kind | filed | what |
|---|---|---|---|
| `mr-upgrade-mistyped-fingerprint` | funds | 2026-12-24 | `mr upgrade` can issue a card with a mistyped fingerprint for a seat that has a key but no seed to check it against. It exits 0 and only prints a line saying that nothing checks the fingerprint. One that the seat's own keys disprove is refused. |

## Minor

| id | kind | filed | what |
|---|---|---|---|
| `mr-changelog-open-slot-line` | docs | 2026-12-24 | The CHANGELOG of 0.1.0-alpha.7 does not announce that `mr export` now tells you to add `--open-slot` for a member of an open slot. |
| `mr-remint-procedure-rows-files` | docs | 2026-12-24 | Steps 3 and 5 of `mr procedure re-minting-a-lost-card` leave out the slot rows files that the printed sheet asks for, and `--epochs`, `--bundle-account` and `--hot`. |
| `mr-32-keys-md1-strings` | docs | 2026-12-30 | A wallet of 32 keys on the longest paths needs more md1 strings than `md encode` accepts, and the `mr` manual does not say how to make the card then. |
| `mr-manual-keyed-parent` | docs | 2026-12-30 | The `mr` manual does not yet mention keyed cards that must be made again, short-form plates, or the new note about an unknown parent. |
| `mr-heir-file-no-absence-note` | funds | 2026-12-08 | The heir file leaves out the screen's note that a scan which finds nothing is not proof of absence, so a reader may stop while funds received out of order remain. |
| `mr-path-lines-drop-quorum-windows` | funds | 2026-12-25 | Some warnings name all the keys of a spending path without saying how many of them are needed (the tip line, late unlocks, open and inverted paths, lock-up and migration lines). |
| `mr-yearly-line-slot0-only` | funds | 2026-12-30 | The yearly reminder in the creator's kit checks slot 0 only. On a card with a hand-written slot shift, coins in another slot can open to the heir earlier than the line suggests. |
| `stale-tip-address` | funds | 2026-12-31 | `mr address` run with an old command line (height and time from months ago) hands out an address whose heir height has already passed. Only the line asking you to check the tip warns you. |
| `kit-request-writer-names` | input | 2026-12-21 | The library writer for a kit request file can save names that the reader then refuses or reads differently. |
| `mr-names-differ-by-case-only` | input | 2026-12-31 | `mr create` accepts two people whose names differ only by letter case or by punctuation (Bob and bob, J.S and J_S). It prints two kits and bag labels that are easily swapped by hand. |
| `mr-sitting-person-name-rule` | input | 2026-12-31 | A sitting plan's person field follows an older naming rule than `mr` does: it refuses a space and accepts an apostrophe and letters outside a to z. |
| `mr-two-parents-depth-1` | input | 2026-12-31 | `mr upgrade` of an md1 card with a one-step key path can print an `mk encode` line that `mk` refuses, because it uses the card's parent fingerprint instead of the record's. |
| `mr-unreadable-character-no-way-named` | input | 2026-12-31 | When a card has an unreadable character, `mr repair` and `mr verify` give no position and do not say that typing any letter in its place lets `mr repair` correct up to four. |
| `sitting-paper-test-flaky` | test | 2026-12-23 | A paper-route sitting test sometimes fails on a loaded machine and passes when run alone. |
| `mr-kit-test-old-mk-wording` | test | 2026-12-31 | One test expects the old wording of an `mk` refusal and fails when a newer `mk` is installed. |
| `mr-sitting-drive-flaky-under-load` | test | 2026-12-31 | The `mr-sitting` screen tests can fail with "no rule for the screen" on a loaded machine. |
| `hot-seat-successor-refused` | ux | 2026-11-22 | A successor card that replaces the hot seat can be refused as if the heir already held every seat, although the new hot key is a different child. |
| `practice-steel-wording` | ux | 2026-11-23 | A practice sitting says it writes to the SeedHammer and refers to "this sitting" as a real one would. |
| `mr-what-privacy-item-can-spend` | ux | 2026-11-24 | In some lost-or-stolen texts, items that only expose privacy (journal, card, key plate) are worded as if their holder could spend. |
| `procedure-argument-position` | ux | 2026-11-25 | `mr procedure` with an unknown page name says "argument 1", while other argument errors would count the same word as position 2. |
| `kit-view-testnet4` | ux | 2026-12-04 | `mr-sitting kit-view` does not accept `testnet4` as a network name; `testnet` covers its keys. |
| `mr-create-tlmix-before-guardrails` | ux | 2026-12-08 | `mr create` and `mr upgrade` reject a template that mixes kinds of timelock only late, so you may first be told to override a guard for a card that is then refused. |
| `public-record-made-twice` | ux | 2026-12-12 | A public record whose SeedHammer write fails can be made on paper a second time. |
| `receipt-refusal-not-held` | ux | 2026-12-12 | When the sitting refuses at the receipt step, the message is not held on screen before the next prompt. |
| `steel-to-paper-no-reason` | ux | 2026-12-12 | An item that was to be cut in steel but is made on paper gets no line saying why. |
| `refused-shape-unnamed` | ux | 2026-12-15 | When `mr create` refuses the policy of a later `--shapes` entry, the message does not say which shape it was. |
| `mr-restore-sheet-export-advice` | ux | 2026-12-24 | The restore sheet tells you to run `mr export` but does not name `--height`, `--time` and `--network`, which the command also needs for some cards. |
| `mr-set-aside-plate-not-numbered` | ux | 2026-12-24 | `mr verify` names a plate that fits no seat only by its path, and prints a single line for two different plates at the same path. |
| `mr-slot0-refusal-names-no-shape` | ux | 2026-12-24 | On a card with several shapes, the refusal "the member is not valid miniscript policy" does not say which shape is meant. |
| `mr-turned-refusal-unit-number` | ux | 2026-12-24 | When `create` has reordered the leaves of a shape, some refusals name the stored unit number and others the one you typed. |
| `mr-upgrade-same-seed-zero-fp` | ux | 2026-12-25 | `mr upgrade` can say that two seats hold one seed and ask for `--same-seed` when both merely declare the empty fingerprint 00000000. |
| `mr-verify-zero-depth1-record` | ux | 2026-12-25 | `mr verify` can set aside a correct key record with an empty fingerprint at a one-step path, and fail a right card with exit 2. |
| `tie-line-names-no-shape` | ux | 2026-12-25 | On a card with several shapes, the line naming the wallet on the key plates does not say which shape it describes. |
| `tie-refused-addendum-stays` | ux | 2026-12-25 | An addendum that draws a warning keeps later `mr verify` runs refused whenever it is given, and `create` of a successor over it says nothing. |
| `tie-successor-new-seat-letter` | ux | 2026-12-25 | The successor command printed after a refused addendum can itself be refused when that addendum is also given with `--sibling`. |
| `mr-sitting-later-without-a-saved-result` | ux | 2026-12-30 | `mr-sitting` can say the finalized public result was kept in a folder when saving it there had failed. |
| `mr-upgrade-sibling-other-parents` | ux | 2026-12-30 | `mr upgrade` run again from an md1 card that states other parent fingerprints, with the old card as `--sibling`, is refused and wrongly advises a new account. |

## Nit

| id | kind | filed | what |
|---|---|---|---|
| `mr-help-plan-file-approval` | docs | 2026-12-11 | The `--plan` help of `mr-sitting sit` and `verify` says "The plan file", although `sit` takes only an approval. |
| `mr-glossary-chunk-header-37` | docs | 2026-12-22 | The glossary still gives the old 37-bit chunk header; the format now uses 38 bits. |
| `mr-manual-help-rows-drift` | docs | 2026-12-25 | Flag tables in the manual for `mr` and `mr-sitting` differ from `--help` for several commands. |
| `mr-changelog-export-every-plate-kept` | docs | 2026-12-30 | A CHANGELOG line about writing on the kits says to leave out a card with nothing to export, without the condition that every plate was given. |
| `mr-kit-notes-no-start-line` | docs | 2026-12-31 | An heir's kit notes are long and have no first line saying where to begin. |
| `mr-no-kit-holds-seed-quoting` | input | 2026-12-31 | The "no kit holds seed" refusals print a `--role` value without quotes. In zsh with extendedglob set, the command fails as printed once the name is filled in. |
| `descriptor-not-for-registration` | ux | 2026-11-23 | Member descriptors that `mr` prints carry empty fingerprints and signers refuse to import them; the output does not say they are not for registration. |
| `viewer-footer-esc` | ux | 2026-12-04 | The QR viewer footer says "Esc back" where Esc closes the viewer. |
| `kit-view-first-line-space` | ux | 2026-12-05 | `mr-sitting kit-view` treats a trailing space on the first line of a kit file as another file version. |
| `kit-view-heading-label` | ux | 2026-12-05 | In `mr-sitting kit-view`, the QR heading of a digest or seat line is just the first three characters of its text. |
| `kit-view-title` | ux | 2026-12-05 | The `kit-view` title says "Kit x/y" for a count of the whole payload, which can hold several people's kits. |
| `verify-handback-loop` | ux | 2026-12-05 | A sitting message says to verify again with the hand-back unchanged, which loops if the sitting itself wrote an inconsistent file. |
| `wallet-check-label` | ux | 2026-12-05 | The wallet check label names the kit twice. |
| `flag-error-order` | ux | 2026-12-07 | Two malformed flag values can be reported in a different order from two values that match no card. |
| `write-retry-silent` | ux | 2026-12-09 | When a SeedHammer write fails, any answer other than `f`, a typing slip included, is taken as "try again". |
| `mr-sitting-panic-line-mr-prefix` | ux | 2026-12-10 | A crash in `mr-sitting` prints its message with the prefix `mr:`. |
| `mr-verify-approval-names` | ux | 2026-12-11 | `mr-sitting verify` on an approval names seats by a person code instead of the name shown during the sitting. |
| `mr-verify-unknown-format-text` | ux | 2026-12-11 | `mr-sitting verify` on an approval of an unknown format reports a filename mismatch, which is the wrong advice. |
| `mr-kit-atleast-fallback-names-all` | ux | 2026-12-22 | If counting fails for a spending path, the kit line may say that all of its keys are needed. |
| `mr-helper-sheet-no-seeds` | ux | 2026-12-24 | A helper's or executor's kit sheet says to read the card with "this kit's seeds and plates", although that kit holds no seeds. |
| `mr-recipe-lower-index-unsaid` | ux | 2026-12-24 | `mr member --for-spend --next` with a high index says how to reach higher indexes but not that a coin below the first index needs a lower one. |
| `mr-slip132-key-text` | ux | 2026-12-25 | A valid Vpub or similar SLIP-132 key given to `mr create` is called mistyped; the message does not name the prefix. |
| `mr-upgrade-names-seat-lines-not-given` | ux | 2026-12-25 | An `mr upgrade` refusal about a key on another seat's path begins with "`--seat-lines` line 1" although no seat lines were given. |
| `sitting-restored-from-past-16-kits` | ux | 2026-12-25 | The "Restored from" line looks at the first 16 kits only, so a path held by later kits can show no kit. |
| `tie-warning-new-helper` | ux | 2026-12-25 | A helper with no seed who joins with an addendum can be named in a warning although the plates made for them pass. |
| `mr-member-empty-seat-checks` | ux | 2026-12-30 | `mr member --as descriptor` lists empty entries in "compare seat checks" for seats the shape leaves out. |
| `mr-parent-note-mk1-words` | ux | 2026-12-30 | A note says an xpub text will not match an mk1 plate's, which is untrue for a plate that itself states the empty parent fingerprint. |
| `mr-two-parents-create-next-step` | ux | 2026-12-31 | The two-parents warning of `mr create` does not say what to do if the signer shows the value on the card. |
