# mnemonic-refugium

> [!CAUTION]
> **Do not use this software. You can lose all your bitcoin.**
>
> This is unfinished alpha software that makes seeds and backup cards. It has not been audited, it has known, unfixed defects, some of them in how it
> handles secrets, and more that nobody has found yet. File and card formats change without notice, and a backup made today may be
> unreadable tomorrow. There is no support and no promise that anything works.
>
> - Never enter a real seed phrase, private key or passphrase.
> - Never keep real bitcoin on a seed it made, and never rely on a card it wrote.
> - Test seeds on signet or testnet only.
>
> The source is public so that it can be read, not so that it can be used. If you are looking for a wallet or a backup tool, please
> choose another one.

> **Not version 1 yet.** This software has not reached v1 and has not been
> formally released. Every version published so far is an early build, including
> those that GitHub or this page calls a release. Backward compatibility is not
> guaranteed: a later build may change commands, file formats and card formats,
> and may not read what an earlier one made. Nor is it guaranteed that the
> software and its downloads stay available.

Refugium: epoch-based deep cold storage wallet sets, and the `mr1` backup card
that lets one set of SeedHammer plates back up every wallet in a set.

Status: pre-release 0.1.0-alpha.10; not v0.1.0. The design is
`design/SPEC_refugium_mr1.md`; `design/IDEA_refugium.md` is the
original idea (F-682, copied from mnemonic-engrave). Plans, follow-ups and
review reports that comments name are not published.

Known open bugs are listed in [docs/OPEN_BUGS.md](docs/OPEN_BUGS.md). Bugs that touch security and are not fixed yet are left out of that list.

The Rust workspace has three crates:

