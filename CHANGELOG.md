# Changelog

## mr [0.1.0-alpha.11] — 2027-01-01

Pre-release. This is unfinished alpha software. Never give it a real seed phrase, private key or passphrase,
and never keep bitcoin with what it makes. It has not been audited and has known, unfixed defects (see the
caution in the README).

> **Do not use `mr lost-or-stolen` of 0.1.0-alpha.10 or earlier.**

What guards money:

- **`mr lost-or-stolen` gives the same answer about a hot device in every order of the cards.** Before, if the first card was an addendum that ends before the hot seat, and its base card came with `--card`, the command could say that a stolen hot device cannot spend, print a successor command that takes its new hot key from the stolen seed, or say that every shape still spends when the device and its seed were destroyed. If you used the command with an addendum first, run it again with this version.

What is new:

- `mr-sitting`: one person may bring or make several keys in one role. The review and the confirmation name each one.

## mr [0.1.0-alpha.10] — 2027-01-01

Pre-release. This is unfinished alpha software. Never give it a real seed phrase, private key or passphrase,
and never keep bitcoin with what it makes. It has not been audited and has known, unfixed defects (see the
caution in the README).

What guards money:

- **`mr verify`, `mr member`, `mr address`, `mr export` and `mr child --check` remove spaces, tabs and a byte-order mark
  at the ends of a passphrase, and say so.** Before, one space typed by accident was another passphrase: the run was
  refused with no word of the space, or, on a card without fingerprints, went on with another wallet. If the space is
  part of your passphrase, give `--passphrase-exact`, new on the first four; the commands that `mr` prints carry it where
  they need it. The parentage check in the closing checklist, and `mr verify`'s refusal of `--passphrase`, ask for a
  parent's passphrase but cannot carry the flag for you: they now say to add it if the passphrase begins or ends with a
  space. Without the flag, a nonempty passphrase made only of spaces, tabs or byte-order marks is refused
  with exit status 8. With the flag, the commands that make something
  print a note: every command that reads the passphrase needs it too. `mr-sitting verify`, `mr-sitting
  kit-seed` and `mr-sitting restore-sheet` do the same at their passphrase questions, and have the flag.
- If a passphrase fails in `mr-sitting kit-seed`, the prompt reminds you that capitals and spaces inside
  the passphrase matter. Press Enter to give up.

## mr [0.1.0-alpha.9] — 2026-12-31

Pre-release; not v0.1.0. This is unfinished alpha software and not for use: never give it a real seed phrase, private
key or passphrase, and never keep bitcoin with what it makes. It has not been audited and it has known, unfixed
defects (see the caution in the README).

**Key plates (`mk1`) made by earlier releases do not read any more, and earlier releases do not read the new ones.** The
key card format has a new version. Cut the plates of a test wallet again with the lines of a new `mr create`.
The `mk encode` lines need `mk` 0.24.0 or later.

**`mr1` cards that hold keys, made by earlier releases, do not read any more, and earlier releases do not read the new
ones.** The card now states the parent fingerprint of each key it was given, so the wallet card (`md1`) it stands for gives
back the xpub of the signer. Make such a card again with `mr upgrade` from the new `md1`. A later card of such a set: then run its `mr create`
command again, with the new card in place of the old one. Cards without keys do not change.

What guards money:

- **A name typed for a new card begins with a letter or a digit and holds only the letters A to Z and a to z, the
  digits 0 to 9, spaces, hyphens, underscores and periods, with no space last and no two in a row.** `mr create` and
  `mr upgrade` refuse any other `--role` name, exit status 2, and name the first such character: `O'Brien` and `Zoë` are
  now refused, and `Mary Jane` and `J. Smith` are now taken. Cards and kits already made read as before. A later card of
  such a set takes its names typed again, in the new form.
- Every kit now says that `mr` is a computer program and where to get it
  (https://github.com/bg002h/mnemonic-refugium), and that the address can be gone when the kit is needed: keep a copy of
  the program and its specification with the kits.
- The values that the kit's re-mint note prints (`--role`, `--heir-card`, `--seat-map`, `--round`, the hot child's
  inputs) are each one shell word, so a pasted line reads them back whole; so are the values that a refusal of `--role`
  tells you to write. A value of letters, digits and `_./,:@+-=` only, that does
  not begin with `=`, prints as before.
- **A key plate now names the wallet that it was made for, or no wallet.** Before, it carried four bytes of the template,
  which every wallet of that template has: the plates of another Refugium with the same template, at the same seat paths,
  passed `mr verify` with no word about it. The name is worked out from every key of the wallet. It is a name and no
  proof: a seat that needed its `--seat-check` value still needs it.
- `mr verify`, `mr member`, `mr address`, `mr create` and `mr upgrade` refuse key plates that name other wallets when none
  of them names the one that their keys make, exit status 1. `mr export` warns and goes on, so that an heir can still
  try. If you know that the keys belong together, pass `--accept-tie-mismatch` (not in `mr verify`) and compare the first
  two addresses with ones you know.
- `mr create` takes the old key plates of seats that stay when the cards declare the fingerprint of every seat that the
  new card uses.
- `mr` no longer tells you to make a plate again when it names another wallet: the name of whatever the keys make, right
  or wrong, would then stand on it.
- On a pass one line says how many of the plates name this wallet, or that they name none.
- `mr export --seat-check` with only one seating left, and a value that does not match it, exits with status 1 (a "no"
  answer), not 2. The text is unchanged.
- **The kit notes say how many keys a path needs.** The line "the first receivable at this run's tip" in every kit, and
  the lines of `mr create` and `mr upgrade` that say when a path opens, listed the keys of a path and left out the count:
  a 2-of-3 that decays to 1 read "@0, @1, @2" for both paths, as if all three were needed. They now read "2 of @0, @1,
  @2" and "1 of @0, @1, @2", as `mr export` does. Print the kit notes of a decaying or k-of-n wallet again.
  `mr current`, `mr member`, `mr address` and `mr decode` name the number in the same way.
- **`mr create` refuses an old seed's key at a seat that takes a new letter**, exit status 2: a seat that `--supersedes`
  replaces, and one that `--addendum-to` adds. It compares the key's master fingerprint with those that the cards of the
  chain declare, retired ones too; the refusal names the seed, the card and the path to export the
  new key at. Before, it made the card and called that seed "a new seed". A card made with `--no-fingerprints` holds
  nothing to compare.
- **A passphrase outside 1 to 100 printable ASCII characters makes nothing new any more.** `mr create`, `mr upgrade`,
  `mr create --root -` and `mr root` refuse it, exit status 8, and no flag lifts that; `mr-sitting` asks for it again.
  Before, a wallet could be made with a passphrase that holds a tab, and `mr verify`, `mr member`, `mr address` and
  `mr export` then refused that passphrase. Those four now take every passphrase that is not empty. `mr child` warns and
  goes on.
- **`mr-sitting` checks a steel seed plate by its `ms1` string alone.** The plate holds no words, and words typed there are
  now refused. Making a plate again means cutting it again, and the cutting instructions stay on the screen until you
  press Enter. If you checked a steel plate by typing words or by scanning a code from paper, check it again, one run
  for each plate: on the offline computer run `mr-sitting verify` with that sitting's approval and hand-back, and type
  the plate's `ms1` string from the steel (it also asks for the seed's passphrase). If it says that the plate's letter
  is on no plate of this plan, use the next way. Or, on the same computer, run `ms decode -`, type the string, end
  with Ctrl-D, and compare the words with your paper. If the string does not read, type it once more from the steel,
  and in `ms decode -` too. If neither reads it, make a new plate from another copy of the seed (for example with
  `mr-sitting kit-seed`) and check that one; only then destroy the plate that does not read (grind or cut through
  every character). A string that `ms decode -` reads is not mis-cut, even if `mr-sitting verify` does not read it or
  you have no paper to compare with: keep that plate. If the string reads but does not match, the plate holds a whole,
  valid seed: it is the plate of another seed or another sitting, or the passphrase was mistyped. Keep it, check the
  passphrase, and look for the right plate. If the plate that does not read is the only
  copy you have, keep it: `ms repair --ms1 -` can correct up to 4 wrong characters. Check the corrected string with
  `mr-sitting verify` before you trust it; then make a new plate from it, check that one, and only then destroy the
  old one.
- **`mr lost-or-stolen` says more, and says it for each case on its own:** every path that opens first for some deposit,
  with the shortest wait first; each slot of a shape when slots differ; the single-sig accounts and the hot wallet that a
  card lists for a seed someone else may have; a seed with no copy left at hand, now counted as missing; the command to
  sweep with your own seeds now; and where to send each sweep. If you ran it before after a real loss or theft, run it
  again.
- **`mr lost-or-stolen` puts the line about a deposit at another epoch under every shape that it applies to**, with that
  shape's own command. The line says that such a deposit may be open now. If you ran it after a loss or theft on a card
  with more than one shape, run it again, and run the command of every such line.
- **The lines that explain a seeds prompt say how to give a seed with a passphrase** (`--passphrase-stdin N`): under the
  commands of `mr lost-or-stolen`, in the kit notes and on the pages "For a co-signer" and "An heir finds a chain in the
  kit", on the "letter typed, not checked against a seed" lines and the seat-check step that `mr create` and
  `mr upgrade` print, and on the commands of `mr upgrade`'s sweep. Kit notes, pages and checklists printed by an earlier
  release do not say it: print them again, or write on them "a seed with a passphrase adds `--passphrase-stdin N`, N its
  position among the seeds typed, and its passphrase on the line after the empty line that ends the seeds".
- **`mr` and `mr-sitting` no longer tell you to wipe a signer, or to load a seed on it, with no word about the seed that
  it holds.** They name a new or empty signer, and no other unless its own seed is backed up. Kit notes and sheets
  printed by an earlier release still have the old texts: print the kit notes again, or write on them "never wipe a
  signer, and never load a seed on it, before every other seed on it is written down elsewhere". `mr-sitting` also names
  a key plate made for another wallet by the last eight characters of a string on it.
- **`mr create --supersedes` refuses a replaced seed that still fills another seat**, exit status 2: whoever has that seed
  could still sign there. The same holds where the seed is the hot seat's parent and a room successor drops the parent's
  seat. Do what the refusal says: a new seed at each seat it names, or a new parent seed for the hot seat. Where the seed
  is safe and is meant to stay at another seat, give the new flag `--accept-kept-seed @i`. If you replaced a stolen seed
  with an earlier release, and that seed filled more than one seat of the card or was the hot seat's parent, look at the
  newest card: if the seed still fills a seat there, or the hot seat still has a child of it, make a new card and move
  the funds.
- **The (0, 0) `md1` card of an addendum was the wrong wallet.** `mr create` and `mr decode` printed it on address
  chains 0 and 1, where no wallet of the addendum is. Take no address from such an `md1` card. `mr decode` prints the right
  one, and `mr verify --against` names an old one. If coins were sent to an address of an old one, keep it: `mr export`
  does not find them, and the text of `mr verify --against` says how to. An addendum with an `UNSPENDABLE(liana)` key has no
  `md1` card, and `mr` says so.
- **`mr export` says when a card that was replaced is not given**, on stderr and as the last line on stdout: coins may
  still be on it. The `mr export` lines on a successor's kit papers now name the older cards too. If you made a successor
  with an earlier release, write on each heir's and executor's kit: "give `mr export` every card of this set, each older
  one with `--card`; leave out a card for which the run stops with "nothing to export for card"".
- **`mr member --for-spend` prints another sweep command for a taproot script path**: `walletcreatefundedpsbt` with the
  weight of each input. With `sendall`, Bitcoin Core takes such an input for a smaller one, and the sweep paid a lower
  fee rate than the one you typed. All other paths keep `sendall`. For a taproot wallet with a script path step (3) also
  says how to raise the fee of a sweep that waits.
- `mr member --for-spend` prints a second command per path, for signers that do not read the version 2 PSBTs of Bitcoin
  Core 32.
- The creator's kit notes say to move the coins once a year. In a set made with a root, they also say how to make the
  wallets of later epochs without `mr`, and name the extras' place for the extra plate of a later card.
- An heir file says what it does not hold.
- `mr root` and `mr-sitting` ask for new rolls, flips or pills for every root, seed and password, and `mr-sitting` refuses
  draws that were already used for another one in the same sitting. If you made two of them from the same draws, treat
  both as known to whoever finds one: make new ones and move the funds.
- `mr-sitting verify` says to keep a plate that reads but does not match, and no longer to destroy it: it can be another
  card's.
- `mr-sitting`: after a check of a backup of a seed that has a passphrase, and before the wallet is delivered, it says
  that the seed's backup restores nothing without the passphrase, which no backup holds.
- `mr-sitting`: when an earlier sitting of the same approval reached delivery without its end, the notice at the start
  names it, however many sittings came after it: "Sitting 1 of this approval may have finished: look for its result
  first, and destroy nothing of it until you know."
- `mr-sitting`: a root made with no letters is taken as a root in the backup check of a seed grown from it. Before, the
  right plate was called wrong.
- `mr-sitting`: Ctrl-C and Ctrl-Q on the screen that scans recovery codes ask before they end the sitting.
- `mr-sitting`: Back from a seed to a root that you keep no longer drops the root's children.
- `mr-sitting`: a refused plan, hand-back, plates file or closing file is named by its line number, its field and the field's
  rule, and no longer by its text, which can be a secret in the wrong place.
- `mr-sitting restore-sheet` and the check of the sheet in the sitting take the recovery sheet of an owner-and-heir
  wallet whose owner's seed has no passphrase of its own.
- `mr-sitting` refuses the rolls, flips and pills that a practice sitting fills in, when they are typed in a sitting that
  is no practice: they are published.
- `mr-sitting` reads a photo for a minute at most, and then says so.
- **`mr-sitting sit` tries the approval before the first question.** A wallet that `mr-finalize-sitting` cannot make, or a
  Refugium Wallet whose kits hold key plates that this release does not read, is refused before any seed is made. Before,
  it was refused after all of them. The review also says in words who can spend the wallet, and when.
- **`mr-sitting` wipes the seeds before it delivers the wallet.** Before, they stayed in memory until you pressed Enter at
  the last screen. A wipe that fails now ends the run with exit status 32 also after a delivery, the review says not to let
  the computer sleep during a sitting, and every sitting and practice ends with the line that says to close the terminal
  window.
- **`mr-sitting` asks before a changed answer ends the sitting.** Once the wallet is made it cannot take another answer.
  Before, a changed one ended the sitting with a file error; now the program says what it costs and you can keep the answer.
- **No crash can write a seed to the disk.** `mr` turns core files off and, on Linux, closes its memory to other programs
  of the same user, before it reads an argument. `mr-sitting` did so already.
- **`mr child` says which key its words are for**: "letter D, index 274131:" or "letter B, seat @0, index 0:" stands
  above each set of words.
- `mr-sitting`: the recovery steps name every kit that a path needs together ("Dave's kit and Erin's kit together") and
  say when a list of keys is one choice of several.
- The paper of a sealed kit:
  - The re-mint sheet names the network where it is not mainnet, and on an addendum `--accept-tie-mismatch` for the mk1
    plates minted for the first card.
  - The sheet that makes a card of the same wallet without the hot child asks for the set id and for the horizon: the
    set id leaves the horizon out.
  - A later card's kit that holds only kept seeds has the note on restoring an ms1 plate.
  - The closing list says to record the digest of a re-mint only once the check with the kit's own digest passed.
- Release programs check every sum for overflow.
- Typed seed words, passphrases and dice rolls, and a passphrase file, are wiped from the memory that reading them used.
- The cost lines and the lines about a shape's first and a far path say how many keys a path needs, "2 of @0, @1, @2", so
  two paths of the same keys are told apart.
- The warning about a passphrase outside 1 to 100 printable ASCII characters gives the place of the character, and names a
  byte order mark, a line end and a tab.