- `crates/mr-codec`: the reference library (no CLI dependencies).
- `crates/mr-cli`: the `mr` binary, the verbs of spec §7.
- `crates/mr-sitting`: the `mr-sitting` binary (Linux only), the program
  that makes the seeds of a plan on the offline computer, checks plates
  and writes the SeedHammer's kit payload (`design/SPEC_mr_sitting.md`).
  Its manual chapter is the toolkit's
  [`mr-sitting`](https://github.com/bg002h/mnemonic-toolkit/blob/master/docs/manual/src/40-cli-reference/46-mr-sitting.md).

`mr` keeps its Refugium verbs. Only `repair` moves: the toolkit's `mnemonic repair` is planned to accept `mr1`, and `mr repair` is planned for removal. Until then, repair an `mr1` string with `mr repair <mr1 strings>`. Full table, for the other formats too: [Which tool owns which verb](https://github.com/bg002h/mnemonic-toolkit/blob/master/docs/manual/src/50-comparing/51-format-decision.md#which-tool-owns-which-verb).

For developers and new agents, start with [AGENTS.md](AGENTS.md) and the
[Refugium architecture guide](docs/architecture/README.md). It gives an overview of
the CLI, the shared codec and the separate refugium-wallet GUI workspace: ownership,
dependencies, invariants and where to change what.

md-codec comes from git at a pinned rev, and `vendor/` holds every dependency
for offline builds; `ci/repro/vendor-freshness.sh` checks it.

## Install / update

These notes are for people who work on the code. The caution at the top holds
for everything below: test seeds on signet or testnet only, never a real seed
and never real bitcoin.

Install `mr`, or update it (`--force` replaces the installed copy; the fetch
goes through `git`). It needs Rust 1.85 or later. `--tag` names the release;
without it you get the head of master, which is work in progress:

```
cargo install --git https://github.com/bg002h/mnemonic-refugium --tag mr-cli-v0.1.0-alpha.10 --locked --force --config net.git-fetch-with-cli=true mr-cli
```

Make key plates with `mk` 0.24.0 or later: the `mk encode` lines that `mr`
prints need it.

The desktop app `mr-gui` lives in `bg002h/refugium-wallet` and needs Rust
1.92 or later (`cargo install` does not read that repository's
`rust-toolchain.toml`) and Slint's system libraries:

```
cargo install --git https://github.com/bg002h/refugium-wallet --locked --force --config net.git-fetch-with-cli=true mr-gui
```

`mr-sitting`, the sitting program (Linux only), installs the same way: `cargo
install --git https://github.com/bg002h/mnemonic-refugium --tag
mr-cli-v0.1.0-alpha.10 --locked --force --config net.git-fetch-with-cli=true
mr-sitting`. Its `sit` command starts a second program,
`mr-finalize-sitting`, which must lie in the same folder and which this
repository does not build: it is part of `bg002h/refugium-wallet`. Without it
`sit` stops before it makes a seed; the other commands of `mr-sitting` do not
need it. The steel plates step and the
`kit-write`, `kit-wipe` and `erase-sealed` commands run picotool 2.0 or later,
found on `PATH`, and your user must be able to open the RP2350 in BOOTSEL mode
(a udev rule). The stick image will ship both; until then, install picotool
yourself and check it with `picotool version`.

On a seed reveal screen, press **Q** to open its private paper backup. The
first QR is CompactSeedQR (raw BIP39 entropy). **F** switches to a QR of the
exact ms1 text. **T** shows the ms1 text and **D** shows the English words.
A screenshot of either seed QR is a copy of the seed. Keep it offline and
private. Record the seed's title and keep any required passphrase separately.

At the first seed backup, press **S** for the seed series. Type **camera**
and select a Linux MJPEG or YUYV camera. A live grayscale preview shows the
whole frame. Leave a white margin around each QR code. Press **Enter** to
verify the displayed frame at full resolution or **Esc** to return to the
series. If a seed is still pending after a check, the preview reopens with
earlier matches retained. The final result also warns if an earlier sheet
contained a foreign seed or an unrecognized QR code. Esc works during camera
warm-up and while waiting for a frame. Camera images stay in memory and leave
no file. The mr-sitting-stick has no camera support (its kernel has no video
capture drivers), so there **camera** finds no camera. Or type **photo** and
enter the path to a JPEG or PNG of the sheet on disk or on a mounted USB drive
(up to 25 megapixels and 32 MiB). A photo of the sheet is a copy of every seed
on it: anyone who has it can restore those seeds. Import leaves the photo
where it was, so delete it after the check from the phone or camera that
took it, from that phone's recently deleted album and cloud photo backup,
from the drive and from any computer that copied it. The helper matches
every readable ms1 and CompactSeedQR against this sitting, asks for each
applicable passphrase and lists the seeds still pending. A printed seed
shown in both formats counts once. Building camera support requires Linux
V4L2 headers and a C compiler.

### One creator photo

The creator's recovery sheet comes at the end of a sitting, after the wallet card is made. It includes the root, each holder’s seed records, and the wallet’s public recovery records. Capture all codes and their white borders in one frame. A copy of this photo gives its holder every photographed seed. Type seed passphrases separately.

Use the helper’s photo or camera check on that same frame. With a keyboard QR scanner, press **S** on the creator screen. Scan each QR from the photo or printout into the multiline input in any order. Each Enter adds a line. Press **Ctrl-D** when finished. A partial batch stays open for missing scans. Use the arrow keys to select a line and **Ctrl-K** to remove a mis-scan. Scanned contents are hidden. Seed passphrases are entered after submission. For individual seed series, type **batch** to use the same input. Successful readback sends a public receipt to the desktop. Each holder’s screen is optional. To read one holder’s own sheet later, add `--holder` to the recovery command below. It checks the material on that holder’s sheet and can export its public records. Other kits may be required to recover the wallet. A paper or steel copy held somewhere else still needs its own check.

To recover on a fresh offline Linux computer, run:

```sh
mr-sitting restore-sheet --network signet --photo creator.png --public-out wallet-kit.txt
```

Use `--scan` in place of `--photo creator.png` to recover from scanned text records. Choose the original network. Import the resulting file in the desktop wallet under **Restore → Scan or import public kit → Import kit file**. To view the recovered seed words on the offline terminal, add `--show-seeds`. Keep the private photo on the offline side. A sitting that uses only an external public key record also requires the original signer’s private backup.

After minting, open a public kit with `mr-sitting kit-view --kit FILE`: a public kit file (in the desktop wallet: **Restore**, open the saved wallet, **Get public records from this wallet**, **View records**, **Export kit file**; or the file that `restore-sheet --public-out` writes), or a kit payload plan that an earlier desktop wallet saved.
A kit whose key plates are for mainnet is shown as a mainnet wallet. For any
other kit give the network the wallet was made for, for example
`--network signet`: test keys do not say which test network they are for, and
`mr-sitting` asks rather than assume one. **[** and **]** move between records. Copy every part of a
card in order. **T** shows its exact record and **D** reads the public key or
wallet policy from the whole card.

In either viewer, **C** shows one module at a time. Start at row 1, column 1
inside a four-module white border. **N** advances one cell, **P** goes back,
**Q** shows the full QR, and **Esc** closes the viewer.

`mr-sitting practice` serves the SeedHammer emulator from
`/usr/share/mr-sitting/emulator/`: the files `index.html`, `wasm_exec.js` and
`emu.wasm` that the seedhammer fork's `cmd/emu/build.sh` builds, readable by
your user. The stick image does not include the emulator. For practice on
a separate development machine, copy the files there, for example `sudo install -D -m 0644 -t
/usr/share/mr-sitting/emulator/ index.html wasm_exec.js emu.wasm`. Without
them, practice warns and lets you cut no steel plate.

`mr --version` names the commit it was built from. For `mr 0.1.0-alpha.10`,
compare the eight characters in parentheses with the first eight characters
of the commit of the tag you installed (`git ls-remote https://github.com/bg002h/mnemonic-refugium
'mr-cli-v0.1.0-alpha.10^{}'`). `-dirty` after the hash means a tracked file
differed from that commit (for `mr`, as of the last change to the workspace
manifest, `Cargo.lock` or the three crates' sources or manifests; a `cargo
install --git` build is always clean);
`(unknown)` means the build could not read a git checkout of the repository
(none there, no `git`, or git refused it). `mr-sitting --version` prints the
same stamp as `mr`. `mr-gui --version` prints the same
stamp, but its `-dirty` is as of the last commit or checkout only, and its
reproducible Nix builds have no git checkout, so they print `(unknown)`.

Do not run `mr-sitting` on mainnet (see the caution at the top). For readers of the code: on mainnet, if it cannot apply all its startup memory protections (or loses its RAM lock mid-sitting), it asks for the typed words `ACCEPT MEMORY RISK` before it reads the next secret. Typing them does not make the run safe. On a test network the warning is shown and the run goes on.