- `mr member --for-spend` refuses one key at two seats; `mr export` leaves such a seating out.
- `mr create` and `mr upgrade` refuse a slot 0 that ends before the planned years, as they do for the other slots;
  `--accept-set-end` accepts it.

What is new or has another name:

- The `mk encode` lines of `mr create`, `mr upgrade` and the kit sheets end with `--tie` and the wallet's name, once for
  each shape that uses the seat, or with `--untied` where the run lacks a key of such a shape. A line below them says how
  to make a shorter plate that names no Refugium.
- `mr create`, `mr upgrade` and `mr decode` print "wallet tie" in place of "(0, 0) stub".
- `--accept-stub-mismatch` is now `--accept-tie-mismatch`. The old name is refused.
- After a successor, or an addendum with a new key, the plates of the seats that were kept name the older card's wallet.
  Give the older card with `--card`, and the new seat's own plate, which names the new wallet. A run with the new seat's
  seed or record in place of its plate is refused.
- `mr create` warns of an addendum of which a shape with no new seat takes keys from older wallets that no plate ties
  together: `mr verify` refuses its kits' plates, exit status 1, also when every plate is right. The warning names the kits
  and the seats, and prints the command for a successor card, whose kits pass. The card is still made.
- An addendum given without its parent card, whose plates name other wallets only, exits 2, not 1, and asks for the
  parent card.
- `mr member --as md1` prints an `md descriptor` line that `md` takes for every epoch and slot.
- `mr-sitting` takes a plate that names no wallet where the plan has one that names it: both hold the same key. It refuses
  a kit whose plate has strings of both, or lacks one: such a plate does not read.
- `mr` and `mr-sitting` read key plates whose path is in the short form (mk-codec at 44898969).
- Library: `mr_codec::ties` is new; `api::record_plates` takes what the plates are for (`PlateUse`); `PlateCheck.stub`,
  `StubVerdict` and `PlateProblem::StubMismatch` are gone.
- An xpub's text holds the fingerprint of the key's parent. A key that you give, as a plate or a record, and a card can
  state different ones for the same key. The key and the addresses are the same; only the xpub text differs. `mr verify`,
  `mr export`, `mr member` and `mr address` use a known one before `00000000`, and where both are known and differ they
  use your plate's and warn you: compare the two xpub texts with your signer. `mr verify` does the same with a record.
  `mr member` and `mr address` take no parent fingerprint from a record: the card's stays, and they do not warn that the
  two differ. A later card that `mr create` makes writes the one of your plate or record, or keeps the earlier card's
  where yours is `00000000`, and warns where both are known and differ. `mr upgrade` writes what the `md1` states,
  `00000000` included, and warns where both are known and differ. If you give the seat's seed to `mr verify`,
  `mr export`, `mr member` or `mr address`, the seed's own is used, without a warning. On a card that holds its keys, the
  hot seat's plate is now accepted beside the seed of the hot key's parent: before, `mr verify`, `mr member` and
  `mr address` refused that right seed as a wrong parent.

The rest:

- `mr upgrade` writes the key paths of the md1 card inside its card in one form: the shared path where all seats have the
  same one, else one path for each seat, with no separate override. The same wallet given in another spelling now gives
  the same card. A card that an earlier release made from another spelling stays valid and is read as before; a re-mint of
  it by this release has another set id and digest, and says that the paths are written in the one form.
- The format specification (`design/SPEC_refugium_mr1.md`) can be read alone: it names the revision of the `md1` text
  that a card embeds, says which values version 1 fixes, and says what the digest does not prove.
- A frozen file of 500 cards with the scripts, waits and addresses of 2,160 members is run by a test, so that a change of
  a library cannot change what an engraved card means.
- A kit printed by this release is kept as a file; a test runs the lines printed on it.
- `mr export` exits 8, not 2, when the only thing missing is the choice that `--try-seatings` makes.
- Printed commands that stopped for want of an input now run as printed:
  - The worked example of "The first sitting" (`mr procedure the-first-sitting`) gives the tip, the answer about other
    cards and the slot table; the page says to bring the tip, and what the two answers are.
  - The page "An heir spending" gives the whole `mr export` line: the card, the network and the tip.
  - The printed `importdescriptors`, `rescanblockchain` and `scantxoutset` calls carry `-rpcclienttimeout=0`. A rescan takes hours;
    without the option `bitcoin-cli` stops waiting after 15 minutes and says that the node is not running, while the
    node goes on. If you run a line that an earlier release printed, add the option.
  - The `mk encode`, `md encode` and `md descriptor` lines end with `--accept-coin-type-mismatch` where a key path has the
    other network's coin type; `mk` and `md` refuse them without.
- The command that `mr lost-or-stolen` prints says what its "…" stands for: the tip, the keys of the seats that stay, the
  roles, the answer about other cards, and the consent flags.
- Kit papers, pages and help use plain words for the project's own labels: "the root check (`mr child --check`)" for
  "T8", "the move check" for "T21". `mr --help` says that a `§` number is a section of the format specification.
- `mr-sitting kit-view` and `kit-write` name the way to a public kit file that Refugium Wallet has today.
- `README.md`: install by tag, the Rust version, and `mr-finalize-sitting`, which `mr-sitting sit` needs.
- `mr export` names the seats that have no key in the same run that refuses an unconfirmed seat.
- `mr-sitting practice`: a passphrase typed again after a jump out of a plate check is compared as typed; a Tab in a
  passphrase stays there too.
- `mr-sitting`: a new copy on paper that was answered `matches` is kept when a kit run stops before anything was put on
  the SeedHammer; `verify` asks for the plate "not from memory"; the print notes say which word of a line is the job and
  that a deleted page's data can stay on the disk; the list of backups names a skip only where it is offered; a wallet
  card that differs twice is a fault of the finalizing program: report it.
- Library: `min_lead_given` in `CurrentRequest`, `LongestLeadRequest` and `GuardRequest`; `HandOutRun::window_lead` is
  `None` on a card without an epoch axis; the create request refuses the passphrases that `mr create` refuses.
- `mr repair` warns after every correction that no whole chunk set checks: a string with more than 4 errors can be
  corrected to another valid string, so compare every corrected position with the engraving.
- The kit's notes name who can spend without the creator, and the commit of the release that printed them. A height and
  a date that have changed places are warned of.
- More warnings on cards that replace or go beside older ones: `create --supersedes`, `current`, `lost-or-stolen`,
  `upgrade --room` and `export --epochs`.

## mr [0.1.0-alpha.8] — 2026-12-25

Pre-release; not v0.1.0. This is unfinished alpha software and not for use: never give it a real seed phrase, private
key or passphrase, and never keep bitcoin with what it makes. It has not been audited and it has known, unfixed
defects (see the caution in the README).

**A card that 0.1.0-alpha.7 made can be wrong although the run succeeded. Check yours before a deposit.**

- A wrong master fingerprint, with no line about it. `mr create`, and `mr upgrade` where the md1 card gives no
  fingerprint for the seat, put into the card the fingerprint that the key you gave says, for a seat whose seed you did
  not give. A key that said the fingerprint of its own xpub, or a mistyped one, made a card that declares it, exit
  status 0. A signer finds its key by the master fingerprint.
- Swapped letters, with one line that says that they were not checked. `mr upgrade` with letters that you typed for two
  or more seats, and no seed that checks them, made the card. Two letters typed the wrong way round gave kits that ask
  for the wrong person's seed at recovery.
- To check a card, the holder of each seat runs `mr verify` of this release on it, with their own seed and the other
  seats' plates or records. A wrong fingerprint or letter at their seat is refused. A pass that calls their seat "only
  filled" has not checked it. A run with plates or records and no seed proves nothing: this release passes a wrong card
  that way too, and alpha.7 also passed some wrong letters with the seed. Without a seed, `mr decode` shows the
  fingerprint that the card declares for each seat ("seat fingerprints"): compare each with the master fingerprint that
  the holder's signer shows. Deposit nothing to a card that fails.

What guards money:

- **`mr upgrade` now asks for a consent where you type the letters of two or more seats** and give no seed that checks
  them: exit status 8 until you give the seeds of all but one of those seats, or `--accept-typed-letter @i` for each. It
  made the card with only a line that says that the letters were not checked; two letters typed the wrong way round gave
  kits that ask for the wrong person's seed at recovery. One such seat alone needs nothing: recovery finds its wrong
  letter. With the consent the card is the same as before. On a card without fingerprints, `--word1` for two or more
  seats no longer replaces the consent. The re-mint line in the kit notes names the flags that it needs. A re-mint line
  that an earlier release printed may lack them: the refusal says which to add.
- `mr upgrade` refuses two kinds of wrong master fingerprint that it can see without a seed, exit status 2: the
  fingerprint of a seat's own xpub, which is not the master key's, and one fingerprint for two seats that have one path
  and two keys. It made a card with them. Where the md1 card gives a seat's xpub but no fingerprint, and the new card
  takes the fingerprint of the key you give for that seat, one line now says that nothing in the run checked it.
- `mr create` refuses, exit status 2, a key that gives the fingerprint of its own xpub as its master fingerprint. It made a
  card with it. For each seat whose seed you do not give, one more line now says that nothing in the run checked the
  fingerprint its key gives; the line below it names the check its holder must run.
- `mr verify` told the holder of a right card to engrave it again, "the card's seat map is wrong for this seat", when the
  card carries a seat's xpub, declares `00000000` as its fingerprint, and the seat's plate and seed were both given. It
  now passes. `mr export` and `mr member --for-spend` gave the same false text as a warning, with the seed alone; they no
  longer do.
- `mr verify` refused the very `--keys` records that `mr upgrade` prints for it, "bind it `@1=`" of a record bound `@1=`,
  when the card carries the xpubs of two seats that have one path and declares `00000000` for both. It now passes. So do
  those records when the card carries the xpub of only one of the two, where it said "the card is wrong: deposit nothing
  to it".
- `mr verify`, `mr member` and `mr address` refuse a card, exit status 1, when a seed you give derives the key of a seat
  that the card gives another letter. They passed it when that seed also fitted the seat of its own letter, or when it was
  set aside for another seed of the same letter.
- The kit notes' "lost or stolen" section says `EMERGENCY` when whoever holds the lost item can spend alone at an
  opening and you cannot sweep the whole shape with the seeds you hold now; it said to sweep now. Delays shorter than a
  day are given in seconds; they read as "0 days".
- `mr export` prints the policy warnings of every shape, not only of the first.
- `mr member` and `mr address` with several cards warn about a key that no seat of that card takes, so that it was not
  checked: run `mr verify` with the card that uses it and that key.
- `mr-sitting`: an approval of a wallet binds the recovery epoch to the chain tip that was approved, with the 30 days of
  lead that `mr create` uses; a sitting receipt for another epoch is refused. The warning that a lock is about to open
  says to set a later lock on the desktop before you approve: approval alone cannot postpone it.
- `mr-sitting`: a steel plate that reads as another seed says so and asks you to check the plate label and the record;
  the engraving steps say when to press Back on the SeedHammer and when to press Enter.

New refusals, and what to type:

- `mr upgrade --funded-address` with an address of another network exits 8, not 2: check `--network`.
- `mr current` exits 1, not 8, when it can answer for no slot that you asked about.
- A kit file is refused that holds an xpub of depth 0 with a parent fingerprint or a child number.
- `mr-sitting --kit` and `kit-view` take a regular file of at most 262144 bytes: export the kit again from Refugium
  Wallet. A section of a sealed file may be 8191 bytes at most (it was 32734).
- `mr-sitting` refuses an approval in an older format, or one without a readable chain tip: approve the wallet again on
  the desktop.
- `mr-sitting sit` and `verify` refuse `-` for `--plan`, `--closing-in` and `--hand-back`, exit 64: give a file.

The rest:

- The help text of `--accept-typed-letter` says what the consent costs: where it is asked for, a wrong letter cannot be
  corrected at recovery.
- Library: `mr_codec::api::input_weights` counts the 1 weight unit that Bitcoin Core counts for an input without a
  witness, so the figure of a `pkh` or `sh(multi)` member is no longer 1 below the signed input's weight. A test compares
  the figures with random inputs that a regtest node accepted.
- `mr repair` runs the card check on the readable strings also when it refuses a corrected set, and an incomplete set
  counts as a decode in the exit status.
- Clearer texts for: a plate without this card's stub (`mr verify` says to try `--card PREDECESSOR` for a kept seat
  before a re-mint), a room successor's root plates, an untied card (copying its values back into the command confirms
  nothing), an md1 card of another network or that cannot be read, `--network`, the card check, `--root-record`,
  `--shapes`, a repeated argument, `mr child`'s root prompt, a worker thread that cannot start (exit 32), a passphrase
  hint of `mr export`, and the recovery procedure (`mr decode MR1_CARD --network NETWORK`). Every verb's help has the
  exit status line.
- Clearer refusals for a `--role` that names one seed twice (write `--role NAME=ROLE[:LETTERS]` with each seed once) and
  for a record whose key the card does not use (make a parent-only seat's plate with the parent card).
- `mr-sitting`: new or clearer texts for passphrases, kit seeds, a stop by a signal, the memory and print queue
  warnings, the emergency wipe, the emulator and practice runs, and the plate titles. The screen shows the version in
  its header, hides hidden input in the seed form and fits a QR code in 80 by 24.

## mr [0.1.0-alpha.7] — 2026-12-24

Pre-release; not v0.1.0. This is unfinished alpha software and not for use: never give it a real seed phrase, private
key or passphrase, and never keep bitcoin with what it makes. It has not been audited and it has known, unfixed
defects (see the caution in the README).

- `mr upgrade` compares the master fingerprints that `--witness-descriptor` or `--witness-md1` gives with the ones the new
  card would declare for the same keys, and refuses when they differ, exit status 1. It took such a witness without a
  word about the fingerprints, so a fingerprint mistyped in the md1 card reached the new card although the wallet's own
  descriptor showed the right one. If the witness has the wrong one, the refusal says how to run without it.
- **`mr create` could apply a slot row to the wrong taproot leaf.** In a second or later block of a `--shapes` file, and in
  every shape of a card added to a set (`--addendum-to`) or of a room successor (`--supersedes … --room`), `mr` puts the
  leaves of a `tr()` template in its own order, the leaf with the lowest seat number first. The rows of a `slots FILE`
  were not moved with them, so `keep off` could remove another person's key than the one it named, with exit status 0 and
  no warning. Each row now goes with its leaf, one line says when the order changed, and the sheet for making the card
  again prints the order that the card has. If you have such a card, made from a rows file, with a leaf typed before one
  of a lower seat: read its slot table with `mr decode` and compare it with what you meant. The sheet of such a card,
  typed into this version, makes a card with another digest. To make that same card again, put the template that
  `mr create` then prints as the stored one in the shapes file, and leave the rows file as it was; the line that says
  the order changed tells you so. Right all along were a template given on the command line, the first block of a first
  card (not of an added card or a room successor), and the rows of `slots none` and `slots classic`.
- `mr create` and `mr upgrade` refuse a template that is itself malleable miniscript, which Bitcoin Core refuses, exit
  status 2. They made a card of it, and `mr export` then put its descriptors into the scan calls, so Core refused the scan
  of every other shape too. `mr export` now leaves such a member of an existing card out and names it.
- `mr create` and `mr upgrade` no longer stop with "spending cost self-check" (exit status 101) on an `or_c` or an `andor`
  whose lock is no shorter than the other branch's.
- `mr upgrade` compares a witness key also when its origin is written with another path or one step lower. On a seat that
  the md1 card gives no key for, it says when the witness showed no fingerprint to compare. When a seed proves the card's
  fingerprint and the witness gives another, it warns that the witness's wallet holds a wrong one.
- `mr verify --against` fails when the two cards give one key two master fingerprints, also where they do not both give
  every key. It passed such cards.
- `mr create --addendum-to` takes the seeds of seats that the new shapes do not use, the parent of the hot child included.
  It refused them with a reason that was not true.
- **The kits' re-mint sheet could not make a lost card again.** Every line of it is now one that its reader can follow.
  - The hot seat's number (`--hot`) is the one that `create` reads. On a template typed out of order it was another one.
  - In a kit that does not hold the seed the hot child comes from (every heir's kit), the sheet says that only a person
    with that seed can make the card again. For a first card it gives what the kit can make alone: a card of the same
    wallet, with the same set id and addresses and another digest.
  - A shapes file whose `slots` line names a rows file: the sheet prints those rows too. It said "in full" and left them
    out, and without them the card, and coins in later slots, cannot be found. **If you made a card with such a file, keep
    the rows file with every kit.** Rows of more than 4,000 characters are not printed; the sheet names what is missing.
  - `mr create` takes an mk1 plate of a seat that only a later shape uses. It refused it as another card's plate.
  - `--epochs` and the values of `--bundle-account` are given.
- `mr member --for-spend --next K`: the import covers the indexes up to the end of window K, as `mr export --next K` searched
  them, and `mr export` prints it on its spend lines. Before, a coin found with `--next` was not in the wallet that the
  printed recipe made. The recipe says which indexes it covers.
- `mr member --for-spend` says "open now" for a path whose date has passed. It said "opens <today> (less than 1 hour)" on
  every later day.
- The bag label and the kit notes of an addendum give `--card` for the set's other cards in their `mr export` line, and
  say where those cards are. Without it the line refused the plates of an heir who already had a kit.
- `mr procedure for-a-co-signer` gives the command that prints a policy to register; it pointed to the kit notes, which do
  not have it.
- `mr-sitting restore-sheet` reads ms1 plates and words of 15, 18 and 21 words. It called good plates damaged. For a plate
  that does not read it names `ms repair`; it asks for `?` marks only where a scanned recovery sheet can fill them in. For a
  card without fingerprints it says how to go on with `mr export`.
- Library: `MemberRequest` has `next`, `RecipeCall` has `range`.
- **`mr address` and `mr member` ignored a record that disproved a seed.** On a card without fingerprints, with
  `--accept-unconfirmed-seeds`, a device record given with `--keys` that did not match the seed at its seat was dropped
  with no word, and the address of the wrong seed or passphrase was printed. Such a record is now refused, exit status 1,
  with or without that flag, and so is one that gives the seat's key another master fingerprint. If you took an address
  with that flag, take it again with the seat's record.
- **`mr-sitting` could take a damaged binary seed scan for another seed.** A `raw12` or `raw24` scan that lost one byte
  and ended in CR LF was read as a whole seed ending in CR. A scan whose last seed byte is a line end is now taken only
  before CR LF, and any other is asked for again. If you brought a seed with `raw12` or `raw24`, compare its words with
  your backup.
- **`mr verify` says at which seats no key was compared.** A run given only a digest, or the key of one seat, ended
  "verify: passed", which reads as if every key plate had been checked. It now ends "verify: passed, but no plate, record
  or seed was compared at seats @1, @2: ...", exit status 0. The bare "verify: passed" means that a plate, record or seed
  was compared at every seat. For a seat of another card it says to run again with that card first. Seats of two
  cards that give neither a key nor a fingerprint are never taken for one seat.
- `mr create --addendum-to` asks for `--hot-cold-seed`, exit status 8, when a seed spends alone on one card of the set
  and sits in a quorum on another. Before, only the shapes of one card were tested together.
- The command that `mr verify`, `mr member` and `mr address` print for a sealed heir's seat names the network off
  mainnet; without it the command failed on a signet, testnet or regtest card.
- `mr-sitting kit-view` no longer assumes signet. It takes mainnet from the kit's key plates, and asks for `--network`
  where they do not say which network the wallet is for. A `--network` that contradicts the plates is refused.

## mr [0.1.0-alpha.6] — 2026-12-24

Pre-release; not v0.1.0. This is unfinished alpha software and not for use: never give it a real seed phrase, private
key or passphrase, and never keep bitcoin with what it makes. It has not been audited and it has known, unfixed
defects (see the caution in the README).

- **`mr upgrade` minted a kit from keys of the wrong network.** With `--network main` and test-network keys (tpub), or
  the reverse, it exited 0 and printed a whole kit whose own mk1 plates `mr verify` and `mr export` then set aside, so an
  heir with that kit finds no wallet. It now refuses such keys, exit status 8, and prints no card. Checked are the keys of
  `--keys` and `--keys-file`, the `--hot` seat's key, the `--hot-key` records, and every key in `--witness-descriptor`;
  one refusal names them all, and says first which `--network` to rerun with (without `--network`, `mr` uses mainnet), so
  a test wallet's owner changes no key. If you made a kit with `mr upgrade`, run `mr verify` on it with its plates.
- `mr export` names the members it skips in every shape of a card. On a card of two or more shapes, members that
  `mr create` refuses today (a card of another release, or one made by hand) were left out with no word when they stood
  in a later shape, and `--next` printed no descriptor for them. The "skipped:" line, the `--next` target's descriptors
  and the advice to keep the card are now given for each shape, and name it.
- `mr upgrade`, and every verb that reads a card, warn when some of a card's origin paths are for the other network, one
  line for each such seat. The warning was given only when every path was.
- The kit notes of a signet, testnet or regtest card print `mr decode MR1_CARD --network <network>`. Without the
  network the command showed the card as a mainnet card.
- Library: `mr_codec::api::input_weights` gives the weight of an input that spends from a member, for each spending
  path, taproot included, as Bitcoin Core's `weight` takes it.
- `mr-sitting`: when the print job of a seed page or of the recovery sheet gets no job number, `mr-sitting` cannot purge
  it, and now says so: on a screen of its own, again with the last backup list and when the run ends, with how to find
  and cancel each job. Before, nothing was said and the job stayed in the print queue.
- `mr-sitting`: a stop made when no more memory could be locked could end in an abort, and nothing held that abort
  back until the wipe was done. The stop's timer is now started in a way that reports a refusal instead of aborting.
- `mr-sitting`: a thread started while no more memory could be locked could abort the program in the middle of a
  sitting, with no wipe. No signal stacks are made now. A stack overflow still ends the program, with no message.
- `mr create`, `mr upgrade`, `mr root` and `mr child` (not `child --check`) refuse a passphrase that begins or ends with
  a space, a tab or a byte-order mark, exit status 8, and an `mr-sitting` sitting asks for it again: the space does not
  show on paper, and the passphrase without it makes another wallet. If it is part of your passphrase, give the new
  `--passphrase-exact`; a sitting that is already running says to stop it and start it again with the flag. Commands
  that only read a passphrase take it as typed, as before.

## mr [0.1.0-alpha.5] — 2026-12-24

Pre-release; not v0.1.0. This is unfinished alpha software and not for use: never give it a real seed phrase, private
key or passphrase, and never keep bitcoin with what it makes. It has not been audited and it has known, unfixed
defects (see the caution in the README).

- **`mr verify` with `--card` could pass a wrong key or seed.** A key, plate or seed for a seat that only another given
  card uses was accepted without being compared with that card's key: the run ended "verify: passed", exit status 0,
  where `mr verify` of that card alone refuses. This affects 0.1.0-alpha.4. It is now compared with that card, and a
  different key is refused with the same words and exit status as that card alone gives, after "card 2: " (the card's
  place in the run). If you checked a key, plate or seed in a run with `--card`, check it again.
- `mr verify` with `--card` compares the hot child's parent, or the hot child's own ms1 plate, with the fingerprint that
  another given card without xpubs declares for its hot seat. Another seed is refused as that card alone refuses it,
  after "card 2: "; a wrong parent was only named ("not checked here") and the run could pass.
- `mr verify` given an addendum and its parent's successor, but not the parent card, asks for the parent card, exit status
  2, when it meets a right mk1 plate minted for the parent. With the successor first it said to mint that plate again.
- On a card without fingerprints, the step that `mr create` prints for registering a policy (first run `mr verify` ...)
  now says that this run may also end "verify: passed, but not everything you gave was compared" or with a line that
  begins "verify: passed, but seat", and when.
- `mr verify` names a wrong key bound `@i=` at a seat the card has a key for, exit status 1, also when another seat is
  given nothing. Where two such seats share an origin path it named only the missing seat, exit status 2.
- `mr verify` refuses a record, exit status 1, at an origin path that several seats the card has keys for share, when it
  is the key of none of them, as it refuses an mk1 plate there. It was only named ("no seat of this card") and the run
  could pass.
- A bare "verify: passed" now says that every key, seed, plate and value you gave was compared with something. In every
  other run that passes the exit status stays 0, and the last line says which case it is:
  - something you gave was compared and something was not: "verify: passed, but not everything you gave was compared: the
    lines above name what was not". A right key can be among those, where no card given has anything to compare it with;
  - nothing was given to compare: only the card was read (with `--card`, only the cards), and `--digest` is named;
  - keys, seeds or `--seat-check` values were given, but none was compared with a card (a seat no shape uses, a seat no
    given card has a key for, a `--seat-check` value that "checks nothing"): nothing you gave was compared, and a line
    above names each value and why;
  - with `--card`, only another card's key was compared: the first card itself was compared with nothing, and `--digest`
    is named, to be found in your kit notes or on the kit sheet the card came with. The bare line stays when a compared
    card names the first card by its digest, as a successor does.
- With `--card`, the line `mr verify` prints for a seat no shape of the first card uses no longer advises to check the
  seat's seed or plate with a card that uses it, once the run has compared it with such a card.

## mr [0.1.0-alpha.4] — 2026-12-23

Pre-release; not v0.1.0. This is unfinished alpha software and not for use: never give it a real seed phrase, private
key or passphrase, and never keep bitcoin with what it makes. It has not been audited and it has known, unfixed
defects (see the caution in the README).

- **`mr1` and `md1` cards made by earlier releases are not read any more. Do not throw any of them away.** One version
  rule: both formats are now version 1, and a card of any other version, older or newer, is refused with its version
  named ("mr1 version 0 is not one this release reads (it reads 1)"). The number named for an old card is read from its
  first characters and is not a release number: a one-string `mr1` of an earlier release shows version 0, one of several
  strings shows version 31, and an old `md1` shows another number, such as 17 or 20. A number above 1 on such a card does
  not mean that the card is damaged or that a newer release reads it. Cards are not converted, and a `--card` or
  `--sibling` value that holds an old card is refused. The program that made a card still reads it
  (`mr` 0.1.0-alpha.3 reads its own `mr1` and `md1` cards), so keep that program: this repository does not hold alpha.3,
  and `cargo install --force` replaces an installed copy. Earlier releases do not read the new cards either, and may call
  one malformed instead of naming a version it cannot read.
- A card for this release is made anew from the full wallet: `mr create`, or `mr upgrade` from an `md1` card of version
  1, with every seat's key and its origin (mk1 plates or `[fingerprint/path]xpub` records) and the other choices the kit
  notes list. The bare template is not enough. The new card has another set id and card digest: record them, check the
  card with `mr verify`, and only then put the old card aside. `mr1` cards are slightly longer than before.
- `mk1` and `ms1` strings of earlier releases have not changed and are still read; they too are refused, by name, when
  their version is one this release does not read. `mr repair` still corrects damaged characters in a card of a version
  it does not read: it prints the corrected string, says that it does not read it, and exits 22. md-codec, mk-codec 0.7.0
  and ms-codec 0.11.0 are pinned at the revisions that carry the rule.
- `mr-sitting` runs a sitting only from an approval made by Refugium Wallet; it no longer runs one from a text plan.
  The approval is number 3 (`refugium-offline-sitting-3`) and any other number is refused, so use a Refugium Wallet and
  an `mr-sitting` from the same time.
- `mr-sitting`, new commands: `restore-sheet` checks a creator's or a holder's recovery sheet from a photo or from
  scanned QR codes, and can write the public kit for the desktop wallet; `kit-view` shows the QR codes and decoded
  `mr1` and `mk1` cards of a public kit or a kit payload plan; `kit-seed` is described below.
- `mr-sitting` sittings: seed backups can be shown as QR codes as well as words, and printed and written backups can be
  checked by reading them back, by scanner, by hand or with a camera or photo. A photo or a printout of a backup page is
  itself a copy of the seed. `kit-write` refuses a plan that holds a card this release does not read.
- Building `mr-sitting` now needs a C compiler and the Linux V4L2 headers (for the camera).
- `mr-sitting` locks its memory in RAM before it reads a secret. Off the mr-sitting-stick, when it cannot: with input
  that is not a terminal it stops; on a terminal it asks before it goes on. `--best-effort-memory` goes on without the
  lock. A stop signal wipes and ends the run.
- `mr create` and `mr upgrade` warn when every path of the card's first slot waits for a date two years or more ahead:
  nobody can move those coins until then.
- `mr child` and `mr-sitting child`: typed or scanned at a terminal, the root prompt ends by itself once the root is
  complete (no empty line needed).
- `mr verify --against` names the xpubs it could not check instead of ending in a bare "verify: passed"; `--seat-check`
  is refused beside `--seat-lines` and `--hot-record`, where it was silently dropped.
- `mr export --heir-file` replaces an existing file through a new one, so a failed write leaves the old file whole.
  `export` and the heir file now say to search on past an empty index window and to stop after two empty windows in a
  row.
- `mr create` and `mr upgrade` with `--first-hot-child` refuse when a given card names a child that the given seed does
  not derive; `--accept-disproved-card <set-id>` lifts the refusal. It was only a warning.
- Refusals and usage errors no longer repeat a typed name, a pasted placeholder or a rejected argument value, which
  could be a secret.
- `mr member --for-spend`, mainnet only (E115): under step (3) the recipe now says which addresses to use for DESTINATION (one that
  starts with bc1q, bc1p, 1 or 3) and that anyone who mines a block can take coins sent to a kind of address, such as bc1z, whose
  Bitcoin upgrade is not active yet. Nothing is refused, and the other networks print what they did.
- `mr-sitting`, approval route, public cards on steel: each payload's plates are read back before the next payload is
  written and before the SeedHammer is cleared. A plate that reads wrong can be cut again, its payload can be written to the
  SeedHammer again (type `write`), or the item can be made on paper (`f`); before, `f` was not offered and the card could be
  gone from the SeedHammer. After a cut again every part of that card is read back. Each steel read-back
  prompt names the kit. `kit-wipe` says that it does not touch the sealed payload region and names `erase-sealed`.
- `mr-codec`: `sitting::kit_files` reads and writes the kit request (`refugium-kit-request 1`) and the check file (`refugium-kit-check 1`) of a kit sitting, and works out the check code. `mr-sitting kit-seed` uses them.
- `mr-sitting kit-seed --request <FILE> --check <NEW_FILE>`: a kit sitting. It makes a second seed plate of one person's
  seed (cut by the SeedHammer, written on paper, or a copy already held), checks it against the request's public keys and
  writes the check file that Refugium Wallet reads. It draws no seed and makes no wallet. The text `mr-sitting` prints
  when it wipes a plates file left by an unfinished session now also names this way on.
- `mr-sitting --sitting-format` prints `refugium-offline-sitting-3`, the newest approval format it reads, and exits 0; with any other argument it is a usage error (exit 64), unless a `-h` or `--help` comes before it, or a `-V` or `--version` right after `mr-sitting`, which print that text, exit 0. `--help` does not list it. Refugium Wallet's launcher asks it before it starts a sitting.
- `mr-sitting`, approval route (E-SIT-74): the wallet check (SI-6) now fails, with "The finalized wallet card does not match the card supplied for its check.", when the finalized result's card is not, string for string and in order, the cards the check ran on. The two stage-B stops that printed the fixed SI-STOP-B text (the SI-6 failure, an unreadable kit inventory) now print the stage-B stop text, which says when the sitting ended before it could wipe the seeds in its memory.
- `mr-sitting` (E-SIT-75): on the mr-sitting-stick (`/etc/mr-sitting/strict-memory` present) mr-sitting now locks its whole memory before any secret and never unlocks it; a lock that fails stops the run (ST-HARD-08, exit 32), `--best-effort-memory` is ignored with ST-HARD-10, and a run that outgrows the limit stops with "Report this: the mr-sitting-stick's limit is too small for this plan." (or "run."). Other computers are unchanged.
- `mr`, `mr-sitting` (§6j script contract): a question's text (the seeds prompt, a root's lines, a passphrase,
  `create`'s questions, ST-R-01) prints only when stdin is a terminal (J12). `mr-sitting`'s stdout write failure
  says `mr-sitting: cannot write the output: …` (J7). A whole-text stdin reader (`--shapes -`, `--slots -`,
  `--keys-file -`, `--root-record -`, `--seat-lines -`, `--seeds-file -`) beside another stdin reader is refused,
  exit 64 (J2), as is a question (`create`'s device name, for one) asked after such a reader read stdin. One leading byte-order mark is skipped in `--shapes`, `--slots`, `--keys-file`, `--seat-lines` and
  the typed seeds and root lines (J4). `export --heir-file` prints `mr: replaced <path>` when it replaces a file,
  and refuses (exit 8) a path that is one of its input files (J8).
- `mr`: `-` reads stdin for `--shapes`, `--slots`, `--keys-file`, `--root-record`, `--seeds-file` and `--seat-lines`
  (§6j J1). They used to open a file named `-` (exit 32), and `--seat-lines -` was read as the text `-`. A file named
  `-` is `./-`. `--seeds-file -` from a pipe is not mode-checked; from a redirected file it is.
  `--passphrase-file <n>=-` reads one line from stdin, as `--passphrase-stdin <n>` does. An empty `--slots` (a file,
  or stdin) is now refused (exit 2) instead of minting a card of slot 0 alone; `--shapes` no longer quotes a word that
  is no block key (it could be a pasted secret).
- `mr-sitting`, mainnet only (E-SIT-63): when a startup memory protection fails (core dumps, dumpable, or the
  RAM lock), or the allocator valve later unlocks memory mid-sitting, the holder must type `ACCEPT MEMORY RISK` before the
  next secret is read; anything else stops (130 for a typed stop, 2 at end of input, ST-HARD-14, or ST-HARD-13 mid-sitting). Test networks warn and go on as
  before. ST-HARD-01's last sentence now names the mr-sitting-stick on an offline computer (it no longer says
  `mr-sitting goes on`).
- `mr-sitting verify` refuses a hand-back that does not cover its plan (ST-V-10, exit 1, E-SIT-64), before any prompt.
- `mr-sitting root` and `child`, mainnet only (E-SIT-69): once the allocator valve unlocks memory mid-run, the holder must type
  `ACCEPT MEMORY RISK` (ST-HARD-13, once per run) before the next secret is read (the draws, the rolls, the root, a passphrase);
  anything else stops with ST-HARD-15 (exit 130; 2 at the end of input), nothing read. `mr root` and `mr child` are unchanged.
- `mr-cli` public API: `common::set_pre_secret_read(fn() -> Result<(), Failure>)`, a hook set once per process that runs first
  in `common::ask_until_empty` and `common::ask_secret`, before the prompt; an `Err` is the ask's result. `mr` sets none.
- `mr-codec` public API: `root::root_master` returns `RootMaster` (it derefs to `bitcoin::bip32::Xpriv`, so calls keep
  compiling) instead of a bare `Xpriv`; its drop zeroes the key and its chain code, and `seeds::erase` now zeroes the
  chain code too. Keep the wrapper and borrow the key. Copies made by dereferencing the wrapper
  are outside its wipe on drop.
- `mr create --shapes FILE` reads FILE once: the re-mint sheet prints the text the card was made from, even when the file changes or is removed while `create` runs (it was read a second time for the sheet).
- A seed-print line that stderr does not take (closed, read-only, full, or a pipe whose reader has gone) now stops the report and adds 32 to the exit code (errata E112).
- md-codec 0.50.0 (was 0.48.7). `create` checks each new card with md-codec's authoring check (Daybreak mr-A): a template over a script resource limit (a `wsh()` script of more than 201 opcodes, which no spend can satisfy) is refused, exit 2, where it was minted before. `--hot-cold-seed`'s help now says the check covers this card only (MR-05). rustix 1.1.6 (RUSTSEC-2026-0486).

## mr [0.1.0-alpha.3] — 2026-12-02

Pre-release; not v0.1.0. Items marked v0.1-blocker in `design/FOLLOWUPS.md`
remain open. Built from master; the facts below come from the merged pull
requests (`git log --first-parent`).

- `mr gui-schema`, a hidden developer verb (spec §19, erratum E109): prints, as one line of JSON, the visible verbs,
  their flags and positionals, for mnemonic-gui's `mr` tab. `mr --help` does not list it. Adding this verb alone changed
  no other verb, flag, text or exit code. The GUI's pin needs an `mr` tag that holds it.
- Exit codes follow the constellation's table (erratum E105): 0 done, every check passed; 1 a check said no; 2 an
  input is invalid; 4 verify the result before trusting it; 8 refused; 16 a correction was applied; 32 a file,
  device or helper failed; a run sums the bits it sets (1 to 63). 64 is a bad command line (nothing ran), 101 an
  internal error, 130 a stop the operator typed and 128+N signal N; these four never combine. This replaces `mr`'s
  0/1/2/5 table, in `mr` and `mr-sitting` alike: a script that tests the old codes needs updating. A closed stdout
  is now caught: a verb that writes to it prints "mr: cannot write the output: Bad file descriptor (os error 9)"
  and exits 32.
- `--seeds-file <file>` (erratum E106) reads the seeds from a private file on every verb that takes `--seeds`
  (create, upgrade, verify, member, address, export), in the prompt's grammar, and leaves stdin to the passphrase
  prompts. It is repeatable up to 16 times and refused beside `--seeds`. A file other users can read or write,
  another user's file, a device, a file larger than 64 KiB or one that is not UTF-8 is refused, named by its place
  among the `--seeds-file` values and never by its path or content.
- `export`, `verify`, `member` and `address` take a seed's passphrase (erratum E107), with
  `--passphrase-stdin <n>` or `--passphrase-file <n>=<path>`. `export` now refuses a seat whose declared
  fingerprint no given seed has, and refuses seats that nothing confirms unless `--accept-unconfirmed-seeds`, as
  `member` and `address` do; before, it could exit 0 with a seed it had not checked. The kit notes and the closing
  checklist no longer tell a holder to leave a seed with a passphrase out, and the commands `mr` prints that type a
  run's seeds carry `--passphrase-stdin <m>` for each seed given one.
- `mr lost-or-stolen` and `mr procedure` no longer echo a value that is not an item or a page name (refugium#1): it
  is named by its position ("`ITEM` value <k> (not echoed) is not an item: …"), so a pasted ms1 string or seed
  words do not come back on stderr.
- md-codec 0.48.7 (was 0.48.5); its 0.48.6 fixed minting a template numbered out of first-occurrence order.
- `mr-codec`'s library API (`mr_codec::api`) gains, for callers such as `mr-gui`; nothing `mr` prints, takes or
  writes changes (`design/SPEC_mr_codec_api_m0_remaining.md`):
  - `api::current` and `api::longest_lead`: `mr current`'s answer per slot as data (`CurrentAnswer`, `SlotAnswer`,
    `SlotResult`), and the longest lead a slot gives with where it comes from (`LongestLead`, `LeadSource`).
  - `api::hand_out`: a member or an address at a tip, with each guardrail refusal typed (`HandOutRefusal`,
    `RefusalKind`) beside `mr`'s text, and on a lock-up window refusal the longest lead to rerun with (`WindowLead`).
  - `api::verify_plate`: one mk1 plate or key record against one card (`PlateVerdict`, `PlateCheck`, `PlateProblem`,
    `SeatTie`, `StubVerdict`). It judges one value; the set is still `api::verify`'s to check.
  - `api::create_typed`'s `TypedOutcome` gains `rows` (each row's hand-out needs and "checked to epoch <c>",
    `typed::RowNeeds`), `check_all_epochs`, and `closing_items` (the closing checklist's lines, each with a
    `typed::ChecklistSource`). The `Io` trait gains `record_handout_refusals`, `wants_row_needs`,
    `record_row_needs` and `record_closing_items`, each with a default body, so an existing `Io` compiles unchanged.
  - `api::MemberForm` is public (`api::hand_out`'s member request names it), and `api::address` and
    `api::member_policy` now also hand their guardrail refusals to the caller's `Io` (`record_handout_refusals`).
    `RowNeeds::needs` is in the kit line's order and `HandOutRun::refusals` in printed order: compare them as sets.
- `mr create` and `mr units` name a preset with `--scheme <name>` (owner-heir, 2of3-heir, 3of5-2heirs, each with
  `-tr`) in place of `--template-preset <name>`, which stays accepted as a hidden alias with the same output; help,
  refusals ("`--scheme`: the presets are …", "create needs a template, or --scheme NAME"), `units`' usage note and the
  kit notes' re-mint note ("`--scheme NAME`") name `--scheme`. The positional template, `--preset none|classic` and
  the `--shapes` keys are unchanged (erratum E108).
- `mr` refuses a `--seeds` ms1 string at share index `s` of threshold 2 … 9 as the secret share: "seed <n>: this is
  the secret share of a K-of-N ms1 set (threshold '<T>', index 's'); it is the secret itself, not a distributed
  share, and `ms combine` does not take it; combine <T> of the set's distributed shares with `ms combine --to ms1 -`
  (…) and give the result". It sent the holder to `ms combine`, which refuses the secret share; the K-of-N share
  refusal now names the runnable `ms combine --to ms1 -` too (bare `ms combine` exits 64) (erratum E104).
- Every `mr create` and `mr upgrade` run's closing checklist prints the card check before its record item: `mr` cannot tell which seat a holder belongs at, so a re-mint is checked with `mr verify MR1_CARD --digest KIT_DIGEST`, the kit notes' digest, never the run's own, and a first run by its role table against the plan; a `--root` run prints the role-table half (erratum E101).
- `mr create --addendum-to` and `--supersedes` also run the two no-override heir tests over every
  shape of each retired card given with `--card`, after the live cards, whether or not its funds
  have been swept: a seed that alone spends a retired card today, or a role holding every seat of
  one, is refused as an heir's, with the same texts (erratum E100).
- `mr lost-or-stolen` prints "EMERGENCY. Whoever holds <what> can spend <shape> <opening> without
  anyone else: … Sweep <shape> now, before it opens to them." when the thief's keys can spend a
  shape at any later height or time, however far away; it printed "Not an emergency today. …
  until <until> (<shape>)." Every EMERGENCY verdict line is now followed by a line of its own,
  "If you do not sweep today, write in your journal why, and when you will." (erratum E103).
- `mr export` prints a `--next` member target the row check refuses on an addendum with shape 0's keys at the
  card seats its mapping names; it put card seat j's key at shape 0's `@j` (another seed's key in the printed
  descriptors), or refused for want of a parent seat the addendum does not use.
- A time lock equal to `--time` is not reached: Core's `IsFinalTx` (BIP 113) cannot mine it in the next block. A
  height lock at or below `--height` is reached, as before; a time lock now only below `--time`. `member
  --for-spend`, the openings, the refuges' `<when>`, `lost-or-stolen`'s e_s and the typed plan's `reached` read
  it so: a holder was told "open now" one block early. The opening of the thief's keys still counts it reached, so the
  `lost-or-stolen` verdict stays urgent at that boundary. No flag, text or exit code changes (erratum E102).
- `mr create --root-record` checks a root-made seat of an excluded letter (a co-signer's or executor's letter, or a
  letter no role lists) against the hand-back's record, as any other seat: a key the root's child does not derive is
  refused with the existing ST-RR-06 refusal, exit 1, and no card. It minted the card at exit 0, its kits saying the
  root made that seat. A `--seeds` seed's letter stays left out: the `--seeds` checks hold its key to the seed.
- `mr create` prints "seed <L> is in two kits: each copy is a theft target" for every seed two or more roles list, once per
  seed, with `B` and `B#<fp>` on an unshared letter read as one seed (spec §5c); it missed a seed one role lists
  bare and another by its fingerprint. The kit notes' extra-plate verify line leaves out the plate's own seed however
  the list spells it, and a role that lists one seed twice (`B,B#<fp>`) is refused: "`<item>` is listed twice".
- mr-codec: `api::record_plates` refuses a record that satisfies no seat at its path (spec §4), and a record bound
  `@i=` to a seat it does not satisfy or that the card does not have (code 1, no plate for any key); it minted a
  plate with the record's own fingerprint. No `mr` text changes.
- `mr-sitting` (no changelog of its own; listed here) gains `kit-write --kit FILE` (writes the kit payload plan
  mr-gui saved to the SeedHammer), `kit-wipe` (overwrites the SeedHammer's kit payload with random bytes) and
  `erase-sealed` (erases a sitting's sealed payload); each needs the SeedHammer in BOOTSEL mode and picotool on
  `PATH`. The sitting gains a Steel plates step that runs picotool, `practice` serves the SeedHammer emulator page
  (README "Install / update"), and `glossary` gains a 22nd entry, `bootsel`. Ctrl-C, SIGTERM or SIGHUP during the
  three kit commands no longer leaves `refugium-device-<pid>.bin` behind; a signal before picotool's first device
  step stops the command with the new text ST-KIT-14, exit 1.

## mr [0.1.0-alpha.2] — 2026-11-22

Pre-release; not v0.1.0. Items marked v0.1-blocker in `design/FOLLOWUPS.md`
remain open. Built from master; the facts below come from the merged pull
requests (`git log --first-parent`).

- `mr create --addendum-to` and `--supersedes` run the two no-override heir tests ("would hold every seat", "spends today") over every shape of each live card given, each read through its own card's seat letters; a room successor refuses an heir that lists the parent of a hot child that fills no seat (errata E96, E97).
- `mr upgrade` prints "seat <i>: the md1 declares fingerprint <c> here and nothing in this run checks its key: its holder's check below is the only check" above the "typed, not checked against a seed" line of a keyed seat whose fingerprint nothing checks; the two refusals of the holder's check (`mr verify <card> --seeds -`, `mr verify --seat-lines`) name a wrong card as a cause (erratum E98).
- `mr create --root`'s report counts the hot seat as made by the root that made its parent: "root <n>'s children alone spend shape <k> at once" (erratum E99).
- An ms1 refusal names `ms repair --ms1 -`, which runs as printed, and says how to end the input (Enter, then ctrl+d; ctrl+z then Enter on Windows); it named `ms repair --ms1`, which exits 64.

## mr [0.1.0-alpha.1] — 2026-11-04

Pre-release; not v0.1.0. Items marked v0.1-blocker in `design/FOLLOWUPS.md`
remain open. Built from master; the facts below come from the merged pull
requests (`git log --first-parent`).

- One mr1 card per seed set, with shapes and root mode (fold I build, #75; build readings of spec PR 76, #83).
- Batch 1: address shape summary, shape-0 sweep notices, compromised later shape (#86).
- Fold J: addendum and successor cards (J1, #95), changes after the first card (J2, #98), loss and theft (J3, #100).
- `mr-codec` public API build (#104).
- Tip warning names its unit (days) (#108).
- Batch 2: twelve printed-command and wrong-data fixes (#117).
- W-14 stage 1: derivation and record grammar (#114).
- W-14 stage 2: roles, refuges and timelocks (#123), with typed create results exposed (#124).
- FIXED epochs preserved in spending and rollover advice (#127); the FIXED destination names the shape (#131).
- Batch 3: one Critical and five Important fixes (#122).
- Gift excision (W23) (#140).
- `mr --version` prints the commit it was built from.
