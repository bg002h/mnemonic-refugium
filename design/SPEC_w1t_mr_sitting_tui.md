# SPEC W1T: the `mr-sitting` TUI, practice mode and the wider closing check (delta over W1)

Erratum 2026-12-13 (minimal owner+heir, draft): for an approval with `preset owner-heir` the TUI's order and texts are refugium-wallet `design/SPEC_minimal_owner_heir.md` §3.2 (`SPEC_mr_sitting.md` E-SIT-73 … E-SIT-78 and E-SIT-82); the tip check (E-SIT-79) and the stop question (E-SIT-80) change for every policy; §T15's other texts stand.

Status: spec draft 3, 2026-11-18 (fold 1: STOP-T1 … STOP-T3 as Brian ruled them, §T20, and the author's I-1,
§T19.4; fold 2: T2b; fold r1: review r1's C-1 and I-1 … I-13, `design/agent-reports/review-w1t-spec-r1.md`; fold r2: review r2's I-1 … I-5, `design/agent-reports/review-w1t-spec-r2.md`; fold r3: review r3's I-1 … I-3, `design/agent-reports/review-w1t-spec-r3.md`; fold walk: the W1T wording walk's Q1 … Q14 and W1b's texts 3, 4 and M-3, `design/agent-reports/fold-w1t-walk.md`, which left STOP-T4 and STOP-T5 open; fold STOPs: STOP-T4 and STOP-T5 as Brian ruled them 2026-11-18, STOP-T5 after the coordinator's Coldcard fact-check, with STOP-T6 and STOP-T7 opened; fold T6/T7/BYO: STOP-T6 and STOP-T7 as Brian ruled them 2026-11-18, STOP-T6 by the plates architect's round 2 with its rulings (P1-P8, STOP-R2-1 … STOP-R2-3, the KDF), and the bring-your-own-seed warning with Brian's addendum, with STOP-T8 opened; fold T8/digest: STOP-T8 as Brian ruled it 2026-11-18 (option A), and Titles Q3 (mr prints the Payload Digest) and Q1's W6 dependency (the title on steel is W6 firmware's, provisional)). Author: Claude Opus 5.5 (claude-opus-5-5). Branch `design/w1t-tui-spec`,
base `build/w1-sitting` c4778669f (W1's head under final review; W1 merges first, then this branch merges
master). Normative for the W1T build. Sonnet-proof: every text a holder sees is in §T15 by id, every refusal
has its exit code, every TRACE row (§T16) has its expected output. Machine gate: `scripts/spec-gate-w1t.sh`
(what it checks: its header; what it does not: §T21).

**This is a delta.** `design/SPEC_mr_sitting.md` (W1, "the base") stays normative wherever this spec does not
replace it. A base section, text or row this spec changes is named at the place, with the ruling that changes
it. Base texts keep their ids; a base text this spec rewrites keeps its id and its new text is in §T15
("replaces the base text"); a base text this spec withdraws is listed in §T15.2.

Sources and how they are cited. Durable cites are `FILE@COMMIT:Lnnnn[-mmmm]`; a cite prefixed `rw:` is in
the refugium-wallet repository. "Base" = `design/SPEC_mr_sitting.md@c4778669f`. "W2" =
`rw:design/SPEC_w2_mr_gui_sitting.md@2fede9e` (rw branch `feat/w2-phase-a`). "mr spec" =
`design/SPEC_refugium_mr1.md@c4778669f`. Rulings "R1" … "R12" are the coordinator's
`status/brainstorm-mr-sitting-tui-2026-11-18.md`, items 1-12 (every quote there is Brian's; R12 was given
during this spec's authoring: "We also need to test. That a password entered differently each time is
rejected as not matching."). Walk rows "walk <n>" are the coordinator's `status/walk-mr-sitting-w1-2026-11-18.md`. Walk rulings "W1T Q<n>" are
the coordinator's `status/w1t-wording-walk.md` (Brian's rulings of 2026-11-18 on this spec's texts, Q1 … Q14; every
quote there is Brian's). "W1b" is the memory-lock change (lock scope B) the coordinator's
`agent-reports/architect-w1b-memlock.md` specifies (its spec texts 3 and 4, its finding M-3).
"Plates r1" and "plates r2" are the coordinator's `agent-reports/architect-plates-encryption.md` and
`agent-reports/architect-plates-encryption-r2.md` (r2 wins where they differ); "BYO" is the coordinator's
`agent-reports/architect-byo-seed-warning.md` (its Deliverable 2, mr-sitting). Their rulings (Brian 2026-11-18: STOP-T6,
STOP-T7, P1-P8, STOP-R2-1 … STOP-R2-3, the KDF count, STOP-B1 … STOP-B3, the bring-your-own-seed warning and its addendum)
are the coordinator's `status/w1t-wording-walk.md`, from "Ruling 2026-11-18 (Brian, typed): bring-your-own-seed warning".
"Titles" is the coordinator's `agent-reports/architect-sysw-payload-titles.md` (the SeedHammer plate titles); its
rulings "Titles Q1" … "Titles Q4" and STOP-T8's (Brian 2026-11-18) are in the same `status/w1t-wording-walk.md`, from
"SeedHammer plate titles Q1-Q4".
Printed texts are ids ST-… (§T15; base ids in base §15); TRACE rows are `ms_w1t_…` names (§T16); STOPs are
STOP-T1 … (§T20).

---

## T1. Rulings against the base (one line each)

- **R1** (full-screen TUI, step list, back/forward, confirmed going back past an event, confirmed quit; the
  confirmation comes only when an answer changes, and nothing goes back while the hand-back waits for the wallet
  check's result, STOP-T3 and W1T Q11, Q14 as ruled; STOP-T2's lock after a pass is reversed, §T19.5): contradicts base §3.7 (a one-way screen sequence; "Ctrl-C in the TUI is the stop of §3.5"; ST-UI-03;
  "From ST-HB-W1 … to ST-END-01 is one screen"); §T3-§T9 replace base §3.7's TUI paragraphs (line mode
  stays as base §3.7 says, §T14). Base §2.1's "no TUI crate" stands (§T2).
- **R2** (the closing check is one waiting screen that goes on by itself, with a Skip that names its cost):
  contradicts base §8.7 (`ready` / `later` typed) and ST-CL-01; replaced by §T10.3 and ST-W-01 … ST-W-03.
- **R3** ("card" is jargon; first mention per screen "the wallet card (its mr1 strings)"; `card` in the
  glossary): contradicts base ST-CL-01, ST-CL-02, ST-END-02, ST-END-04 (bare "the card"); every rewritten text
  in §T15 follows it, and the glossary has `card` (§T13).
- **R4** (the waiting screen's "why" is generic; draft text; no "secure memory" wording): contradicts base
  ST-CL-01 (phone-wallet only); ST-W-01 is the draft, and ST-W-01b the draft with STOP-T1's ruled clause.
- **R5** (every seed made or read is checked against its seat on the card, passphrased seeds included, for
  every plan): contradicts base §7.1 (I8 only for a `hot` plan; seeds = seed L and the hot holder's
  passphrase-free seeds), §8.1 step 8, §8.7, §3.1 (closing flags only with `hot`), ST-START-08, ST-START-09;
  replaced by §T10; the mr-codec erratum of §T19.4 lets the check prove a passphrased seed's seats.
- **R6** (drop the phone wallet seed's word 1 from the hand-back): contradicts base §5 (`hot <L> <12|24> <i>
  <word 1>`, Base:L409, L424-425), base §12.2 (Base:L776, the hot child's letter "from its word 1"), mr spec
  §5c's `--hot-record … =<word>` form (mr spec:L19308-19312), W2's `hot_record` (W2:L486); replaced by §T11.1
  and §T19.1.
- **R7** (practice mode, signet only, PRACTICE banner, pre-filled answers, `practice yes`, a library): no base
  text; new §T12, plus I2's `practice` line (§T11.2) and W2 errata (§T19.3).
- **R8** (fixed practice entropy from a published value; the same path is the end-to-end test): no base text;
  §T12.3, row `ms_w1t_practice_e2e`.
- **R9** (the practice file decides each seed's passphrase yes/no; the TUI may change it, the banner then says
  so; a generated library covering every key kind x yes/no and interacting pairs, with a completeness test):
  no base text; §T12.2, §T12.6, §T12.7.
- **R10** (mr-gui writes `handback-sha256` into I8; mr-sitting refuses a wrong file): contradicts base §7.1's
  grammar; §T10.1, ST-CI-06.
- **R11** (practice commentary footer): no base text; §T12.5, ST-PF-….
- **R12** (practice cases that type a passphrase differently the second time, and one with a wrong passphrase
  at the plate check): no base text (ST-PP-04 and ST-PL-08 are base texts, unchanged); §T12.6, §T12.7.
- **walk 17, walk 18** (closing and end screens unclear, jargon): base ST-CL-02, ST-END-01 … ST-END-04
  rewritten (§T15.1).
- **FOLLOWUPS `w1-walk-hard-tui`**: base §3.7 ("Texts printed before §3.3 step 7 … print as line mode prints
  them, before the TUI starts") as it applies to ST-HARD-01 is replaced by §T9.1.
- **FOLLOWUPS `w1-walk-glossary`**: new verb `glossary` and the TUI overlay (§T13).
- **W1T walk, Q1 … Q14** (this spec's own texts, walked with Brian): the explanation moves to the `Hand-back` screen
  and shows before the hand-back is written, whose Enter writes it (Q1, Q3; §T9.3); `Hand-back` and `Wallet check`
  are one continuous screen (Q4); Skip only while no wallet file is found, then an Enter to verify (Q5 … Q7; R2's
  "goes on by itself" now ends at that Enter, §T10.3); a short loud failure, the failed I8 renamed `.failed` (Q8,
  Q9); a short success screen with a record seat's holder's own check (Q10, Q12); going back blocked only while the
  hand-back waits for a result, and allowed after a pass (Q11, Q11b, Q14; reverses STOP-T2/T2b's lock, §T19.5);
  ST-Q-02 stays short (Q13). The W2 items the walk names are §T19.3's items 7 … 11.

## T2. Library choice and secret screen buffers (technical, decided)

**Decision: keep `crates/mr-sitting/src/tui.rs` (libc termios and ANSI sequences) and extend it; no TUI crate.**
Reasons, each checked on 2026-11-18:

1. The repo's toolchain is Rust 1.85.0 (`rust-toolchain.toml`). ratatui 0.30.x declares `rust-version` 1.86.0
   (0.30.0, 2025-12-26) and 1.88.0 (0.30.1, 0.30.2): it does not build here.
2. ratatui 0.29.0 (2024-10-21, `rust-version` 1.74.0) builds on 1.85, but depends on `lru ^0.12`, which
   RUSTSEC-2026-0002 (2026-01-07, "`IterMut` violates Stacked Borrows", patched `>= 0.16.3`) marks unsound
   (`cargo tree` resolves `lru v0.12.5`), and adds 26 crates that `Cargo.lock` does not hold today with
   `default-features = false` (32 with its default crossterm backend; `cargo tree -e normal` of a probe crate,
   2026-11-18), proc-macro crates among them (`darling`, `strum_macros`, `instability`), each then under
   `ci/repro/vendor-freshness.sh`'s provenance checks.
3. crossterm (ratatui's usual backend) reads input into its own buffers, which no code here can wipe; the
   typed draws, words and passphrases must go straight from `read(2)` into `Zeroizing` buffers, as tui.rs
   does today.
4. What the TUI needs (a fixed layout, word wrapping of ASCII texts, a list, overlays, a key parser) is small;
   the renderer is a pure function from a screen model to a frame (§T3.4), so the tests read frames without a
   pty, as a ratatui `TestBackend` would have let them.

**Secret screen buffers (secret-handling: specified here; such defects never gate, ruling 2026-08-27).**
(a) A frame is one `Zeroizing<String>`, built for each redraw and dropped after it is written; no earlier
frame is kept (every redraw writes the whole screen, §T3.4). (b) A screen's body lines that hold words, an
ms1 string, draws or a typed plate are `Zeroizing<String>` and are dropped when the screen is left. (c) The
input line is a `Zeroizing<Vec<u8>>`, cleared (zeroed) when its answer is taken. (d) Frames are written to
fd 2 with `write(2)` from the frame's own bytes (no `std::io::BufWriter`, `LineWriter` or `Stderr` lock
buffer holds a copy). (e) The key reader reads with `read(2)` into a `Zeroizing<[u8; 64]>`. (f) Leaving a
secret screen redraws the whole terminal (`ESC[H ESC[2J` first); every exit path writes base §3.7's restore
sequence, `ESC[3J` included. What the terminal emulator and the kernel's tty buffer keep is outside the
program's reach; nothing here claims otherwise.

## T3. Screen layout (TUI)

### T3.1 When the TUI runs

As base §3.7: `sit` and `practice` (§T12) run the TUI when stdin and stderr are both terminals, else line mode.
`verify` keeps base §3.7's screens exactly (no step list, no footer; mr#270 draws them in the shared frame, §T19.9 item L); `root`, `child` and `glossary` never
open the TUI. Raw mode is base §3.7's plus `IXON` off (so Ctrl-Q reaches the program).

### T3.2 Size

The terminal size is read with `ioctl(TIOCGWINSZ)` before each redraw. Below 80 columns or 24 rows the
whole screen is ST-T-02 alone, at row 1, wrapped to the width; every key but Ctrl-Q and Ctrl-C is ignored
(those open the quit question, §T8, which is then drawn alone the same way). At 80 x 24 or more the layout
below is drawn. A size change is seen at the next key or within 500 ms (§T10.3's poll), and the screen is
redrawn.

### T3.3 Regions, for a terminal of W columns and H rows (W >= 80, H >= 24)

> **Erratum E-W1T-9** (mr#270, §T19.9): the build replaced items 1 to 4 and 6 below, the banner, the two titled panes, the
> step list pane, the borders and the footer's bottom edge, with the layout of §T19.9 item L (a header row, a rule, a rail, one
> body area, a rule, the key line); the step list is the same list drawn in the rail's place after Esc. Items 5 (the body's
> text, its width and scrolling) and 7 (overlays) stand, with the geometry of §T19.9 item L. The text of items 1 to 4 and 6 is
> history (the gate's check 12 still reads its row counts).

1. **Banner**, row 1: ST-T-01 (practice: ST-PR-01 or ST-PR-02, §T12.4), in reverse video (`ESC[7m` …
   `ESC[0m`), padded with spaces to W, cut at W; the practice banner (the text starts `PRACTICE`) is also red and bold
   with colour on (§T3.5, the practice badge).
2. **Panes** (restyle, Brian 2026-11-20, §T3.5), row 2 and the rows down to the bottom edge: two titled boxes side by
   side, drawn with the frame characters of §T3.5. The left box is columns 1-26, the right box columns 27-W
   (54 wide at W = 80); each has a top edge on row 2 (corner, ` <title> `, the edge character to the other corner)
   and a bottom edge on row H-F (F, item 6). The left title is ST-T-06 (`Steps`); the right title is the label of
   the current step (the list's row with the current mark, §T5.1; no title when none). There is no rule row.
3. **Step list**, inside the left box: rows 3 to H-F-1 (F the footer's rows, below; so rows 3-22 at 80 x 24 without the
   practice footer, 20 rows), columns 2-25: one row
   per step and sub-step of §T5.1, each `<mark> <label>` (sub-steps indented by two more spaces), cut at 24
   columns (ST-T-06 is the box's title, not a row). When the list is taller than its rows, it scrolls so that the
   current step (or, in the list's focus, the chosen one) is on screen.
   While the list has the focus, the chosen row is drawn in reverse video (`ESC[7m` … `ESC[0m`), padded with
   spaces to 24 columns; without the focus no row is (build readings 2, ruled by the architect 2026-11-19).
4. **Borders**, columns 1, 26, 27 and W of rows 3 to H-F-1: the frame's vertical character; the left box's right
   border and the right box's left border are side by side (columns 26 and 27). There is no divider.
5. **Body**, inside the right box: rows 3 to H-F-1, columns 28 to W-1 (one padding column each side, §T3.5 r2 R1, so
   the text is columns 29 to W-2): the screen's texts (§T9), each wrapped to
   W-30 columns at
   spaces (a word longer than the width is cut into pieces of the width), then the input line. Lines the base
   lays out (the words in four columns, the ms1 groups, ST-D-02) are not re-wrapped; at W = 80 they fit the 50
   columns (the four words 50, an ms1 line of 10 groups 49, ST-D-02 at most 49; the gate computes them). ST-PL-17's
   lines (up to 66 columns: `word 24: <11 bits> from rolls 125 (2nd bit)-127 and the checksum`) are wrapped as body
   text, each continuation line indented 4 spaces. Nothing else is drawn on rows 3 to H-F-1 (besides an overlay, item 7). When the body is taller than its rows it shows the rows that hold
   the input line (the last rows), and PgUp/PgDn move it by its height less one row.
   PgUp and PgDn stop at the body's first and last rows. A screen opens at its last rows, and shows them again
   after a key that changes its input line or its texts and after a size change; a redraw that changes neither
   (the 500 ms poll) keeps the rows shown (build readings 2, ruled by the architect 2026-11-19).
6. **Footer**, the last F rows: row H is the key line (§T4); row H-F is the boxes' bottom edge; in practice mode the
   practice footer (ST-PF-…, §T12.5) is wrapped to W columns on the rows between them, at most 5 rows (the bottom
   edge is its rule); F = 1 without the practice footer, else its rows + 1. A practice footer longer than 5 rows
   is a build defect (row `ms_w1t_practice_footer_texts` holds every footer to 5 rows at W = 80).
7. **Overlays** (the quit question, the change confirmation of §T7.3, the glossary, ST-T-13 of §T5.3): a box drawn
   over the right box's inside, cleared first (every cell of the box written), centred in it (the gaps above and
   below differ by at most one row, the columns left and right by at most one); the panes, banner and footer stay; the
   key line (row H) shows the overlay's own keys (§T4). The box is W-32 columns wide at most 64 (48 at W = 80)
   and has a top edge with its title (`Quit?`, `Change`, `Glossary`, `Locked`), one space of padding inside each side,
   the texts wrapped to its width less 4 (item 5's rule, 44 at W = 80), then one key row inside the box (the overlay's keys:
   ST-T-09, ST-BK-06b's keys, ST-T-10, or `any key: close` for ST-T-13; the scroll hint ST-T-05 is on row H only),
   then the bottom edge. Its height is its text rows + 3, at most the pane's height (20 at 80 x 24, so 17 text rows).
   An overlay taller than that opens at its
   first row; Up, Down, PgUp and PgDn scroll it as they scroll the glossary (§T4; a page is its text height less one
   row), and its key line, the glossary's ST-T-10 aside, is followed by ST-T-05; its other keys are as §T4 says
   (build readings 2, ruled by the architect 2026-11-19). The input line's cursor is hidden while an overlay shows.

### T3.4 Drawing

Each redraw writes `ESC[H ESC[2J`, then every row of the frame with `ESC[<row>;1H` before it (an overlay box's
rows, drawn last over the panes, with `ESC[<row>;<column>H`), then puts the
cursor at the end of the input line (`ESC[?25h`) or hides it (`ESC[?25l`) when the screen has no input line or an
overlay shows.
No row is written in part (no diffing). The frame is built by `tui::frame(model, w, h) -> Zeroizing<String>`, a
pure function the rows of §T16 test; the model carries the look of §T3.5.

### T3.5 Frame characters, colour and the look (restyle, Brian 2026-11-20)

Decisions of 2026-11-20 (Brian walked bitcoin_tax's TUI live, called it "much nicer", and said "Yes" to adopting the
recon's items 1-4, `agent-reports/recon-tui-layout-bitcoin-tax.md`; the coordinator decided D1-D6 as obvious and told
Brian; the build's own choices are marked "build"):

- **D1 frame characters.** The panes' and boxes' edges are drawn with the box-drawing characters `┌ ┐ └ ┘ ─ │` only
  in the frame; every text stays ASCII (T2 point 4 stands). When the locale is not UTF-8 the same frame is drawn with
  `+` (corners), `-` and `|`. The locale is the first of `LC_ALL`, `LC_CTYPE`, `LANG` that is set and not empty; it is
  UTF-8 when its value, lower-cased, contains `utf-8` or `utf8`; none set: not UTF-8 (mr-gui's launcher may pass
  none). (build: the order and the empty rule are the usual POSIX ones.)
- **D2 colour.** The palette is bitcoin_tax's: the chosen list row yellow bold (with the reverse video of item 3
  kept: `ESC[7m` then `ESC[1;33m`); the current step's row (not chosen) yellow bold (`ESC[1;33m`); done rows (mark
  `+`) dim (`ESC[2m`); rows marked `!` or `=` red (`ESC[31m`); the focused pane's border cyan (`ESC[36m`: the list
  box while the list has the focus, else the body box; the other box's border has no colour); the practice footer
  yellow (`ESC[33m`); an overlay box's border yellow bold (`ESC[1;33m`), red bold (`ESC[1;31m`) for the quit
  question and ST-T-13; its key row cyan bold. Each colour is followed by `ESC[0m` after its text. With `NO_COLOR` set
  and not empty, or `TERM` equal to `dumb`, the frame has no colour sequence at all: only the reverse video the layout
  rows state (banner, chosen row, ST-END-05) remains. Colour never carries a meaning alone: every coloured row keeps
  its mark or text.
- **D3 key line and practice badge.** On row H each key (the words before `: ` of a two-space-separated part, at most
  three words) is cyan bold (`ESC[1;36m` … `ESC[0m`), the rest plain; a part with a longer lead (a message such as
  ST-T-07) is not styled. The visible text is the key line as §T4 and §T15 give it, unchanged. The practice badge is the
  red bold reverse banner of item 1 (the banner's text already starts `PRACTICE`; no new text).
- **D4 overlay boxes**: item 7. Titles, and the key text `any key: close` of ST-T-13's box, are new texts (build; they
  are listed in the build report for the wording review).
- **D5 not adopted**: recon item 5 (the marks of §T5.1 stay), item 6 (no progress row), tabs, tables. The restyle covers
  every TUI screen; `verify` keeps base §3.7's screens (§T3.1) and has no panes.
- **D6 limits unchanged**: 80 x 24 minimum, no new dependency, the frame one `Zeroizing<String>` (T2); the body's rows
  are copied into the frame by character (the restyle makes no new plain copy of a body line; the wrap rows are
  `Zeroizing` as before).

**Round 2: the right pane's layout (2026-11-20 r2; Brian: "the text in the right pane needs much better layout. More
white space and better formatting. Maybe highlight something for selecting entries like 1 dice 2 coin etc").** The
coordinator decided R1-R4 as obvious; the build decided the rest, listed here (layout only, no text is reworded):

- **R1 white space.** One padding column each side inside the right pane (text columns 29 to W-2, so 50 wide at
  W = 80). One, not two: the base's own lines (the four-word rows 50, an ms1 row 49 columns) must stay one row each
  and need 50. A blank row separates the paragraphs (one `say` is one paragraph), the body and the input line, and
  the choice list from its lead and its prompt. Exceptions: rows said one per call that are data (every word at most
  12 characters, none ending in `. , : ; ? ! )`, none starting with `(`: the words grid, the ms1 rows) and ST-END-05's
  reversed rows stay together; an empty `say` is its own blank row. A text is wrapped at spaces to the padded width.
  Where a screen no longer fits 20 rows with the blank rows, nothing is cut: the body scrolls as §T3.3 item 5 says
  (the tests that read such a screen whole resize to 80 x 40 or 80 x 50, as in round 1).
- **R2 choice lists.** The two numbered texts (ST-M-01 and ST-PW-03: `lead? 1 label[: hint]; 2 ...; N label. Press
  Enter for ..., or type ...:`) and the y/n questions that name both answers (`lead? (y/n) n: ...; y: ...`) are laid
  out by the frame (the body keeps the text as it is): the lead; a blank row; one row per choice, the key as a key cap
  `[1]` (bold, the selection colour `ESC[1;33m`) then the label, a continuation row indented 4 spaces; the text after
  the label's `: ` as a dim hint row under it (4 spaces in); the choice whose label holds `(selected)` is drawn
  whole-row in reverse video, its key cap in the selection colour; a blank row; then the prompt (the text from
  `Press` on, or `(y/n)`) dim. The words themselves are those of the text; the `; ` and `: ` separators and the
  full stop before `Press` are not drawn. Monochrome keeps `[1]`; only reverse video (the selected row) remains.
- **R3 headings, hints.** The first body line of a named screen (its ST-NAME) is bold. Hints and prompts of a choice
  list are dim (`ESC[2m`). Other secondary text (re-ask lines, ST-UI-01) stays plain: those texts are not marked
  apart from the prose in the body model. Warnings stay red with their text mark (the footer's yellow, the quit
  and locked boxes' red are unchanged).
- **R4 limits.** 80 x 24, ASCII text, no new dependency, no wording change; a body line is still a `Zeroizing<String>`
  and the laid-out rows are `Zeroizing` too (a marker character leads a styled row). `verify` draws no panes: its plain
  frame (base §3.7) gets the paragraph blank rows, one padding column on the left, each text wrapped at spaces to
  the terminal's width less 2, and a blank row before the input line; no styling. (Superseded by mr#270: `verify` draws the shared frame of §T19.9 item L, and its plate entry is the seed form, §T19.9 item S; row `ms_w1t_verify_shared_frame`.)

## T4. Keys (TUI)

The key parser reads bytes as they come. `ESC` followed within 50 ms by `[` or `O` starts a CSI or SS3
sequence; an `ESC` with no byte after it within 50 ms is the key Esc. Unknown sequences are dropped.

| Key | On a step screen | In the step list (focus) | In an overlay |
|---|---|---|---|
| printable, Backspace, Enter | the answer (base §3.7: echo, Backspace removes the last character, Enter ends the line; a passphrase does not echo) | Enter: go to the chosen step (§T6) | `y` yes, `n` no (questions); Enter nothing |
| Esc | open the step list, focus on it, the current step chosen | back to the current screen | `n` (questions); close (glossary) |
| Up, Down | nothing | move the choice to the previous, next row (every row of the list, sub-steps included; §T5.2 and §T5.3 say what Enter on it does) | glossary: scroll by one row |
| PgUp, PgDn | scroll the body (§T3.3 item 5) | nothing | glossary: scroll by a page |
| Ctrl-G | the glossary overlay (§T13.3) | the glossary overlay | nothing |
| Ctrl-Q, Ctrl-C | the quit question (§T8) | the quit question | quit question: `n`; other overlays: nothing |
| `s` | the wallet check's waiting screen only, while ST-W-02 is shown (no wallet file found, no run in flight): Skip (§T10.3) | nothing | nothing |
| `c` | on ST-T-11 only: change the kept answer | nothing | nothing |
| `b` | the dice-hand words screen: base ST-PL-17's toggle | nothing | nothing |

An Enter whose line holds bytes that are not UTF-8 text (a terminal not set to UTF-8) does not end the answer
(secmn pp-s1-1, Brian 2026-12-06): the line is thrown away, the body shows `this answer holds a character that is not
UTF-8 text (set the terminal to UTF-8): type it again`, and the same prompt is asked again. It never reads the bytes
as lossy text, so a passphrase never differs silently from what the holder meant.

The live dice screen (base §9.2) reads its keys as the base says, and Esc, Ctrl-G, Ctrl-Q, Ctrl-C, PgUp and PgDn
as this table; those are not counted and do not show ST-D-03. Mouse reports are discarded (base §3.7).

While a closing check's run is in flight (§T10.2), the waiting screen takes only Ctrl-Q, Ctrl-C, Ctrl-G, PgUp and PgDn
as this table says; every other key, `s`, Esc and Enter included, is read and dropped (§T10.3). While ST-W-09 (a
Refugium wallet found) is shown, and while ST-CL-07 or ST-W-10 waits for a retry, the waiting screen takes Enter (ST-W-09:
verify, §T10.3; ST-CL-07, ST-W-10: try again), Ctrl-Q, Ctrl-C, Ctrl-G, PgUp and PgDn as this table says; every other
key, `s`, Esc, `y` and `n` included, is read and dropped (W1T Q6, Q7). On the `Hand-back` screen before the hand-back
is written, Enter writes it (§T9.3). An open overlay takes its own keys as this table says.

The key line (row H) shows: ST-T-03 on a step screen; ST-T-03 followed by ST-T-05 when the body is taller than
its rows; ST-T-04 in the step list; ST-T-08 on the waiting screen while ST-W-02 is shown (ST-T-15 while ST-W-09, ST-CL-07 or ST-W-10 is shown; ST-T-14 while a run is in flight; each followed by ST-T-05 when the body is taller than its rows); ST-T-09 in a question overlay; ST-T-10 in the
glossary. Each is cut at W.

## T5. Steps

### T5.1 The step list

> **Erratum E-KD-5** (S3, `design/SPEC_sitting_kit_day.md` §K15): `Plates password`'s place is S3 §K6's, and the `Steel plates` row is listed as S3 §K7.1 says. Where the text below disagrees, S3 governs.

One row per step, in base §8.1's order; sub-steps (indented) are the screens a step's answers are on:

| Step (label, ST-T-20) | Sub-steps (ST-T-21) | When |
|---|---|---|
| `Start` | none | always |
| `Brought seed`, then `Seed <L> (brought)` once its letter is read | `words`, `passphrase` | each `existing` key, plan order |
| `Root <n>` | `random bits`, `passphrase` | each root |
| `Seed <L>` | `random bits`, `passphrase` (drawn); `passphrase` (a grown key base §10 asks one); none (any other grown key) | each key that is not `existing`, plan order |
| `Phone wallet` | none | the plan has `hot` |
| `Plates password` | none | immediately before the first plate row, iff the RAM folder is usable (base §3.5: ST-RAM-01 not printed) and base §11.1 lists at least one `Plate …` row; decided at start from the plan and the RAM folder (§T9.2, STOP-T6 as ruled) |
| `Plate root <n>`, `Plate seed <L>`, `Words seed <L>`, `Plate phone wallet`, `Words phone wallet` | none | base §11.1's order: a root's plate; a key's plate (a brought key's ST-PL-12 question and its own-backup check are on its `Plate seed <L>`); a creator's grown key's ST-PL-13 screen is `Words seed <L>`; the phone wallet seed's screen is `Plate phone wallet` with `hot-plate yes`, else `Words phone wallet` |
| `Hand-back` | none | always |
| `Wallet check` | none | always (§T10) |
| `End` | none | always |

A step "has" its sub-steps' screens; a step with no sub-step is one screen sequence (base texts in base order).
Marks (the row's first character, ST-T-22): `>` the current step or sub-step; `+` done; `!` to do again (done
before, then made stale by a change, §T7.2); `=` done and locked (§T5.3); a space: not yet reached. A step's mark
is `=` when the step is locked, else `!` when any of its sub-steps is `!`, else `>` when one is current, else its own
state.
A step's own state is `+` when it is done (each sub-step `+`; a step with none: its screens done), else a space;
a row left before its answers are taken is a space (build readings 2, ruled by the architect 2026-11-19).
A row with no sub-step (a sub-step, or a step that has none) is marked `=` when locked, else `!` when it is to do again,
current or not, else `>` when current, else its own state. The current row is the one whose screen shows, whatever its mark:
Esc chooses it (§T4) and the list scrolls to show it (§T3.3 item 3) (build readings 6, ruled by the architect 2026-11-19).
A brought key's plate row is `Plate brought seed` until its letter is read, then `Plate seed <L>`, as its step row is
`Brought seed`, then `Seed <L> (brought)`; the row is listed from `Start` on, in its place, so `Plates password`
stands before it as the table says (build readings 4, ruled by the architect 2026-11-19).

Where base §8.2 assigns a number, use `Brought seed <n>` and `Plate brought seed <n>` until the letter
is read. The number comes from the original plan, even when two people display the same name.

### T5.2 Selectable rows

The holder may go to: any step or sub-step marked `+` or `!`; the current one; and the first row marked a
space after them only when every row before it is done (marked `+`; the current row once its answers are
taken; or a step row whose sub-steps before this row are done), so a row not yet done is never skipped (going forward one row past the last done one is going on, as
Enter does). A sub-step is a row of its own; going to a step row goes to its first sub-step (a
step with none: to its first screen). Enter on any other row shows ST-T-07 on the key line (row H) until the
next key, and nothing else changes.
That next key puts ST-T-04 back and is then read as the step list reads it, as after ST-T-13 (§T5.3)
(build readings 2, ruled by the architect 2026-11-19).
A row marked `!` is never skipped. While a sub-step, or a step with no sub-step, is marked `!`, a row is selectable only
when the screen going to it opens (its own, or its first sub-step's) is the first such row's or comes before it; Enter
on any other row shows ST-T-07, as above, whatever its mark. So every row a change made stale is entered again, row by
row, and its results are made again, before the hand-back is written: no hand-back is written while a row before
`Hand-back` is marked `!`, and base §5's `verified` keeps its base meaning (`no` iff a plate that covers the block was
skipped; every other plate was checked after the last change that made it stale) (build readings 5, ruled by the architect 2026-11-19).

### T5.3 The lock while the hand-back waits for a result (W1T Q11, Q11b, Q14; reverses STOP-T2/T2b, §T19.5)

From the moment the hand-back is written (Enter on the `Hand-back` screen, ST-HB-W4 or ST-HB-W3 printed, §T9.3) until
the wallet check has a result (a run's I9 written: ST-CL-06 printed, `result pass` or `result fail`) or the holder
skips it (`s`, §T10.3), every row before `Wallet check`, `Hand-back` included and their sub-steps, is locked: marked
`=` and not selectable. Enter in the step list on a locked row shows ST-T-13 over the body region (an overlay, §T3.3
item 7, a box titled `Locked`; the key line stays ST-T-04) until the next key, which closes it and is then read as
the step list reads it; the list keeps its focus and nothing else changes. Esc on the waiting screen still opens the
step list (not while ST-W-09, ST-CL-07 or ST-W-10 is shown, nor during a run: §T4), and Esc in the list goes back to
the current screen. A write that failed (ST-CL-07) is no result: the lock stays until the retry's ST-CL-06.

Once the check has a result, or after Skip, nothing is locked: every row is selectable as §T5.2 says, after a pass
too (W1T Q11: "after successful verification but before exit, allow user to go back and change entered data"), until
the session ends. Going back costs nothing (§T6); a changed answer taken after the hand-back is written carries
ST-BK-04, after a failed run also ST-BK-05, and after a pass ST-BK-07 (§T7.3, §T7.4). When a changed answer's cost
writes the hand-back again (Enter on `Hand-back`), the lock begins again. Line mode, which never goes back (§T14), has
no lock.

On the approval route the wallet is made once: a changed answer after that is asked about with ST-BK-08
(`SPEC_mr_sitting.md` E-SIT-92). After SI-8's Enter every row but the current one is locked for good, with ST-T-27 in
place of ST-T-13 (E-SIT-90).

## T6. Going to a step

Going to a row R (Enter in the step list, §T5.2) never asks a question and costs nothing (STOP-T3, ruled:
"Only when an answer changes"): R's screen opens and the step list loses its focus; the holder goes on from R,
row by row. An answer kept on R's screen (§T7.1) is offered as kept. The change confirmation comes only when a
changed answer is about to be taken (§T7.3).

Going forward over a row marked `+` (Enter on each screen, or the list) keeps its answers and results as they
are; nothing is recomputed unless the row is marked `!`.
Leaving a screen for a row other than the current one (Enter in the step list) drops what its input line and an
unended multi-line answer hold (zeroed, §T2 (c)), so that screen, entered again, starts as §T7.1 says; Esc, then
Esc back to it, keeps them as they were (build readings 2, ruled by the architect 2026-11-19).

## T7. What going back keeps, what a change makes stale, and the costs

### T7.1 Kept answers

Every answer stays in RAM, with its result, until the session ends, a change replaces it, or a cost clears it
(§T7.4). A screen entered again offers its answers:
- a non-secret answer (ST-M-01's digit, a y/n, ST-HOT-09, ST-PL-09's letter, ST-PL-12): already typed in the
  input line; Backspace edits it; Enter takes it;
- a secret answer (a seed's draws, a brought seed's typed words, the phone wallet seed's typed words (ST-HOT-06), a
  passphrase): ST-T-11 with `<what>` naming it,
  in place of the prompt; Enter keeps it (no change, nothing made stale), `c` shows the base prompt (for a
  passphrase, the pair of base §10 again) for a new answer, the kept one staying in RAM until a new answer is
  taken (§T7.3); Esc before then leaves the kept answer as it was;
  on ST-T-11 any key but Enter, `c`, Esc, Ctrl-G, Ctrl-Q, Ctrl-C, PgUp and PgDn is read and dropped
  (build readings 2, ruled by the architect 2026-11-19);
- ST-HOT-02 entered again offers its kept y/n as a non-secret answer and is not counted as a second asking (base
  §8.5's "asked once in a session" counts the first asking only);
- a plate (§11.2) entered again starts at its step 1; its earlier check result stays kept until the new check's
  result is taken (§T7.3), and the hand-back's `verified` then comes from the new check;
- the `Plates password` row (§T9.2 step 7): once its words are drawn they never change. Entered again after
  ST-PW-09: ST-PW-10 and the words; entered again after the draw and before ST-PW-09: its step 4 with the same words,
  then step 5; entered again before the draw: its step 1, with the count and source digit already typed as
  non-secret answers. It is never changed, so no answer on it is a change (§T7.2), and no table row marks it `!`.

### T7.2 Changes and what they make stale

> **Erratum E-KD-7** (S3, `design/SPEC_sitting_kit_day.md` §K15): applied: the table's last row gains S3's clause; K-numbered sections are S3's.

A **change** is an answer taken on an entered-again screen whose result differs from the kept result (a draw
with other entropy; a passphrase with other bytes; a brought seed with other entropy; a method, y/n or ST-HOT
answer with another value). An answer equal to the kept one is no change. A change marks `!` every row the
table names; those rows' kept answers stay offered (§T7.1), and their results are made again when entered.

| Changed | Marked `!` (when done) |
|---|---|
| a root's `random bits` | the root's `passphrase`; every seed grown from it (its `passphrase` sub-step, or its row); `Phone wallet` when the parent is grown from it; the root's plate; each grown seed's plate or `Words` row; the phone wallet seed's row when `Phone wallet` is marked |
| a root's `passphrase` | as a root's `random bits`, but the root's `passphrase` itself |
| a drawn seed's `random bits` | its `passphrase`; `Phone wallet` when it is the parent; its plate; the phone wallet seed's row when `Phone wallet` is marked |
| a seed's `passphrase` (drawn, brought, a creator's grown key, the root holder's grown emergency key) | `Phone wallet` when it is the parent; its plate (the check compares keys made with it); for a grown seed, its root's plate; the phone wallet seed's row when `Phone wallet` is marked |
| a brought seed's `words` | its `passphrase`; `Phone wallet` (the letters taken change); its plate; the phone wallet seed's row |
| `Phone wallet` | the phone wallet seed's row |
| any of the above, or a plate | `Hand-back`, `Wallet check`, `End` when done (a change taken after the hand-back is written always carries ST-BK-04, §T7.3); `Steel plates` when a steel-set plate's copy stops being current (K7.6) |

A brought seed retyped with another letter is read as base §8.2 reads it: a clash is ST-BR-07 and ends the
session (exit 1), as in the base.
A brought seed retyped with another letter, when the new words are about to be taken (§T7.3): ST-BK-01's `<row>` and
ST-BK-03's `<ST-NAME>` and `<L>` are the kept seed's, as the list and that seed's plate read then (the plate to
destroy is titled with the kept letter); once the new words are taken (`y`, or at once with an empty C), the seed's
rows, its ST-NAME and its plate's title take the new letter (build readings 4, ruled by the architect 2026-11-19).

### T7.3 Events, the cost set and when the confirmation shows (STOP-T3, ruled)

An **event** is one of: (E1) a seed's words were shown: the words screen of its plate (base §11.2 step 1),
its `Words seed <L>` screen (ST-PL-13), or the phone wallet seed's screen (ST-HOT-05); (E2) the hand-back was
written (ST-HB-W4 or ST-HB-W3 printed; line mode: ST-HB-W1). The closing result (ST-CL-06) is no event of its own: a
change after it costs ST-BK-05 (a fail) or ST-BK-07 (a pass), each with ST-BK-04 (§T7.4). R1's third
event ("a draw once its words were shown") is E1 for that seed.

Browsing is free: going to a row, reading a screen, keeping a kept answer (Enter on ST-T-11, Enter on a non-secret
answer left as it was) and an answer equal to the kept one (§T7.2) never ask. The confirmation asks only when a
**changed answer** (§T7.2) is about to be taken, and only when its cost set C is not empty. A changed answer is
"about to be taken" at the moment the base would take it, after the base's own checks of it (a refusal, ST-BR-07
included, is the base's, before any question): a draw when its last roll, flip or line is taken; a passphrase when
base §10's pair agrees; a brought seed's words when base §8.2 has read them; a non-secret answer at its Enter; a
plate's check when its result is known (checked, ST-PL-04; or skipped, ST-PL-10's sentence typed); a changed
ST-HOT-06 answer when ST-HOT-04 would print (a refusal of it, ST-HOT-07 or ST-HOT-08, keeps the kept phone wallet
seed, as an `n` at the confirmation does). A method answer
(ST-M-01's digit) with another value is no change by itself: it is taken together with the draws it leads to, which
are the `random bits` change; until those are complete the kept method and draws stay.

The `Phone wallet` row's answer on the `hot ?` path is one value: ST-HOT-09's `y`; `n` and the child taken; or `n`
and an empty ST-HOT-06 line. It is about to be taken when the base would end the row, as ST-HOT-03 or ST-HOT-04
would print, and it is a change when it differs from the kept value: so `y`, or an empty line, after a kept child
asks ST-BK-01 when C is not empty, and `n` after a kept `y` asks nothing at its Enter (the ST-HOT-06 answer after
it is the change). Enter on ST-T-11 for the kept phone wallet words reads them again as base §8.5 reads typed
words, against the parent and the taken letters as they are then: no child of the parent is ST-HOT-07; a child
whose letter is the parent's or taken is ST-HOT-08; either is followed by ST-HOT-06, and the kept answer stays
until a new one is taken (build readings 7, ruled by the architect 2026-11-19).

The edits that count, by row (the answer changed there, and C in this order; "shown" is E1 for that seed, "written"
is E2):

| Row where the answer changes | The answer | C, in this order |
|---|---|---|
| `Start` | none (ST-START-06's Enter takes no answer) | never asks |
| `Brought seed` / `Seed <L> (brought)`, `words` | the typed words, when their entropy differs | ST-BK-02 (b) when the phone wallet seed's words were shown; ST-BK-03 when this seed's own new plate's words were shown (ST-PL-12 `y`); ST-BK-04 when written |
| the same, `passphrase` | the passphrase, when its bytes differ | ST-BK-02 (b) when this seed is the phone wallet seed's parent and those words were shown; ST-BK-04 when written |
| `Root <n>`, `random bits` | the draws, when their entropy differs | ST-BK-02 (a) for the root when its plate's words were shown, then for each seed grown from it whose words were shown, in base §11.1's plate order; ST-BK-02 (b) when the phone wallet seed's parent is grown from it and its words were shown; ST-BK-04 when written |
| `Root <n>`, `passphrase` | the passphrase, when its bytes differ | as `random bits`, but no ST-BK-02 for the root itself (its words do not change) |
| `Seed <L>` (drawn), `random bits` | the draws, when their entropy differs | ST-BK-02 (a) for the seed when its words were shown; ST-BK-02 (b) when it is the phone wallet seed's parent and those words were shown; ST-BK-04 when written |
| `Seed <L>`, `passphrase` (drawn, or a creator's grown key) | the passphrase, when its bytes differ | ST-BK-02 (b) when this seed is the phone wallet seed's parent and those words were shown; ST-BK-04 when written |
| `Seed <L>` (a grown key with no sub-step) | none | never asks |
| `Phone wallet` | ST-HOT-09's or another ST-HOT answer, when its value differs | ST-BK-02 (b) when the phone wallet seed's words were shown; ST-BK-04 when written |
| `Plate root <n>`, `Plate seed <L>`, `Words seed <L>`, `Plate phone wallet`, `Words phone wallet` | the check's result (checked or skipped) or ST-PL-12's answer, when it differs | ST-BK-04 when written (a plate's words do not change: the plate stays right) |
| `Hand-back` | none (its Enter writes the hand-back, §T9.3, and takes no answer) | never asks |
| `Wallet check` | none (Skip writes nothing; §T10.3) | never asks |
| `End` | none | never asks |

Wherever the table names ST-BK-04, C also holds, right after it, ST-BK-05 when an I9 `result fail` is at the
closing-out path, or ST-BK-07 when an I9 `result pass` is there (§T7.4).

An empty C: the changed answer is taken at once, with no overlay. A C that is not empty: the confirmation overlay,
ST-BK-01, then one line per cost in the table's order, then the key line ST-T-09. `y`: each cost is carried out
(§T7.4) and the changed answer is taken. `n` or Esc: the new answer is wiped from RAM, the kept answer stays as it
was, nothing is marked or renamed, and the screen shows the kept answer again (ST-T-11 for a secret answer, the kept
value in the input line for a non-secret one, the kept result for a plate).

### T7.4 Carrying out a cost

On `y` (§T7.3): ST-BK-02 and ST-BK-03 are the holder's to carry out (their texts say what to destroy); the session
takes the new answer in place of the kept one, so the seeds they name get new words, shown when their screens are
next entered. ST-BK-04, ST-BK-05 and ST-BK-07 are carried out by renames, each to `<p>.replaced-<k>`, `<p>` the file's
path and `<k>` the least of 1, 2, … for which no entry of that name exists (each file its own least free `<k>`), with
`renameat2(RENAME_NOREPLACE)` (so no file is overwritten):
- ST-BK-04: the hand-back;
- ST-BK-05 (an I9 `result fail` at the closing-out path, a failed run's, now for the replaced hand-back): that I9 (the
  failed run's I8 is already at `<closing-in>.failed`, §T10.2, and stays there);
- ST-BK-07 (an I9 `result pass` at the closing-out path, W1T Q11b: "mr-sitting marks the passed result as replaced"):
  that I9, then the I8 at the closing-in path (the passed run's), so that the next wait finds only a new Refugium
  wallet file.

The renames are made in this order: the I9, then (ST-BK-07) the I8, then the hand-back. If one fails, each rename made
before it is undone, in the reverse order, by renaming the file back (`renameat2(RENAME_NOREPLACE)`), then ST-BK-06 names
the path that failed, so ST-BK-06's "nothing is changed" is true; the overlay stays, nothing is carried out and the new
answer is not yet taken (`y` tries again, `n` or Esc as §T7.3). If an undo fails too (every undo is tried, each once),
ST-BK-06b names the path that failed and each rename not undone, and `n` is the only key that continues (`y` is
ignored); `n` leaves the hand-back as it was, with each file ST-BK-06b names at its `.replaced-<k>` name (with no I9 at
the closing-out path `End` shows ST-CL-02). Then the rows §T7.2's table names for the change are marked `!` where done,
and, with ST-BK-04, `Hand-back`, `Wallet check` and `End`. The hand-back is written again (atomically, base §3.5, at
the same path) when Enter is pressed on the `Hand-back` screen next entered (§T9.3; W1T Q3); it prints ST-HB-W3 in place
of ST-HB-W4.

## T8. Quitting

Ctrl-Q and Ctrl-C (TUI: raw keys, `ISIG` off) open the quit overlay: ST-Q-01 while no hand-back is written,
ST-Q-02 after (on the approval -2 route: SPEC_backup_workflow 3.2's quit question); key line ST-T-09. `n` or Esc closes it, nothing changed. `y` is base §3.5's stop: the wipe, the
restore, then ST-END-03 (no hand-back written) or ST-END-04 (written), exit 1. A signal
of base §3.5's list (E-SIT-70) from
another process stops at once, as base §3.5 (no question; when a thread still holds secrets after the 5 second grace, base ST-END-16, ST-END-17 or ST-END-18 print instead of ST-END-03 or ST-END-04, base E-SIT-62). Line mode: as the base (end of input stops).

During a closing check's run (in flight, §T10.2): ST-Q-02 carries its `<running>` clause; `n` or Esc closes the
overlay and the run goes on (one that ended while the overlay was open is shown, ST-Q-02 redrawn without the clause
as it ends); `y` stops at once, without waiting for the run: the main thread writes no I9 for it (an I9 of an earlier
run stays as it was), and ST-END-04's `<check>` is read from the closing-out path as it then is. A signal of that
list during a run, in either mode, likewise write no I9 for it; one that comes during the main thread's I9 write
leaves the atomic write's result (E-SIT-46): the new file whole or the one before it.

ST-Q-02 and ST-END-04 apply only while a file is at the hand-back's path. After a §T7.4 rename of it and before the new one is
written, ST-Q-01 and ST-END-03 apply, each followed by `<replaced>`: `. Every file named <path>.replaced-<k> is a hand-back of seeds that no longer exist: use none of them in mr-gui` (own text for the fill: `<path>.replaced-<k>` is the list of every hand-back file this session renamed, ascending by `<k>`, separated by `, `), and `<replaced>` is empty otherwise. The fill's leading `. ` ends the sentence before it (build readings 3, ruled by the architect 2026-11-19).

## T9. The screens

Every base screen (base §3.7's "TUI screens", base §15's last paragraph) is the body of its row: line 1 its
ST-NAME when it has one, then its texts in base order, then the input line. Base ST-UI-03 is not shown (the
key line, §T4, replaces it; §T15.2). A base text "followed by ST-UI-01" in the TUI (base E-SIT-33, E-SIT-36) is
still followed by it. Base §3.7's "From ST-HB-W1 … to ST-END-01 is one screen" is replaced: `Hand-back`,
`Wallet check` and `End` are three rows; `Hand-back` and `Wallet check` show one continuous screen (W1T Q4, §T9.3),
and `End` is its own.

### T9.1 Start (and ST-HARD-01 in the TUI, `w1-walk-hard-tui`)

In the TUI, the texts of base §3.3 step 4 (ST-HARD-10 and each ST-HARD-01) are not printed to stderr when printed: they are
kept, in order, and shown on the `Start` screen. Base §3.3 decides the TUI at step 7, after step 4; the
build decides it at step 4 by the same test (stdin and stderr both terminals; base §3.7), so a run that will
open the TUI keeps them, and a run in line mode prints them as the base says. Texts of steps 5 and 6 (ST-NET-…,
ST-LOG-01 and their ST-UI-01 answers) print before the TUI starts, as the base says. ST-HARD-05 and ST-HARD-09 (base §3.3 step 4, E-SIT-71) are never kept: they print on stderr, and ST-HARD-05 reads its line, before the TUI starts; after `continue` the lock form of ST-HARD-01 is kept as above. ST-HARD-06 is a line of the current screen, as the mid-session ST-HARD-01 it replaces on a test network.

The `Start` screen, unnamed: ST-RAM-01 when base §3.5 prints it; then ST-HARD-10 if kept (the stick ignores `--best-effort-memory`), then each kept ST-HARD-01, each followed by an
empty line; then, in practice mode, ST-PR-08; then ST-START-06 with its ST-NAME lines; then, iff the plan has a
`record-seed` block (§T19.7), an empty line and ST-START-12; then ST-START-06's ST-UI-01 (the bring-your-own-seed ruling,
Brian 2026-11-18; BYO's Deliverable 2). With a
kept ST-HARD-01 the screen also puts ST-T-12 above ST-START-06. ST-START-12 asks no answer of its own (BYO D-2: the
holder confirmed each key record in mr-gui; the way out is to quit). Line mode prints the same lines on stderr in the
same place: base §3.3 step 8's "the start screen ST-START-06" reads "the start screen ST-START-06, with ST-START-12
before its ST-UI-01 when the plan has a `record-seed` block". Under W1b (its text 3) the lock holds on the
mr-sitting-stick and on a host within the lock limit, so no ST-HARD-01 `lock its memory in RAM` is kept there and
ST-T-12 is not shown; no text changes.
ST-T-12's place: directly after the last kept ST-HARD-01 and its empty line, then an empty line, then (practice
mode) ST-PR-08, then ST-START-06; it reads "the warning above", so no other text comes between them
(build readings 2, ruled by the architect 2026-11-19).

### T9.2 The seed, phone wallet and plate rows

Base §8.2 … §11.3, unchanged in content and order, each screen on its row (§T5.1). Where the base re-prompts
after a refusal on the same screen (base §15's last paragraph), the refusal text stays on the screen above the
prompt until the next answer is taken (this settles walk 14a: a refusal is never cleared before it is read).

**The `Plates password` row** (STOP-T6 as ruled, then P8: generated BIP-39 words only, 6 to 12, its own fixed step,
shown and written down; plates r2 item 3, plates r1 item 3 where r2 keeps it). Its row and when it is present: §T5.1.
Its screens are unnamed, in this order; line mode prints the same texts at the same point on stderr and reads one line
per answer (a multi-line draw ends at an empty line, as base §9's draws do):
1. **Count.** ST-PW-01. Answer: empty -> 6; a decimal `6` … `12` with no leading zero (spaces around it ignored) ->
   that n; anything else (`5`, `13`, `06`, `x`, …): ST-PW-02, then ST-PW-01 again. Counts outside 6 to 12 are refused
   (STOP-R2-2, ruled).
2. **Source.** ST-PW-03 with `<n>`. Empty or `0` -> this computer's random source; `1` dice, hand-checkable; `2` dice,
   hashed; `3` coin flips; `4` Entropia pills (ST-M-01's numbers for the four hand sources); anything else: ST-PW-04,
   then ST-PW-03 again.
3. **Draw** the n words from N = 11 × n bits, as §T19.6 says (no checksum). Source `0`: `getrandom::fill` of
   ceil(N/8) bytes, the first N bits; on its error, ST-PW-11 (`<os error>` the error) and ST-PW-03 again (the hand
   sources need no random source). Sources `1` … `4`: base §9's readers with this N (§T19.6), on an unnamed screen;
   ST-PL-17 is not shown and ST-D-17 is not applied (no published table exists for the password).
   In an approved owner-heir sitting, hand-checkable dice for the plates password use the same lead line as seed dice
   ("Hand-checkable dice: roll one die and type each result, 1 to 6, as it lands."). The live dice screen's lines under it
   hold "Make new rolls: never use rolls you used before, for any seed." on every route; the other draw prompts have
   ST-D-18 above them (E-SIT-88). The last required roll advances
   immediately, with no opportunity to take back that roll.
4. **Show.** A secret screen (§T2's buffers), cleared first: ST-PW-06, then the words in base §11.2 step 1's layout
   (four to a line, each number right-aligned in 2, a space, the word left-aligned in 8, two spaces between, trailing
   spaces cut), then ST-UI-01.
5. **Check** (that the paper exists, not a memory test). The screen is cleared (the words are not on it). ST-PW-07
   with positions a < b fixed by the words: P = the n words joined by one space, h = SHA-256(P); a' = 1 + (h[0] mod n);
   b' = 1 + (h[1] mod (n - 1)), plus 1 if b' >= a'; {a, b} = {a', b'} in ascending order. The answer, split on
   whitespace and lower-cased, must be exactly two tokens, the first word a and the second word b. Otherwise step 4's screen again,
   cleared first, with ST-PW-08 as its first body line above ST-PW-06 (line mode: ST-PW-08 on stderr, then ST-PW-06
   and the words), then ST-PW-07 with the same a and b (STOP-R2-1, ruled: "show words again if two typed
   wrong").
6. **Seal key.** salt = `getrandom::fill` of 16 bytes; key = PBKDF2-HMAC-SHA256(P, salt, 600,000, 32 bytes) (§T19.6);
   the session keeps `PlatesKey { key: Zeroizing<[u8; 32]>, salt: [u8; 16] }`, dropped by every path that drops the
   session (end, stop, SIGINT/SIGTERM/SIGHUP, Ctrl-C, end of input; a panic abort or stack overflow skips Drop as for
   every other secret). The check answer is `Zeroizing` and dropped once the KDF has run; P is kept, `Zeroizing`, for step 7
   and dropped with the session. A
   salt-draw error: no key yet, and P is kept until it has run; the first I3 write draws the salt again and, failing,
   takes the failed-write path below. Then ST-PW-09, then (TUI only; line mode has no wait) ST-UI-01.
7. **Going back** to the row once ST-PW-09 is shown: ST-PW-10, then the same words in step 4's layout on a secret
   screen, then ST-UI-01 (STOP-R2-1's going back: the same words shown again, the coordinator's call on the
   architect's recommendation). Never changeable; never marked `!` (§T7.1, §T7.2).

> **Erratum E-KD-3** (S3, `design/SPEC_sitting_kit_day.md` §K15): this paragraph and the next two ("A failed I3 write in the TUI …", "The Payload Digest …") are withdrawn: the paper step writes no I3 (S3 §K3), and ST-PL-21 is withdrawn.

Every I3 write (base §11.2 step 1, each time a plate's words screen opens) seals the plate with the session's key, its
salt and a fresh 12-byte iv (`getrandom::fill`) before `ram.put` (§T19.6). A failed iv draw is a failed I3 write
(E-SIT-21's path): ST-HARD-03 with `<os error>` the draw's error, ST-PL-01b, no plates file for this plate; the next
plate tries again. No exit code is new: end of input at any of the row's prompts in line mode is base §3.7's stop
(ST-END-03, exit 1), as at any prompt before the hand-back. The RNG (words, salt, iv) is a test seam, a
`fn(&mut [u8]) -> io::Result<()>` the unit test replaces (not in the binary's flags, as base row
`ms_start_hardening_warning`'s); rows `ms_w1t_plates_*`.
A failed I3 write in the TUI (STOP-B6, ruled by the architect 2026-11-19): the plate's screen is line 1 its ST-NAME,
then each ST-HARD-02 of that write's wipe and ST-HARD-03, in base §11.2 step 1's order, then the words and the rest
of the screen in base order, so ST-PL-01b's "as the warning above says" holds on the screen the holder reads.
An ST-LINK-01 of that wipe keeps base §3.5's place, before the plate's screen with its ST-UI-01; line mode is
unchanged (those texts print on stderr before the ST-NAME line).

**The Payload Digest** (Titles Q3 as ruled: mr prints its own line after the plates file is written). After every I3
write that succeeds, the plate's screen shows ST-PL-21 directly after ST-PL-01, `<DIGEST>` being `sealed::plate_digest`
of the plate (§T19.8): the digest the engraving machine's Payload Digest screen shows for this file. It is a function of
R1 alone (§T19.6; salt, iv, password and ms1 do not enter it), so every write of one plate shows the same digest. A
write that fails (ST-PL-01b) shows no ST-PL-21. When the screen is shown again with a new write (ST-PL-02 `n`, ST-PL-09
`e`), ST-PL-21 follows ST-PL-01 again. TUI: a body text, wrapped as §T3.3 item 5 says (at W = 80 two lines, the label
and the first two groups, then the other six groups); line mode: on stderr directly after ST-PL-01 (§T14). Practice
shows it too (its plates file is written, §T12.2 item 3). The machine's screen and its text are W6 firmware's (§T19.6,
§T19.8); rows `ms_w1t_plates_digest_vectors`, `ms_w1t_plates_digest_line`, `ms_w1t_line_plates_digest`.

### T9.3 Hand-back (W1T Q1, Q3, Q4)

TUI. The `Hand-back` screen, unnamed, before the hand-back is written: ST-W-01d when a seed sheet was written (below); else ST-W-01 when memory is locked at that screen
(base §3.3 step 4's lock succeeded and W1b's valve has not unlocked it since; W1b text 4) and the swap probe (below)
finds no active swap or no plates file written (STOP-T1 and STOP-T4 as ruled), else ST-W-01c when a plates file was
written (STOP-T6 as ruled: the plates file is sealed, §T19.6), else ST-W-01b; then the input line. Nothing is written on entering the row (W1T Q3: "the hand back file must not
be written until user approves"). Enter writes the hand-back (base §8.1 step 7: ST-HB-W2 and its retries on failure;
after a cost of §T7.4 the write prints ST-HB-W3, else ST-HB-W4) and the current row becomes `Wallet check` with no clear:
the body keeps ST-W-01, ST-W-01c, ST-W-01b or ST-W-01d above, then an empty line, then ST-HB-W4 (or ST-HB-W3), then the waiting screen's
own lines (§T10.3). E-SIT-46's ST-LINK-01, when the write printed one, follows ST-HB-W4 (or ST-HB-W3) with its ST-UI-01
and one answer line, as the base says; the waiting begins after that answer. Going to the `Hand-back` row while the
hand-back the session wrote last is at its path (after a result or a Skip, with no change since, §T5.3) opens the
`Wallet check` screen, as Enter on `Hand-back` would after writing; nothing is written again.

**The swap probe** (STOP-T4 as ruled, Brian 2026-11-18: ST-W-01 only when memory is locked and either no swap is
active or no plates file was written; else ST-W-01c or ST-W-01b, by whether a plates file was written). It runs each time the `Hand-back` screen is entered, at the
lock test above, and the text it chooses holds for that screen and for the `Wallet check` screen that continues it
(§T10.3); it is not run again while they show. It reads the whole file `/proc/swaps` (opened read-only, read to its
end). **No active swap** means: the read succeeds, the file's first line starts with `Filename` (the kernel's header
line), and no later line holds a character other than space or tab. Anything else is **swap active**: the file cannot
be opened or read (any error: an unreadable `/proc/swaps` is treated as swap active), its first line is missing or
starts otherwise, or a later line lists a device (any device, a zram device too). **A plates file was written** means
this session has created `plates.tmp` in the RAM folder (base §3.5) at least once, for any plate, whether or not that
I3 write then succeeded (a write that failed may have put the plate's bytes there first); a session without a usable
RAM folder (ST-RAM-01) writes none. Nothing is printed for the probe or for a failed read. The file's path and its read
are a test seam (in the unit test, not in the binary's flags), as base row `ms_start_hardening_warning`'s; rows
`ms_w1t_wait_text_lock`, `ms_w1t_wait_text_swap`.

**A seed sheet was written** means this session's `print` in the seed series wrote `seed-backups.html` in the RAM folder at least once
(`write_atomic` succeeded, with or without ST-LINK-01); a failed write does not count. The probe runs for ST-W-01d whatever the lock test found.

Line mode (§T14) keeps base §8.1 step 7 as it is (ST-HB-W1, or ST-HB-W2 and its retries, when the step is reached,
with no Enter before the write: line mode serves pipes and the tests, so the base rows' answer lists do not change),
then ST-W-L1; ST-W-01, ST-W-01c, ST-W-01b and ST-HB-W4 are TUI texts.

### T9.4 Wallet check

§T10.3; its screen continues the `Hand-back` screen (§T9.3).

### T9.5 End

Unnamed. "An I9 is at the closing-out path" decides every case below (a renamed one, §T7.4, is not). With no I9 at
the closing-out path (the check skipped, or its result renamed by a later change, §T7.4): ST-END-01, whose Enter ends the session: the wipe,
the restore, ST-END-02, exit 0. With an I9 at the closing-out path holding `result fail` (the holder chose Skip after a
failed check, §T10.3): ST-END-01 the same, its `<result>` `failed`, with ST-CL-02 not shown. ST-END-01's `<result>` and
ST-END-02's `<next>` are `skipped` with no I9 at the closing-out path and `failed` with that one. Going back from `End`
is allowed as from any row (§T5.2, §T5.3), after a pass too.

With the closing result written and `result pass`, the **success screen** (W1T Q4, Q10: "This is good enough"; it
replaces draft 3's STOP-T2 screen) in place of ST-END-01. A passing run opens it at once (§T10.2). Its lines, in order:
1. ST-END-05, drawn in reverse video across the body's width (as ST-T-01 on row 1), then an empty line;
2. one ST-END-07 line per seat of the wallet card that a seed of this sitting fills, ascending `<j>`: form (a) for a
   seat a key of this sitting fills (a brought, drawn or grown key: the `@<j>` of each of its `record` lines in I2);
   form (b) for I2's `hot-seat @<j>`; then one form (d) per root, in plan order; then, iff the hand-back has a `hot`
   block, form (e); then an empty line. Which seed fills which seat is read from the hand-back this session wrote last
   and from I8, never from the runs' lines, and each such line stands because §T10.2 step 3 found that seat of the
   card holding that key (a pass means step 3 found nothing);
3. for each seat an I8 `record` line fills (a key record typed in mr-gui; W1T Q10, Q12), ascending `<j>`: ST-END-13,
   then ST-END-14's steps (1) … (4), then ST-END-15, then an empty line (STOP-T5 as ruled). Their fills come from that
   `record` line, `[<fp>/<path>]<key>`: `<fp>` its 8 hex digits; `<path>` its path as written there (no `m/`); `<j>`
   the seat's number. So every seat of the card has exactly one form (a), (b) or ST-END-13 block;
4. ST-END-10, then an empty line;
5. ST-END-12; then the input line, whose Enter ends the session as ST-END-01's does (the wipe, the restore,
   ST-END-02 with its `passed` `<next>`, exit 0).

The body scrolls as any body taller than its rows (§T3.3 item 5; the key line then shows ST-T-05). Line mode prints the same lines on stderr in
place of ST-END-01, then reads the line ST-END-01 reads.

## T10. The wider closing check (R2, R4, R5, R10)

### T10.1 I8 (replaces base §7.1's grammar and its first paragraph)

```
refugium-closing-in 1
network <net>
plan-id <the plan's>
plan-sha256 <the hand-back's>
handback-sha256 <64 lowercase hex>
card <mr1 string>                 (one or more)
record @<j>=[<fp>/<path without m/>]<xpub>   (zero or more)
arg <word>                        (zero or more)
```

- `handback-sha256`: SHA-256 of the hand-back file's bytes as mr-gui read them, the hand-back it minted from (R10).
- `card`: the wallet card's strings, one per line, in their order (one line for a one-string card).
- `record`: one per seat of the card that no plan key fills (a seat mr-gui filled from a key record typed in
  mr-gui), ascending `<j>`, each a valid `--keys` value (base §5's `record` form). A seat a plan key or the
  phone wallet seed (`hot-seat`) fills has no `record` line.
- `arg`: exactly when the hand-back has a `hot` block: base §7.1's parentage-form words, unchanged.
- The version stays 1: no release has shipped I8 (W1 and W2 are both unmerged), so no reader of the old
  grammar exists.
- `record` and `arg` are "one or more"/"zero or more" repeating lines of base §4.1 (`record`, `arg`, `card`
  repeat); a line out of this order is ST-FILE-10, as the base says.

### T10.2 What is checked, and how

On each closing file read (§T10.3) and accepted (§T10.4), two runs of `mr_codec::api::verify` (K15 of the
base), each on the session's worker thread with the plan's network, then the seat map check, in this order:

1. **The card form, every sitting seed against its seat.** A `VerifyRequest` built field by field (not from an
   argv): `card` = I8's `card` values; `seeds` = the words of every seed of this sitting that fills a seat, a
   passphrased one included, in base §8.1's order (brought, drawn and grown keys; the phone wallet seed last, iff
   the plan has `hot-seat`), comma-separated as `--seeds` takes them; `passphrase` = one `<n>=<passphrase>` per seed
   of `seeds` with a non-empty passphrase, `<n>` its position in `seeds` (from 1), ascending `<n>`, the passphrase
   from RAM (the card form reads it by §T19.4's mr-codec erratum); `keys` = I8's `record` values, in order; every
   other field empty or `None`. (No seed of this sitting is given as a key record: a record fills a seat untied on
   a card mr-gui mints, so it would prove nothing, §T19.4.) A root fills no seat: it is checked through the seeds
   grown from it, whose words are made from the root and its passphrase.
2. **The parentage form** (iff the hand-back has a `hot` block): base §7.1 and §8.7 exactly (I8's `arg` words
   through `mr_cli::parse_cli`, seed L's words and the hot holder's passphrase-free seeds in `--seeds`, seed L's
   passphrase answered from RAM).
3. **The seat map** (no `mr` run; C-1 of review r1, its fix text): mr-sitting decodes I8's card (`mr_codec` decode,
   the plan's network) and checks that (i) for every `record @<j>` line of a key in the hand-back this session
   wrote last, and for its `hot-seat @<j>`, the card's seat @j has that key's letter, the fingerprint of that
   `record` line and its path; (ii) every other seat of the card is named by exactly one I8 `record` line; (iii) no
   I8 `record` line names a seat of (i). A seat that breaks (i), (ii) or (iii) prints ST-W-08 (the review's text, §T15.1) and makes the
   result `fail`. How (decided here): the card is `mr_codec::chunked::decode_strings` of I8's `card` values
   (crates/mr-codec/src/chunked.rs@c4778669f:L518) and its seats are `mr_codec::seating::SeatingCard::of`'s
   (crates/mr-codec/src/seating.rs@c4778669f:L102): seat j's letter `letters[j]` (L56), its fingerprint
   `fingerprint(j)` (L254) and its path `paths()[j]` (L244), every card seat of every shape; a `None` fingerprint or an `Err` path breaks (i). For `hot-seat @<j>`
   the key is the phone wallet seed: its letter I2's `hot` line's `<C>` (§T11.1), its fingerprint the `hot-key`
   lines' and its path the plan's `hot-seat` path. ST-W-08's fill is the ST-NAME of the key the hand-back gives
   seat @j (`the phone wallet seed` for `hot-seat`), or `no key of this sitting` for a seat (ii) names. The
   ST-W-08 lines follow the runs' lines, ascending `<j>`, one per seat. A card that does not decode is not checked
   here: the card form's own refusal has made the result `fail`. (iii) cannot be met by a file §T10.4 accepted
   (ST-CI-09 refuses it first); it stays the check's own statement. (iv) A seat @j that (i) names and the card does
   not have is broken as (i) is (ST-W-08 for it, keeping `<name>`). Why: the card form does not refuse a given
   seed whose letter no seat uses (it warns "fills no seat of this card: not checked here", E50 option A,
   crates/mr-codec/src/seating.rs@c4778669f:L5254-5289) and passes a seat a record fills ("only filled", exit 0),
   so its exit code alone cannot say which seed fills which seat, and `api::verify` returns no seat map.
   (v) An I8 `record @<j>` line for a seat the card does not have is not the seat map's: the card form refuses it
   (``mr: `@<j>=` is refused: this card has <n> seats``, crates/mr-codec/src/app/seat.rs@c4778669f:L752-763), so
   the result is `fail` with no ST-W-08 for it (build readings 8, ruled by the architect 2026-11-19).

The screen shows ST-W-04; then ST-W-05 and the card form's lines (base §8.7's rule for "the parentage form's
lines": each `Io` stderr line as it comes, then the report's lines in `printed()` order, then for a failure
`mr: <message>`); then, for a `hot` hand-back, ST-W-06 and the parentage form's lines by the same rule. Then the
seat map's ST-W-08 lines, if any. The result is `pass` iff every run exits 0 and step 3 finds nothing (a run ending
"verify: passed, but …", exit 0, is a pass of that run: its lines say what it could not tie, and step 3 has tied
every seat the hand-back fills). Then I9 is written (§T10.6's grammar; base §7.2's "`pass` iff the parentage form's exit
code is 0" is replaced by this rule; ST-CL-06, or ST-CL-07 and Enter tries
again). For a pass: in the TUI `End` opens at once on the success screen (§T9.5; W1T Q4: "If clicking yes and wallet
verifies, a loud success message …"), and nothing is locked (§T5.3); line mode prints ST-CL-03, then the success
screen's lines (§T14). For a fail (W1T Q8, Q9): once ST-CL-06 is printed, the I8 is renamed: the entry at the closing-in path, iff its
(device, inode) is still the file this run read, is renamed `<closing-in>.failed` with `rename(2)`, which replaces an
earlier `<closing-in>.failed` (only the last failed I8 stays, as only the last run's I9 does); a newer file there
(another inode: mr-gui writes I8 atomically, §T19.3) is left for the next poll to read. A rename that fails prints
ST-W-10, and Enter tries it again (as ST-CL-07, E-SIT-26; keys §T4); the screen does not poll until it succeeds. Then
ST-W-11 when the run printed no ST-W-08 line, then ST-CL-04, then ST-W-07, and the screen goes on waiting (§T10.3). The
I9 is written before the rename, so a stop while ST-W-10 waits leaves the `result fail` file for mr-gui to read.

**Each run's result file** (STOP-T2b, decided): every run that ends writes I9 to the closing-out path as its last step (a run a stop cuts short writes none, §T8), and
replaces the file of the run before it (the atomic write of E-SIT-46, whose rename replaces an existing file); ST-CL-06
is printed after each. Only the last run's file stays on disk; no run's file is renamed or numbered. The closing-out
path must not exist when the session starts (ST-START-07), as before.

**The worker and a run in flight** (review r3 I-4): the worker thread runs steps 1-3 and nothing else; it writes
nothing to the terminal or to disk, and hands each `Io` line as it comes, then its result, to the main thread, which
draws the lines (§T3.4) and writes I9. A run is **in flight** from ST-W-04 until the I9 write returns (ST-CL-06 or
ST-CL-07 drawn). What keys do then: §T10.3 (TUI), §T14 (line mode).

### T10.3 The waiting screen (R2, R4)

`Wallet check`, unnamed, continuing the `Hand-back` screen (§T9.3; W1T Q4): ST-W-01, ST-W-01c, ST-W-01b or ST-W-01d (as §T9.3 chose it
when the screen was entered), an empty line, ST-HB-W4 (or ST-HB-W3), an empty line; then the **wait lines**: ST-W-02
and ST-W-03 while no Refugium wallet file is found (W1T Q5: Skip is offered while waiting), or ST-W-09 in their place
once one is found (W1T Q6, Q7); then one status line (empty at first); then the lines of the last run, if any (§T10.2).
Key line: §T4 (ST-T-08 while ST-W-02 is shown, ST-T-15 while ST-W-09 is). No input line. In practice mode ST-PR-10 or
ST-PR-11 follows the wait lines (§T12.8). The rows before `Wallet check` are locked until a result or a Skip
(§T5.3).

The screen polls (`poll(2)` on stdin, 500 ms timeout): after each timeout or key, `stat` on the closing-in
path. The file is read when it exists and its (device, inode, size, mtime in ns) differs from the last read's,
or at the screen's first poll when it exists. A read that is refused (§T10.4) puts the refusal's text in the
status line (replacing the one before), ST-W-02 and ST-W-03 stay (or come back in place of ST-W-09), and the screen goes
on polling. A read that is accepted is **found**: the status line is emptied and ST-W-09 replaces ST-W-02 and ST-W-03
(no Skip and no `n` once a file is found, W1T Q6). The poll goes on while ST-W-09 is shown: a file that differs is read
by the same rule (accepted: ST-W-09 stays; refused: as above); no file at the closing-in path any more: ST-W-02 and
ST-W-03 come back. Enter on ST-W-09 runs §T10.2 on the bytes last accepted, on the same screen, below the status line
(W1T Q7: the holder takes part; nothing else starts a run in the TUI). After a pass `End` opens (§T10.2) and the poll
stops. After a fail (W1T Q8, Q9) the screen stays open: the run's lines, ST-CL-06, ST-W-11 or the ST-W-08 lines,
ST-CL-04 and ST-W-07 stay shown; the failed I8 is at `<closing-in>.failed` (§T10.2), so ST-W-02 and ST-W-03 show again
until mr-gui writes a new Refugium wallet file; the poll goes on with the last-read memory kept; a refusal of the next
file goes to the status line and leaves the shown run as it is; a new run (Enter on its ST-W-09) clears the lines of the
run before and shows its own, below the status line, as the first run did. So a failed check may be run again as often
as mr-gui writes a new file, and the result file of each run is §T10.2's. `s` (Skip), while ST-W-02 is shown (before
any run or after a failed one): the screen ends with no further check, and nothing is locked any more (W1T Q14). With
no I9 at the closing-out path (none written, or the last renamed, §T7.4), `End` shows ST-CL-02 above ST-END-01. After
a fail the last run's I9 (`result fail`) stays, and `End` shows ST-END-01 with its `failed` result and without ST-CL-02
(§T9.5). Esc, Ctrl-G, Ctrl-Q, PgUp, PgDn: §T4. Going back from the waiting screen (after a fail, or to browse the
locked list) and returning starts the wait again (the last-read memory cleared). Returning to `Wallet check` after a pass
with no change since (§T5.3) polls nothing and runs nothing: the screen shows ST-W-01, ST-W-01c or ST-W-01b, ST-HB-W4, then
ST-CL-03 and ST-UI-01, and its Enter opens `End`.

**While a run is in flight** (§T10.2; review r3 I-4): the closing-in path is not polled, so a closing file written
meanwhile is read at the first poll after the run, by the rule above. The main thread waits on stdin and on the
worker's lines for at most 500 ms at a time, reads the terminal size after each wake (§T3.2) and redraws; the key line
is ST-T-14. On the waiting screen itself Ctrl-Q and Ctrl-C open the quit overlay (§T8), Ctrl-G the glossary, PgUp and
PgDn scroll the body; every other key, `s`, Esc and Enter included, is read and dropped: it does nothing, then or
later. Bytes still unread on stdin when the run ends are read under this rule before ST-CL-06 or ST-CL-07 is drawn, so
no key pressed during a run acts on its result: a passing run always opens `End`'s success screen, whose Enter is then
taken only from a key pressed after it is drawn, and after a failed run `s` is taken from the next key on. Below 80 x 24 the run goes on: ST-T-02 alone, keys as §T3.2; the run's
lines and result are drawn when the size is back. The poll and a run go on under the quit overlay and the glossary;
while the step list has the focus the closing-in path is not polled, so no file is found until Esc gives the focus back
to the waiting screen (and Esc is dropped during a run, so the list never takes the focus in one).

Closing paths (replaces base §3.1's `--closing-in` and `--closing-out` rule): both flags are optional for every
plan; either one without the other stays clap's `requires` error (exit 2). Without them the paths are
`<hand-back's folder>/refugium-closing-in-<plan-id>.txt` and `<hand-back's folder>/refugium-closing-out-<plan-id>.txt`
(W2's names, W2:L227). Base §3.3 step 3's ST-START-07 applies to the closing-out path, given or not. ST-START-08
and ST-START-09 are withdrawn (§T15.2).
Each default path is the hand-back's path with its last component replaced, so `--hand-back hb` gives
`refugium-closing-in-<plan-id>.txt` in the current folder (never a path under `/`); it is printed as so built
(build readings 3, ruled by the architect 2026-11-19).

### T10.4 Refusals of a closing file (replaces base §8.7's second paragraph's refusal list)

In this order, each in the status line: the file cannot be read, or breaks §4.1's or §T10.1's grammar (ST-CI-01);
its `plan-id`, `plan-sha256` or `network` is not the plan's (ST-CI-02, the first that differs, in that order); its
`handback-sha256` is not the SHA-256 of the hand-back this session wrote last (ST-CI-06); an I8 `record @<j>` line for
a seat the hand-back fills (a key's `record @<j>` or its `hot-seat @<j>`; ST-CI-09, the least such `<j>`); `arg` lines with no `hot`
block in the hand-back (ST-CI-07); a `hot` block and no `arg` line (ST-CI-08); then, with `arg` lines, base
ST-CI-03, ST-CI-04, ST-CI-05 and ST-CI-02 (`network`) in the base's order. A card that does not decode, a seat that
differs, and every other failure are the runs' own lines and a `fail` (§T10.2), not a refusal.

### T10.5 Base texts this section changes

Base ST-CL-01 is withdrawn (ST-W-01 … ST-W-03 replace it); ST-CL-02, ST-CL-03 and ST-CL-04 are rewritten (§T15.1).
Base §8.1 step 8 reads "**Wallet check** (§T10), every plan". Base §8.7's "With no `hot` block nothing waits" is
withdrawn.

### T10.6 I9 (replaces base §7.2's grammar)

```
refugium-closing-out 1
network <net>
plan-id <the plan's>
plan-sha256 <the hand-back's>
closing-in-sha256 <64 lowercase hex>
result <pass|fail>
```

- `closing-in-sha256`: SHA-256 of the I8 bytes the run checked (the file's bytes as §T10.4 read and accepted
  them, read once). mr-gui takes a result as its card's only when this is the SHA-256 of the I8 it wrote last
  (W2 §W2-12, W2-C-09), so a result left from an earlier card, or one written by a run on an I8 that mr-gui has
  since replaced, is never taken for this card (rw#144 s1 I-1; architect rw144-i1-i2, 2026-11-20).
- The version stays 1, as §T10.1's: no release has shipped I9.
- A missing line is ST-FILE-06, a bad value ST-FILE-09 with the rule `closing-in-sha256 is 64 lowercase hex
  digits`, a line out of order ST-FILE-10, as base §4.1.

## T11. Hand-back (I2) changes

### T11.1 The `hot` line (R6)

Base §5's grammar line `hot <L> <12|24> <i> <word 1>` reads `hot <L> <12|24> <i> <C>`; in its bullet, "the child's
word 1" reads "`<C>`, the child's own letter, A to P (the top 4 bits of its entropy; ST-HOT-04's `<C>`)". A
`<C>` that is not one capital letter A-P is ST-FILE-09 with `<rule>` `the hot child's letter is one capital letter
A to P`. No word of the phone wallet seed is written anywhere: the hand-back holds no secret. Base §12.2's "the
hot block's child's letter (from its word 1)" reads "(its `<C>`)".
A `hot` line without four fields, or with a bad `<L>`, `<12|24>` or `<i>`, is ST-FILE-09 with `<rule>`
`hot is a letter A to P, 12 or 24, an index (0 to 2147483647, no leading zero) and the child's letter A to P`; base
§5's "`<word 1>`: a word of the BIP-39 English list." reads "`<C>`: one capital letter A to P." (build STOP-B1,
ruled by the architect 2026-11-19).

### T11.2 The `practice` line (R7)

After `networked`, an optional header line `practice yes`, written iff the session is a practice run (§T12);
absent otherwise, so a real hand-back's bytes do not change. A `practice` line with any value but `yes` is
ST-FILE-09 with `<rule>` `practice is yes, or the line is left out`. `verify` and `create --root-record` read a
`practice yes` hand-back as any other (both are signet-only in practice, by the network check: base ST-HB-02,
ST-RR-03).

### T11.3 A hand-back written again

§T7.4: the old file is renamed `<path>.replaced-<k>` before the new one is written at `<path>`. The new file's
bytes follow base §5 from the session's state at that time.


## T12. Practice mode (R7, R8, R9, R11, R12)

### T12.1 Starting it

`mr-sitting practice [<case>] [--dir <folder>]` (a fifth subcommand; base §3.1 gains it, and `glossary`, §T13.1, the sixth; base §3.2's "all four subcommands" reads "all six"):
- no `<case>`: prints ST-PR-03 on stdout (one line per case of §T12.6, in its order) and exits 0, with no
  hardening, no lock, no file read (it reads no secret; walk 3's rule, base E-SIT-48);
- `<case>` not a case of §T12.6 (exact, case-sensitive): ST-PR-06, exit 2, before any hardening;
- `<case>`: the case's files are read from the binary (§T12.6: built in with `include_bytes!`); a case whose
  plan's `network` is not `signet` is ST-PR-04, exit 2 (the library has none; the check stands, row
  `ms_w1t_practice_mainnet_refused`). The folder: with `--dir`, it must exist (else ST-PR-07, exit 2) and hold
  none of the four file names below (else ST-PR-05 naming the first found, in the list's order, exit 2);
  without `--dir`, the folder `practice-<case>` in the current folder, or `practice-<case>-2`, `-3`, … the first
  name with no entry, created mode 0700. Files, in the folder: `refugium-plan-<plan-id>.txt` (the case's plan,
  written at start, atomically), `refugium-handback-<plan-id>.txt` (the hand-back),
  `refugium-closing-in-<plan-id>.txt` and `refugium-closing-out-<plan-id>.txt` (§T10.3's default paths).
- Then `sit`'s run with that plan and those paths, base §3.3 from step 2, with the practice rules below.
  Exit codes: `sit`'s (base §3.2), plus 2 for ST-PR-04 … ST-PR-07.
- After the checks above and before base §3.3 step 2, the folder (without `--dir`) is made and the plan file
  written; a failure of either is ST-PR-12 naming that path, exit 2. The practice files' paths print as
  `<dir>/<file>`, `<dir>` as ST-PR-08 names it (ST-PR-05's `<path>`, the hand-back's, the closing paths', ST-PR-10's).
  ST-PR-03's first line prints `<case>` as is: there it names the argument and is no fill. `--dir` without `<case>`
  is clap's `requires` error (exit 2). The `--help` lines (clap doc lines in `crates/mr-sitting/src/main.rs`), from S34:
  the top line reads "`mr-sitting`: the plan-driven sitting, `verify`, `root`, `child`, `practice`, `glossary`" (§T13.1's
  with `practice`, which the subcommand list puts before `glossary`, as base §3.1 orders them); `practice`'s line reads
  "Run a practice sitting on signet from a built-in case (with no case, list them)"; its `[CASE]` argument's "The case
  to run, as mr-sitting practice lists it"; `--dir <DIR>`'s "The folder for the practice files: it must exist and hold
  none of them (default: a new folder practice-<case> here)" (build readings 3, ruled by the architect 2026-11-19).

### T12.2 What practice changes in the session

> **Erratum E-KD-9** (S3, `design/SPEC_sitting_kit_day.md` §K15): applied: items 2 and 3 are S3's text; K-numbered sections are S3's.

1. The banner is ST-PR-01 (§T12.4); the footer has the practice line (§T12.5).
2. Every answer the base asks but the prompts of the `Steel plates` row (K7.8), which have no pre-fill, is pre-filled from the case (§T12.3): in the TUI it is already in the input line
   (a passphrase shown in clear: practice values are published), or, on the live dice screen, the rolls are
   counted as if typed; Enter takes it (a multi-line input's pre-fill whole: that Enter also ends the input).
   In line mode the prompt line ends with ST-PR-09 and an empty line takes the pre-fill (for a multi-line
   input: an empty first line takes it whole, the input's ending empty line included, whether the pre-fill
   has one line or several), so line mode cannot change a pre-filled
   passphrase to an empty one (the TUI can). Typing anything else is a change (§T12.4).
3. Plates: shown as the base shows them, with ST-PL-01 (K11) when `Steel plates` is listed; ST-PF-11 (K11) says not to
   engrave them by hand; the `Steel plates` row writes the practice payload to the emulator file (K7.8), never to a
   SeedHammer.
4. The hand-back gains `practice yes` (§T11.2).
5. The wallet check uses the library's closing file when the run matches (§T12.8).
6. Every other rule (network test, lock, wipe, refusals, going back) is `sit`'s.

### T12.3 The fixed practice value and what is derived from it (R8)

The practice value is the ASCII string `mr-sitting practice 1` (published here). For a seed label X (`root <n>`,
`key <L>`, `brought <person>`; ASCII, one space), its bits are B(X) = SHA-256(`mr-sitting practice 1` ‖ 0x00 ‖ X),
256 bits, most significant first. Vectors (row `ms_w1t_practice_values`; the gate recomputes them):

```
root 1        d3562aadd5ea0c8789669aff0656b639646c1187f9611d2a3ab7fa6cc6c60aac
key C         da544fc2d842ffc85148449af09fb747d71296abd07746e0f4bd83c39f4cf4ea
brought dave  ec886cfc1958ad9453bbf8b34ade6d807bdb0bb611dc0c6e5f6685d58e757bd5
brought erin  1c6861df70df46f71c09b9c88810f66b9c55cd4f518e46bf89a007d0830ef399
```

Pre-fills, with N = 237 (root) or 252 (drawn), b_k the k-th bit of B(X) from 0:
- method: the case's `method` digit (§T12.6);
- coins (`3`): N characters, `H` for a 1 bit and `T` for a 0, bits b_0 … b_(N-1), in lines of 50 characters;
- dice, hand-checkable (`1`): one roll per bit pair (b_0 b_1), (b_2 b_3), …: 00 -> `1`, 01 -> `2`, 10 -> `3`,
  11 -> `4`; for odd N the last bit alone: 0 -> `5`, 1 -> `6` (base §9.2's map read backwards; 119 rolls for a
  root, 126 for a drawn seed); line mode: lines of 50 digits;
- dice, hashed (`2`): 99 digits, digit k = 1 + (byte k mod 6) of D = SHA-256(P ‖ 0x00 ‖ X ‖ 0x00 ‖ `dice 0`) ‖
  SHA-256(P ‖ 0x00 ‖ X ‖ 0x00 ‖ `dice 1`) ‖ SHA-256(… `dice 2`) ‖ SHA-256(… `dice 3`) (P the practice value), in
  lines of 50 digits;
- pills (`4`): a drawn seed: ST-D-13a's 7 flips = b_0 … b_6 as coins; ST-D-13b's 22 words = the BIP-39 English
  words of b_7 … b_248, 11 bits each; ST-D-13c's 3 flips = b_249 … b_251 (so its entropy equals the coins
  pre-fill's, as base row `ms_sit_drawn_pills_equals_coins` holds); a root: the 22 words of b_0 … b_241;
- a brought seed `brought <person>` with the case's `words <n> <L>`: entropy = L's 4 bits ‖ b_0 … b_251 (24
  words) or ‖ b_0 … b_123 (12 words), with the BIP-39 checksum; its words, on one line; ST-BR-08: `y`;
- a passphrase, `passphrase yes`: `practice-<X with each space as ->` (e.g. `practice-root-1`,
  `practice-key-C`, `practice-brought-dave`), both prompts; `passphrase no`: empty, both prompts; with
  `mismatch yes` (only with `passphrase yes`): the first pair is the value then `<value>-typo` (ST-PP-04
  follows), the second pair the value twice;
- ST-HOT-09: `n`; ST-HOT-06 (a `hot ?` case): the 24 words of the brought parent's BIP-85 child (with the
  parent's passphrase) at the case's `index <i>`, on one line;
- ST-PL-02: `y`; ST-PL-12: the case's `new-plate`; ST-PL-03 and ST-PL-14: the plate's seed's words, one line;
- ST-PL-15 and ST-PL-16: the seed's passphrase (as above), or, with `check wrong-passphrase`, the first time
  `practice-<X with each space as ->-wrong` (ST-PL-08 follows), then ST-PL-09: `a`, then the right one;
- every Enter-only screen (ST-UI-01): Enter.
- the `Plates password` row (§T9.2; plates r2's practice values, replacing plates r1's P6): X = `plates`, B(`plates`) =
  `6eaa24145336cc618f0833ab6a9bb1969d4453f560113f795d7444618f703012`. Count: empty (6); source: empty (0), and in practice
  the `0` draw is B(`plates`)'s first N bits in place of the random source (practice values are published); a hand
  source chosen in practice is pre-filled as a seed's is above, from B(`plates`) and this N (coins: N characters;
  dice, hand-checkable: the bit pairs; pills: the n words are the draws; dice, hashed: m + 1 digits of D with X =
  `plates`, m = ceil(N / log2 6)); the check: words a and b. Values (BIP-39 English list, SHA-256 `2f5eed53…dbda`):
  6 words `huge eye agree please holiday cotton`, check positions 1 and 5 (pre-fill `huge holiday`); the coins
  `THHTHHHTHTHTHTHTTTHTTHTTTTTHTHTTTHTHTTHHTTHHTHHTHHTTHHTTTHHTTTTHHT` and the 33 rolls
  `234333331321122122141423414123123` give the same 6 words; dice, hashed, 27 digits `623651134332156664621114441` give
  `coyote exercise alter magnet vivid icon`; 12 words `huge eye agree please holiday cotton destroy all problem feel
  unaware coffee`, check positions 4 and 11; dice, hashed, 53 digits
  `62365113433215666462111444152444135614665346353161132` give `sad calm income crater eyebrow match faint typical
  abandon roast theme hidden`.

Everything else (grown seeds, the phone wallet search, fingerprints, records, the hand-back) is the session's
own work on these inputs, so a fresh run matches the library's files (§T12.7).

### T12.4 The banner and a changed run (R9)

ST-PR-01 from the first screen. An answer taken that is not the pre-fill (a change in the sense of §T7.2, or
any other text typed at a pre-filled prompt and taken) makes the run **changed**: from the next redraw to the
end the banner is ST-PR-02. Going back and re-taking the pre-fill does not undo it.

### T12.5 The practice footer (R11, R12)

One ST-PF text per screen, by the screen's kind (§T15.1's ST-PF rows say which). Each has three parts: what
was filled in and where it came from; what a real holder does there; the case it exercises (`<case tags>`).
`<case tags>` is, joined by `, `: the screen's seed's kind phrase (`root <n>`; `drawn seed`; `brought seed, 24
words`; `brought seed, 12 words`; `the creator's grown seed`; `the root holder's grown emergency seed`; `a grown
seed`; `phone wallet seed`); then the phrase of the screen's answer: on a method screen `method <d>`; on a
passphrase screen `passphrase yes` or `passphrase no`, and on its second pair after a scripted mismatch
`passphrase typed differently: refused`; at a plate check's passphrase `plate check, passphrase right` or `plate
check, wrong passphrase: refused`; on ST-PL-12 `new plate yes` or `new plate no`; on the phone wallet screen
(ST-PF-09) and, in a `hot ?` case, at ST-HOT-09 and ST-HOT-06 (ST-PF-10)
`parent passphrase yes` or `parent passphrase no`; none on other screens. The `Plates password` row's screens (§T9.2)
are no seed's: their `<case tags>` is `plates password` alone (ST-PF-22 … ST-PF-27, STOP-T8 as ruled). Example:
`drawn seed, passphrase yes`.

### T12.6 The library (R7, R9, R12)

Folder `crates/mr-sitting/practice/<case>/`, one per case, five files each: `plan.txt` (I1), `practice.txt`
(the case file, below), `hand-back.txt` (I2, as a fresh run writes it with `made-by mr-sitting 0.0.0
(00000000)` and `networked no`), `closing-in.txt` (I8, as mr-gui would write it from `hand-back.txt` and the
card the generator mints; its `handback-sha256` is `hand-back.txt`'s), `closing-out.txt` (I9, `result pass`).
Plus `crates/mr-sitting/practice/cases.txt`: one line per case, `<case> <description>`, in the order below.

The case file (text rules base §4.1; a reader refuses what they refuse, `<file>` `practice file`):

```
refugium-practice 1
case <name>
plan-id <the plan's>

seed <root <n>|key <L>|brought <person>|hot>   (one block per seed of the sitting, base §8.1's order)
method <1|2|3|4>                 (exactly for a root and a drawn key)
words <12|24> <L>                (exactly for a brought seed: its length and letter)
passphrase <yes|no>              (exactly for a seed base §10 asks one)
mismatch <yes|no>                (exactly with passphrase; yes only with passphrase yes)
new-plate <yes|no>               (exactly for a brought seed)
check <right|wrong-passphrase>   (exactly with passphrase)
index <i>                        (exactly for the hot block of a `hot ?` plan)
```

The cases (the gate reads this block; `-` = the plan's grown key that §10 asks no passphrase; each case's plan is
the shape named, with the plan-id given and the changes listed):

```
case full-1 plan 70000001 shape full hot B 12 hot-plate yes
  brought dave: words 24 K, passphrase no, new-plate yes, check right
  brought erin: words 12 M, passphrase yes, mismatch yes, new-plate no, check right
  root 1: method 3, passphrase yes, mismatch yes, check wrong-passphrase
  key B: grown-creator, passphrase yes, mismatch no, check right
  key D: grown-other
  key E: grown-emergency, passphrase no, check right
  key C: drawn, method 1, passphrase yes, mismatch no, check right
case full-2 plan 70000002 shape full hot B 24 hot-plate no
  brought dave: words 24 K, passphrase yes, mismatch no, new-plate no, check right
  brought erin: words 12 M, passphrase no, new-plate yes, check right
  root 1: method 1, passphrase no, check right
  key B: grown-creator, passphrase no, check right
  key D: grown-other
  key E: grown-emergency, passphrase yes, mismatch yes, check right
  key C: drawn, method 3, passphrase no, check wrong-passphrase
case full-3 plan 70000003 shape full hot C 12 hot-plate yes
  brought dave: words 24 K, passphrase no, new-plate no, check right
  brought erin: words 12 M, passphrase yes, mismatch yes, new-plate yes, check right
  root 1: method 2, passphrase yes, mismatch no, check right
  key B: grown-creator, passphrase no, check right
  key D: grown-other
  key E: grown-emergency, passphrase yes, mismatch no, check right
  key C: drawn, method 4, passphrase yes, mismatch yes, check right
case full-4 plan 70000004 shape full hot C 24 hot-plate no
  brought dave: words 24 K, passphrase yes, mismatch yes, new-plate yes, check right
  brought erin: words 12 M, passphrase no, new-plate no, check right
  root 1: method 4, passphrase no, check right
  key B: grown-creator, passphrase yes, mismatch yes, check right
  key D: grown-other
  key E: grown-emergency, passphrase no, check right
  key C: drawn, method 2, passphrase no, check right
case brought-phone-1 plan 70000005 shape hotq hot ? hot-plate yes
  brought dave: words 24 K, passphrase yes, mismatch no, new-plate yes, check right
case brought-phone-2 plan 70000006 shape hotq hot ? hot-plate no
  brought dave: words 24 K, passphrase no, new-plate no, check right
case one-seed plan 70000007 shape c hot none hot-plate none
  key C: drawn, method 3, passphrase no, check right
```

Shapes (signet; each plan's header `refugium-plan 1`, `network signet`, `plan-id <the case's>`):
- **full**: base §4.4's `plan-full.txt` with `letters B,D,E` for root 1; a block `key E` (`person
  alice-emergency`, `role creator`, `make grown root 1`, `seat @5 m/270028h/1h/5h`) after `key D`; a block
  `key ?` (`person erin`, `role heir`, `make existing`, `seat @6 m/270028h/1h/6h`) after dave's; the hot block
  `hot <L> <len>` as the case says, `hot-holder` the parent's person (alice for B, bob for C), `hot-floor none`,
  `hot-taken B,C,D,E`, `hot-plate` as the case says, the four signet `hot-path` lines.
- **hotq**: base `plan-hotq.txt` (base §18.1) with `hot-plate` as the case says.
- **c**: base `plan-c.txt`.

Each shape's plan also gains, after its key blocks (§T19.7), one block per extra seat (below), ascending `<j>`:
`record-seed extra<j>`, `role` as that seat's `--role` below (`creator` for the least `<j>` when no plan key of the shape
is a creator, else `cosigner`), and `seat @<j> m/270028h/1h/<j>h`; so a practice sitting shows ST-START-12 as a real one
with record seats does (BYO, decided there: practice mirrors a real sitting).

**Cards** (review r1 I-3's text, with the letter rule decided here). Each case's card: template
`wsh(sortedmulti(<k>,@0,…,@<n-1>))`, `<n>` = 1 + the plan's highest seat number (`hot-seat` included), `<k>` = 2
(every shape has at least two seats: full 7, hotq 5, c 2); every seat no plan key fills is filled by the `--keys`
record at that seat's path `m/270028h/1h/<j>h` of the extra seed X(<j>) = the BIP-39 words of B(`extra <j>`)
(§T12.3's B), 24 words, no passphrase, with role `--role extra<j>=cosigner:<its letter>` (when no plan key of the shape has role `creator`, the extra seat
of the least `<j>` takes `--role extra<j>=creator:<its letter>` instead of `cosigner`); the extra seat's letter is
the one its words give; each plan key on the card is listed by `--role <person>=<role>:<letters>` with its
hand-back key block's person and role, one `--role` per (person, role), the letters in hand-back order, except
that the plan keys of role `creator` share one `--role`, named by the first one's person in hand-back order
(`create` takes one creator role: `alice=creator:B,E` in the full shape), and that a plan key of role `heir`
that is the hot child's parent is listed as `cosigner` (`create` refuses an heir that lists the hot child's
parent, and a parent no role lists; STOP-S34-A as ruled: `dave=cosigner:K` in the `hot ?` cases; the plan,
the hand-back and every screen keep `heir`); `--seat-map` the seats' letters in seat order; `--preset none --height 1000000 --time
1900000000 --no-other-cards-on-these-paths`; with a root, `--root-record <hand-back> --root-first-card --same-seed`;
with a hot block, the flags but `--role` of base row `ms_sit_closing_ready_pass`'s helper (crates/mr-sitting/tests/closing.rs,
`mr_create`), its `--hot-record` in the letter form `<L>/<len>/<i>=<C>` (§T19.1), and `Alice's phone` as the hot
wallet's name on stdin; I8 gets one `record` line per extra seat, ascending `<j>`. Extra seeds' letters: B(`extra
0`) … B(`extra 3`) give O, G, B, M (the gate recomputes them); an extra seat whose letter would be a plan key's,
the hot child's or an earlier extra seat's takes the label `extra <j> <t>` instead, for the least t = 1, 2, … whose
letter clashes with none (decided here: the labels are published, so any
deterministic rule keeps the library reproducible; none clashes in the c shape, letter C; the hotq shape's letters
are K and the found child's, known only once the generator has run, hence the rule). The same rule mints the
cards of rows `ms_w1t_wide_check_no_hot`, `ms_w1t_wide_check_passphrased`, `ms_w1t_wide_check_wrong_seat`,
`ms_w1t_fail_then_retry`, `ms_w1t_fail_then_change`, `ms_w1t_skip_passphrased`, `ms_w1t_success_screen` and
`ms_w1t_success_screen_plate_skipped` from their sessions' hand-backs (the plan's own seats; plan-c's seat @0 is
extra 0's, letter O), and those rows' variants say only what they change; base row `ms_sit_closing_ready_pass`'s
helper keeps its own template (`sortedmulti(3,…)`).

`check` of a grown key with a passphrase (key B and key E of the full shape, which have no plate of their own,
base §11.1) drives that key's ST-PL-16 on its root's plate check (base §11.2 step 3), not a plate of its own.

The hot block's `index` (`hot ?` cases) is written by the generator: the least i in 0 … 15 at 24 words whose
child's letter is neither the parent's (K) nor taken (base §8.5's taken set). Descriptions (`cases.txt` and
ST-PR-03), exact: `full-1` `every kind of seed; passphrases on root 1, seeds B and C and erin's; two passphrases
typed differently; a wrong passphrase at root 1's plate check; phone wallet from seed B`; `full-2` `every
kind of seed; passphrases on seed E and dave's; a passphrase typed differently; a wrong passphrase at seed C's
plate check; phone wallet from seed B, no plate`; `full-3` `every kind of seed; passphrases on root 1, seeds E
and C and erin's; passphrases typed differently twice; phone wallet from seed C`; `full-4` `every kind of seed;
passphrases on seed B and dave's; passphrases typed differently twice; phone wallet from seed C, no plate`;
`brought-phone-1` `a brought seed with a passphrase and its phone wallet`; `brought-phone-2` `a brought seed
with no passphrase and its phone wallet, no plate`; `one-seed` `one drawn seed, no phone wallet`.

### T12.7 Generator, coverage rule and tests (R9, R12)

- **Generator**: `scripts/practice-library.sh` runs `MR_PRACTICE_WRITE=1 cargo nextest run --locked -p mr-sitting -E
  'test(/(^|::)ms_w1t_practice_library_current$/)'`; with `MR_PRACTICE_WRITE=1` the row writes every case's five files
  and `cases.txt` (from this section's block, kept as `crates/mr-sitting/practice/cases.in`, the gate checking the
  two agree), else it builds them in memory and fails on any byte that differs from the committed files. It
  builds each `hand-back.txt` by running the case through the session in line mode with every pre-fill taken,
  and each card by `mr_codec::api::create` from the plan and hand-back by §T12.6's **Cards** rule; a case `create` refuses is a build STOP, reported, never a changed case.
- **Tags** (computed by `practice::tags(case) -> BTreeSet<String>` from the case file and plan, never read from
  a file): for each seed block, its kind K (`root`; `drawn`; `brought24`, `brought12`; `grown-creator`, a grown key
  whose role is `creator` and person its root's; `grown-emergency`, the root holder's grown emergency key, base
  §8.4; `grown-other`, any other grown key): `pp:<K>:<yes|no>` (K with a passphrase line), `method:<root|drawn>:<d>`,
  `mismatch:<K>` (mismatch yes), `check-wrong:<root|key>` (check wrong-passphrase: `root` for a root's block,
  `key` otherwise); pairs: `pair:root+grown-creator:<r>/<g>` and `pair:root+grown-emergency:<r>/<g>` (`<r>` root 1's
  passphrase, `<g>` that key's), `pair:root+grown-other:<r>` (a case with a grown-other key); hot:
  `hot:<none|letter|brought>`, `hot-plate:<yes|no>` (hot cases), `pair:hot-parent:<K>:<yes|no>` (the parent's kind
  and passphrase); `new-plate:<yes|no>` (brought blocks).
- **Coverage rule**: the union of every case's tags holds every tag of the required set: `pp:<K>:<v>` for K in
  {root, drawn, brought24, brought12, grown-creator, grown-emergency}, v in {yes, no} (12); `method:root:<d>` and
  `method:drawn:<d>`, d in 1-4 (8); `mismatch:<K>` for the same six K (6); `check-wrong:root`, `check-wrong:key`
  (2); `pair:root+grown-creator:<r>/<g>` and `pair:root+grown-emergency:<r>/<g>`, r, g in {yes, no} (8);
  `pair:root+grown-other:<r>` (2); `hot:none`, `hot:letter`, `hot:brought` (3); `hot-plate:yes`, `hot-plate:no`
  (2); `pair:hot-parent:<K>:<v>` for K in {drawn, grown-creator, brought24}, v in {yes, no} (6); `new-plate:yes`,
  `new-plate:no` (2). 51 tags. Not every combination of seeds (not 2^N): each kind's yes and no, each listed pair's
  four (or two) combinations. Row `ms_w1t_practice_coverage_complete` checks it on the committed files; the gate
  checks it on this section's block.
- **End-to-end** (R8, R12): row `ms_w1t_practice_e2e` runs every case, line mode, every prompt answered by an empty
  line, and checks the hand-back, the closing file use and I9 against the library, and that each `mismatch yes`
  printed ST-PP-04 once and each `check wrong-passphrase` printed ST-PL-08 once; `ms_w1t_practice_e2e_tui` runs
  `full-1` through the TUI's frame model with Enter at every screen.

### T12.8 The wallet check in practice

When `Hand-back` writes the hand-back and the run is not changed (§T12.4), and the written bytes equal
`hand-back.txt`'s line for line but the `made-by` and `networked` lines (`hand-back.txt` holds `practice yes`
too), mr-sitting writes the case's `closing-in.txt` at the closing-in path (atomically, base
§3.5), with its `handback-sha256` line set to the SHA-256 of the hand-back it wrote, and the waiting screen shows
ST-PR-10; the screen then finds it (ST-W-09, §T10.3), and Enter verifies it (line mode: ST-W-L1's empty line). Otherwise no closing file is written and the waiting screen shows
ST-PR-11.

## T13. The glossary (`w1-walk-glossary`, R3)

### T13.1 The verb

`mr-sitting glossary [<term>]`: no hardening, lock or file (it reads no secret). No `<term>`: ST-G-01, then
every entry of §T13.2 in its order, each `<term>: <text>` on one line, on stdout, exit 0. A `<term>`: matched
after ASCII case folding, spaces read as `-`, against each entry's term; found: that entry's line alone, exit 0;
not found: ST-G-02 on stderr, exit 2.
The words after `glossary` are one `<term>`, joined by one space (`mr-sitting glossary phone wallet` is
`mr-sitting glossary "phone wallet"`); ST-G-02's `<term>` is that joined text. The verb runs base §3.3 step 1
alone (no stick detection, network test, logging-terminal check or mode). Its `--help` lines (clap doc lines in
`crates/mr-sitting/src/main.rs`): the top line reads "`mr-sitting`: the plan-driven sitting, `verify`, `root`,
`child`, `glossary`"; `glossary`'s line reads "What each term the sitting uses means (every entry, or the one
named)"; its `[TERM]...` argument's reads "The term, in any case; a space reads as -"
(build readings 2, ruled by the architect 2026-11-19).

### T13.2 Entries (each `<term>`: text; ST-G-E01 … ST-G-E21 in §T15.1)

`card`, `seat`, `seed`, `root`, `grown`, `brought`, `drawn`, `hand-checkable`, `hashed`, `coins`, `pills`,
`passphrase`, `ms1`, `plate`, `plates-file`, `phone-wallet`, `bip85`, `hand-back`, `wallet-check`, `fingerprint`,
`practice`, in that order. No holder text of this spec uses "gloss", "parentage", `SEEDS_YOU_HOLD` or "closing
checklist" (walk 18; the gate checks §T15's texts).

### T13.3 The overlay

Ctrl-G (§T4): ST-G-03, then first the entries whose term (or its words: `phone-wallet` as "phone wallet",
`plates-file` as "plates file", `hand-back`, `wallet-check` as "wallet check", `ms1` as "ms1", `bip85` as
"BIP-85", `coins` as "coin") occurs in the current screen's body (ASCII case folded), in §T13.2's order, then an empty line, then
the others in that order. "Occurs" (decided here, review r1 I-8): the folded term or its words are found in the
folded body at a word start, that is at the body's first character or after a character that is not a letter, a
digit or `-` (so `seed` matches "seeds" and "seed's", `root` matches "roots", `card` does not match "discard",
`hand-back` does not match "the-hand-back" … ); the gate computes row `ms_w1t_glossary_overlay`'s list by this rule.
Each entry wrapped to the body width; scrolled by Up, Down, PgUp, PgDn; Esc closes it and the
screen is as it was (its input line kept).
The empty line between the two groups is drawn only when both hold an entry (build readings 2, ruled by the
architect 2026-11-19).

## T14. Line mode

Base §3.7's line mode stands, one-way (no step list, no going back: line mode serves pipes and the tests; a
holder at a terminal gets the TUI), with these changes: the wallet check for every plan is ST-W-L1 (an empty line
reads the closing file now and, when it is accepted, runs §T10.2 at once (line mode has no ST-W-09: the empty line is
its Enter), §T10.4's refusals then print and ST-W-L1 again; after a failed run (ST-W-11 or the ST-W-08 lines, then
ST-CL-04) ST-W-07 prints with its line-mode ending and ST-W-L1 again, the failed I8 renamed `<closing-in>.failed` as
§T10.2 says (ST-W-10 and an empty line to try a failed rename again); after a pass, ST-CL-03 and the success screen's
lines (§T9.5); `skip`, ASCII case folded, trimmed: no
further check, then ST-CL-02 iff no I9 is at the closing-out path (after a failed run its `result fail` stays and `End`
says `failed`, §T9.5); any other answer: ST-W-L1 again), in place of base ST-CL-01's `ready`/`later`. Line mode
reads no input while a run is in flight (§T10.2): a line sent during it is read, in order, by the first prompt after
the run's texts; after a pass that prompt only waits for Enter (any line goes on), so a `skip` sent during a passing run does not skip; practice pre-fills
(§T12.2 item 2); ST-HARD-01 prints as the base says; ST-START-12 prints before ST-START-06's ST-UI-01 when the plan has
a `record-seed` block (§T9.1); the `Plates password` row's texts print on stderr at its place, before the first plate's
ST-PL-01, one line read per answer, with no wait after ST-PW-09 (§T9.2); ST-PL-21 prints on stderr directly after
ST-PL-01 when the plates file was written (§T9.2). When the worker thread of §T10.2 cannot start, ST-W-12 prints, then ST-W-L2 in place of ST-W-L1 until a run starts: its empty line reads the closing file and runs as ST-W-L1's does (a refusal prints, then ST-W-L2 again; after a run that started, the prompts are as after ST-W-L1's empty line).
In practice, line mode prints no ST-PF text (the practice footer is the TUI's, §T3.3 item 6); it prints ST-PR-10 or
ST-PR-11 on stderr once, directly before the first ST-W-L1, and ST-W-L1 ends with no ST-PR-09 (its practice answer is
the empty line, §T12.8) (build readings 3, ruled by the architect 2026-11-19).

## T15. Printed texts

Channels as base §15 (**T** the TUI screen, line mode stderr; **E** stderr; **O** stdout). `<…>` are fills.
Each id occurs once in this table; an id also in base §15 is a rewrite ("replaces the base text").

### T15.1 Texts

> **Erratum E-KD-9** (S3, `design/SPEC_sitting_kit_day.md` §K15): applied: ST-PF-11 is S3's text, ST-PF-21 excludes the `Steel plates` row's screens, ST-PF-28 is added (S3 §K11); ST-PL-21 is withdrawn (E-KD-3).

| Id | Ch | Text |
|---|---|---|
| ST-T-01 | T | `mr-sitting: plan <plan-id> on <network>` (the banner; `verify` has none) |
| ST-T-02 | T | `make this window at least 80 columns wide and 24 rows high: the sitting shows again when it is` |
| ST-T-03 | T | `Enter  Continue    Esc  All steps    Ctrl-G  Glossary    Ctrl-Q  Quit` (mr#270, §T19.9 item K; four spaces between the pairs; replaces `Enter: go on  Esc: steps  Ctrl-G: glossary  Ctrl-Q: quit`) |
| ST-T-03b | T | `Enter  Continue   Esc  Steps   Ctrl-G  Glossary   Ctrl-Q  Quit` (ST-T-03 in three-space form, used in its place when ST-T-03 followed by ST-T-05 is wider than W; §T19.9 item K) |
| ST-T-04 | T | `Up/Down: choose a step  Enter: go to it  Esc: back to this screen` |
| ST-T-05 | T | `    PgUp/PgDn` (four spaces first; appended to ST-T-03 or ST-T-03b; mr#270, §T19.9 item K; replaces `  PgUp/PgDn: scroll`) |
| ST-T-06 | T | `Steps` (retired by mr#270, §T19.9 item L: no step-list pane is drawn, so no box has this title; the id is kept so that no number is reused) |
| ST-T-07 | T | `that step comes later: finish the ones before it first` |
| ST-T-08 | T | `s: skip the check  Esc: steps  Ctrl-G: glossary  Ctrl-Q: quit` |
| ST-T-09 | T | `y: yes  n or Esc: no` |
| ST-T-10 | T | `Up/Down, PgUp/PgDn: scroll  Esc: close` |
| ST-T-11 | T | `kept from before: <what>. Press Enter to keep it, or c to change it` (`<what>`: `the random bits drawn`, `the words typed`, `the phone wallet words typed`, `the passphrase`) |
| ST-T-12 | T | `read the warning above before any seed is made: for real funds, quit now (Ctrl-Q) and run mr-sitting from the mr-sitting-stick on an offline computer` |
| ST-T-13 | T | `locked: the hand-back is written for mr-gui. You can go back once the wallet check has a result, passed or failed.` (W1T Q14, verbatim; §T5.3: drawn over the body region, 114 characters; a Skip also ends the lock) |
| ST-T-14 | T | `verifying the Refugium wallet  Ctrl-G: glossary  Ctrl-Q: quit` (the key line while a run is in flight, §T10.3; 61 characters, 80 with ST-T-05) |
| ST-T-15 | T | `Enter: verify  Ctrl-G: glossary  Ctrl-Q: quit` (the key line while ST-W-09, ST-CL-07 or ST-W-10 is shown, §T4, §T10.3; 45 characters) |
| ST-T-20 | T | step labels: `Start`; `Brought seed`; `Seed <L> (brought)`; `Root <n>`; `Seed <L>`; `Phone wallet`; `Plate root <n>`; `Plate seed <L>`; `Plate brought seed` (§T5.1: a brought key's plate before its letter is read); `Words seed <L>`; `Plate phone wallet`; `Words phone wallet`; `Plates password` (its place: §T5.1); `Hand-back`; `Wallet check`; `End` |
| ST-T-21 | T | sub-step labels: `words`; `random bits`; `passphrase` |
| ST-T-22 | T | marks: `>`; `+`; `!`; `=`; a space (§T5.1) |
| ST-T-23 | T | `REFUGIUM  /  <section>` (row 1 of every TUI screen from column 2, bold cyan with colour on; `<section>` is `SITTING`, or `VERIFY` for `verify`; §T19.9 item L) |
| ST-T-24 | T | the rail's title (row 4, column 2): `SITTING`, or `PLATE CHECK` in `verify` (§T19.9 item L) |
| ST-T-25 | T | the task title (§T19.9 item L), by the current step: `Prepare for the sitting` (Start); `Collect randomness` (random bits); `Set the passphrase` (a passphrase sub-step); `Create the root seed` (Root); `Prepare the wallet seed` (a key seed); `Enter a seed` (a brought seed or its words); `Prepare the phone wallet`; `Check the backup plate` (a plate); `Check the seed words` (the words of a key seed or the phone wallet seed); `Hand back to the wallet`; `Check the wallet`; `Protect the plate bundle`; `Prepare the steel plates`; `Finish the sitting` (End); in `verify` `Verify a backup plate`; any other `Sitting`; two screens set their own: `Enter dice rolls` (the live dice screen) and `Record the seed backup` (ST-SW-01's screen) |
| ST-T-26 | T | `Enter: continue  PgUp/PgDn: scroll  Ctrl-C: quit` (`verify`'s key line outside its plate form; §T19.9 item L) |
| ST-T-27 | T | `locked: this sitting's seeds are no longer kept, so nothing can be shown or changed any more. Esc goes back to this sitting's last screens.` (`SPEC_mr_sitting.md` E-SIT-90; drawn as ST-T-13, §T5.3) |
| ST-SF-01 | T | `Seed words or ms1`, or `Seed words or ms1 or CompactSeedQR` when the instructions offer CompactSeedQR (the seed form's field label; §T19.9 item S; a steel plate's: `SPEC_mr_sitting.md` E-SIT-87) |
| ST-SF-02 | T | `Finish with an empty line. If the scanner sends Enter, press Enter once more.` (the seed form's help line) |
| ST-SF-03 | T | `Enter accepts the practice input.` (the help line instead of ST-SF-02 in a practice sitting, but at a steel plate, where nothing is filled in: `SPEC_mr_sitting.md` E-SIT-87) |
| ST-SF-04 | T | `Esc  All steps      Ctrl-G  Glossary      Ctrl-Q  Quit` (the seed form's key line, six spaces between the pairs; in `verify` `Enter  Submit line      Ctrl-C  Quit`) |
| ST-SF-05 | T | `Enter the creator’s seed` (a brought seed of the creator; the others `Enter <person>’s seed`, `<person>` as the card's person label; the apostrophe is U+2019). Append ` <n>` to either title when base §8.2 numbers the seed. |
| ST-SF-06 | T | `Scan the ms1 code or CompactSeedQR from the backup (hex scanner, or type raw12/raw24 for binary), or type its 12 or 24 English words.` (the brought seed's instruction) |
| ST-SF-07 | T | `Letters already used: <letters>. A repeated letter ends the sitting.` (the brought seed's notice once a letter is taken, `<letters>` the letters taken so far, as a list; empty before) |
| ST-SF-08 | T | `Check root <n> from its backup`; `Check the phone wallet seed`; `Check seed <L> from its backup` (the readback form's title, by the plate; a steel plate's: `SPEC_mr_sitting.md` E-SIT-87) |
| ST-SF-09 | T | `Use <PLATE>. Scan its ms1 or CompactSeedQR if present (hex scanner, or type raw12/raw24 for binary). Or type its <12 or 24> words from the paper or steel, not from memory.` (the readback form's instruction for a paper copy; a steel plate's is `SPEC_mr_sitting.md` E-SIT-87's; `<PLATE>` is ST-PL-03's, its title; the full-screen form's ST-PL-03, §T19.9 item S) |
| ST-SF-10 | T | `Then mr-sitting asks the passphrase of <who>` with `, then of <who>` for each further seed asked, or `No passphrase is asked for this plate` (the readback form's notice; ST-PL-03's `<next>`) |
| ST-SW-01 | T | `Q: view backup (QR, words or text). Enter: continue.` (the screen after a seed's words, ST-PL-17 and the base's words screens, that opens the backup viewer; §T19.9 item V) |
| ST-SW-01b | T | `Q: view backup (QR, words or text) · P: print this backup · Enter: continue with your copy.` (ST-SW-01 on an approval -2 paper copy's record screen with the RAM-only folder, and no `S`: `P` prints this seed's own page; §T19.9 item V, FIX_walk_qr3_backups_1212 §W5) |
| ST-QV-01 | T | `Q QR   C cell   T record   D decoded   Esc back` (the backup viewer's key line, row H-1; §T19.9 item V) |
| ST-QV-02 | T | `F ms1 for text scanners   Up/Down scroll` (row H of a seed's viewer in CompactSeedQR form; `F CompactSeedQR   Up/Down scroll` in ms1 form; `[ previous record   ] next   Up/Down scroll` for a public record, kit-view) |
| ST-QV-03 | T | `Too large for one QR. Press T for exact text.` (a record that no QR holds) |
| ST-QV-04 | T | `Kit <x>/<y>  Card <n>  Part <i>/<m>` (kit-view's title for a record of a kit payload plan: payload `<x>` of `<y>`, card `<n>`, record `<i>` of the card's `<m>`); for a public kit (Kv): `Public kit  Card <n>  Part <i>/<m>` (`  Seat @<s>` appended for a seat's key record), `Public kit  Card digest`, `Public kit  Seat key`, `Public kit  Seat check` |
| ST-QV-05 | T | `mr-sitting: kit-view needs an interactive terminal` (stderr, exit 32). In kit-view a signal stop exits 128 + signal number. |
| ST-QV-06 | E | `mr-sitting: kit payload plan <file> line <n>: <reason>` (stderr, exit 2: a refused line of the plan, §K9's grammar, once line 1 is `refugium-kit-payload 1`; ST-QV-07 for a file that is neither kind; the unreadable file, exit 32: `mr-sitting: the kit file <file> cannot be read: <error>`; the digest line that does not match: exit 2) |
| ST-QV-07 | E | `mr-sitting: <file> is neither a public kit nor a kit payload plan (line 1 is not "# Refugium public kit v1" or "refugium-kit-payload 1"): open a public kit file. Refugium Wallet saves one: on Restore, open the saved wallet, press Get public records from this wallet, then View records, then Export kit file. `mr-sitting restore-sheet --public-out FILE` writes one too` (stderr, exit 2; an empty file too) |
| ST-QV-08 | E | `mr-sitting: <file> is a Refugium public kit in a version other than v1, the only one this mr-sitting reads: install the mr-sitting released with your mr-gui, then open the file again` (stderr, exit 2; line 1 starts `# Refugium public kit v` and is not `# Refugium public kit v1`) |
| ST-QV-09 | E | `mr-sitting: public kit <file> line <n>: <reason>: export the kit file again from Refugium Wallet` (stderr, exit 2; `<reason>` r-unknown: `not a public record (an mr1, mk1 or md1 record, a card digest, a seat key or a seat check line)`, also for a line that is not UTF-8; r-chars: `a record of an <kind> card starts <kind> and then holds only the characters qpzry9x8gf2tvdw0s3jn54khce6mua7l`) |
| ST-QV-10 | E | `mr-sitting: public kit <file> holds no record: export the kit file again from Refugium Wallet` (stderr, exit 2) |
| ST-KIT-17 | E | `mr-sitting: --kit needs a regular file of at most 262144 bytes. Export the kit again from Refugium Wallet.` (kit-view and kit-write, exit 8. Check the open file and limit the read to 262145 bytes before parsing.) |
| ST-SS-01 | T | `This photo is a copy of every seed on the sheet: anyone who has it can restore those seeds. Copies of it are on the phone or camera that took it, in that phone's cloud photo backup if it is turned on, on this drive and on any computer that copied it. After this check, delete every copy.` (the seed series' `photo` path prompt, title `Import a seed sheet`: `Photo path · `, this text, one space, then `Enter the JPEG or PNG path on this computer or a mounted USB drive. Spaces are fine. Leave blank to go back. Reading a photo can take up to a minute.`; base ST-PL-19b, §T19.10 item 1) |
| ST-SS-02 | T | `Delete the photo now from the phone or camera that took it, from that phone's recently deleted album and cloud photo backup, from this drive and from any computer that copied it: it is a copy of every seed on the sheet.` (after every `photo` whose path was not blank, whatever its outcome, at the end of the seed series' feedback after one space; and on the series' result screen after the banner's lines and before `<m> of <n> matched. Press Enter to continue.` when a `photo` path was given in this series; §T19.10 item 2) |
| ST-SS-03 | T | `No accessible camera found. Connect a USB camera, or scan each seed with the scanner. A photo of the sheet is a copy of every seed on it; type photo to import one that already exists.` (`camera` in the seed series when no capture device opens; replaces the mr#274 build's `No accessible camera found. Connect a USB camera or type photo to import a JPEG or PNG.`; §T19.10 item 3) |
| ST-SS-04 | T | `Before the seed series shows or prints any seed, seed <L>'s holder answers: y engraves a new plate for seed <L> and puts it in the series; n leaves seed <L> out of the series, and its plate step checks its own backup.` (the series' question to a brought key whose ST-PL-12 is unanswered, before its roster: this text, one space, then base ST-PL-12; a repeat after ST-UI-02 is ST-PL-12 alone; §T19.11 item 1) |
| ST-SS-05 | T | `Left out (own backup, checked at its plate): seed <L>` (the series screen, one line for each brought key whose ST-PL-12 answer is `n`, after the unmatched plates' labels, base §11.1 order; and the feedback for a seed read in the series that is such a key's; §T19.11 items 2 and 3) |
| ST-SS-06 | T | `<page> · hand this page only to the holder of <whose> · do not copy` (each printed page's first line, then a dashed cut line; `<page>`: `Seed <L>` for a key's plate, `Root <n>` for a root's, `Phone wallet seed` for `HOT SEED <C>`; `<whose>`: `plate <TITLE>` for a key's or the phone wallet seed's plate, `root <n>'s plate` for a root's; §T19.11 item 5) |
| ST-SS-07 | T | `Give each page only to the holder of the plate its top line names, and mark it here when it is handed out. This series checks a seed only after its page is marked.` (the text of the screen `Hand out the printed pages`; §T19.11 item 6) |
| ST-SS-08 | T | `[<m>] <page>: page <p>` (one row per printed page, page order; `<m>`: `x` when marked handed out, else one space; `<page>` as ST-SS-06's; §T19.11 item 6) |
| ST-SS-09 | T | `Shred any misprint or spare copy.` (after the ST-SS-08 rows; §T19.11 item 6) |
| ST-SS-10 | T | `Type a page number to mark it handed out (again to clear the mark). Enter: back to the series.` (the list's last line before its answer; §T19.11 item 6) |
| ST-SS-11 | T | `Type a page number from 1 to <n>, or press Enter.` (after ST-SS-09, when the last answer was neither empty nor a page number; `<n>`: the page count; §T19.11 item 6) |
| ST-SS-12 | T | `Page <p> (<page>) is not marked handed out: type hand and mark it, then scan it again.` (the series' feedback for a seed read whose printed page is not marked; no passphrase is asked; §T19.11 item 8) |
| ST-SS-13 | T | `Other choices: view, print, hand, single.` (the last sentence of the series' text once this series printed its sheet, in place of `Other choices: view, print, single.`; §T19.11 item 7) |
| ST-BK-01 | T | `take the new answer for <row>, in place of the one kept from before? That costs:` (`<row>`: the row's label; a sub-step's as `<step label>, <sub-step label>`) |
| ST-BK-02 | T | (a) `- <ST-NAME> gets new words: its words were already shown, so <made> is then wrong. Destroy it (grind or cut through every character of a plate; burn paper) and make the new one when this sitting shows it` (`<made>`: `its plate "<TITLE>" and any paper copy of its words` for a seed with a plate, `any paper copy of its words` for one without); (b), the phone wallet seed: `- the phone wallet seed gets new words: its words were already shown, so load them into no wallet, and destroy <made>` (`<made>` as (a)) |
| ST-BK-03 | T | `- <ST-NAME> now has other words: its plate "SEED <L>", made in this sitting, is wrong. Destroy it (grind or cut through every character; burn paper)` |
| ST-BK-04 | T | `- the hand-back <path> is already written: mr-sitting renames it <path>.replaced-<k> now, so that mr-gui cannot use it by mistake, and writes a new one when you press Enter at the Hand-back step. mr-gui reads the new one by itself: return there to finish Check and mint again` (W1T Q11) |
| ST-BK-05 | T | `- the closing result <path> (result fail) is for that hand-back: mr-sitting renames it <path>.replaced-<k> now` (§T7.4: shown after ST-BK-04 iff an I9 `result fail` is at the closing-out path) |
| ST-BK-06 | T | `<path> could not be renamed (<os error>): nothing is changed; fix the drive, then press y to try again, or n to keep the answer from before` |
| ST-BK-06b | T | `<path> could not be renamed (<os error>), and these renames made before it could not be undone: <stuck>. The hand-back is as it was; press n to keep the answer from before, then fix the drive` (`<stuck>`: each rename not undone, in the order made, as `<p> is now <p>.replaced-<k> (<os error>)`, `<os error>` the undo's, joined by `; `; §T7.4) |
| ST-BK-07 | T | `- the wallet check passed for the wallet as it was; this change makes that wallet wrong. mr-sitting marks the passed result as replaced, mr-gui stops taking deposits to that wallet, and you press Mint again and verify again` (W1T Q11b, verbatim; §T7.4: shown after ST-BK-04 iff an I9 `result pass` is at the closing-out path) |
| ST-BK-08 | T | `- the wallet of this sitting is already made from the answer kept, and it cannot be changed. y ends this sitting: its wallet is not delivered, and every plate and paper of the seeds made in it must be destroyed. n keeps the answer and the wallet` (the approval route, once the wallet is finalized; the only cost; `SPEC_mr_sitting.md` E-SIT-92) |
| ST-Q-01 | T | `quit the sitting? Nothing is kept: mr-sitting wipes every seed it made or read from its memory and deletes any temporary plates file and print sheet; the seeds it made are never used (a brought seed stays as it was). Destroy any plate or paper copy made in this sitting` |
| ST-Q-02 | T | `quit the sitting? The hand-back <path> stays, for mr-gui; mr-sitting wipes your secrets from its memory and deletes any temporary plates file and print sheet. <check><running>` (W1T Q13: kept short, its words aligned) (`<running>`: `; the check now running stops, and no result of it is written` while a closing check's run is in flight, §T8, else empty) (`<check>`: `The wallet check is not done: run it before any deposit, as mr-gui lists it`; after ST-CL-03: `The wallet check passed`; after ST-CL-04, while that run's I9 is at the closing-out path: `The wallet check failed: mr-gui will not take deposits to this wallet`; after its rename (§T7.4): the first form) |
| ST-START-12 | T | `not seen here: <seats>. Each is filled from a key record typed in mr-gui, so its seed never comes to this sitting: no plate is made for it here, and the wallet check cannot prove it. Filling a seat from a key record is less well tested and is not recommended. Its holder backs up its words and passphrase, checks the fingerprint on their Coldcard and registers the wallet there with Skip Checks off before any deposit, as mr-gui listed when the record was typed. To make one of these seeds here instead, quit now (Ctrl-C) and choose another way to make it in mr-gui.` (Brian 2026-11-18, bring-your-own-seed ruling, BYO's text with the ruling's addendum as its third sentence: "this is less well tested and not recommended"; `<seats>`: one item per `seat` line of every `record-seed` block, ascending `<j>`, each `seat @<j> (<name>, <role>)` with its block's `record-seed` name and `role`, joined by `, `; shown iff the plan has a `record-seed` block, §T9.1) |
| ST-HB-W3 | T | `Hand-back written again: <path>. The one before is now <path>.replaced-<k>. Return to mr-gui to finish Check and mint again; this screen then finds the wallet by itself.` (TUI; §T7.4, §T9.3; W1T Q4, Q11) |
| ST-HB-W4 | T | `Hand-back written: <path>. Return to mr-gui to finish Check and mint; this screen then finds the wallet by itself.` (TUI, in place of base ST-HB-W1, which line mode keeps; §T9.3; W1T Q4) |
| ST-W-01 | T | `Your seeds and their secret keys stay in this program's memory, and this program wipes its memory when it ends; your secrets are never written to disk. When you press Enter, this program (mr-sitting) gives mr-gui the PUBLIC keys made from your secrets, in the hand-back file: mr-gui needs them to make your Refugium wallet. After the Refugium wallet is made, this program confirms that your secrets can make the keys needed to sign the spending paths in your wallet. Press Enter to write the hand-back for mr-gui.` (W1T Q1, Q3: Brian's text in the future tense, on the `Hand-back` screen before the write, §T9.3; shown when memory is locked at that screen, W1b text 4, and the swap probe finds no active swap or no plates file written; STOP-T1 and STOP-T4 as ruled) |
| ST-W-01b | T | `Your seeds and their secret keys stay in this program's memory, and this program wipes its memory when it ends; this program writes them to no file. When you press Enter, this program (mr-sitting) gives mr-gui the PUBLIC keys made from your secrets, in the hand-back file: mr-gui needs them to make your Refugium wallet. After the Refugium wallet is made, this program confirms that your secrets can make the keys needed to sign the spending paths in your wallet. Press Enter to write the hand-back for mr-gui.` (ST-W-01 with STOP-T1's ruled clause; shown when neither ST-W-01 nor ST-W-01c is: memory not locked at that screen and no plates file written, §T9.3; STOP-T4 and STOP-T6 as ruled) |
| ST-W-01c | T | `Your seeds and their secret keys stay in this program's memory, and this program wipes its memory when it ends; the only file this program writes them to is the plates file, encrypted with your plates password, which it wipes when it ends. When you press Enter, this program (mr-sitting) gives mr-gui the PUBLIC keys made from your secrets, in the hand-back file: mr-gui needs them to make your Refugium wallet. After the Refugium wallet is made, this program confirms that your secrets can make the keys needed to sign the spending paths in your wallet. Press Enter to write the hand-back for mr-gui.` (ST-W-01b with its first sentence's second clause replaced; shown when ST-W-01 is not and a plates file was written: memory not locked at that screen, or swap active, §T9.3; STOP-T6 as ruled, plates r1 item 4, kept by plates r2) |
| ST-W-01d | T | (a) `Your seeds and their secret keys stay in this program's memory, and this program wipes its memory when it ends; the seed sheet you printed was a file in this program's memory, removed when you left the series, but the print system (CUPS) keeps the printed sheet as a file on this computer's disk for a day, which clearing the queue does not remove and this program cannot check: run lpstat -W all -o, then cancel -x <job> for each of your jobs it lists before you leave this computer. When you press Enter, this program (mr-sitting) gives mr-gui the PUBLIC keys made from your secrets, in the hand-back file: mr-gui needs them to make your Refugium wallet. After the Refugium wallet is made, this program confirms that your secrets can make the keys needed to sign the spending paths in your wallet. Press Enter to write the hand-back for mr-gui.` (b) `Your seeds and their secret keys stay in this program's memory, and this program wipes its memory when it ends; the seed sheet you printed was a file in this program's memory, removed when you left the series, but this computer's disk (swap) can still hold every seed, and the print system (CUPS) keeps the printed sheet as a file on this disk for a day, which clearing the queue does not remove and this program cannot check: run lpstat -W all -o, then cancel -x <job> for each of your jobs it lists before you leave this computer. When you press Enter, this program (mr-sitting) gives mr-gui the PUBLIC keys made from your secrets, in the hand-back file: mr-gui needs them to make your Refugium wallet. After the Refugium wallet is made, this program confirms that your secrets can make the keys needed to sign the spending paths in your wallet. Press Enter to write the hand-back for mr-gui.` (c) `Your seeds and their secret keys stay in this program's memory, and this program wipes its memory when it ends; the seed sheet you printed is still a file in this program's memory, <path>, which this program could not remove when you left the series: delete it now; the print system (CUPS) keeps the printed sheet as a file on this computer's disk for a day, which clearing the queue does not remove and this program cannot check: run lpstat -W all -o, then cancel -x <job> for each of your jobs it lists before you leave this computer. When you press Enter, this program (mr-sitting) gives mr-gui the PUBLIC keys made from your secrets, in the hand-back file: mr-gui needs them to make your Refugium wallet. After the Refugium wallet is made, this program confirms that your secrets can make the keys needed to sign the spending paths in your wallet. Press Enter to write the hand-back for mr-gui.` (d) `Your seeds and their secret keys stay in this program's memory, and this program wipes its memory when it ends; the seed sheet you printed is still a file in this program's memory, <path>, which this program could not remove when you left the series: delete it now; this computer's disk (swap) can still hold every seed, and the print system (CUPS) keeps the printed sheet as a file on this disk for a day, which clearing the queue does not remove and this program cannot check: run lpstat -W all -o, then cancel -x <job> for each of your jobs it lists before you leave this computer. When you press Enter, this program (mr-sitting) gives mr-gui the PUBLIC keys made from your secrets, in the hand-back file: mr-gui needs them to make your Refugium wallet. After the Refugium wallet is made, this program confirms that your secrets can make the keys needed to sign the spending paths in your wallet. Press Enter to write the hand-back for mr-gui.` (ST-W-01 with its first sentence's second clause replaced; shown in place of ST-W-01, ST-W-01b and ST-W-01c once a seed sheet was written in this session (Brian 2026-12-05, mr#272 S-2); (b)/(d) when the swap probe finds swap active, (c)/(d) when something is at the sheet's path in the RAM folder when the screen is drawn, `<path>` being that path; (a) otherwise; §T9.3) |
| ST-W-02 | T | `s = Skip: check later, retyping each seed's words from its plate` (R4's bracket, verbatim) |
| ST-W-03 | T | `waiting for the Refugium wallet file: <path>` (W1T vocabulary) |
| ST-W-04 | T | `Refugium wallet file read: verifying it against every seed of this sitting` (W1T vocabulary) |
| ST-W-05 | T | `each seat of the Refugium wallet, against this sitting's seeds:` (W1T vocabulary) |
| ST-W-06 | T | `the phone wallet seat, against seed <L>'s BIP-85 child:` |
| ST-W-07 | T | `Go back to mr-gui, read the hand-back again and press Mint again. This screen then asks you to verify again.` (W1T Q8, verbatim; shown after ST-CL-04, §T10.3; line mode: the text ends at `press Mint again.`, then ST-W-L1) |
| ST-W-08 | T | (a) `ERROR! Seat @<j> does not hold <name>'s key!` (W1T Q8; `<name>`: the ST-NAME of the key the hand-back gives seat @j, or `the phone wallet seed` for its `hot-seat`); (b) `ERROR! Seat @<j> is filled by no seed of this sitting and by no key record typed in mr-gui!` (a seat §T10.2 step 3 (ii) names) |
| ST-W-09 | T | `New Refugium wallet found: <path>. Press Enter to verify it.` (W1T Q7, verbatim; §T10.3) |
| ST-W-10 | T | `the Refugium wallet file <path> could not be renamed <path>.failed (<os error>): fix the drive and press Enter to try again` (§T10.2; as ST-CL-07, E-SIT-26) |
| ST-W-11 | T | `ERROR! This Refugium wallet does not match this sitting's seeds! The lines above say which check failed.` (W1T Q8; a fail with no ST-W-08 line, §T10.2) |
| ST-W-12 | T | `The wallet check did not run.` (Brian 2026-11-19, P4 / I-1: the worker thread of §T10.2 could not start; the memory locks stay, the hand-back is as written, no I9 is written; shown on the Wallet check screen with ST-T-15's keys: Enter tries the check again, Ctrl-Q quits as ever, and no `s` skip is offered or taken while it is shown) |
| ST-W-L2 | T | `press Enter to try the wallet check again, or type quit to stop:` (line mode, §T14: directly after ST-W-12; one line read: an empty line tries the check again, `quit` (ASCII case folded, trimmed) or the end of input stops (ST-END-04, exit 130 for `quit`, 2 for end of input), any other line, `skip` included, gives ST-W-L2 again; Brian 2026-11-19, P4; architect os-memlock M7/M8/I-2, 2026-11-19) |
| ST-W-L1 | T | `wallet check, before any deposit: finish Check and mint in mr-gui; when mr-gui says the Refugium wallet file is written, press Enter here to verify it, or type skip to check later:` (line mode, §T14; W1T vocabulary) |
| ST-PW-01 | T | `plates password. The plates file holds each plate's ms1 string while you make it, encrypted with this password; whatever reads the plates file during this session needs it. The password is words from the BIP-39 English list, drawn at random: you do not choose them, and you will write them down. It is not a seed passphrase and goes on no plate. The file is wiped when the session ends, so the words are needed only until then. How many words, from 6 to 12? More words are stronger. Press Enter for 6, or type 6 to 12:` (§T9.2 step 1; STOP-T6 as ruled, P8; plates r2 item 4) |
| ST-PW-02 | T | `type a number from 6 to 12, or press Enter for 6` (§T9.2 step 1) |
| ST-PW-03 | T | `how are the <n> words drawn? 0 this computer's random source (selected); 1 dice, hand-checkable; 2 dice, hashed; 3 coin flips; 4 Entropia pills. Press Enter for 0, or type 1, 2, 3 or 4:` (§T9.2 step 2) |
| ST-PW-04 | T | `type 0, 1, 2, 3 or 4, or press Enter for 0` (§T9.2 step 2) |
| ST-PW-05 | T | `Entropia pills: type the <n> words that landed face up, one draw at a time, on as many lines as you like, then an empty line:` (after TOSS_RULE with `<n> draws`, §T19.6) |
| ST-PW-06 | T | `plates password, <n> words: write them down now, in this order, and keep the paper until the session ends:` (§T9.2 step 4; the words follow) |
| ST-PW-07 | T | `check: type word <a> and word <b> of the plates password, from your paper, on one line:` (§T9.2 step 5) |
| ST-PW-08 | T | `those are not words <a> and <b> of the plates password: here are the words again; write them down as shown` (§T9.2 step 5; then step 4's screen) |
| ST-PW-09 | T | `plates password set: the plates file is encrypted with it` (§T9.2 step 6) |
| ST-PW-10 | T | `the plates password is set for this session and cannot be changed` (§T9.2 step 7; followed by the words, STOP-R2-1's going back) |
| ST-PW-11 | T | `this computer's random source failed (<os error>): choose another way to draw the words` (§T9.2 step 3) |
| ST-D-01 | T | replaces the base text: `dice, hand-checkable: roll one die at a time and type each roll (1 to 6) as it lands, until it says stop. 1 gives 00, 2 gives 01, 3 gives 10, 4 gives 11, 5 gives 0, 6 gives 1; <N> bits are needed, about <about> rolls. A die that favours a number passes that bias straight into the bits.` (line mode adds ` Then an empty line:`) (`<about>` = round(0.6 × N): 142 for a root and 151 for a drawn seed, as the base prints them; 40, 46, 53, 59, 66, 73 or 79 for a plates password of 6 … 12 words; §T19.6) |
| ST-D-09 | T | replaces the base text: `dice, hashed: type your dice rolls (1 to 6; at least <m>, <m+1> recommended), on as many lines as you like, then an empty line to end:` (m = ceil(N / log2 6): 98 for a drawn seed, as the base prints it; 26, 30, 35, 39, 43, 47 or 52 for a plates password of 6 … 12 words; §T19.6) |
| ST-D-10 | T | replaces the base text: `dice: at least <m> rolls, you gave <n>` (m as ST-D-09's) |
| ST-D-11 | T | replaces the base text: `coin flips: type your <N> coin flips (H or T), on as many lines as you like, then an empty line to end:` (252 for a drawn seed, as the base prints it; 11 × n for a plates password; §T19.6) |
| ST-D-12 | T | replaces the base text: `coins: give exactly <N> flips (H/T), you gave <n>` (N as ST-D-11's) |
| ST-PL-01 | T | replaces the base text: `make plate "<TITLE>" now: write these words and the ms1 string on paper, or engrave them on steel, under the title "<TITLE>". This plate is also in the plates file, <path>, encrypted with your plates password (in this computer's RAM; wiped when the session ends). Press Enter when the plate is done` (`<path>`: I3's path; plates r1's form (b), P7 as ruled; STOP-T6 as ruled, §T19.6; the title an engraving machine cuts
from the plates file holds only with W6 firmware, provisional, Titles Q1, §T19.6) |
| ST-PL-21 | T | `Payload Digest for the engraving machine: <DIGEST>` (Titles Q3 as ruled, its words; directly after ST-PL-01 when the plates file was written, never with ST-PL-01b, §T9.2; `<DIGEST>`: eight groups of 4 lower-case hex digits joined by one space, `sealed::plate_digest`, §T19.8; the machine's Payload Digest screen and its Refugium text are W6 firmware's, provisional, Titles Q4) |
| ST-FILE-08 | E | replaces the base text for a plan: `mr-sitting: plan <path> line <n>: blocks are out of order: the header, then roots, then keys, then record seeds, then the phone wallet` (§T19.7; a hand-back keeps the base text) |
| ST-CI-06 | T | `the closing file <path> was made from another hand-back than the one this sitting wrote last (<hand-back path>): in mr-gui, read the hand-back <hand-back path> again and make the wallet card (its mr1 strings) again; mr-gui then writes the closing file again, and this screen goes on by itself` (line mode: the text ends at `writes the closing file again`) |
| ST-CI-07 | T | `the closing file <path> holds a phone wallet check, but this sitting's hand-back has no phone wallet: in mr-gui, read the hand-back <hand-back path> again and make the wallet card (its mr1 strings) again` |
| ST-CI-08 | T | `the closing file <path> holds no phone wallet check, but this sitting's hand-back has a phone wallet: in mr-gui, read the hand-back <hand-back path> again and make the wallet card (its mr1 strings) again` |
| ST-CI-09 | T | `the closing file <path> fills seat @<j> from a key record typed in mr-gui, but this sitting's hand-back gives that seat to <name>: in mr-gui, read the hand-back <hand-back path> again and make the wallet card (its mr1 strings) again` (`<name>`: as ST-W-08's; §T10.4) |
| ST-CL-02 | T | replaces the base text: `wallet check skipped: make no deposit until it is done. With the wallet card (its mr1 strings), mr-gui lists the checks to run before any deposit: run them on an offline computer that has mr, typing each seed's words from its plate<regrow>; a seed with a passphrase is typed with it (mr verify takes it with `--passphrase-stdin N`, N the seed's position, on the line after the empty line that ends the seeds), never without it` (review r1 I-6's text, its passphrased-seed route replaced by STOP-T5's as STOP-T7 rules, Brian 2026-11-18: "Same as T5"; its passphrased-seed clause then replaced by `SPEC_refugium_mr1.md` §18 item 10 (k), Brian 2026-11-24, ruling (3); `<regrow>`: for each grown key base §11.1 gives no plate (a creator's), in plan order, ` (seed <L> has no plate of its own: regrow its words from root <n>'s plate with mr-sitting child --network <net> --letters <L>)`; empty when none) |
| ST-CL-03 | T | replaces the base text: `wallet check passed: on the wallet card (its mr1 strings), each seat the hand-back gives a seed of this sitting holds that seed's key<hot>` (`<hot>`: `, and the phone wallet seed is seed <L>'s BIP-85 child` iff the hand-back has a `hot` block, else empty) |
| ST-CL-04 | T | replaces the base text: `mr-gui will not take deposits to this wallet.` (W1T Q9, verbatim; true once §T19.3 item 9 is built in mr-gui) |
| ST-END-01 | T | replaces the base text: `the sitting is done. It made or read: <names>. It wrote the hand-back <path> (public keys only, for mr-gui)<closing>. Wallet check: <result>. Press Enter to end: mr-sitting then wipes the seeds and passphrases from mr-sitting's memory<plates>, and clears this screen` (`<names>`: ST-START-06's ST-NAME lines as named by now (a brought seed by ST-NAME-02), joined by `; `; `<closing>`: ` and the closing result <path>` iff an I9 is at the closing-out path, else empty; `<result>`: `failed: mr-gui will not take deposits to this wallet`, or `skipped: make no deposit until it is done` (a pass shows the success screen in its place, §T9.5); `<plates>`: `, deletes the plates file` iff the session wrote a plates file, else empty (E-SIT-70); line mode, which clears no screen: the text ends before `, and clears this screen`) |
| ST-END-05 | T | `SUCCESS! Your secrets can sign for this Refugium wallet: each seat marked proved below holds the key your seed makes.` (§T9.5, reverse video; W1T Q4, Q10) |
| ST-END-07 | T | (a) `  seat @<j>: proved: its key is made from the words<pp> of <ST-NAME>` (`<pp>`: ` and the passphrase` iff that seed's passphrase is not empty, else empty); (b) `  seat @<j>: proved: its key is made from the words of the phone wallet seed` (form (c) is gone: W1T Q10 replaces it by ST-END-13); (d) `  <ST-NAME>: fills no seat itself; seats <seats> above are proved from seeds this sitting grew from its words<pp>` (a root's ST-NAME; `<seats>`: the `@<j>` of every form (a) line whose seed is grown from this root, ascending, joined by `, `, never empty, as every root grows a key (base ST-PLAN-11, ST-PLAN-13), every key has a seat and a pass proved each (§T10.2 step 3 (i); build readings 8); `<pp>`: ` and its passphrase` iff the root's passphrase is not empty, else empty); (e) `  the phone wallet seed: proved: it is seed <L>'s BIP-85 child, as the wallet card records it` |
| ST-END-10 | T | `Next: in mr-gui, finish the Refugium wallet and run its other checks before any deposit<unchecked>` (W1T Q10's one Next line; `<unchecked>` as ST-END-02's) |
| ST-END-12 | T | `Press Enter to wipe your secrets from mr-sitting's memory and end.` (W1T Q10; E-SIT-70, Brian 2026-12-01 M10) |
| ST-END-13 | T | `  seat @<j>: not proved here: only its holder's public key was given to mr-gui, so this sitting cannot check the seed behind it. Before any deposit, its holder checks it on their signer:` (W1T Q10) |
| ST-END-14 | T | (1) `    1. load the seed's words on your Coldcard, with its passphrase if it has one`; (2) `    2. check that the Coldcard's main screen shows the fingerprint <fp> (in either case): another fingerprint means the wrong words or the wrong passphrase`; (3) `    3. from mr-gui, register this Refugium wallet on the Coldcard, with its Skip Checks setting off (Skip Checks turns every check off): the Coldcard registers it only if the key it makes at m/<path> is in the wallet, and otherwise refuses it with a message such as "my key not included", "My key … missing in descriptor." or "… wrong pubkey"`; (4) `    4. make no deposit to this wallet until the Coldcard has registered it` (STOP-T5 as ruled (E), Brian 2026-11-18, in place of W1T Q12's five steps: the fingerprint check, then registration as the key-match proof; `mr verify --keys` leaves the route, since this sitting's wallet check has already read the card and a record seat's run there ends `only filled`, §T20; fills §T9.5. Coldcard facts from the coordinator's fact-check `agent-reports/factcheck-coldcard-registration.md` (Coldcard firmware master fab5f64a, Edge tag 2026-11-17T1904-v6.6.2X 825ab7d7), used only as it states them: the fingerprint the device uses is the active secret's, its passphrase included (stash.py:360-372), so step (2) catches a wrong passphrase before step (3); registration derives the key at the stated path for every key claiming the device's fingerprint and compares the whole public key (mainline multisig.py:876-883; Edge desc_utils.py:332-342); the refusals quoted, as examples only: mainline `my key not included` (multisig.py:805), Edge `My key <XFP> missing in descriptor.` (descriptor.py:196), both `[<XFP>/<path>] wrong pubkey` (multisig.py:876-883, desc_utils.py:338-339), the last two shortened with `…` because the rendering of their fills is not checked; Skip Checks skips every check (multisig.py:130, 1313-1317; wallet.py:509, 555); a W1T card is `wsh(sortedmulti(…))` (§T12.6), which mainline Mk4/Q multisig import takes) |
| ST-END-15 | T | `    Registering proves only that this wallet holds the key your Coldcard makes at m/<path>; it does not check the other seats' keys, or that this key is the one at seat @<j>.` (STOP-T5 as ruled; replaces the KEY footnote and the addendum's mk1 caveat, which leave with `mr verify`; the fact-check's limits: registration proves the device's own key at its stated path, never the other seats' keys or which seat is the holder's; fills §T9.5) |
| ST-END-02 | E | replaces the base text: `session over: the seeds and passphrases are wiped from mr-sitting's memory<plates>. Next, in order: (1) <next>; (2) keep every plate (steel or paper) that passed its check, each in its own safe place<unchecked>; (3) only once the wallet check has passed, destroy every other copy of words or of an ms1 string (a note, a print, a photo; not a plate), and every plate engraved again after a failed check<wait>. mr-sitting glossary explains each term` (`<next>`: passed: `in mr-gui, finish the wallet card (its mr1 strings) and run its other checks before any deposit`; skipped: `in mr-gui, finish the wallet card (its mr1 strings) and run the wallet check before any deposit, as mr-gui lists it`; failed: `mr-gui will not take deposits to this wallet: the wallet card (its mr1 strings) does not match this sitting's seeds; in mr-gui, read the hand-back <path> again, press Mint again, and run the wallet check`; `<unchecked>`: `; check <PLATE list> before anything else, as mr-gui lists it, and keep <it/them> until then (<its check was/their checks were> skipped)` iff the hand-back has a `verified no`, else empty, `<PLATE list>` each plate whose check this sitting skipped (`<it/them>`, `<its check was/their checks were>`: the first when one plate, else the second), in base §11.1's plate order, in ST-PL-02's `<PLATE>` form (e.g. `seed C's plate "SEED C"`), joined by `, `; `<wait>`: `, but only once every skipped plate check has passed` iff the hand-back has a `verified no`, else empty; `<plates>`: `, and the plates file is deleted` iff the session wrote a plates file and the wipe removed every file with no ST-HARD-02, else empty (E-SIT-70); review r1 I-2's text, moved here from draft 3's success-screen steps, which W1T Q10 drops) |
| ST-END-03 | E | replaces the base text: `mr-sitting: the sitting stopped before the hand-back was written: the seeds and passphrases are wiped from mr-sitting's memory<plates>, and nothing is kept. The seeds it made are never used (a brought seed stays as it was): destroy any plate or paper copy made of them, then run the plan again (new draws make new seeds)` (`<plates>`: `, the plates file is deleted` on ST-END-02's condition, else empty) |
| ST-END-04 | E | replaces the base text: `mr-sitting: the sitting stopped after the hand-back was written: the hand-back <path> is kept (take it to mr-gui to make the wallet card, its mr1 strings), <and>the seeds and passphrases are wiped from mr-sitting's memory<plates><check>` (`<and>`: `and ` when `<plates>` is empty, else empty; `<plates>`: `, and the plates file is deleted` on ST-END-02's condition; `<check>`: `; the wallet check was not run: run it before any deposit, as mr-gui lists it` when no I9 is at the closing-out path; `; the wallet check failed: mr-gui will not take deposits to this wallet` when an I9 `result fail` is there; else empty) |
| ST-END-19 | E | `The terminal program that showed your words can keep text it displayed, outside mr-sitting's control (the mr-sitting-stick's terminal is designed with scrollback disabled): close this terminal window now.` (after every post-cleanup report of `sit` and `practice`: ST-END-02, -03, -04, -16, -17, -18; never in `verify`, `root`, `child`, `restore-sheet`; E-SIT-70) |
| ST-PR-01 | T | `PRACTICE on signet, case <case>: not a real wallet; values are public` |
| ST-PR-02 | T | `PRACTICE on signet, case <case>, changed: differs from the stored files` |
| ST-PR-03 | O | `practice cases (run one with mr-sitting practice <case>):` then one line per case: `  <case>: <description>` (§T12.6's descriptions) |
| ST-PR-04 | E | `mr-sitting: practice case <case> is on <network>: practice runs on signet only` (exit 2) |
| ST-PR-05 | E | `mr-sitting: <path> already exists: practice writes its files into a folder that has none of them; give another --dir` (exit 2) |
| ST-PR-06 | E | `mr-sitting: there is no practice case <case>: mr-sitting practice lists them` (exit 2) |
| ST-PR-07 | E | `mr-sitting: the folder <dir> does not exist` (exit 2) |
| ST-PR-12 | E | `mr-sitting: could not make <path> (<os error>): practice writes its files into a folder it can write; give another --dir` (exit 2; the folder made without `--dir` or the plan file, §T12.1; build readings 3, ruled by the architect 2026-11-19) |
| ST-PR-08 | T | `practice files go into <dir>: the plan <file> and approval now; the hand-back, result and closing files as the sitting goes on` (`<dir>`: `--dir`'s value as given, or the folder made, `practice-<case>` or `practice-<case>-<n>`, as named in the current folder, with no leading path; `<file>`: `refugium-plan-<plan-id>.txt`, the name alone) |
| ST-PR-09 | T | ` [practice: <value>; press Enter to take it]` (line mode, after the prompt; `<value>`: a one-line pre-fill as is, a passphrase included; a multi-line one `<n> lines`) |
| ST-PR-10 | T | `practice: the stored closing file for case <case> is now at <path>, as mr-gui would write it from this hand-back` |
| ST-PR-11 | T | `practice: this run changed, so no stored closing file fits its hand-back: press s to skip the check and end the practice (line mode: type skip)` |
| ST-PF-01 | T | `Practice: every answer is filled in from the practice file and the published practice value; press Enter to take each one, or change it (the banner then says so). Case <case>: <description>` (the `Start` screen) |
| ST-PF-02 | T | `Filled in: <d>, from the practice file. A real holder chooses how to draw this seed's random bits. Case: <case tags>` (ST-M-01) |
| ST-PF-03 | T | `Filled in: the <what>, made from the published practice value. A real holder <does> and types each result as it comes. Case: <case tags>` (draws; `<what>`/`<does>`: coins `<N> coin flips`/`flips a coin`; dice `<n> dice rolls`/`rolls one die`; pills `pill words and coin flips`/`draws the pills`) |
| ST-PF-04 | T | `Filled in: <pp>, from the practice file. A real holder (<person>) types their own, twice, seen by no one. Case: <case tags>` (a passphrase pair; `<pp>`: `the passphrase <value>` or `no passphrase (empty)`) |
| ST-PF-05 | T | `Filled in: <value2> the second time, on purpose: the two differ, so mr-sitting refuses them and asks for both again. A real holder who mistypes types both again. Case: <case tags>` (the first pair of a `mismatch yes` seed) |
| ST-PF-06 | T | `Filled in: <person>'s practice seed (<n> words, letter <L>), made from the published practice value. A real holder types the seed they already have, from its backup. Case: <case tags>` (ST-BR-01) |
| ST-PF-07 | T | `Filled in: y, from the practice file. A real holder answers from how this seed was made. Case: <case tags>` (ST-BR-08) |
| ST-PF-08 | T | `Nothing to fill in: seed <L> is made from root <n>. A real holder reads this screen and goes on. Case: <case tags>` (ST-GR-01's screen) |
| ST-PF-09 | T | `Nothing to fill in: mr-sitting finds the phone wallet seed itself. A real holder reads where it came from and goes on. Case: <case tags>` (the phone wallet screen, `hot <L>`) |
| ST-PF-10 | T | `Filled in: <answer>, from the practice file and seed <L>'s BIP-85 child <i>. A real holder answers for their own seed and types the phone wallet's words from its backup. Case: <case tags>` (`hot ?`; `<answer>`: `n` at ST-HOT-09, `the phone wallet seed's 24 words` at ST-HOT-06) |
| ST-PF-11 | T | `Shown: practice words, which are published: engrave or keep none of them; this practice's steel plates step cuts them only in the SeedHammer emulator. A real holder writes or engraves them now, seen by no one. Case: <case tags>` (every words screen; K7.8) |
| ST-PF-12 | T | `Filled in: y. Compare the plate with the words shown earlier. Type n to show them again. Case: <case tags>` (ST-PL-02) |
| ST-PF-13 | T | `Filled in: this plate's words, as if typed from it. A real holder types them from the steel or the paper, not from memory or the screen. Case: <case tags>` (ST-PL-03, ST-PL-14; on paper only: a steel plate's screen has ST-PF-28, `SPEC_mr_sitting.md` E-SIT-87) |
| ST-PF-14 | T | `Filled in: <pp>, from the practice file. A real holder types it again, as they would to sign. Case: <case tags>` (ST-PL-15, ST-PL-16, right) |
| ST-PF-15 | T | `Filled in: <value>, a wrong passphrase on purpose: the keys then differ, and mr-sitting says so. A real holder types it again (a). Case: <case tags>` (ST-PL-15, ST-PL-16, `check wrong-passphrase`, first time) |
| ST-PF-16 | T | `Filled in: a, to type the plate and its passphrase again. Case: <case tags>` (ST-PL-09 after the scripted ST-PL-08) |
| ST-PF-17 | T | `Filled in: <y or n>, from the practice file. A real holder decides whether a seed they brought gets a new plate. Case: <case tags>` (ST-PL-12) |
| ST-PF-18 | T | `Written: the practice hand-back, public keys only. A real holder takes this file to mr-gui. Case: <case>` (`Hand-back`) |
| ST-PF-19 | T | `Filled in: the stored closing file, as mr-gui would write it. A real holder switches to mr-gui here and makes the wallet card. Case: wallet check` (`Wallet check`; in a changed run, §T12.4, ST-PF-21 in its place, since no file is filled in) |
| ST-PF-20 | T | `A real holder now keeps the plates and destroys paper copies once the checks pass. Case: <case>, <match>` (`End`; `<match>`: `matching the stored files` or `no longer matching the stored files`) |
| ST-PF-21 | T | `Nothing is filled in on this screen. Case: <case>` (any other screen but the `Steel plates` row's, which have ST-PF-28; the `Plates password` row's screens have ST-PF-22 … ST-PF-27) |
| ST-PF-22 | T | `Filled in: an empty answer, which is 6 words, the published practice count. A real holder chooses how many words the plates password has, 6 to 12. Case: <case tags>` (the `Plates password` row's count screen, ST-PW-01, §T9.2 step 1; STOP-T8 as ruled) |
| ST-PF-23 | T | `Filled in: an empty answer, this computer's random source; in practice the words come from the published practice value instead. A real holder chooses how to draw the plates password's words. Case: <case tags>` (its source screen, ST-PW-03 and ST-PW-04, step 2) |
| ST-PF-24 | T | `Filled in: the <what> for the plates password, made from the published practice value. A real holder <does> and types each result as it comes. Case: <case tags>` (a hand source's draws, step 3; `<what>`/`<does>`: coins `<N> coin flips`/`flips a coin`; either dice source `<k> dice rolls`/`rolls one die`, `<k>` the pre-filled rolls' count, §T12.3; pills `<n> pill words`/`draws the pills`) |
| ST-PF-25 | T | `Shown: the practice plates password (the published one, unless this run's draws were changed). A real holder writes these words on paper, seen by no one, and keeps the paper until the session ends. Case: <case tags>` (its words screen, ST-PW-06, step 4, and that screen again with ST-PW-08 above ST-PW-06) |
| ST-PF-26 | T | `Filled in: words <a> and <b> of the practice plates password, as if typed from the paper. A real holder types them from their paper, not from the screen or from memory. Case: <case tags>` (its check screen, ST-PW-07, and ST-PW-09's screen, steps 5-6; `<a>`, `<b>` the check positions) |
| ST-PF-27 | T | `Nothing to fill in: the practice plates password is set for this session and cannot be changed. A real holder checks their paper against these words and goes on. Case: <case tags>` (ST-PW-10's screen, step 7) |
| ST-PF-28 | T | `Practice: the steel plates step writes a file for the SeedHammer emulator and never a SeedHammer; nothing is filled in. A real holder writes the SeedHammer in BOOTSEL, cuts each plate on steel and types it here from the steel. Case: <case tags>` (every screen of the `Steel plates` row in practice, `<case tags>` `steel plates`; W1T §T12.5's ST-PF-21 no longer covers them; K7.8) |
| ST-G-01 | O | `mr-sitting glossary: each term and what it means (mr-sitting glossary <term> shows one):` |
| ST-G-02 | E | `mr-sitting: there is no glossary entry <term>: mr-sitting glossary lists them` (exit 2) |
| ST-G-03 | T | `What the words on this screen mean, then the rest (Esc closes):` |
| ST-G-E01 | O | `card: the wallet card (its mr1 strings): the wallet's public description, which mr-gui makes from the hand-back. It holds no secret: it records which seed fills each seat and how the wallet spends.` |
| ST-G-E02 | O | `seat: a place on the wallet card for one key, numbered @0, @1 and so on. One seed may fill more than one seat.` |
| ST-G-E03 | O | `seed: the secret a signer makes its keys from, written as 12 or 24 words. Each seed of a wallet card has its own letter, A to P, read from its words.` |
| ST-G-E04 | O | `root: a seed kept only to make other seeds again: its plate, titled KEEP; DO NOT LOAD, regrows the seeds grown from it. A root is never loaded on a signer.` |
| ST-G-E05 | O | `grown: a grown seed is made from a root by BIP-85, so it can be made again from the root's plate (and the root's passphrase, if any) with mr-sitting child.` |
| ST-G-E06 | O | `brought: a brought seed is one its holder already has, typed into the sitting so that its keys go on the wallet card. Its letter is read from its words.` |
| ST-G-E07 | O | `drawn: a drawn seed is a new seed made in the sitting from random bits its holder draws: dice, coin flips or Entropia pills.` |
| ST-G-E08 | O | `hand-checkable: dice, hand-checkable: each roll becomes bits by a fixed table (1 gives 00, 2 gives 01, 3 gives 10, 4 gives 11, 5 gives 0, 6 gives 1), so each word can be checked by hand from its rolls. It needs more rolls than hashed dice.` |
| ST-G-E09 | O | `hashed: dice, hashed: the rolls are mixed by SHA-256 into the seed's bits. Fewer rolls, but no word can be checked by hand.` |
| ST-G-E10 | O | `coins: coin flips: each flip is one bit, H for 1 and T for 0.` |
| ST-G-E11 | O | `pills: Entropia pills: pills drawn one at a time, each landing on a word that gives 11 bits, with a few coin flips for the bits left over.` |
| ST-G-E12 | O | `passphrase: an extra secret typed with a seed's words. The same words with another passphrase make another wallet; empty means none. No plate holds it: its holder keeps it in memory or apart from every plate.` |
| ST-G-E13 | O | `ms1: an ms1 string is the same seed as its words, written another way (codex32, BIP-93): either one alone restores the seed.` |
| ST-G-E14 | O | `plate: a seed's words and its ms1 string, written on paper or engraved on steel under the plate's title. It restores that seed, so it is a secret.` |
| ST-G-E15 | O | `plates-file: the plates file is a copy of the plate being made, for an engraving machine, kept only in this computer's RAM. Each plate replaces the one before, and it is wiped when the sitting ends.` |
| ST-G-E16 | O | `phone-wallet: the phone wallet seed is made from its holder's seed by BIP-85, for a phone wallet app or mr-gui's hot wallet, with a letter no other seed of the wallet card has.` |
| ST-G-E17 | O | `bip85: BIP-85 is a published way to make child seeds from a seed: the same seed always gives the same child at the same number.` |
| ST-G-E18 | O | `hand-back: the hand-back is the file the sitting writes for mr-gui: each seed's public keys and fingerprints, and no secret. mr-gui makes the wallet card from it.` |
| ST-G-E19 | O | `wallet-check: the wallet check (closing check): once mr-gui has made the wallet card, the sitting reads it back and works each seat's key out again from the seeds it holds, proving that each seat this sitting's seeds fill on the wallet card holds that seed's key. It comes before any deposit.` |
| ST-G-E20 | O | `fingerprint: a short public number (8 hex digits) that names a seed with its passphrase: another passphrase gives another fingerprint.` |
| ST-G-E21 | O | `practice: practice mode (mr-sitting practice) runs a stored sitting on signet with every answer filled in from published values. Nothing made there is a real wallet.` |
| ST-MR-01 | E | `create`'s and `upgrade`'s `--hot-record` usage reason (`hotrecord::split_value`, word required; crates/mr-codec/src/hotrecord.rs@c4778669f:L72), with two spans changed: ```=WORD``` reads ```=CHILD``` (both times), and ```WORD the child's word 1``` reads ```CHILD the child's letter A … P or its word 1``` |
| ST-MR-02 | E | `verify`'s `--hot-record` usage reason (`split_value`, word optional; crates/mr-codec/src/hotrecord.rs@c4778669f:L74), with two spans changed: ```=WORD``` reads ```=CHILD```, and ```WORD the child's word 1``` reads ```CHILD the child's letter A … P or its word 1``` |
| ST-MR-03 | O | `create`'s and `upgrade`'s record line (mr spec:L19345-19350; crates/mr-codec/src/app/create/hotrun.rs@c4778669f:L1147) for a `--hot-record` value given with a letter, with one span changed: ```comes from the word given in``` reads ```comes from the letter given in```; for a value given with a word the shipped line is unchanged |

### T15.2 Base texts withdrawn

Withdrawn: ST-UI-03, ST-CL-01, ST-START-08, ST-START-09.

ST-UI-03 in `sit` and `practice` (the key line replaces it; `verify` never showed it); ST-CL-01 (ST-W-01 … ST-W-03 and
ST-W-L1 replace it); ST-START-08 and ST-START-09 (closing paths are optional for every plan, §T10.3). Every other base
text stands as the base gives it.

## T16. TRACE rows

Test functions carry these names exactly; the build adds them to `design/TRACE_mr_sitting.md` (base Build impact
14). Fixtures are base §18.1's, and `plan-c-rec.txt` (§T19.7); "the C answers" is base §18.1's list with the plates answers
before its `Enter (plate)` and `skip` before its final Enter (§T17). **The plates answers** (§T9.2's row, in every session
with a usable RAM folder and a plate, unless a row says otherwise): Enter (6 words); `3`; 66 flips; an empty line;
Enter (step 4's ST-UI-01); the check; in the TUI, Enter (ST-PW-09's ST-UI-01). In a practice the flips are §T12.3's
plates pre-fill, and make the words PW6 = `huge eye agree please holiday cotton` (check: `huge holiday`), with which a
test opens I3. Any other sitting refuses those flips (`SPEC_mr_sitting.md` ST-D-20, E-SIT-93), so its flips are
`HTTHTTTHTHTHTHTHHHTHHTHHHHHTHTHHHTHTHHTTHHTTHTTHTTHHTTHHHTTHHHHTTH`, which make PW6b = `mule put wife flower nasty
song` (check: `mule song`).
A row marked **seam** runs in process with §T9.2's RNG seam (a unit test in `crates/mr-sitting/src/`, as base row
`ms_start_hardening_warning`), as a frame row or in line mode as it says.
The `ms_w1t_plates_*` rows' common inputs (plates r2): plate K = network `signet`, plate `key C`, title `SEED C`, ms1
M16 = `ms10entrsqqqssrckr5jzkv3egpr5u42uvd4q9ae848ru359q2`; plate R = `signet`, `root 1`, `KEEP; DO NOT LOAD`, ms1 M32 =
`ms10entrsqqqssrckr5jzkv3egpr5u42uvd48z7rls6xefxaz4xct00k9enfa55gu4jjqs6ypqg`; PW6 (above); salt = 16 × 0x07; iv = 12 × 0x09.
A row marked **frame** runs the session's screen model with injected keys and reads `tui::frame(model, 80, 24)`
(no pty); **pty** runs the binary on a pty as base row `ms_tui_restores_terminal` does; others run line mode as
base §18 says. Codec rows are in `crates/mr-codec/tests/sitting.rs`; `mr` rows in
`crates/mr-cli/tests/w1t_hot_letter.rs` (listed in `crates/mr-cli/tests/all.rs`); frame, seam and unit rows in `#[cfg(test)]` modules under `crates/mr-sitting/src/` (`mr-sitting` has no library target, so its
integration tests cannot reach `tui::frame` or a seam); pty rows and rows that run the binary in `crates/mr-sitting/tests/`.
A seam or frame row has no binary leg.

| Row | Covers | Run | Expected |
|---|---|---|---|
| ms_w1t_layout_80x24 | §T3.3 (superseded), §T19.9 item L | frame: plan-c.txt, the `Start` screen; then Esc | row 1 holds ST-T-23 `REFUGIUM  /  SITTING` and, at its right, `SIGNET / TEST`; rows 2 and 23 are 80 `─`; `│` at column 21 on rows 3-22; row 6 begins its body text at column 24 (`p` of `plan 0000000c on signet`); row 24 ST-T-03; after Esc the step list in the rail's place, rows `> Start`, `  Seed C`, `    random bits`, `    passphrase`, `  Plate seed C`, `  Hand-back`, `  Wallet check`, `  Plates password`, `  Steel plates`, `  End` in this order |
| ms_w1t_choice_keycap | §T3.5 r2 (R1, R2, R3) | frame of a model holding ST-M-01 and an input line, colour on at 80 x 24; then colour off | text from column 24 (column 29 with the step list open, §T19.9 item L); rows `[1] dice, hand-checkable (selected)`, `[2] dice, hashed`, `[3] coin flips`, `[4] Entropia pills` each on its own row, a hint row between `[1]` and `[2]`, a blank row after the lead, the prompt `Press Enter for 1, or type 2, 3 or 4:` on its own row; colour: `ESC[1;33m[2]ESC[0m dice, hashed`, `ESC[7mESC[1;33m[1] dice, hand-checkable (selected)`, an `ESC[2m` hint; colour off: only `ESC[7m`/`ESC[0m` styles, `ESC[7m[1] dice, hand-checkable (selected)`, the same rows as with colour |
| ms_w1t_choice_yn | §T3.5 r2 (R2) | frame of a model holding `keep it? (y/n) n: stay as it is; y: wipe it` and an input line, colour on at 80 x 24 | rows in order, each on its own row: `keep it?`, `[n] stay as it is`, `[y] wipe it`, `(y/n)`; colour: `ESC[1;33m[n]ESC[0m stay as it is` |
| ms_w1t_verify_shared_frame | §T19.9 item L (replaces the earlier plain-frame row of §T3.5 r2 R4) | verify's frame (`Tui::with_port(_, true)`) of a model holding `first line`, a 149-character line of `word` repeats, and the input `ab`; then the same with the input hidden | the frame holds ST-T-23 `REFUGIUM  /  VERIFY`, `first line` and `ab`; hidden, `ab` appears nowhere in the frame |
| ms_w1t_verify_form_echoes_typed_words | §T19.9 item S (W1T Q3, Brian 2026-12-03, reaffirmed 2026-12-04) | `verify`'s plate form (title `Verify a backup plate`, ST-SF-01) holding the line `cash dog negative` as entered and the line being typed `stem include` | the frame holds `Seed words or ms1`, `cash dog negative` and `stem include` |
| ms_w1t_seed_form_echoes_brought_words | §T19.9 item S (W1T Q3) | plan-k.txt to the brought seed's form (ST-SF-06); `point day chuckle` and Enter; then `bottom maze` unfinished | the screen holds `point day chuckle` and `bottom maze` |
| ms_w1t_brought_backup_review | §T19.9 item S (s2 I4) | plan-k.txt, a brought seed with its own backup, to ST-SW-01's screen; once with `q` (the viewer; Esc closes it) and once with Enter alone | the screen holds ST-SW-01; `q` shows `CompactSeedQR`, Esc returns to ST-SW-01's screen; Enter then shows the readback form (ST-SF-08 `from its backup`) with no ST-SW-01 |
| ms_w1t_look_env | §T3.5 (D1, D2) | `Look::from_vars` on environment values: a UTF-8 `LANG`; `LC_ALL=C` over a UTF-8 `LANG`; an empty `LC_ALL`; `LC_CTYPE` UTF-8 over `LANG=C`; none set; `NO_COLOR=1`; `NO_COLOR` empty; `TERM=dumb` | unicode: yes, no, yes (the `LANG`), yes, no; colour: no, yes, no |
| ms_w1t_layout_ascii | §T3.5 (D1), §T19.9 item L | frame of a small model (a done, the current, a redo, a locked step) with the ASCII look at 80 x 24 | every byte ASCII; rows 2 and 23 are 80 `-`; `\|` at column 21 on rows 3-22; row 6 holds `+ Done step` and begins its body text at column 24; with the box-drawing look row 23 is 80 `─` |
| ms_w1t_no_color | §T3.5 (D2) | frame of the same model with colour off, a chosen row, a practice banner and a practice footer | the only SGR sequences are `ESC[0m`, `ESC[1m` and `ESC[7m` (every other sequence a cursor or erase one); the chosen row is `ESC[7m` + its text; the screen's rows equal the coloured frame's |
| ms_w1t_color_palette | §T3.5 (D2, D3), §T19.9 item L | frame of the same model with colour on and the step list open and a row chosen; then colour on with a practice banner | the frame holds `ESC[1;36mREFUGIUM` and `ESC[7m`; the rows hold `+ Done step`, `> Current step`, `! Redo step` and `= Locked step`; with a practice banner row 2 is the banner's text (marks in the text either way) |
| ms_w1t_key_line_style | §T3.5 (D3), §T19.9 item K | frame with the key line ST-T-03; then ST-T-07 | ST-T-03 is in the frame as it is (unstyled, legible without colour); ST-T-07 is unstyled (`ESC[24;1H` then its text); row 24's visible text is ST-T-03; a key line of the `Key: action` form (ST-T-04, ST-T-08, ST-T-09) styles each key `ESC[1;36m` … `ESC[0m` |
| ms_w1t_overlay_box_quit | §T3.3 item 7 | frame: plan-c.txt at ST-PP-01; Ctrl-Q; then `n` | a box at columns 30-77, top edge `┌ Quit? ` + `─` to `┐`, each row `│ ` + 44 columns + ` │`, the panes' borders intact on rows 3-22, centred (gaps differ by at most one row), the text from ST-Q-01, the last row inside ST-T-09, bottom edge `└` + 46 `─` + `┘`; row 24 ST-T-09; after `n` no box and row 24 ST-T-03 |
| ms_w1t_overlay_box_glossary | §T3.3 item 7 | frame: plan-c.txt at ST-M-01; Ctrl-G; Esc | the same box titled `Glossary`, first text ST-G-03, key row ST-T-10, row 24 ST-T-10; after Esc no box |
| ms_w1t_overlay_box_change | §T3.3 item 7 | frame: the walk of `ms_w1t_back_words_shown_confirm` to ST-BK-01; then `n` | the same box titled `Change`, text from ST-BK-01, key row ST-T-09; after `n` no box |
| ms_w1t_overlay_box_locked | §T3.3 item 7 | frame: plan-c.txt waiting for the wallet file; Esc; choose `Plate seed C`; Enter; Up | the same box titled `Locked`, text ST-T-13, key row `any key: close`; after Up no box |
| ms_w1t_too_small | §T3.2 | frame at 79 x 24, then 80 x 23 | only ST-T-02 at row 1, both times; a key `1` changes nothing |
| ms_w1t_wrap_body | §T3.3 item 5 | frame: plan-c.txt at ST-PP-01; then plan-root.txt drawn by dice, hand-checkable (the driver's 119 rolls, each of 1-4), at root 1's words screen | ST-PP-01 wrapped at spaces to 50 columns, no line longer than 50, the words in order; ST-PL-17's word-24 line (`word 24: <11 bits> from rolls 118-119 and the checksum`, 56 columns) on two body rows, `word 24: <11 bits> from rolls 118-119 and the` then `    checksum` (indented 4 spaces); no other row of the body shown indented 4 spaces (the other ST-PL-17 lines, the four-word lines and the ms1 lines not re-wrapped) |
| ms_w1t_scroll_hint | §T3.3 item 5, §T4, §T19.9 item K | frame: plan-root.txt drawn by dice, hand-checkable, at root 1's words screen at 80 x 24 (its body is taller than 20 rows); then plan-full.txt `Start` (its body is not) | words screen: row 24 is ST-T-03b then ST-T-05; it opens at its last rows (PgDn changes nothing); PgUp moves it by 19 rows (the first row shown before is the last row shown after); PgDn then shows the last rows again; `Start`: row 24 is ST-T-03 alone, and the cursor is shown (`ESC[?25h`) at column 24 of the input line, the row below ST-UI-01 |
| ms_w1t_step_marks | §T5.1 | frame: plan-root.txt after root 1's passphrase is taken | rows, the mark first: `+ Root 1`, `+   random bits`, `+   passphrase`, `> Seed B`, `>   passphrase`, `  Seed D`, `  Plates password`, then the plates, `  Hand-back`, `  Wallet check`, `  End` |
| ms_w1t_forward_limit | §T5.2, §T4 | frame: plan-c.txt at `Seed C` random bits; Esc, Down to `Plate seed C`, Enter; then at `Seed C` random bits with 40 coins typed, Esc, Down to `passphrase`, Enter | ST-T-07 on row 24 both times; the list keeps its focus; nothing else changes (the 40 coins kept); while the list has the focus the chosen row is in reverse video, padded to 24 columns (`  Plate seed C`, then `    passphrase`) |
| ms_w1t_back_keeps_answers | §T6, §T7.1 | frame: plan-c.txt, the C answers through the passphrase pair, stopped at ST-PP-07's ST-UI-01 (no words shown yet); Esc, Up to `random bits`, Enter; Enter on ST-T-11; then Enter on the passphrase's ST-T-11, and the rest of the C answers | no ST-BK-01; ST-T-11 `the random bits drawn` then `the passphrase`; the hand-back byte-equal to base `ms_sit_drawn_coins`'s |
| ms_w1t_back_change_redo | §T7.2 | frame: plan-root.txt (root 1 passphrase empty); after seed B's passphrase and before any plate, back to `Root 1`/`passphrase`, `c`, `r`, `r` | `Seed B` and its `passphrase` marked `!`; going on shows ST-T-11 `the passphrase` for B; I2 `child B`/`child D` fingerprints = `bip85::grown` with root passphrase `r` |
| ms_w1t_back_words_shown_confirm | §T7.3, §T7.4, E-SIT-92 | frame: plan-c.txt after ST-PL-01 (plate SEED C shown), ST-PL-02 `y` and its check passed (ST-PL-04: the plate row's answer is taken, so it is done, §T5.2, §T7.3; build readings 5); Esc, to `Seed C`, `random bits`, Enter; `c`, Enter on ST-M-01, a new coin draw whose entropy differs from the kept one; `n`; again `c`, Enter, the same new draw; `y` | going to the row shows no overlay, only ST-T-11 `the random bits drawn`; after the new draw's last line ST-BK-01 `take the new answer for Seed C, random bits, in place of the one kept from before? That costs:` and ST-BK-08; after `n` ST-T-11 `the random bits drawn` again and every mark as before; after `y` the run has ended: SI-STOP-B, ST-END-19, exit 130 (E-SIT-92) |
| ms_w1t_back_root_pass_grown_words | §T7.3, E-SIT-92 | frame: plan-root.txt after `Words seed B` (ST-PL-13) and plate SEED D shown; back to `Root 1`, `passphrase`; `c`, a passphrase pair other than the kept one; then plan-full.txt at 80 x 24, every plate row done (before the hand-back), back to `Root 1`, `random bits`, `c`, a new draw | no overlay on going back; both times ST-BK-01 for the row, then ST-BK-08 as the only cost, no `gets new words`; the overlay fits the box: row 24 is ST-T-09 alone |
| ms_w1t_back_handback_replaced | §T5.3, §T7.3, §T7.4, §T9.3, §T11.3 | frame: plan-c.txt to the waiting screen (plate SEED C checked; Enter on `Hand-back`), `s`; back to `Plate seed C`, its check skipped (ST-PL-09 `s`, ST-PL-10's sentence), `y`; on to `Hand-back`, then Enter there; `s`; again back to `Plate seed C`, its check passed, `y`; on to `Hand-back`, Enter | no overlay on going back; ST-BK-04 once the skip is taken; the file renamed `<path>.replaced-1` at `y`; entering `Hand-back` writes nothing (no file at `<path>` until its Enter); at its Enter ST-HB-W3 naming `.replaced-1` and a new hand-back at `<path>` with key C `verified no`; the second time ST-BK-04, `.replaced-2`, and `verified yes` |
| ms_w1t_back_rename_fails_second | §T7.4 (I-2) | frame: plan-c.txt, passphrase `b`; the I8 of `ms_w1t_wide_check_wrong_seat`, Enter on ST-W-09 (a fail, I9 `result fail`); back to `Seed C`, `passphrase`, a new pair, `y`, with a read-only seam on the hand-back rename (the I9 rename made first); second leg: the same, with the undo seam (the I9's rename back) also read-only | ST-BK-06 naming the hand-back; the I9 back at its path (renamed back before ST-BK-06); nothing changed; no `.replaced-1` of either left; second leg: ST-BK-06b naming the hand-back's path, with `<stuck>` `<closing-out> is now <closing-out>.replaced-1 (`…`)`, `y` ignored, `n` closes; the I9 at `.replaced-1`; the hand-back at its path |
| ms_w1t_back_browse_free | §T6, §T7.3 (STOP-T3) | frame: plan-c.txt to the waiting screen (plate SEED C shown and checked; Enter on `Hand-back`), `s`; Esc, to `Seed C`, `random bits`, Enter on ST-T-11; to `Plate seed C`, its check passed again; on to `Hand-back` (it opens the `Wallet check` screen, §T9.3) | no ST-BK-01 at any point; no `<path>.replaced-1`; the hand-back's bytes and mtime unchanged (not written again); every mark `+` as before |
| ms_w1t_back_hot_words_kept | §T7.1, §T7.3 (I-4) | frame: plan-hotq.txt, dave's seed brought, ST-HOT-06's 24 words typed, on to `Hand-back`; back to `Phone wallet`; Enter on ST-T-11; again back, `c`, other 24 words whose child is taken (ST-HOT-08); then (build readings 7) back to `Phone wallet`, `y` at ST-HOT-09, `n` at ST-BK-01; again back, `n`, Enter, `c`, an empty line, `n` at ST-BK-01; back to seed B's `passphrase`, `c`, `x` twice, `y` at ST-BK-01, on to `Phone wallet`, `n`, Enter on ST-T-11; a second session: plan-hotq2.txt (plan-hotq.txt with a second `key ?` block, erin, heir, seat @5), dave's seed B, erin's SEED P, `n`, C5's words; back to erin's `words`, `c`, the words of a letter-D seed; on to `Phone wallet`, `n`, Enter on ST-T-11; a third session: the same up to ST-HOT-04, back to seed B's `words`, `c`, SEED P's words; a fourth session: plan-hotq.txt, `n`, an empty line, on to `Hand-back`; back to `Phone wallet`, `n`, C5's words | ST-T-11 `the phone wallet words typed`, none of the 24 words on screen; Enter keeps it (no overlay); after ST-HOT-08 the kept phone wallet seed stays (I2's `hot` line unchanged), no ST-BK-01; `y` and the empty line each show ST-BK-01, and its `n` leaves the kept child (I2's `hot` line unchanged); after the passphrase change Enter on ST-T-11 shows ST-HOT-07, then ST-HOT-06; second session: `Phone wallet` is marked `!` after erin's new words, Enter on ST-T-11 shows ST-HOT-08 (`letter D`), never ST-HOT-04; third session: ST-BR-07 (`letter P is already Seed P (erin, heir)'s`), exit 1; fourth session: ST-BK-01 with ST-BK-04 before C5 is taken, and `Hand-back` marked `!` after `y` |
| ms_w1t_locked_while_waiting | §T5.3 (W1T Q11, Q14) | frame: plan-c.txt to the waiting screen (Enter on `Hand-back`; no closing file); Esc; Up to `Plate seed C`, Enter; a key; Up to `Hand-back`, Enter; Esc; `s`; on `End`: Esc, Up to `Plate seed C`, Enter | every row before `Wallet check` marked `=`, sub-steps included; each Enter on them shows ST-T-13 over the body region (key line ST-T-04) and the list keeps its focus; the key after it closes it; Esc returns to the waiting screen; after `s`: no row marked `=`, and Enter on `Plate seed C` opens its screen; no `.replaced-1` file; no I9 |
| ms_w1t_success_screen | §T9.5 (W1T Q10) | frame: plan-root-e.txt as `ms_w1t_wide_check_passphrased` (root passphrase `r`, B `x`, E `y`), `XDG_RUNTIME_DIR` unset; Enter on ST-W-09; then Enter; then line mode, the same | after the run, with no key, the `End` body: ST-END-05 in reverse video; `  seat @0: proved: its key is made from the words and the passphrase of Seed B (alice, creator), grown from root 1`, `  seat @1: … Seed E (alice-emergency, creator), grown from root 1` with ` and the passphrase`, `  seat @2: proved: its key is made from the words of Seed D (carol, heir), grown from root 1`, `  seat @3: …` for Seed F without it; `  Root 1 (alice, creator): fills no seat itself; seats @0, @1, @2, @3 above are proved from seeds this sitting grew from its words and its passphrase`; no ST-END-13 (no `record` line); ST-END-10 with an empty `<unchecked>`; ST-END-12; no ST-END-01, no ST-CL-03; Enter: ST-END-02 with the `passed` `<next>`, exit 0. Line mode: ST-CL-03, then the same lines on stderr, ST-END-12 included |
| ms_w1t_success_screen_plate_skipped | §T15.1 ST-END-10, ST-END-02 (I-2) | frame: plan-c.txt, plate SEED C's check skipped (ST-PL-09 `s`, ST-PL-10's sentence), then a passing check | ST-END-10 ends `; check seed C's plate "SEED C" before anything else, as mr-gui lists it, and keep it until then (its check was skipped)`; line mode the same; ST-END-02's (2) ends with the same clause and its (3) with `, but only once every skipped plate check has passed` |
| ms_w1t_wait_text_lock | §T9.3 (STOP-T1; W1b text 4; STOP-T6) | frame: plan-c.txt with a usable RAM folder (I3 written at plate SEED C) to the `Hand-back` screen, the hardening step's lock made to succeed (`/proc/swaps` given as its header line only, through §T9.3's seam); then made to fail (base row `ms_start_hardening_warning`'s seam); then, once W1b is built, locked at start and W1b's valve made to unlock memory before the `Hand-back` screen | ST-W-01 (holding `your secrets are never written to disk`) the first time; ST-W-01c (holding `the only file this program writes them to is the plates file, encrypted with your plates password`, and neither `writes them to no file` nor `never written to disk`) the second and third (they were ST-W-01b before STOP-T6; ST-W-01b's own leg is `ms_w1t_wait_text_swap`'s (7)); in each leg no file at the hand-back path before Enter |
| ms_w1t_wait_text_swap | §T9.3 (STOP-T4, STOP-T6) | frame: plan-c.txt to the `Hand-back` screen, the hardening step's lock made to succeed in legs (1)-(6), the swap probe's read given through §T9.3's seam; legs: (1) a usable RAM folder (I3 written at plate SEED C) and `/proc/swaps` holding its header line and the line `/dev/sda2 partition 8388604 0 -2`; (2) that RAM folder and the read failing (`EACCES`); (3) that RAM folder and an empty file; (4) `XDG_RUNTIME_DIR` unset (ST-RAM-01, no I3) and the `/proc/swaps` of (1); (5) `XDG_RUNTIME_DIR` unset and the read failing; (6) a usable RAM folder with every I3 write made to fail after `plates.tmp` is created (ST-HARD-03), and the `/proc/swaps` of (1); (7) the lock made to fail (base row `ms_start_hardening_warning`'s seam) and `XDG_RUNTIME_DIR` unset; (8) the lock made to fail, a usable RAM folder (I3 written at plate SEED C) and `/proc/swaps` holding its header line only; each leg then Enter | ST-W-01c (holding `the only file this program writes them to is the plates file, encrypted with your plates password`, and neither `writes them to no file` nor `never written to disk`) in legs (1), (2), (3), (6) and (8); ST-W-01 (holding `your secrets are never written to disk`) in legs (4) and (5); ST-W-01b (holding `this program writes them to no file`, and not `never written to disk`) in leg (7); in each leg the `Wallet check` screen after Enter keeps the same text above ST-HB-W4 |
| ms_w1t_quit_before_handback | §T8 | pty: plan-c.txt, the C answers to the plate screen; Ctrl-C; `n`; Ctrl-Q; `y` | ST-Q-01 twice; after `n` the plate screen as before; after `y` the restore, ST-END-03, exit 1; no `refugium-sitting` folder; no hand-back |
| ms_w1t_quit_after_replaced | §T8, §T7.4 | pty: plan-c.txt to the waiting screen (Enter on `Hand-back`) with plate SEED C skipped-then-checked as `ms_w1t_back_handback_replaced`, `s`; back, change, `y`; Ctrl-Q, `y` | ST-Q-01 (not ST-Q-02) with the `<replaced>` clause naming `.replaced-1`; ST-END-03 with it; exit 1; `<path>` absent, `<path>.replaced-1` present |
| ms_w1t_quit_after_handback | §T8 | pty: plan-c.txt to the waiting screen (Enter on `Hand-back`); Ctrl-Q; `y` | ST-Q-02 with `The wallet check is not done: …`; ST-END-04 with its `<check>` clause; exit 1; the hand-back kept |
| ms_w1t_sigterm_stops_at_once | §T8 | pty: SIGTERM at the plate screen | no ST-Q text; the restore; ST-END-03; exit 1 (base `ms_sit_wipe_on_sigterm`'s rule) |
| ms_w1t_hard_on_start | §T9.1 | frame: the hardening step's `mlockall` made to fail (base row `ms_start_hardening_warning`'s seam), plan-c.txt | the `Start` body holds ST-HARD-01 `lock its memory in RAM`, an empty line, ST-T-12, an empty line, then ST-START-06; nothing on stderr before the alternate screen; line mode (same seam): ST-HARD-01 on stderr as the base |
| ms_w1t_refusal_stays | §T9.2 (walk 14a) | frame: plan-root.txt at ST-PL-03, a plate with word 5 `zzzz` | ST-PL-20 `word 5 is not a word of the BIP-39 English list` stays on the body above ST-PL-09 |
| ms_w1t_keys_parser | §T4 | unit: bytes `ESC` then 60 ms of nothing; `ESC [ A`; `ESC [ 5 ~`; `0x11`; `0x03`; `0x07` | Esc; Up; PgUp; Ctrl-Q; Ctrl-C; Ctrl-G |
| ms_w1t_dice_live_nav | §T4 | frame: dice-hand live screen; Esc; Esc; Ctrl-G; Esc; `1` | the step list opens and closes; the glossary opens and closes; ST-D-02 counts one roll only; no ST-D-03 |
| ms_w1t_glossary_overlay | §T13.3 | frame: plan-c.txt at ST-M-01 (body: ST-NAME-02 `Seed C (bob, cosigner)`, then ST-M-01); Ctrl-G; Esc | ST-G-03; the first entries `seed`, `drawn`, `hand-checkable`, `hashed`, `coins`, `pills` (the terms the body holds, §T13.3's rule, §T13.2 order), then an empty line, then the rest from `card`; after Esc the input line as it was |
| ms_w1t_frame_zeroizing | §T2 | unit: the types of `tui::frame`'s result, the body line and the input buffer | `Zeroizing<String>`, `Zeroizing<String>`, `Zeroizing<Vec<u8>>`; the writer is the fd-2 `write(2)` writer (no `BufWriter`) |
| ms_w1t_waiting_goes_on | §T9.3, §T10.2, §T10.3 (W1T Q4, Q7) | frame: plan-full.txt to the waiting screen (the lock made to succeed, as `ms_w1t_wait_text_lock`); the test writes the I8 of base `ms_sit_closing_ready_pass` (in §T10.1's grammar) 1 s later; no key for 2 s; then Enter | ST-W-01, ST-HB-W4, ST-W-02, ST-W-03; then, with no key, ST-W-09 naming the closing-in path in place of ST-W-02 and ST-W-03, key line ST-T-15, and no ST-W-04 (no run without Enter); after Enter: ST-W-04, ST-W-05 and the card form's lines, ST-W-06 and the parentage lines, ST-CL-06; then `End`'s success screen with form (e) `  the phone wallet seed: proved: it is seed B's BIP-85 child, as the wallet card records it`; I9 `result pass` |
| ms_w1t_handback_enter_writes | §T9.3, §T5.3 (W1T Q1, Q3, Q4) | frame: plan-c.txt to the `Hand-back` screen; 1 s with no key; Enter | before Enter: ST-W-01 then the input line, key line ST-T-03, no file at the hand-back path, no ST-HB-W1 or ST-HB-W4; after Enter: the hand-back at its path; the same body with ST-W-01 above, an empty line, ST-HB-W4 naming the path, an empty line, ST-W-02, ST-W-03; key line ST-T-08; the current row `Wallet check`; every row before it marked `=` |
| ms_w1t_found_prompt_keys | §T4, §T10.3 (W1T Q6, Q7) | frame: plan-c.txt to the waiting screen; the test writes the I8 of `ms_w1t_wide_check_no_hot`; at ST-W-09: `s`, `n`, `y`, Esc; then Enter | ST-W-09 naming the closing-in path in place of ST-W-02 and ST-W-03, key line ST-T-15; after `s`, `n`, `y` and Esc the frame unchanged (no ST-W-02, the step list without the focus, no `End`, no run, no I9); after Enter: ST-W-04 and the run |
| ms_w1t_found_prompt_poll | §T10.3 (W1T Q6) | frame: plan-c.txt to the waiting screen; the I8 of `ms_w1t_wide_check_no_hot`; at ST-W-09 the test deletes it, waits 1 s, then writes the I8 of `ms_w1t_wide_check_record_over_seat`, waits 1 s | after the delete: ST-W-02 and ST-W-03 again, no ST-W-09; after the refused file: ST-CI-09 in the status line, ST-W-02 and ST-W-03, no ST-W-09; no run, no I9 |
| ms_w1t_failed_i8_replaced | §T10.2 (W1T Q9) | frame: plan-c.txt, passphrase `b`; the I8 of `ms_w1t_wide_check_wrong_seat`, Enter on ST-W-09 (a fail); then the test writes the same I8 bytes again at the closing-in path (atomically, as mr-gui does: a new inode), Enter on its ST-W-09 (a second fail) | after the second fail one `<closing-in>.failed`, holding the second I8's bytes; no file at the closing-in path; I9 `result fail` |
| ms_w1t_fail_rename_fails | §T10.2, §T4 (W1T Q9) | frame: plan-c.txt, passphrase `b`; the I8 of `ms_w1t_wide_check_wrong_seat`, Enter on ST-W-09, with a seam making the I8's rename fail; at ST-W-10: `s`, Esc; then the seam removed and Enter | ST-CL-06 and I9 `result fail` before ST-W-10; ST-W-10 naming the closing-in path, key line ST-T-15; `s` and Esc dropped (no `End`, no step list focus), the I8 not read again while ST-W-10 waits; after Enter: the I8 at `<closing-in>.failed`, ST-W-08 (a), ST-CL-04, ST-W-07, ST-W-02, ST-W-03 |
| ms_w1t_success_record_seat | §T9.5 (W1T Q10, Q12) | frame: plan-c.txt; the I8 of `ms_w1t_wide_check_no_hot` (its `record @0=[<fp>/<path>]<key>` line); Enter on ST-W-09 | the success screen: ST-END-05; `  seat @1: proved: its key is made from the words of Seed C (bob, cosigner)`; then ST-END-13 for `seat @0`; ST-END-14 (1) … (4) with (2) `<fp>` and (3) `m/<path>` from that `record` line; ST-END-15 with that `m/<path>` and `@0`; ST-END-10; ST-END-12; no line of the screen holds `mr verify` or `KEY` |
| ms_w1t_back_after_pass | §T5.3, §T7.3, §T7.4 (W1T Q11, Q11b) | frame: plan-c.txt, a passing check (the I8 of `ms_w1t_wide_check_no_hot`, Enter on ST-W-09); on `End`: Esc, to `Seed C`, `passphrase`, `c`, a new pair `d`, `n`; again `c`, the pair `d`, `y` | going to the row: no overlay, no row marked `=`; ST-BK-01, then ST-BK-04, then ST-BK-07; after `n` nothing renamed; after `y`: the I9 (`result pass`) at `<closing-out>.replaced-1`, the I8 at `<closing-in>.replaced-1`, the hand-back at `<path>.replaced-1`; no file at the closing-out, closing-in or hand-back path; `Hand-back`, `Wallet check` and `End` marked `!` |
| ms_w1t_return_after_pass | §T10.3, §T9.3 | frame: plan-c.txt, a passing check as `ms_w1t_back_after_pass`; on `End`: Esc, Up to `Hand-back`, Enter; then Enter | the `Wallet check` screen: ST-W-01, ST-HB-W4, ST-CL-03, ST-UI-01; no ST-W-09, no run; the I9's and the I8's bytes and mtimes unchanged; after Enter: `End`'s success screen |
| ms_w1t_wide_check_passphrased | §T10.2 (R5), §T19.4 | plan-root-e.txt, root passphrase `r`, B `x`, E `y`; I8 from a card minted from its I2 by `mr create` with `--keys` only (no `--addendum-to`, no `--supersedes`: as mr-gui mints, so the card has no Pubkeys TLV) | the card form's request: `seeds` = B's, D's, E's and F's words, in that order (base §8.1's); `passphrase` = `1=x`, `3=y`; `keys` empty; exit 0; its last line `verify: passed` (no `only filled`); ST-CL-03 without `<hot>`; I9 `result pass` |
| ms_w1t_verify_card_passphrase | §T19.4 | codec: `api::verify` card form on a two-seat card `api::create` mints from `--keys` records only (no chain), seed 1 at `@0`, seed 2 at `@1` with passphrase `x`: (1) `seeds` both, `passphrase` [`2=x`]; (2) `seeds` seed 1, `keys` seed 2's records (draft 1's request); (3) `seeds` both, `passphrase` [`3=x`]; (4) `passphrase` [`1=x`] and no `seeds` | (1) exit 0, last line `verify: passed`; (2) exit 0, last line starting `verify: passed, but seat @1 is only filled`; (3) exit 1, `` `--passphrase 3`: there is no seed 3 (2 given) ``; (4) exit 1, `` `--passphrase`: no --seeds given; a passphrase belongs to a seed given with --seeds `` |
| ms_w1t_wide_check_no_hot | §T10 (R5) | plan-c.txt; I8 with C's card, no `arg` | one card form run; no ST-W-06; ST-CL-03; I9 `result pass` |
| ms_w1t_wide_check_no_seed_words | §T10.2 (FOLLOWUPS w1t-s5) | plan-root-e.txt to a pass; plan-c.txt with passphrase `b` and a card minted under `a` (a fail); each in the TUI and in line mode | no line `seed <n> read as <language>: <words>` on the success screen, the waiting screen or stderr; the check's other lines stay |
| ms_w1t_wide_check_wrong_seat | §T10.2 (W1T Q8, Q9) | frame: plan-c.txt, passphrase `b`; I8 whose card was minted with C's key under passphrase `a` | ST-W-08 (a) `ERROR! Seat @1 does not hold Seed C (bob, cosigner)'s key!`, then ST-CL-04, then ST-W-07; I9 `result fail`; the I8 renamed `<closing-in>.failed` (no file at the closing-in path); the waiting screen stays open with ST-W-02 and ST-W-03, no `End`; `s`: `End` with ST-END-01 `Wallet check: failed: mr-gui will not take deposits to this wallet`, no ST-CL-02, exit 0 |
| ms_w1t_wide_check_seat_swapped | §T10.2 step 3 (C-1) | plan-root-e.txt (root passphrase `r`, B `x`, E `y`); a card minted by §T12.6's Cards rule but with D's and E's `--keys` records and `--seat-map` letters swapped (seat @1 D's, seat @2 E's) | the card form's lines, whatever they end with (review r1 says the swap passes it; not run); then ST-W-08 for `seat @1` naming `Seed E (alice-emergency, creator), grown from root 1` and for `seat @2` naming `Seed D (carol, heir), grown from root 1`; ST-CL-04; I9 `result fail` |
| ms_w1t_wide_check_record_over_seat | §T10.4 (C-1) | frame: plan-c.txt; a card `wsh(sortedmulti(2,@0,@1))` with `--keys @0=<extra 0's record> @1=<M's record>` (§9.6's brought 12 M, `m_words`), `--seat-map O,M`; its I8 with `record @0=<extra 0's record>` and `record @1=<M's record>`; then line mode, the same, an empty line at ST-W-L1, then `skip` | ST-CI-09 naming `seat @1` and `Seed C (bob, cosigner)` in the status line; no run; no I9; the screen keeps polling (no I9 is written; without ST-CI-09 the run would write one, `result fail` for this fixture); line mode: ST-CI-09, then ST-W-L1 again, no run's lines, no I9; after `skip`: ST-CL-02 and ST-END-01 `Wallet check: skipped: make no deposit until it is done`, exit 0 |
| ms_w1t_wide_check_seat_other_letter | §T10.2 step 3 (C-1) | plan-c.txt; the card of `ms_w1t_wide_check_record_over_seat`; its I8 with `record @0=<extra 0's record>` only | the card form's lines: the `fills no seat of this card` warning for seed 1, then `mr: no given seed fills a seat of this card or agrees with what fills it: ...`, exit 1; then ST-W-08 for `seat @1` naming `Seed C (bob, cosigner)`; ST-CL-04; I9 `result fail` |
| ms_w1t_wide_check_record_over_seat_only_filled | §T10.4 (C-1) | frame: plan-root-e.txt (seats @0-@3 by seeds B, E, D, F; root passphrase `r`, B `x`, E `y`); a card minted from its hand-back as `ms_w1t_wide_check_passphrased`; its I8 with `record @2=<another key>` (a key no seed of this sitting gives), the card's seat @2 holding that record; then line mode, the same, an empty line at ST-W-L1, then `skip` | ST-CI-09 naming `seat @2` and `Seed D`; no run; no I9; the screen keeps polling (its card form run would end `verify: passed, but seat @2 is only filled`, exit 0, the exit-0 path of review r1's C-1); line mode: ST-CI-09, then ST-W-L1 again, no run's lines, no I9; after `skip`: ST-CL-02 and ST-END-01 `Wallet check: skipped: make no deposit until it is done`, exit 0 |
| ms_w1t_wide_check_card_missing_seat | §T10.2 step 3 (iv) (I-4) | plan-full.txt; a card minted as its hand-back's but with seats @0-@3 only (no @4); its I8 with `record` lines for the seats it has; then (step 3 (v), build readings 8) plan-c.txt, the I8 of `ms_w1t_wide_check_no_hot` with `record @5=<extra 5's record>` after its `record @0`, an empty line at ST-W-L1, then `skip` | the card form's lines (a seed whose letter no seat uses is only warned); ST-W-08 for `seat @4` naming dave's seed; ST-CL-04; I9 `result fail`; plan-c: the line ``mr: `@5=` is refused: this card has 2 seats``, no ST-W-08 line, ST-W-11, ST-CL-04, no ST-END-05, I9 `result fail` |
| ms_w1t_check_spawn_fails | §T10.2 (Brian 2026-11-19, P4 / I-1) | plan-c.txt, passphrase `a`; a card that passes in the I8; the worker-thread start seam fails; Enter on ST-W-09; the seam off, Enter again; then line mode, the same, the seam on: an empty line at ST-W-L1; at ST-W-L2 `skip`, then `QUIT` (architect os-memlock M7/M8/I-2, 2026-11-19); and a second leg with the seam off before the empty line at ST-W-L2 | ST-W-12 on the Wallet check screen, no `internal error`, the hand-back's bytes unchanged, no I9; the second Enter runs the check and writes `result pass`; line mode: ST-W-12, then ST-W-L2; `skip`: ST-W-L2 again, no ST-W-L1, no ST-CL-02, no ST-END-01 `skipped`; `QUIT`: ST-END-04, exit 130, the hand-back's bytes unchanged, no I9; second leg: `result pass` |
| ms_w1t_fail_then_retry | §T5.3, §T10.2, §T10.3 (W1T Q6 … Q9, Q11) | frame: plan-c.txt, passphrase `b`, to the waiting screen; the test writes the I8 of `ms_w1t_wide_check_wrong_seat`; Enter on ST-W-09; then, with no key, 1 s after ST-W-07, the test writes a new I8 whose card was minted with C's key under passphrase `b`; Enter on ST-W-09; on `End`: Esc, Up to `Plate seed C`, Enter | after the first I8: ST-W-09 and no run before Enter; after Enter: ST-W-04, ST-W-05 and the card form's lines, ST-W-08 (a), ST-CL-06, ST-CL-04, ST-W-07; I9 `result fail`; the first I8 at `<closing-in>.failed`, no file at the closing-in path; ST-W-02 and ST-W-03 shown again, key line ST-T-08; no row marked `=`; after the new I8: ST-W-09; after its Enter: the first run's lines gone, a new run's lines, ST-CL-06, then `End`'s success screen; I9 now `result pass` at the same path, replacing the first (one file, no numbered or renamed copy); `<closing-in>.failed` still the first I8's bytes; no row marked `=`; Enter on `Plate seed C` opens its screen |
| ms_w1t_fail_then_change | §T7.4, §T9.5 (I-5; W1T Q9, Q11) | frame: plan-c.txt, passphrase `b`; the I8 of `ms_w1t_wide_check_wrong_seat`, Enter on ST-W-09 (a fail, I9 `result fail`); back to `Seed C`, `passphrase`, `c`, a new pair `d`, `y`; on to `Hand-back`, Enter; `s` | ST-BK-01 with ST-BK-04 then ST-BK-05 naming the closing-out path; after `y` the hand-back renamed `.replaced-1` and the I9 renamed `<closing-out>.replaced-1`; `<closing-in>.failed` unchanged; at Enter on `Hand-back` ST-HB-W3 and the rows before `Wallet check` marked `=`; the wait shows ST-W-02 and ST-W-03 (no file at the closing-in path); after `s`: `End` with ST-CL-02 above ST-END-01 `Wallet check: skipped: make no deposit until it is done`, no `<closing>` clause; exit 0 |
| ms_w1t_handback_sha_mismatch | §T10.4 (R10) | frame: plan-c.txt; an I8 whose `handback-sha256` is 64 `0`; then the right one | ST-CI-06 in the status line; the screen keeps polling; then the check runs |
| ms_w1t_closing_hot_mismatch | §T10.4 | plan-c.txt with an I8 holding `arg` lines; plan-full.txt with one holding none | ST-CI-07; ST-CI-08 |
| ms_w1t_skip | §T10.3 | frame: plan-c.txt, `s` at the waiting screen | `End` with ST-CL-02 (empty `<regrow>`) above ST-END-01 `Wallet check: skipped: make no deposit until it is done`; no I9; exit 0 |
| ms_w1t_skip_passphrased | §T15.1 ST-CL-02 (I-6; STOP-T7) | plan-root-e.txt (B `x`), `skip` (line mode) | ST-CL-02 holding `takes no passphrase: its holder loads the seed with its passphrase on their Coldcard, checks the fingerprint on the Coldcard's main screen, then, from mr-gui, registers this Refugium wallet on the Coldcard with its Skip Checks setting off)`, and not `key record` nor `--keys`; exit 0 |
| ms_w1t_skip_regrow | §T15.1 ST-CL-02 | plan-full.txt, `skip` (line mode); then the printed `mr-sitting child --network signet --letters B` run with an Enter, root 1's words, an empty line and an empty passphrase twice on stdin (§T18 item 14) | ST-CL-02 with ` (seed B has no plate of its own: regrow its words from root 1's plate with mr-sitting child --network signet --letters B)`; the printed command exits 0 and prints the 24 words the sitting showed for seed B at ST-PL-13 |
| ms_w1t_closing_default_paths | §T10.3 | plan-full.txt with no closing flags; then with a file at `<dir>/refugium-closing-out-3f9a0c1e.txt` | the session runs (no ST-START-08) and waits on `<dir>/refugium-closing-in-3f9a0c1e.txt`; then ST-START-07 naming the default path, exit 2 |
| ms_w1t_closing_flags_any_plan | §T10.3 | plan-c.txt with `--closing-in` and `--closing-out` | no ST-START-09; the session waits on the given path |
| ms_w1t_line_mode_closing | §T14 | plan-c.txt; at ST-W-L1 an empty line with no I8, then `ready`, then `SKIP` | ST-CI-01 then ST-W-L1; ST-W-L1 again; ST-CL-02; exit 0 |
| ms_w1t_i8_grammar | §T10.1 | `closing::parse` of an I8 with `handback-sha256`, two `card`, one `record`, three `arg`; one with no `card`; one with `card` after `record` | the first round-trips; ST-FILE-06 `card`; ST-FILE-10 |
| ms_w1t_hot_line_letter | §T11.1 (R6) | plan-full.txt to the end | I2 `hot B 12 <i> <C>`, `<C>` ST-HOT-04's letter; no token of I2 other than the first of its line is a BIP-39 English word (the phone wallet seed's word 1 is in no line; review r1 I-9's text) |
| ms_w1t_hot_line_bad_letter | §T11.1 | `handback::parse` with `hot B 12 3 orbit`, `hot B 12 3 Q`; with `hot b 12 3 C`, `hot B 18 3 C`, `hot B 12 03 C`, `hot B 12 3` | ST-FILE-09 `the hot child's letter is one capital letter A to P`, both; ST-FILE-09 `hot is a letter A to P, 12 or 24, an index (0 to 2147483647, no leading zero) and the child's letter A to P`, all four |
| ms_w1t_practice_line | §T11.2 | `handback::parse` with `practice yes`; with `practice no` | parses; ST-FILE-09 `practice is yes, or the line is left out` |
| ms_w1t_hot_record_letter_form | §T19.1 | `mr create` from base `ms_sit_closing_ready_pass`'s I2 with `--hot-record B/12/<i>=<C>`; the same with `=<word 1>` | the same card strings; the letter run prints ST-MR-03's line, the word run the shipped one |
| ms_w1t_hot_record_bad_child | §T19.1 | `mr create … --hot-record B/12/3=Q`; `… =b` | exit 2 with ST-MR-01's reason; exit 1 with the shipped "not in the English list" refusal for `b` (a word) |
| ms_w1t_verify_hot_record_letter | §T19.1 | `mr verify` parentage form with `--hot-record B/12/<i>=<C>` and seed B | exit 0; `=Q` is exit 2 with ST-MR-02's reason |
| ms_w1t_practice_list | §T12.1 | `mr-sitting practice`; then the printed `mr-sitting practice one-seed` (ST-PR-03's form) in line mode in an empty folder, stdin closed at its first prompt | stdout ST-PR-03 and seven lines, `full-1` first, `one-seed` last, the §T12.6 descriptions; exit 0; no ST-HARD text; the printed command reaches the `Start` screen's ST-PR-08 … ST-START-06 (no ST-PF text in line mode, §T14) and its ST-UI-01 (then the stop, ST-END-03, exit 1) |
| ms_w1t_practice_unknown | §T12.1 | `mr-sitting practice full-9` | ST-PR-06; exit 2 |
| ms_w1t_practice_mainnet_refused | §T12.1 | unit: the case loader given `one-seed` with its plan's `network main` | ST-PR-04 naming `one-seed` and `main`; the refusal's exit code 2, the code `practice` exits with |
| ms_w1t_practice_dirs | §T12.1 | `practice one-seed` twice in an empty folder (ended at the waiting screen by `skip`); `--dir` an existing folder holding `refugium-handback-70000007.txt`; `--dir` a missing folder | folders `practice-one-seed`, then `practice-one-seed-2`, mode 0700; ST-PR-05 naming that file, exit 2; ST-PR-07, exit 2 |
| ms_w1t_practice_values | §T12.3 | unit: B(X) for the four labels of §T12.3; the coins pre-fill of `key C`; the dice-hand pre-fill of `root 1` | the four hex values; 252 characters, first 8 `HHTHHTHT` (0xda = 11011010); 119 rolls, first 4 `4214` (0xd3 = 11 01 00 11) |
| ms_w1t_practice_e2e | §T12.7 (R8, R12) | every case of §T12.6, `mr-sitting practice <case>` in line mode, every prompt an empty line | exit 0; each hand-back equals its `hand-back.txt` line for line but `made-by` and `networked`, with `practice yes`; ST-PR-10; I9 equals `closing-out.txt`; ST-PP-04 once per `mismatch yes` and ST-PL-08 once per `check wrong-passphrase` |
| ms_w1t_practice_e2e_tui | §T12.7 | frame: `full-1`, Enter at every screen | the same files as `ms_w1t_practice_e2e`'s `full-1`; ST-PR-01 on row 1 of every frame |
| ms_w1t_practice_library_current | §T12.7 | unit: the generator in memory | every case's five files and `cases.txt` byte-equal to the committed ones |
| ms_w1t_practice_coverage_complete | §T12.7 (R9, R12) | unit: `practice::tags` over the committed cases | the union holds the 51 required tags; a test copy without `full-2` misses `mismatch:grown-emergency` and fails |
| ms_w1t_practice_changed_banner | §T12.4, §T12.8 | frame: `one-seed`, a passphrase `x` typed at the first ST-PP-01; line-mode leg: `practice one-seed`, line mode, a non-empty line at ST-PP-01, then `s`, then `skip` | ST-PR-02 from the next frame on; ST-PR-11 at the waiting screen; no closing-in file written; the hand-back holds `practice yes`; line-mode leg: ST-PR-11 holds `type skip`; `s` gives ST-W-L1 again; `skip` ends, exit 0 |
| ms_w1t_practice_footer_texts | §T12.5 | frame: `full-1`, every screen | each screen's footer is its ST-PF text with `<case tags>` as §T12.5 gives (root 1's second passphrase pair: `root 1, passphrase typed differently: refused`; root 1's plate check: `root 1, plate check, wrong passphrase: refused`); the `Plates password` row's count, source, words and check screens: ST-PF-22, ST-PF-23, ST-PF-25, ST-PF-26 (`words 1 and 5`), each ending `Case: plates password`; no footer wider than 5 rows at 80 columns |
| ms_w1t_practice_prefill_line_mode | §T12.2 | `practice one-seed`, line mode | ST-M-01's line ends with ` [practice: 3; press Enter to take it]`; ST-D-11's with ` [practice: 6 lines; press Enter to take it]`; `practice brought-phone-2`, line mode, 16 empty lines then stdin closed: exit 0 (one empty line per pre-filled one-line block, §T12.2) |
| ms_w1t_glossary_all | §T13.1 | `mr-sitting glossary`; then the printed `mr-sitting glossary card` (ST-G-01's form) | stdout ST-G-01 then ST-G-E01 … ST-G-E21 in order; exit 0; no ST-HARD, ST-NET or ST-LOG text; the printed command prints ST-G-E01 alone, exit 0 |
| ms_w1t_glossary_one | §T13.1 | `mr-sitting glossary "Phone Wallet"`; `mr-sitting glossary MS1`; `mr-sitting glossary phone wallet` | ST-G-E16 alone; ST-G-E13 alone; ST-G-E16 alone; exit 0 |
| ms_w1t_glossary_unknown | §T13.1 | `mr-sitting glossary gloss` | ST-G-02 naming `gloss`; exit 2 |
| ms_w1t_end_texts | §T15.1, §T9.5 | plan-c.txt: a passing check; `skip`; a failing check (as `ms_w1t_wide_check_wrong_seat`) | the pass: the success screen (ST-END-05 …, no ST-END-01); `skip`: ST-END-01 with `Wallet check: skipped: make no deposit until it is done`; the fail then `s`: ST-END-01 with `Wallet check: failed: mr-gui will not take deposits to this wallet`, no ST-CL-02, no row marked `=`; ST-END-02 with the matching `<next>`; exit 0 each |
| ms_w1t_exit_codes | §T12.1, §T13.1 | the refusals above | ST-PR-05 … ST-PR-07 and ST-G-02 exit 2; quitting exit 1 (ST-PR-04's exit 2: row `ms_w1t_practice_mainnet_refused`, as no library case is on `main`) |
| ms_w1t_keys_during_run_pass | §T10.3, §T4 (r3 I-4; W1T Q4) | frame: plan-c.txt to the waiting screen, run held; the test writes the I8 of `ms_w1t_wide_check_no_hot`; Enter on ST-W-09; once ST-W-04 is drawn: `s`, Esc, Enter, Enter; then the release; then Enter | while held: key line ST-T-14, the waiting screen shown, the step list without the focus, no `End`, no file at the closing-out path; after the release: ST-CL-06, then `End`'s success screen, and the session not ended (the Enters pressed during the run are dropped); after the last Enter: ST-END-02 with the `passed` `<next>`, exit 0; no ST-CL-02 anywhere; I9 `result pass` |
| ms_w1t_keys_during_run_fail | §T10.3 (r3 I-4; W1T Q8) | frame: plan-c.txt, passphrase `b`, to the waiting screen, run held; the I8 of `ms_w1t_wide_check_wrong_seat`; Enter on ST-W-09; at ST-W-04: `s`; the release; then `s` | after the release: ST-W-08 (a), ST-CL-06, ST-CL-04, ST-W-07, the waiting screen open with ST-W-02 and key line ST-T-08, no `End`; I9 `result fail`; after the second `s`: `End` with ST-END-01 `Wallet check: failed: mr-gui will not take deposits to this wallet`, no ST-CL-02; exit 0 at its Enter |
| ms_w1t_quit_during_run | §T8 (r3 I-4) | frame: plan-c.txt to the waiting screen, run held, the I8 of `ms_w1t_wide_check_no_hot` (a run that would pass); Enter on ST-W-09; at ST-W-04: Ctrl-Q, `n`, Ctrl-C, `y`; the test then releases the run. Second leg: the I8 of `ms_w1t_wide_check_wrong_seat` run to its fail (Enter on ST-W-09; I9 `result fail`, its bytes kept), then a new I8 (a different mtime) whose card was minted with C's key under passphrase `b`, Enter on its ST-W-09, run held; at ST-W-04: Ctrl-Q, `y`; then the release | first leg: ST-Q-02 with `The wallet check is not done: …` followed by `; the check now running stops, and no result of it is written`; after `n` the waiting screen with key line ST-T-14; after `y` the stop: ST-END-04 with `; the wallet check was not run: run it before any deposit, as mr-gui lists it`, exit 1; after the release no file at the closing-out path and no `<closing-out>.tmp`; the hand-back kept. Second leg: ST-Q-02 with `The wallet check failed: mr-gui will not take deposits to this wallet` and the `<running>` clause; ST-END-04 with `; the wallet check failed: mr-gui will not take deposits to this wallet`; exit 1; after the release the I9 at the closing-out path is byte-identical to the failed run's (`result fail`) |
| ms_w1t_run_ends_under_quit | §T8, §T10.3 (r3 I-4) | frame: plan-c.txt to the waiting screen, run held, the I8 of `ms_w1t_wide_check_no_hot`, Enter on ST-W-09; at ST-W-04: Ctrl-Q; the release with the overlay open; then `n` | after the release, with the overlay still open: ST-Q-02 redrawn with `The wallet check passed` and no `<running>` clause; I9 `result pass`; after `n`: `End`'s success screen, no row marked `=` |
| ms_w1t_resize_during_run | §T3.2, §T10.3 (r3 I-4) | frame: plan-c.txt to the waiting screen, run held, the I8 of `ms_w1t_wide_check_no_hot`, Enter on ST-W-09; at ST-W-04: the frame at 79 x 24, `s`; the frame at 80 x 24; the release; the frame at 80 x 24 | at 79 x 24: only ST-T-02 at row 1; at 80 x 24 while held: ST-W-04, ST-W-05 and the card form's lines so far, key line ST-T-14; after the release: ST-CL-06, then `End`'s success screen (the `s` did nothing: no ST-CL-02); I9 `result pass` |
| ms_w1t_no_poll_during_run | §T10.2, §T10.3 (r3 I-4; W1T Q9) | frame: plan-c.txt, passphrase `b`, to the waiting screen, run held; the I8 of `ms_w1t_wide_check_wrong_seat`, Enter on ST-W-09; while held the test writes a new I8 (a new inode, as mr-gui's atomic write) whose card was minted with C's key under passphrase `b`, then waits 1.5 s; the release; no key for 1 s; then Enter | while held: one ST-W-04 only, no second run's lines; after the release: the first run's ST-CL-06, ST-W-08 (a), ST-CL-04, ST-W-07; the new I8 left at the closing-in path (its inode is not the read one's) and no `<closing-in>.failed`; then, with no key, within 1 s, ST-W-09 for it; after Enter the second run: its lines, ST-CL-06, `End`'s success screen; I9 `result pass` |
| ms_w1t_no_run_under_step_list | §T10.3 (r3 I-4) | frame: plan-c.txt to the waiting screen; Esc (the list takes the focus); the test writes the I8 of `ms_w1t_wide_check_no_hot`, waits 1.5 s; then Esc; no key for 1 s; then Enter | while the list has the focus: no ST-W-04, no file at the closing-out path, the key line ST-T-04; after Esc, within 1 s: ST-W-09 (no run); after Enter: ST-W-04 and the run, then `End`'s success screen; I9 `result pass` |
| ms_w1t_line_skip_during_pass | §T14 (r3 I-4) | line mode: plan-c.txt; the I8 of `ms_w1t_wide_check_no_hot` written before ST-W-L1; stdin at ST-W-L1: an empty line, `skip`, an empty line | ST-CL-06, ST-CL-03, the success screen's lines on stderr (§T9.5's line mode); no ST-CL-02; ST-W-L1 printed once only; I9 `result pass`; exit 0 |
| ms_w1t_line_skip_after_fail | §T14 (r3 I-4) | line mode: plan-c.txt, passphrase `b`; the I8 of `ms_w1t_wide_check_wrong_seat` written before ST-W-L1; stdin at ST-W-L1: an empty line, `skip`, an empty line | ST-W-08 (a), ST-CL-06, ST-CL-04, ST-W-07 with its line-mode ending (ending `press Mint again.`), ST-W-L1 again; the I8 at `<closing-in>.failed`; after `skip`: no ST-CL-02; ST-END-01 `Wallet check: failed: mr-gui will not take deposits to this wallet`; I9 `result fail`; exit 0 |
| ms_w1t_plates_sealed_vectors | §T19.6 (STOP-T6, P8, the KDF) | codec: `seal(K, plates_key(PW6, salt, 100_000), salt, 100_000, iv)`; the same at 600_000; `seal(R, plates_key(PW6, salt, 100_000), salt, 100_000, iv)` | 241 bytes equal to `4d4e454d5359535701010100000186a0070707070707070707070707070707070909090909090909090909090000007b00000032746578743a373236353636373536373639373536643264373036633631373436353733323033313061366536353734373736663732366232303733363936373665363537343061306137303663363137343635323036623635373932303433306137343639373436633635323035333435343534343230343330610e6de4f11bcd17d6ed3876ee0c02feba9aa0834ffe21f69ef6e87ff050e8e67a2344bc4739551648f3b0f10d243e15fcad9d1fca0e8bd19959bf8d7ff93d5110e9fb`; at 600_000: 241 bytes, bytes 12-15 `00 09 27 c0`, SHA-256 `79c4fd3721e949b6d463b96ccb9c853f61984e2b6892d5d44b55c2ad289e506d`; R: 290 bytes, SHA-256 `2d78a1740435cf5ea144b0c7277a7af1f78078f5f685801d82afc1fb21039168` (each made by me 8829885's `pack_deterministic`, reproduced by plates r2's Python and by this fold's own Python; seedhammer a41e919's `sysw.Open` opens all three) |
| ms_w1t_plates_sealed_open | §T19.6 | codec: `open` of `ms_w1t_plates_sealed_vectors`'s 100_000 bytes with `Huge  EYE agree please holiday cotton`; with `huge eye agree please holiday cottons`; each single byte of the 241 flipped (xor 0x01); the iterations field 99_999 and 2_000_001; ct_len 0; R1 replaced by two records, or by one without `text:`; the bytes plus 10 × 0xFF | the payload K; a crypto refusal; every flip refused; both iterations refused before any KDF (each returns in under 50 ms); NotSealed; a shape refusal each; K (a padded image reads) |
| ms_w1t_plates_words | §T9.2 steps 3 and 5, §T19.6 | codec: `words_from_bits(B(plates), 6)` and `(…, 12)`; `check_positions` of each; `words_from_bits([0; 17], 12)`; n = 5 and 13 | PW6, positions (1, 5); `huge eye agree please holiday cotton destroy all problem feel unaware coffee`, positions (4, 11); `abandon` 12 times (no checksum applied); both refused |
| ms_w1t_plates_count | §T9.2 step 1 | plan-c.txt to `Plates password`; answers `5`, `13`, `06`, `x`, then empty | ST-PW-02 four times, each followed by ST-PW-01 again; then ST-PW-03 holding `how are the 6 words drawn?` |
| ms_w1t_plates_source_os | §T9.2 steps 2-5 | seam, frame: plan-c.txt; count `12`, source empty, the seam giving B(`plates`)'s first 17 bytes | ST-PW-06 holding `plates password, 12 words:`, then the 12 words of `ms_w1t_plates_words` in the four-column layout (its first line ` 1 huge       2 eye        3 agree      4 please`); then ST-PW-07 holding `type word 4 and word 11` |
| ms_w1t_plates_source_coins | §T9.2 step 3, §T19.6 | count empty, `3`, then 65 flips; then 66 `H`; then the 66 flips of PW6b | ST-D-11 holding `type your 66 coin flips`; ST-D-12 `coins: give exactly 66 flips (H/T), you gave 65`; base Q9's text `every source gives mixed bits: this input is a test pattern or a mistake`; then ST-PW-06 and the words PW6b |
| ms_w1t_plates_source_dice_hand | §T9.2 step 3, §T19.6 | frame: count empty, `1`, §T12.3's 33 plates rolls | ST-D-01 holding `66 bits are needed, about 40 rolls`; ST-D-04 holding `stop: 66 bits reached` at roll 33; after Enter, the words PW6 |
| ms_w1t_plates_source_dice_hashed | §T9.2 step 3, §T19.6 | count empty, `2`, 25 rolls; then `245316642135524613316254435` | ST-D-09 holding `at least 26, 27 recommended`; ST-D-10 `dice: at least 26 rolls, you gave 25`; then the words `eight fever mind shine action kiss` |
| ms_w1t_plates_source_pills | §T9.2 step 3, §T19.6 | count empty, `4`; 5 words; then 6 words whose 6th is `songx`; then `mule` 6 times; then PW6b | TOSS_RULE ending `put the pill back; 6 draws`, then ST-PW-05 holding `type the 6 words`; `pills: give exactly 6 draws, you gave 5`; `pills: draw 6 is not a word of the BIP-39 English list` (no line holds `songx`); base Q9's text; then the words PW6b |
| ms_w1t_plates_check | §T9.2 step 5 (STOP-R2-1) | seam, frame: a non-practice plan-c.txt session, the seam giving B(`plates`)'s first 9 bytes, count and source empty; after ST-PW-06, Enter; `huge please`; Enter; `HUGE   holiday` | ST-PW-07 holding `word 1 and word 5`; ST-PW-08; ST-PW-08 is the first body line of the second words screen, above ST-PW-06; ST-PW-06 and the words PW6 again; ST-PW-07 holding `word 1 and word 5` again; then ST-PW-09 (the normalised answer accepted) |
| ms_w1t_plates_file_sealed | §T9.2, §T19.6 | seam, frame: `ms_w1t_plates_check`'s session to plate SEED C's screen, the seam also fixing the salt and the iv; then ST-PL-02 `n`, the seam giving another iv | the I3 file starts `MNEMSYSW`, bytes 12-15 `00 09 27 c0`, and holds no byte string `ms1`; `sealed::open(file, PW6)` equals the plate shown; ST-PL-01 holding `encrypted with your plates password`; after `n` the re-written file has the same salt (bytes 16-31) and a different iv (bytes 32-43), and opens to the same plate |
| ms_w1t_plates_password_no_ram | §T5.1, §T9.2 | seam, line mode: plan-c.txt with `XDG_RUNTIME_DIR` unset | ST-RAM-01; no `Plates password` row (frame) and no ST-PW-01 in the whole session; no KDF run (the seam is never asked for a salt) |
| ms_w1t_plates_password_back | §T9.2 step 7, §T7.1 (STOP-R2-1) | seam, frame: `ms_w1t_plates_check`'s session after ST-PW-09 and plate SEED C: Esc, Up to `Plates password`, Enter | ST-PW-10, then the words PW6 in the four-column layout, then ST-UI-01; the next I3 written opens with PW6; no row marked `!` |
| ms_w1t_plates_rng_fail | §T9.2 steps 3 and 6 | seam, frame: plan-c.txt, the seam failing at the words draw (source empty), then giving B(`plates`)'s first 9 bytes; then failing at the iv draw for plate SEED C only | ST-PW-11 holding the seam's error, then ST-PW-03 again; at plate SEED C ST-HARD-03 with the seam's error, on that screen directly under its ST-NAME (line 1) and above the words (§T9.2's failed I3 write in the TUI; read at the screen's top, PgUp), ST-PL-01b, no ST-PL-21 and no `plates` file; the next plate's I3 opens with PW6, and its screen shows ST-PL-21 after ST-PL-01 |
| ms_w1t_line_plates_password | §T14, §T9.2 | seam, line mode: plan-c.txt, the seam giving B(`plates`)'s first 9 bytes, answers empty, empty, empty (ST-UI-01), `huge holiday` | on stderr in this order, before ST-PL-01: ST-PW-01, ST-PW-03, ST-PW-06, the words PW6, ST-UI-01, ST-PW-07, ST-PW-09 (no ST-UI-01 after it) |
| ms_w1t_line_plates_password_eof | §T14, §T9.2 | line mode: plan-c.txt, stdin ending after ST-PW-01 | ST-END-03, exit 1, the RAM folder wiped |
| ms_w1t_practice_plates_password | §T12.3, §T9.2 | frame: a `practice` session of the library case `one-seed` | count and source pre-filled empty; the words PW6; the check pre-filled `huge holiday`; the case's I3 opens with PW6 |
| ms_w1t_practice_plates_footers | §T12.5, §T9.2 (STOP-T8) | frame: a `practice` session of the library case `one-seed`: Enter at ST-PW-01; `3` at ST-PW-03 (a change, §T12.4); Enter on the pre-filled 66 flips; Enter at the words; Enter on the pre-filled check and on ST-PW-09's ST-UI-01; then Esc, Up to `Plates password`, Enter | the footers in order: ST-PF-22; ST-PF-23; ST-PF-24 with `66 coin flips` and `flips a coin`; ST-PF-25 with the words PW6 on the body; ST-PF-26 with `words 1 and 5`; ST-PF-27 with ST-PW-10 on the body; each ends `Case: plates password` and is at most 5 rows at 80 columns |
| ms_w1t_plates_digest_vectors | §T19.8 (Titles Q3) | codec: `public_data_hash(&[r1], true)` and its `format_hash`, r1 the public section (bytes 52 … 52+pub_len) of each of `ms_w1t_plates_sealed_vectors`'s three containers; `plate_digest` of plates K and R; `format_hash(&public_data_hash(&[K's r1], false))` | K at 100_000 and at 600_000: `910e 0c53 eca4 876b 816d b27f 09ed bb59`; R: `691d 5326 cf64 9e86 73f1 1264 7758 c879`; `plate_digest` the same two; K unsealed: `4481 2205 3e4d d163 dbaa bcec ad90 8b5c` |
| ms_w1t_plates_digest_line | §T9.2 (Titles Q3), §T3.3 | seam, frame: `ms_w1t_plates_file_sealed`'s session to plate SEED C's screen; then ST-PL-02 `n` | after ST-PL-01's lines the body's next two lines are `Payload Digest for the engraving machine: 910e 0c53` and `eca4 876b 816d b27f 09ed bb59`, then the input line; after `n` (a new iv) the screen again with the same two lines after ST-PL-01 |
| ms_w1t_line_plates_digest | §T14, §T9.2 (Titles Q3) | seam, line mode: plan-c.txt, the seam giving B(`plates`)'s first 9 bytes, the C answers (the plates answers included, §T17) | on stderr, the line after ST-PL-01's is `Payload Digest for the engraving machine: 910e 0c53 eca4 876b 816d b27f 09ed bb59`, once; ST-PL-02 follows it |
| ms_w1t_start_record_seats | §T9.1, ST-START-12 (BYO) | frame: plan-c-rec.txt; then line mode | the `Start` body: ST-START-06's head line, `Seed C (bob, cosigner)`, an empty line, ST-START-12 starting `not seen here: seat @0 (extra0, creator). Each is filled` and holding `less well tested and is not recommended`, then `press Enter to go on`; line mode: the same lines on stderr, in that order |
| ms_w1t_start_no_record_seats | §T9.1 | frame: plan-c.txt | no line of the `Start` body holds `not seen here` |
| ms_w1t_plan_record_seed_parse | §T19.7 | codec: `mr_codec::sitting::plan::parse` of plan-c-rec.txt; then `write` of the result | one record seed (`extra0`, `creator`, seat 0 `m/270028h/1h/0h`); `write` gives the file's bytes back |
| ms_w1t_plan_record_seed_seat_twice | §T19.7, base ST-PLAN-16 | plan-c-rec.txt with its record seat `seat @1 m/270028h/1h/1h` | `mr-sitting: plan <path> line 13: seat @1 is given twice`, exit 2 |
| ms_w1t_plan_record_seed_coin | §T19.7, base ST-PLAN-10 | plan-c-rec.txt with `seat @0 m/270028h/0h/0h` | `mr-sitting: plan <path> line 13: path m/270028h/0h/0h has coin 0h, but network signet uses 1h`, exit 2 |
| ms_w1t_plan_record_seed_order | §T19.7, ST-FILE-08 | plan-c-rec.txt with its `record-seed` block moved before `key C` | `mr-sitting: plan <path> line 9: blocks are out of order: the header, then roots, then keys, then record seeds, then the phone wallet`, exit 2 |
| ms_w1t_plan_record_seed_person_role | §T19.7, base ST-PLAN-19 | plan-c-rec.txt with `record-seed bob` and `role cosigner` | `mr-sitting: plan <path> line 11: bob has two keys for role cosigner: one key per person and role`, exit 2 |
| ms_w1t_series_photo_prompt_warns | §T19.10 item 1, ST-SS-01, base ST-PL-19b | pty, plan-c.txt, the TUI: the coin flips to seed C's words screen (`Q: view backup`), `s`, then `photo` | the body holds `Photo path · `, ST-SS-01, one space and `Enter the JPEG or PNG path`, in that order; no `stays on its drive` |
| ms_w1t_series_photo_match_warns_delete | §T19.10 item 2, ST-SS-02 | pty as above; `photo` with a PNG holding seed C's ms1 QR alone, then an empty passphrase | the result screen holds `ALL SEED BACKUPS MATCHED`, then ST-SS-02 before `1 of 1 matched. Press Enter to continue.` |
| ms_w1t_series_photo_no_match_warns_delete | §T19.10 item 2, ST-SS-02 | pty as above; `photo` with a PNG holding one QR of 16 bytes 0x55 (no seed of this sitting); then `photo` with a blank white PNG | each: `0 of 1 seeds matched`, its outcome (`No match in this sitting.`; `No QR codes could be read.`) and ST-SS-02 |
| ms_w1t_series_photo_cancel_and_scanner_no_warning | §T19.10 items 1 and 2 | pty as above; `photo` and an empty path; then seed C's words typed and an empty passphrase | `Photo import canceled.` and no `Delete the photo now`; then `ALL SEED BACKUPS MATCHED` and no `Delete the photo now` |
| ms_w1t_series_no_camera_text | §T19.10 item 3, ST-SS-03 | pty as above, wrapped, with `MRT_NO_V4L` set (the wrapper mounts an empty tmpfs over the wrapped `/sys/class/video4linux`, so no V4L2 device shows whatever the host has); `camera` | ST-SS-03 |
| ms_w1t_series_open_asks_brought_seed_first | §T19.11 items 1, 2, 4, ST-SS-04 | frame row (`w1t_tests/series.rs`), plan-kk.txt: seed K's plate (ST-PL-12 `y`), `s`; then `y`; seed K's and seed A's ms1, each with an empty passphrase; then Enter only, to the hand-back, and Enter | after `s`: ST-SS-04, one space and ST-PL-12, no `seeds matched`; after `y`: `0 of 2 seeds matched` and no ST-SS-05; `ALL SEED BACKUPS MATCHED`; the hand-back screen is reached with Enter alone (no ST-PL-12 at seed A's plate) and the hand-back holds `verified yes` twice |
| ms_w1t_series_open_n_leaves_seed_out | §T19.11 items 2, 3, ST-SS-05 | frame row, plan-kk.txt as above; `s`, `n`; `print`; Enter; seed A's ms1 | `0 of 1 seeds matched`, ST-SS-05 for seed A, no `seed A's plate "SEED A"`; the list holds `[ ] Seed K: page 1` and no `Seed A: page`; the sheet has one `<section>`, holds `SEED K` and not `SEED A`; seed A's read: ST-SS-05 twice on the screen (roster and feedback), `0 of 1 seeds matched`, no `No match in this sitting`, no `outside this sitting`, no `its passphrase` |
| ms_w1t_series_answer_not_asked_again_at_plate | §T19.11 item 4 | frame row, plan-kk.txt; `s`, `n`; seed K's ms1 and an empty passphrase; then Enter only | `ALL SEED BACKUPS MATCHED`; `Check seed A from its backup` is reached with Enter alone and the screen holds no ST-PL-12 |
| ms_w1t_series_generated_then_brought_asks_first | §T19.11 item 1 (Codex audit 2026-12-05 finding 1) | frame row, the plan `ROOT_AND_BROUGHT` of `w1t_tests/series.rs` (root 1 with B, D; a brought key), dice to root 1's plate screen, `s`; then `n` | after `s`: ST-SS-04 and ST-PL-12, no `seeds matched`; after `n`: `0 of 2 seeds matched` |
| ms_w1t_series_sheet_page_heading_and_cut | §T19.11 item 5, ST-SS-06 | frame row, `ROOT_AND_BROUGHT` as above; `s`, `n`, `print` | the sheet holds, for root 1 and seed D, `<section><p class='handout'>` ST-SS-06 `</p><hr class='cut'><h1>` the plate label `</h1><p>Plan 0000007a · Private seed backup</p>`; its style holds `.cut{border:0;border-top:1px dashed #000`; it holds none of `alice`, `carol`, `dave` |
| series_handout_heading_names_page_and_plate | §T19.11 item 5, ST-SS-06 | unit (`session/seed_series.rs`): `handout_heading` for `Plate::Key('A')` `SEED A`, `Plate::Root(1)` `KEEP; DO NOT LOAD`, `Plate::Hot` `HOT SEED C` | the three ST-SS-06 lines (`plate SEED A`, `root 1's plate`, `plate HOT SEED C`) |
| ms_w1t_series_print_lists_pages_to_hand_out | §T19.11 items 6, 7, ST-SS-07 … ST-SS-11, ST-SS-13 | frame row, plan-kk.txt; `s`, `y`, `print`; `3`; `2`; Enter; `hand`; `2` | after `print`: ST-SS-07, `Private print sheet:`, `[ ] Seed K: page 1`, `[ ] Seed A: page 2`, ST-SS-09, ST-SS-10; after `3`: ST-SS-11 with `1 to 2`; after `2`: `[x] Seed A: page 2`; after Enter: ST-SS-13 and `0 of 2 seeds matched`; after `hand`, `2`: `[ ] Seed A: page 2` |
| ms_w1t_series_unmarked_page_is_not_checked | §T19.11 item 8, ST-SS-12 | frame row, plan-kk.txt; `s`, `y`, `print`, Enter; seed K's ms1; `hand`, `1`, Enter; seed K's ms1 and an empty passphrase | first read: ST-SS-12 for page 1 (Seed K), `0 of 2 seeds matched`, no `its passphrase`; second: `SEED MATCHED · seed K`, `1 of 2 seeds matched` |
| ms_w1t_series_reprint_keeps_marks | §T19.11 item 7 | frame row, plan-kk.txt; `s`, `y`, `print`, `1`, Enter, `print` | the list again: ST-SS-07, `[x] Seed K: page 1`, `[ ] Seed A: page 2` |
| ms_w1t_record_screen_print_key | ST-SW-01b, §T19.9 item V | pty, plan-km approval, TUI | ST-SW-01b's line; `p` shows the viewer line and the note; the page ends with seed-backup.html and holds 2 SVG; Enter returns to the record screen; the file is gone |

## T17. Tests that change

W1 rows (base §18.2) and existing tests whose texts or flow change; a test outside this list that changes is a
miss of this list (STOP and report; never edit a test to pass):

- Base §18.1 "the C answers": gains `skip` before its final Enter (ST-W-L1 is asked for every plan, §T14). Every
  base row that runs `sit` to its end therefore types one more line; their expected cells are unchanged unless named
  below. The base rows that run `sit` to its end: `ms_plan_letter_a_warns`, `ms_start_stale_wipe`, `ms_ram_none_warns`,
  `ms_net_none_silent`, `ms_net_signet_warns`, `ms_net_main_override`, `ms_sit_drawn_coins`,
  `ms_sit_drawn_dice_hand_equals_coins`, `ms_sit_drawn_pills_equals_coins`, `ms_sit_drawn_dice_hashed`,
  `ms_sit_passphrase_prompts`, `ms_sit_brought_24`, `ms_sit_brought_12_yes`, `ms_sit_root_grown`,
  `ms_sit_grown_passphrase`, `ms_sit_grown_emergency_passphrase`, `ms_sit_root_fp_screen_only`, `ms_sit_plate_order`,
  `ms_sit_skip_ack`, `ms_sit_root_skip_covers`, `ms_sit_handback_atomic`, `ms_sit_hot_basic`, `ms_sit_hot_other_length`,
  `ms_sit_hot_exhausted_no`, `ms_sit_hot_brought_child`, `ms_sit_hot_brought_none`, `ms_sit_hot_brought_made_before`,
  `ms_sit_hot_words_screen`, and every `ms_verify_*` row that makes its hand-back with a session (the build lists them
  from the code; each gains the line).
- `ms_start_closing_flags`: withdrawn (ST-START-08, ST-START-09 withdrawn); `ms_w1t_closing_default_paths` and
  `ms_w1t_closing_flags_any_plan` replace it. Every base row that passes `--closing-in` and `--closing-out` keeps them.
- `ms_tui_restores_terminal`: Ctrl-C opens ST-Q-01, so the row types `y` after it; its expected cell is unchanged.
- `ms_sit_hot_basic`: I2 `hot B 12 <i> <C>` (§T11.1) in place of `<word1>`.
- `ms_handback_roundtrip`, `ms_handback_pairing`: any `hot` line in their I2 reads `<C>`.
- `ms_sit_hot_brought_child`: its I2 `hot` line ends with the child's letter (C5WORDS's), not `crash`.
- `ms_sit_closing_ready_pass`: the I8 is §T10.1's (`handback-sha256` of the I2 written, the card in `card` lines, the
  `arg` lines as before); `ready` reads an empty line; the output gains ST-W-05 and the card form's lines before
  ST-W-06 and the parentage form's; ST-CL-03 is the new text with its `<hot>` clause; its I9's `closing-in-sha256`
  is the SHA-256 of the I8 file it read (§T10.6).
- `ms_sit_closing_later`: `later` reads `skip`; ST-CL-02 is the new text.
- `ms_sit_closing_later_no_plate`: `skip`; ST-CL-02's `<regrow>` clause in place of form (b).
- `ms_sit_closing_bad_files`: each refusal is followed by ST-W-L1, not ST-CL-01; its I8s gain `handback-sha256` and
  `card` lines so that the refusal tested is the one reached.
- `ms_closing_files_roundtrip`, `ms_closing_i8_parse`: §T10.1's grammar (a `handback-sha256` and a `card` line
  added) and §T10.6's (a `closing-in-sha256` line; `result maybe` is line 6; `closing-in-sha256 abc` and an I9
  without the line are refused).
- `ms_verify_hot_match`, `ms_verify_hot_letter_a`: their I2's `hot` line carries `<C>`; base §12.2 reads it (§T11.1).
- `ms_rr_hot_record_route` (phase 0): its hand-back's hot block reads `hot B 24 <i> <C>`.
- `ms_exit_codes_pinned`: unchanged (it pins the codec's three exit constants, which `practice` and `glossary` use; their exits are row `ms_w1t_exit_codes`).
- `crates/mr-sitting/src/tui.rs` has no unit tests (grep at 1cbb2fa26); the TUI tests are `crates/mr-sitting/tests/tui.rs`'s
  pty rows, listed below (review r1 I-13).
- mr: `crates/mr-cli/tests/jf8_pr63.rs` L874, L899 and `jf8_runprint.rs` L604 hold the word-form line (ST-MR-03's
  shipped form): unchanged (they pass a word). Tests that hold the `--hot-record` usage reason (`split_value`'s
  shipped text) take ST-MR-01's or ST-MR-02's: none at 1cbb2fa26 (grep of `LETTER/12/I` and `WORD the child` over
  `crates/*/tests`: no hit; the reason is held only in `crates/mr-codec/src/hotrecord.rs`), and no test passes a
  one-capital-letter `--hot-record` value (grep of `[A-P]/(12|24)/<i>=[A-Z]`: no hit), so the letter form changes none.
- mr-codec (§T19.4): no shipped test sets `VerifyRequest::passphrase` without `hot_record` (none in
  `crates/mr-codec/tests/api.rs` or `crates/mr-cli/tests/api_parity.rs`; the CLI cannot, clap's `requires`), so none
  changes; `crates/mr-cli/tests/jf7_nits.rs` L196, L232 (the CLI's card-form note) stay as they are.
- **Found by grepping the whole `crates/mr-sitting` and `crates/mr-codec` test trees (and `crates/mr-cli/tests` for the
  shared I2 reader) at 1cbb2fa26, review r1 I-13** (patterns: `ready`, `later`, the base ST-CL-01 … 04, ST-END-01 … 04,
  ST-START-08/09 and ST-UI-03 texts and constants, `word1`, `handback::Hot {`, `closing::parse_i8`, `--closing-in`,
  Ctrl-C; and every test reaching, through any helper, the C answers, `common::c_tail`, `common::c_run`,
  `sit_hot.rs`'s `full_stdin` or `hotq`, `sit_core.rs`'s `run_c_to`, `sit_roots.rs`'s `root_session`, `verify.rs`'s
  `c_session`, `full_session`, `none2_session`, `walk.rs`'s `full`, `closing.rs`'s `end_later`, `ready_then_cl01`, or
  `tui.rs`'s `to_plate_pass`). Each, with its rule:
  - withdrawn with ST-START-08/ST-START-09 (§T15.2): `ms_walk_start08_paths` (its plan-full run with no closing
    flags now runs; `ms_w1t_closing_default_paths` covers it) and `ms_start_closing_flags_first` (plan-c with closing
    flags is now legal; `ms_w1t_closing_flags_any_plan` covers it); the consts `ST_START_08`/`ST_START_09` of
    `start.rs` go with them.
  - as `ms_sit_closing_ready_pass` (§T10.1's I8, an empty line for `ready`, `skip` for `later`, ST-W-L1 for
    ST-CL-01, the new ST-CL texts): `ms_sit_closing_bad_command`, `ms_sit_closing_ready_fail`,
    `ms_sit_closing_tmp_link_removed`, `ms_sit_stop_after_handback`; `ms_sit_closing_ready_fail` expects ST-CL-04,
    then ST-W-07 with its line-mode ending, then ST-W-L1 (W1T: ST-W-08 or ST-W-11 before ST-CL-04, the new ST-CL-04 and
    ST-W-07 texts, and its I8 at `<closing-in>.failed` afterwards, §T10.2). Their helpers `start`, `write_i8`, `ready_then_cl01`,
    `end_later` and `mr_create` change with them (`mr_create`'s `--hot-record` takes the letter form, §T19.1).
  - their ST-CL/ST-END/ST-W texts as §T15.1 rewrites them, `later` read as `skip`: `ms_sit_transcript_drawn`,
    `ms_tui_session_end` (also: `Hand-back`, `Wallet check` and `End` are three rows, `Hand-back` writes at its Enter and
    continues as `Wallet check`, §T9.3), `ms_walk_closing_and_end_texts`,
    `ms_walk_stop_texts`, `ms_sit_drawn_coins` (ST-END-02), `ms_sit_skip_ack`, `ms_sit_handback_write_failure`,
    `ms_sit_hand_back_tmp_link_removed`, `ms_sit_plates_tmp_link_removed` (ST-END-01), `ms_sit_eof_stops`,
    `ms_sit_start_screen_names`, `ms_sit_start_screen_hotq`, `ms_sit_wipe_on_sigterm`, `ms_start_stale_link_eof`,
    `ms_tui_signal_restores`, `ms_tui_restores_terminal` (ST-END-03's new text; the constant `ST_END_03` of
    `sit_core.rs`, `start.rs` and `tui.rs`), `ms_sit_stop_at_end_prompt`, `ms_sit_hand_back_tmp_link_eof`,
    `ms_sit_check_screen_named` (ST-END-04's new text; a plan with no `hot` block now meets ST-W-L1 after the
    hand-back, so end of input there stops with ST-END-04's `<check>` clause, which these rows then expect).
  - the phone wallet seed's word 1 leaves I2 (§T11.1; `handback::Hot`'s word field becomes the child's letter):
    `ms_sit_hot_brought_12_words` and `ms_sit_hot_brought_parent_passphrase` (they compare the `hot` line's last field
    with the child's letter, not its word 1), and in mr-codec `ms_rr_handback_strict` (its `xpub_kind_legs` and
    `value_rule_legs` build `Hot` with `word1: "abandon"`: they set a letter) and `ms_rr_handback_reader` (its
    `hot_record_leg` builds `Hot` from the child's word 1: from its letter; its `--hot-record …={word1}` word form
    stays valid, §T19.1).
  - the TUI (§T3-§T8): every `sit` row of `tests/tui.rs` reads §T3's frame (step list, panes, body from column
    28 wrapped to W-28, key line; the pty is `common::Term`'s 200 x 50, started with `LANG=C.UTF-8`): a text it looks for is looked for in the body
    region's rows joined with spaces (the build adds that read to `common::Term`; with an overlay box, its text rows), and no screen ends with ST-UI-03
    (withdrawn): `ms_tui_screen_layout`, `ms_tui_dice_keys`, `ms_tui_dice_hand_bits_toggle`,
    `ms_tui_root_dice_hand_bits`, `ms_walk_tui_plate_pass_hidden` and `ms_walk_tui_plate_refusal_visible` (these two
    send Ctrl-C, which now opens ST-Q-01: they then send `y`, as `ms_tui_restores_terminal`), and
    `ms_tui_verify_after_restore` (its `sit` leg gains the `skip` line; its `verify` legs are unchanged, §T3.1).
  - their scripts pass the hand-back, so each gains the `skip` line before the end's Enter and its expected cell is
    unchanged (the first bullet's rule): `ms_sit_dice_hand_too_few`, `ms_sit_dice_hand_too_many`,
    `ms_sit_draws_bad_character`, `ms_sit_method_default`, `ms_sit_pills_counts_and_words`,
    `ms_sit_plates_write_failure`, `ms_sit_hand_back_tmp_file_unlinked`, `ms_sit_hand_back_tmp_folder`,
    `ms_sit_transcript_hot`, `ms_sit_transcript_root`, `ms_plan_hot_seat_optional`, `ms_sit_hot_brought_letter_taken`,
    `ms_sit_hot_brought_not_child`, `ms_sit_hot_brought_other_answer`, `ms_sit_hot_brought_refusals`,
    `ms_start_lock_link_removed`, `ms_start_stale_file_removed`, `ms_start_stale_link_removed`, `ms_verify_ambiguous`,
    `ms_verify_grown_mismatch`, `ms_verify_hot_mismatch`, `ms_verify_key_match`, `ms_verify_key_mismatch`,
    `ms_verify_no_block`, `ms_verify_root_match`, `ms_verify_root_mismatch`, `ms_verify_selector_absent`,
    `ms_verify_selector_disagrees`, `ms_verify_writes_nothing`, `ms_walk_brought_letter_and_passphrase`,
    `ms_walk_hot_found_text`, `ms_walk_passphrase_and_grown_lines`, `ms_walk_root_plate_screen` (a row among these
    whose script stops before the hand-back is unchanged).
  - `ms_cli_args_and_version`: its subcommand `--help` loop gains `practice` and `glossary` (§T12.1, §T13.1); its
    `--closing-in`-without-`--closing-out` leg is unchanged (§T10.3 keeps clap's `requires`).
  - read and found unchanged: `ms_start_file_refusals` (plan-full with both closing flags and an existing
    closing-out file: ST-START-07, as before), `probe_closing_newer` (I8 version 2 refused), the fixture
    `w2-hot-vectors.txt` (its `word1=` column is vector data; it already holds each child's letter).
  - **The rule for any test not named here**: every test whose script holds `ready` or `later` at ST-CL-01, or whose
    expected text holds a §T15.1-rewritten or §T15.2-withdrawn text, or whose script passes the hand-back of a
    session, changes as this section says; such a test is not a miss (review r1 I-13's text, the last clause added
    here because the C answers' rule reaches tests through helpers).
- W1T walk (§T9.3, §T10.2, §T10.3): every TUI (frame or pty) test, base or W1T, that reaches the hand-back types one
  Enter on the `Hand-back` screen before the hand-back exists (W1T Q3), and one Enter on ST-W-09 before a run (W1T Q7);
  a TUI pass opens `End` with no ST-CL-03 and ST-UI-01 between; a fail renames the I8 `<closing-in>.failed`. Line mode's
  answer lists do not change (§T9.3, §T14). Such a test is not a miss.
- rw (W2 owner, §T19.3): W2 rows `w2_hot_brought_request` (`hot K 24 0 educate`), `w2_hot_request`
  (`hot B 24 3 <word>`, `hot_record ["B/24/3=<word>"]`), `w2_verified_no_warning` (`hot B 24 5 crash`),
  `w2_closing_files` (I8 bytes), and W2's fixtures `handback-example.txt` and `closing-in-example.txt`.
- Fold T6/T7/BYO, the plates file sealed (§T9.2, §T19.6): every test, base or W1T, whose session reaches its first
  plate row with a usable RAM folder (through any helper above, `common::live_c`, `common::live_plan` and
  `common::to_plate_screen` included) answers the `Plates password` row with the plates answers (§T16) before that
  plate's answers, so the C answers gain them; its expected cell is unchanged unless named here. A session with
  `XDG_RUNTIME_DIR` unset (ST-RAM-01) or with no plate row gets no such row and is unchanged. Such a test is not a
  miss; the build lists them from the code, as the first bullet's rows. Named, with their change:
  - ST-PL-01's new text (§T15.1) in place of the base text: the constants `ST_PL_01` (`sit_core.rs`) and
    `common::ST_PL_01_C`, and the literal forms in `walk.rs` (`ms_walk_root_plate_screen`), `sit_roots.rs` and
    `sit_hot.rs`; every test that matches them takes the new text.
  - tests that read I3 open it with `sealed::open(<file>, PW6)` and compare the payload, not the bytes:
    `ms_payload_one_block` (`sit_core.rs`: the payload is network `signet`, plate `key C`, title `SEED C`, its ms1;
    `payload::write` of it is the base row's text; mode 0600, folder 0700 as before), `ms_sit_brought_12_yes` and
    `ms_sit_brought_plate_choice` (`sit_brought.rs`), `ms_sit_root_fp_screen_only` (`sit_roots.rs`: the opened
    payload's text, and the file's bytes, hold no root fingerprint).
  - `ms_sit_engrave_no_resends` (`sit_core.rs`): after `n` at ST-PL-02 the file is written again with a fresh iv
    (§T9.2), so its bytes differ; the row asserts the file opens with PW6 to the same payload, with the same salt
    (bytes 16-31), in place of byte equality. Its other assertions are unchanged.
  - mr-codec: `payload::write`/`parse` keep their format (H ‖ `ms1 <ms1>`, §T19.6), so their tests
    (`crates/mr-codec/tests/sitting.rs`, `sitting_s2.rs`) are unchanged.
- Fold T6/T7/BYO, the I1 `record-seed` block (§T19.7): `ms_plan_block_rules` (`crates/mr-codec/tests/sitting.rs`) holds
  ST-FILE-08's plan form twice (`late_root`, `two_hot`): both take §T15.1's plan form (`… then keys, then record seeds,
  then the phone wallet`). The hand-back form's tests (`ms_rr_handback_strict`, `value_rule_legs`) are unchanged.
  No test passes a plan with a `record-seed` block today (base plans have none), so no other test changes.
- Fold T6/T7/BYO, STOP-T7: `ms_w1t_skip_passphrased` (§T16) only; base row `ms_sit_closing_later` holds ST-CL-02's
  new text through the rule above.
- Fold T8/digest: ST-PL-21 is a new line between ST-PL-01 and ST-PL-02 on every plate screen with a plates file. The
  tests that match ST-PL-01 (`sit_core.rs`, `walk.rs`, `tui.rs`, `start.rs`, `sit_roots.rs`, `sit_hot.rs`, read at
  9d4e9a345) test order (`common::in_order`, `pos`, a forward scan) or presence, never the line after ST-PL-01, so none
  changes. The rows this fold changes are `ms_w1t_practice_footer_texts` and `ms_w1t_plates_rng_fail` (§T16).
- §T19.11 (the series asks first; the hand-out list): every `w1t_tests/series.rs` row whose `s` opens the series on
  plan-kk.txt or `ROOT_AND_BROUGHT` answers seed A's (the brought key's) question `y` right after `s`
  (`series_two_seeds_keep_credit_and_refuse_a_repeat`, `series_two_plates_of_one_seed_need_single_checks`,
  `series_single_leaves_the_other_seed_to_its_own_check`, `series_wrong_passphrase_names_the_passphrase`,
  `series_file_is_written_only_on_print`,
  `series_print_is_refused_without_the_ram_folder`, `ms_w1t_wait_text_seed_sheet_write_failed`,
  `ms_hard_valve_gate_raw_retry`, `ms_hard_valve_gate_raw_retry_refused`, `ms_hard_valve_gate_raw_first_scan`,
  `ms_hard_reprint_zeroes_earlier_sheet`, `ms_hard_reprint_unzeroed_earlier_sheet_keeps_the_new_one`,
  `ms_hard_reprint_put_failure_keeps_prewipe_warning`, `ms_hard_series_wipes_sheet_tmp`, and the helper
  `print_then_hand_back`, so `ms_w1t_wait_text_seed_sheet`, `_swap`, `_left`, `_left_swap`, `_reentry`); a row that
  answered seed A's ST-PL-12 `y` at its plate after the series no longer types it (`series_single_leaves_the_other_seed_to_its_own_check`,
  which now asserts no ST-PL-12 there; `print_then_hand_back`; `ms_w1t_wait_text_seed_sheet_write_failed`); a row
  whose `print` wrote the sheet types Enter on the list before its next series answer (`series_file_is_written_only_on_print`,
  the three `ms_hard_reprint_*` rows), and `print_then_hand_back` marks page 1 (`1`, Enter) before seed K's read.
  `bk.rs` `series_never_credits_own_backup_when_not_first_plate` (plan-kb.txt) answers seed K's question `n` at the
  series, reads K's own backup page there (ST-SS-05 as the feedback, no credit), and asserts no ST-PL-12 at K's plate.
  `tests/tui.rs` `seed_series_requires_key_proof_before_handback` marks page 1 on the list (`1`, Enter) after `print`.
  The unit `printable_pages_hold_two_separate_qrs_for_each_seed_and_escape_labels` passes ST-SS-06 in place of the
  holder and checks its escaped `<section><p class='handout'>…<hr class='cut'><h1>`. `valve_gate_tests.rs`'s plate
  record gains the new field. No other test changes.

## T18. Build impact (each a FOLLOWUPS `owed-to-build` line, closed by its GREEN commit)

**Build order.** Items 1, 3, 16, 19a and 20a (codec and `mr`) first, landable alone; then 2 with 8, 4-12, 19b and 20b (`mr-sitting`; item 2's
grammar ends W1's closing check, which runs the old `arg` lines as the whole command, so it lands with item 8's line-mode half);
13-14 and 19c with the items they document. Item 15 is the W2 owner's, in rw.

1. `mr_codec::sitting::handback`: the `hot` line's `<C>` and the `practice` line (§T11.1, §T11.2), rows
   `ms_w1t_hot_line_bad_letter`, `ms_w1t_practice_line`; phase 0's reader takes the same parser.
2. `mr_codec::sitting::closing`: §T10.1's I8 grammar, row `ms_w1t_i8_grammar`.
3. mr `--hot-record` letter form (§T19.1): `hotrecord::split_value` returns the child's letter or word; `create`
   (`app/create/hotrun.rs` L739-745) takes a letter as the child's letter and a word through `word_letter` as today;
   `verify`'s parentage form (`app/verify/parentage.rs` L192, L462-473) the same; ST-MR-01 … ST-MR-03; the `mr` docs
   of `create.rs` L285, `upgrade.rs` L207, `verify.rs` L48; rows `ms_w1t_hot_record_*`,
   `ms_w1t_verify_hot_record_letter`. In lockstep: mr spec §5c erratum (§T19.1) and the toolkit manual's
   `--hot-record` rows (`docs/manual/src/40-cli-reference/`), `ci/toolkit-manual.rev` moved to that merge.
4. `crates/mr-sitting/src/tui.rs`: the frame model and renderer (§T3), the key parser (§T4), overlays, the fd-2
   writer and buffers (§T2); rows `ms_w1t_layout_80x24`, `ms_w1t_too_small`, `ms_w1t_wrap_body`,
   `ms_w1t_scroll_hint`, `ms_w1t_keys_parser`, `ms_w1t_frame_zeroizing`.
5. The step model and going back (§T5-§T7): kept answers, the stale table, the confirmation on a changed answer
   and its cost set, renames, the lock while the hand-back waits for a result (§T5.3); rows `ms_w1t_step_marks`,
   `ms_w1t_forward_limit`, `ms_w1t_back_*`, `ms_w1t_locked_while_waiting`, `ms_w1t_fail_then_retry`, `ms_w1t_dice_live_nav`.
6. Quitting (§T8), rows `ms_w1t_quit_*`, `ms_w1t_sigterm_stops_at_once`.
7. ST-HARD-01 on the `Start` screen (§T9.1; FOLLOWUPS `w1-walk-hard-tui`), the refusal that stays (§T9.2), rows
   `ms_w1t_hard_on_start`, `ms_w1t_refusal_stays`.
8. The wallet check (§T10): optional closing paths and their defaults, the waiting screen and its poll, the two runs and
   the seat map check (§T10.2 step 3, ST-W-08), the refusals (ST-CI-09 included), the I9 rename with a replaced
   hand-back (§T7.4, ST-BK-05), ST-W-L1 in line mode, ST-W-01, ST-W-01c or ST-W-01b by the memory lock, the swap probe and the plates file (§T9.3), the success screen (§T9.5), the waiting screen's retry after a fail (ST-W-07); rows
   `ms_w1t_waiting_goes_on`, `ms_w1t_wait_text_lock`, `ms_w1t_wait_text_swap`, `ms_w1t_success_screen`, `ms_w1t_success_screen_plate_skipped`,
   `ms_w1t_wide_check_*`, `ms_w1t_fail_then_change`, `ms_w1t_skip_passphrased`,
   `ms_w1t_handback_sha_mismatch`, `ms_w1t_closing_hot_mismatch`, `ms_w1t_skip`, `ms_w1t_skip_regrow`,
   `ms_w1t_closing_default_paths`, `ms_w1t_closing_flags_any_plan`, `ms_w1t_line_mode_closing`.
9. `practice` (§T12.1-§T12.5, §T12.8): the subcommand, the case loader, pre-fills, the banner, the footers; rows
   `ms_w1t_practice_list`, `_unknown`, `_mainnet_refused`, `_dirs`, `_values`, `_changed_banner`, `_footer_texts`,
   `_prefill_line_mode`.
10. The practice library (§T12.6, §T12.7): `crates/mr-sitting/practice/`, `cases.in`, `scripts/practice-library.sh`
    (with its catalog row), `practice::tags`; rows `ms_w1t_practice_library_current`,
    `ms_w1t_practice_coverage_complete`, `ms_w1t_practice_e2e`, `ms_w1t_practice_e2e_tui`.
11. `glossary` (§T13): the verb and the overlay; rows `ms_w1t_glossary_*`, `ms_w1t_glossary_overlay`; FOLLOWUPS
    `w1-walk-glossary` closed by its GREEN.
12. The rewritten texts (§T15.1: ST-CL-02 … ST-CL-04, ST-END-01 … ST-END-04, ST-HB-W3, ST-HB-W4) and §T17's test changes;
    rows `ms_w1t_end_texts`, `ms_w1t_exit_codes`, `ms_w1t_hot_line_letter`.
13. The toolkit manual in lockstep (RULES "Builds and tests"): `mr-sitting`'s page gains `practice` and `glossary`
    with their texts, the TUI keys (§T4), the wallet check for every plan and the optional closing flags;
    `ci/toolkit-manual.rev` moves to that merge.
14. `design/TRACE_mr_sitting.md` gains §T16's rows. `scripts/trace-runs-check.py` does not read that file (it reads
    `design/TRACE_mr_v0_1.md` only, its L246), so no `trace-runs-rows.txt` line is added (one would be a stale entry
    and fail CI's `trace` job); instead each row about a command `mr-sitting` prints runs it in its test (review r1
    I-12's text): `ms_w1t_skip_regrow` runs ST-CL-02's `mr-sitting child --network signet --letters B` with an
    Enter (the network warning's ST-UI-01), root 1's words, an empty line and an empty passphrase twice on stdin, and
    asserts it exits 0 and prints seed B's 24 words as the sitting showed them (ST-PL-13); `ms_w1t_practice_list`
    runs one printed `mr-sitting practice <case>` to its first prompt; `ms_w1t_glossary_all` runs one printed
    `mr-sitting glossary <term>`.
15. (rw, the W2 owner) §T19.3's W2 errata, each its own W2 build item.
16. mr-codec `verify`'s card form reads `VerifyRequest::passphrase` (§T19.4): `app/verify.rs` (the card form's seed
    read, `crates/mr-codec/src/app/verify.rs@c4778669f:L614`) and the `passphrase` field's doc
    (`crates/mr-codec/src/app/request.rs@c4778669f:L341-344`); row `ms_w1t_verify_card_passphrase`; mr spec §7
    erratum (§T19.4) in the same PR. Before item 8's `ms_w1t_wide_check_passphrased`.
17. The run in flight (§T10.2, §T10.3, §T8, §T14; review r3 I-4): the worker writes nothing to the terminal or disk
    and hands its lines and result to the main thread, which writes I9; the in-flight key rule and the stdin drain
    before ST-CL-06/ST-CL-07; no poll during a run or under the step list's focus; Ctrl-Q `y` abandons the run;
    ST-T-14 and ST-Q-02's `<running>`; line mode's `skip` with ST-CL-02 only with no I9. A run-hold test seam (a
    test seam, not in the binary's flags, as base row `ms_start_hardening_warning`'s): the worker, once steps 1-3
    return, waits for the test's release before it hands over its result. Rows `ms_w1t_keys_during_run_pass`,
    `ms_w1t_keys_during_run_fail`, `ms_w1t_quit_during_run`, `ms_w1t_run_ends_under_quit`,
    `ms_w1t_resize_during_run`, `ms_w1t_no_poll_during_run`, `ms_w1t_no_run_under_step_list`,
    `ms_w1t_line_skip_during_pass`, `ms_w1t_line_skip_after_fail`.
18. The W1T walk fold (W1T Q1 … Q14): the `Hand-back` screen's explanation before the write and its Enter (§T9.3);
    the continuous `Hand-back`/`Wallet check` screen and the wait lines, ST-W-09 and its keys, the poll under it
    (§T10.3, §T4); the failed I8's rename to `<closing-in>.failed` (same inode only, replacing an earlier one) and
    ST-W-10's retry, ST-W-11 (§T10.2); the lock while the hand-back waits and its ST-T-13 overlay (§T5.3); ST-BK-07's
    renames (I9, I8, hand-back) and their undo with ST-BK-06b's `<stuck>` (§T7.4); the success screen's record seat
    block (ST-END-13 … ST-END-15, STOP-T5 as ruled); returning to `Wallet check` after a pass;
    rows `ms_w1t_handback_enter_writes`, `ms_w1t_found_prompt_keys`, `ms_w1t_found_prompt_poll`,
    `ms_w1t_failed_i8_replaced`, `ms_w1t_fail_rename_fails`, `ms_w1t_success_record_seat`, `ms_w1t_back_after_pass`,
    `ms_w1t_return_after_pass`, `ms_w1t_locked_while_waiting`, and the rows §T16 changed with it. Item 13's manual
    page follows these texts and keys.
19. The plates file sealed (STOP-T6 as ruled, P8; §T9.2, §T19.6; FOLLOWUPS `w1t-stop-t6-plates-sealed`):
    - 19a mr-codec `sitting::sealed` (OS-free: words, salt and iv are arguments): `pub const PLATES_ITERATIONS: u32 =
      600_000;` `pub fn words_from_bits(bits: &[u8], n: usize) -> Zeroizing<String>` (n 6..=12; the first 11n bits, no
      checksum); `pub fn check_positions(words: &str) -> (usize, usize)`; `pub fn plates_key(words: &str, salt: &[u8;
      16], iterations: u32) -> Zeroizing<[u8; 32]>` (me's normalise inside); `pub fn seal(p: &Payload, key: &[u8; 32],
      salt: &[u8; 16], iterations: u32, iv: &[u8; 12]) -> Result<Vec<u8>, FileError>` (`payload::write`'s title
      refusal kept); `pub fn open(bytes: &[u8], words: &str) -> Result<Payload, SealedError>`. pbkdf2, hmac and sha2 move to
      `[dependencies]`; aes-gcm 0.10.3 (`default-features = false, features = ["aes", "alloc", "zeroize"]`) is added and its
      crates vendored (`ci/repro/vendor-freshness.sh` passes). Rows `ms_w1t_plates_sealed_vectors`,
      `ms_w1t_plates_sealed_open`, `ms_w1t_plates_words`.
    - 19b mr-sitting: the `Plates password` row and its steps 1-7 (§T9.2), the N-bit draws reusing base §9's readers
      with N as a parameter and the base texts §T15.1 generalises (ST-D-01, ST-D-09 … ST-D-12, TOSS_RULE's `<n>
      draws`, the pills refusals), getrandom 0.3 as a direct dependency (in the lock and vendored), the RNG seam for
      the words, salt and iv, the I3 write sealing before `ram.put`, ST-W-01c (§T9.3), ST-PL-01's new text, the
      practice pre-fills (§T12.3); `sit_core.rs` and `sit_brought.rs` read I3 through `sealed::open` (§T17). Rows the
      other `ms_w1t_plates_*`, `ms_w1t_line_plates_password`, `ms_w1t_practice_plates_password`, and the changed
      `ms_w1t_wait_text_lock`, `ms_w1t_wait_text_swap`, `ms_w1t_layout_80x24`, `ms_w1t_step_marks`. The row's
      practice footers ST-PF-22 … ST-PF-27 (§T12.5, STOP-T8 as ruled), row `ms_w1t_practice_plates_footers` and the
      changed `ms_w1t_practice_footer_texts`.
    - 19c the toolkit manual's mr-sitting page (item 13's): the row, ST-PW-01 … ST-PW-11, ST-W-01c, ST-PL-01.
20. The record seats a sitting does not see (the bring-your-own-seed ruling; §T9.1, §T19.7): 20a mr-codec
    `sitting::plan`: the `record-seed` block (parse, its rules, `write`; `Plan` gains `records: Vec<RecordSeed { person,
    role, seats: Vec<Seat> }>`), ST-FILE-08's plan form; rows `ms_w1t_plan_record_seed_*`. 20b mr-sitting: ST-START-12
    on the `Start` screen and in line mode, the practice shapes' `record-seed` blocks (§T12.6); rows
    `ms_w1t_start_record_seats`, `ms_w1t_start_no_record_seats`. mr-gui writes the block only after this merges to mr
    master (BYO D-5; its W2 side is BYO's follow-up item 22, in rw, not this spec's §T19.3).
21. The Payload Digest (Titles Q3 as ruled; §T9.2, §T19.8; FOLLOWUPS `w1t-q3-plates-digest-line`):
    - 21a mr-codec `sitting::sealed`: `public_data_hash`, `format_hash`, `plate_digest` (§T19.8), after item 19a; row
      `ms_w1t_plates_digest_vectors`.
    - 21b mr-sitting: ST-PL-21 after ST-PL-01 on a plate screen whose I3 write succeeded, TUI and line mode (§T9.2,
      §T14), after item 19b; rows `ms_w1t_plates_digest_line`, `ms_w1t_line_plates_digest` and the changed
      `ms_w1t_plates_rng_fail`.
    - 21c the toolkit manual's mr-sitting page (item 13's): ST-PL-21, with item 19c.

## T19. Errata

### T19.1 R6: the phone wallet seed's word 1 leaves the hand-back (mr, mr-codec, W1, W2)

- **W1 (base §5, §12.2)**: §T11.1.
- **mr spec §5c** (mr spec:L19308-19312), the record sentence: "It is `--hot-record <L>/<len>/<i>=<word>`, the
  parent letter, length and index and the child's word 1, whose letter `mr` computes as `--word1` does (a word outside
  the English list refused the same way);" reads: "It is `--hot-record <L>/<len>/<i>=<C>`, the parent letter, length
  and index and the child's own letter `<C>`, A … P (the top 4 bits of its entropy, the letter its seat map entry
  holds), or `--hot-record <L>/<len>/<i>=<word>`, with the child's word 1 in place of `<C>`, whose letter `mr` computes
  as `--word1` does (a word outside the English list refused the same way); one capital letter A … P is the child's
  letter; any other single capital letter (Q … Z) is a usage error (`split_value`'s reason, exit 2); any other value
  is a word. `mr-sitting` writes the letter form, so no word of the child leaves the sitting;". Every other
  `=<word>` of §5c's `--hot-record` text reads `=<C>` or `=<word>` the same way; the record line (mr spec:L19345-19350)
  gains ST-MR-03's letter form. (a)'s syntax check (mr spec:L19359-19361) reads "`<L>/<12|24>/<i>=<C>` or
  `=<word>`". Why: R6 ("Drop the phone wallet seed's word 1 from the hand-back … so nothing secret leaves the
  sitting"); the letter is public (it is on the card), the word is 11 bits of the child's entropy. The word form stays,
  so no shipped command, test or kit text that passes a word changes.
- **mr-codec** (`crates/mr-codec/src/hotrecord.rs@c4778669f:L66-90`, L105-114): `split_value` returns
  `(ChildRef, Option<HotChild>)`: `HotChild::Letter(u8)` for one capital letter A-P, its usage reason (ST-MR-01 or
  ST-MR-02, exit 2) for one capital letter Q-Z, and `HotChild::Word(&str)` otherwise (review r1 I-1's text); `word_letter` is called only for a word; Build impact 3.
- **mr `--help`** (`create.rs`, `upgrade.rs`, `verify.rs` under `crates/mr-cli/src/`; build readings 1, ruled by the
  architect 2026-11-19; FOLLOWUPS `w1t-plan-r1-m3`): `create`'s and `upgrade`'s `--hot-record` value name
  `letter/12|24/i=word` reads `letter/12|24/i=child`, and `verify`'s `letter/12|24/i[=word]` reads
  `letter/12|24/i[=child]`; in their doc lines "`<letter>/<12|24>/<i>=<word>`, the child's word 1 (repeat" reads
  "`<letter>/<12|24>/<i>=<child>`, the child's letter A … P or its word 1 (repeat" (`create`, `upgrade`), and
  "`<letter>/<12|24>/<i>[=<word>]` (its word 1 optional)" reads "`<letter>/<12|24>/<i>[=<child>]` (the child's
  letter A … P or its word 1, optional)" (`verify`).
- **W2** (W2:L486): `hot_record` = one value `<L>/<len>/<i>=<C>` from I2's `hot` line; W2:L380's `<C>` "is
  `mr_codec::hotrecord::word_letter(1, <word 1>)` of I2's `hot` line" reads "is I2's `hot` line's fourth field"; W2:L474's
  "`hot <L> <len> <i> <word 1>`" reads "`hot <L> <len> <i> <C>`" (§T19.3).

### T19.2 R10: `handback-sha256` in I8

- **W1** (base §7.1): §T10.1; the sitting side, ST-CI-06 (§T10.4).
- **W2** (W2:L498-505): mr-gui writes `handback-sha256 <SHA-256 of the hand-back's bytes as it read them for this Mint>`
  after `plan-sha256` (§T19.3 item 3).

### T19.3 W2 errata (for the W2 owner to fold; this spec does not edit rw)

1. **R6** (W2:L380, L474, L486): as §T19.1's W2 bullet. W2 rows and fixtures: §T17's rw item.
2. **R5, every plan** (W2:L240, L270, L279, L498-499): `--closing-in <path> --closing-out <path>` are given for every
   plan, not only one with a `hot` block, and mr-gui writes I8 after every Mint that gives a card, with or without a
   `hot` block; W2-C-01 … W2-C-08 show for every plan.
3. **I8's lines** (W2:L498-512): after `plan-sha256`, `handback-sha256` (§T19.2); then one `card <string>` line per
   string of the minted card, in order; then one `record @<j>=<record>` line per seat of the card that no key of the
   hand-back fills (a seat filled from a key record typed in mr-gui), ascending `j`; then, only with a `hot` block, the
   `arg` lines as today. W2's "none or more than one such span: … no I8 is written" applies to a plan with a `hot`
   block only; a plan without one gets its I8 with no `arg` line. mr-gui writes I8 atomically (`<path>.tmp`, write, `fsync`, rename), so the sitting, which
   polls, never reads half a file.
4. **The texts** (W2:L671-678): W2-C-01 reads `Wallet check before any deposit: not yet done.`; W2-C-02: item 8 (W1T Q4 replaces this
   spec's earlier text); W2-C-05 reads `Wallet check
   passed: each seat the sitting's seeds fill on the wallet card holds that seed's key.`; W2-C-06 reads `Wallet check failed: make no
   deposit to this wallet. The sitting's screen says why.`; W2-C-08's `In the sitting, type later.` reads `In the
   sitting, press s to skip the check.`; W2:L517's "If the holder typed `later` in the session (ST-CL-02)" reads "If
   the holder skipped the check in the session (ST-CL-02)".
5. **R7, a `practice yes` hand-back**: mr-gui shows a banner on every step while the hand-back read has
   `practice yes`: `PRACTICE: this hand-back is from a practice sitting; its seeds are published, so the wallet card
   made from it is for practice on signet only.` (proposed id W2-PR-01); and Mint on `main` from such a hand-back is
   refused, with the card not made: `This hand-back is from a practice sitting, whose seeds are published: Refugium
   Wallet makes no mainnet wallet card from it.` (proposed W2-PR-02; reachable only with a mainnet plan, since a
   hand-back's network must be its plan's). The W2 owner may renumber the ids; the texts are this spec's.
6. **A passphrased seat in mr-gui's list of checks** (review r1 I-6; ST-CL-02 sends the holder there; STOP-T7 as
   ruled, Brian 2026-11-18: "Same as T5"): the list mr-gui shows with the wallet card carries, for each seed with a
   passphrase, the signer route of item 10 for that seed's seats: its holder loads the seed with its passphrase on
   their Coldcard, checks that the Coldcard's main screen shows the seed's fingerprint, then registers this Refugium
   wallet on the Coldcard from mr-gui with Skip Checks off, and makes no deposit until it is registered (ST-END-14's
   steps and ST-END-15's limit). It does not carry `mr create`'s records-only `--keys` run for it
   (`mr_codec::guard::passphrase_seed_lines`, crates/mr-codec/src/guard.rs@c4778669f:L3377-3383): on mr-gui's cards,
   with no Pubkeys TLV, that run ends `only filled` (§T19.4's finding, §T20 STOP-T5) and proves no key. So a holder who
   skipped the sitting's check has a step for that seat that does not type the seed without its passphrase. Draft 1's
   reading (mr-gui shows create's checklist lines for it, decided before STOP-T5's finding) is withdrawn.

7. **W2-a, mr-gui reads the hand-back by itself** (W1T Q2, Brian: "mr-gui comes forward and reads the hand-back on its
   own"): mr-gui watches the hand-back path; when a hand-back is written there (the sitting writes it at the Enter of
   its `Hand-back` screen, §T9.3, atomically, so a new file is a new inode), mr-gui comes to the front and reads it,
   then the holder looks the keys over and presses Mint (ST-HB-W4 tells the holder so). A hand-back renamed
   `<path>.replaced-<k>` (§T7.4) is one mr-gui must no longer use; the next one written at `<path>` is read the same
   way. "mr-sitting drives mr-gui" was not taken (W1T Q2).
8. **W2-b, W2-C-02** (W1T Q4): W2-C-02 reads `Refugium wallet file written: <path>. Go back to mr-sitting to verify
   it.` (the walk's text), in place of item 4's earlier text. The sitting then shows ST-W-09 and verifies at its Enter.
9. **W2-c, no deposits to a wallet that failed or was replaced** (W1T Q9, Q11b; ST-CL-04 "mr-gui will not take
   deposits to this wallet." and ST-BK-07 "mr-gui stops taking deposits to that wallet" are true only once this is
   built): mr-gui turns Receive off for a wallet, and keeps it off until a new wallet's check passes, when (a) the I9
   at the closing-out path holds `result fail`; or (b) its I8 is at `<closing-in>.failed` (§T10.2); or (c) a closing
   result it read as `result pass` is no longer at the closing-out path because the sitting renamed it
   `<closing-out>.replaced-<k>` (with its I8 at `<closing-in>.replaced-<k>`, §T7.4, ST-BK-07). W2-C-06's "make no
   deposit to this wallet" then reads as ST-CL-04 does (the W2 owner words W2-C-06 within that).
10. **W2-d, a record seat's check in mr-gui's checklist** (W1T Q10: "We should default to Carol using signer"): mr-gui's
   list of checks puts the signer route first for a seat filled from a key record typed in mr-gui, with the same
   steps as ST-END-14 and ST-END-15 (STOP-T5 as ruled: the fingerprint check, then registration on the Coldcard;
   §T20).
11. **I8 written atomically** (already item 3's last sentence): §T10.2's `.failed` rename relies on it (a newer I8 is a
   new inode, so the sitting never renames a file it did not read).
12. **I9 names its I8** (§T10.6; rw#144 s1 I-1): "Read the closing result" refuses an I9 whose `closing-in-sha256`
    is not the SHA-256 of the I8 mr-gui wrote last for the card shown, after the plan-id, plan-sha256 and network
    checks: W2-C-09 (W2's text), W2-C-01 staying.

### T19.4 I-1: the card form proves a passphrased seed's seats (mr-codec, mr spec)

**Finding (read in the code).** Every card mr-gui mints carries the Fingerprints TLV for every seat, but no Pubkeys
TLV, so a seat a key record fills is untied:
- mr-gui's Mint request sets neither `addendum_to` nor `supersedes` nor `no_fingerprints`
  (rw:crates/refugium-view/src/create/run.rs@2fede9e:L159-210: every other field is `CreateRequest::default()`'s);
- with neither chain flag, `create`'s chain run is `None` (crates/mr-codec/src/app/create/chainrun.rs@c4778669f:L484-487),
  so the Pubkeys TLV is never written (crates/mr-codec/src/app/create.rs@c4778669f:L3272-3275); the Fingerprints TLV is
  (`fps_on` = `!no_fingerprints`, crates/mr-codec/src/app/create.rs@c4778669f:L1710-1712);
- a seat filled by a record (or plate), with no given seed deriving its key, is untied unless the card keys it: a
  fingerprint "confirms a seed that has it, never a plate's or record's xpub"
  (crates/mr-codec/src/seating.rs@c4778669f:L1687-1698), and `verify` then ends "verify: passed, but seat @<j> is only
  filled: …", exit 0 (crates/mr-codec/src/app/verify.rs@c4778669f:L1084-1088).

So draft 1's request (a passphrased seed's seats as records) proved such a seat only "filled". `verify`'s card form
reads `--seeds` with no passphrase (crates/mr-codec/src/app/verify.rs@c4778669f:L614; the CLI's `--passphrase`
`requires` `--hot-record`, crates/mr-cli/src/verify.rs@c4778669f:L64-73).

**The change (the least: the library only; no CLI flag, text or manual changes).** In `mr_codec::api::verify`'s card
form (neither `seat_lines` nor `hot_record` set), `VerifyRequest::passphrase` is read as `create` reads
`--passphrase` (`seedrun::parse_passphrases`, crates/mr-codec/src/app/create/seedrun.rs@c4778669f:L96-125) and passed
as `SeedOptions::passphrases` to the `seeds` read, so the seed at that position (or of that letter) derives its keys
with that passphrase, and its seats are seated and confirmed as any seed's (by the card's fingerprint). Its refusals
are the shipped ones, each exit 1: a value with no `=` or a bad key: `` `--passphrase` value <k> (not echoed):
expected N=PASSPHRASE (N a seed position, from 1) or LETTER=PASSPHRASE `` (`<k>` the value's place among the
`passphrase` values, from 1; `common::nth`, crates/mr-codec/src/app/common.rs@c4778669f:L1371-1373); a position past
the seeds: `` `--passphrase <n>`: there is no seed <n> (<count> given) ``; a letter that not exactly one given seed
has: `` `--passphrase <L>=`: <count> given seeds have letter <L>; give it by position, `--passphrase N=` ``; two
values for one seed: `seed <n> is given two passphrases`; and, new to `verify` but `create`'s text verbatim
(crates/mr-codec/src/app/create/seedrun.rs@c4778669f:L130-134), a `passphrase` with `seeds` empty: `` `--passphrase`: no
--seeds given; a passphrase belongs to a seed given with --seeds ``. The `seat_lines` form and the parentage form are
unchanged. `mr verify`'s CLI is unchanged: its `--passphrase` still `requires` `--hot-record`, so its card form takes
none, the note of crates/mr-cli/src/common.rs@c4778669f:L656 stays true, and FOLLOWUPS `mr-m11-passphrase-prompt`
stays open for the CLI.

**mr spec erratum** (§7 `verify`, in the library's terms; the build's PR adds it as an errata entry): "In the library,
`api::verify`'s card form reads `VerifyRequest::passphrase` as `create` reads `--passphrase` (by `--seeds` position or
letter, the same refusals, and `create`'s refusal of a passphrase with no seed), so a caller holding a seed's
passphrase (`mr-sitting`'s wallet check) proves that seed's seats; `mr verify`'s `--passphrase` still requires
`--hot-record`." Build impact 16.

### T19.5 W1T walk: STOP-T2/T2b's lock reversed (Brian 2026-11-18, W1T Q11, Q11b, Q14)

STOP-T2 ruled "We should lock with a loud and detailed success message", and STOP-T2b "Lock only on a pass"; draft 3
locked every row before `End` once a check passed, and nothing else. The W1T walk rules otherwise (Q11, verbatim:
"after a handback is written, user can't go back. Going back is allowed after failed verification. But after successful
verification but before exit, allow user to go back and change entered data."; Q11b "Yes" to the reversal; Q14 "A":
Skip also unlocks). Changed: §T5.3 (the lock now runs from the hand-back's write to a result or a Skip; none after a
pass); ST-T-13 (W1T Q14's text); ST-END-12 (W1T Q10's text; no lock to name); ST-BK-07 and §T7.4 (the after-pass cost:
the passed I9 and its I8 renamed `.replaced-<k>`); §T9.5 (the success screen is short, W1T Q10: "This is good enough";
draft 3's file list and four steps are gone); rows `ms_w1t_locked_while_waiting` (in place of draft 3's lock row),
`ms_w1t_back_after_pass`, `ms_w1t_return_after_pass`, `ms_w1t_fail_then_retry`, `ms_w1t_run_ends_under_quit`,
`ms_w1t_keys_during_run_pass`. STOP-T2's "loud" stands (ST-END-05 in reverse video); "detailed" is replaced by Q10's
short screen. §T20's STOP-T2 entry keeps its history and points here.

### T19.6 STOP-T6 and P1-P8: the plates file is sealed in mnemonic-engrave's systemwide container (base §3.5, §6, §9, §11.2 step 1, ST-PL-01, ST-D-01/09/10/11/12, TOSS_RULE)

> **Erratum E-KD-1** (S3, `design/SPEC_sitting_kit_day.md` §K15): the container is replaced by S3 §K4 (MNEMBLOB v2); the "W6" paragraph is superseded by S3 §K5 and §K7 (the device path) and S1b §14.4 (the titles). Where the text below disagrees, S3 governs.

Rulings (Brian 2026-11-18): STOP-T6 "Encrypt now, use some kdf with many iterations and strong salt and allow weak user
passwords"; then P8, "reuse seedhammers payload encryption format/requirements", which overrides the typed password and
P3/P4's KDF schedule (so no password is typed, and P1 and P2 are moot); the KDF count: "Yes, move to 600,000";
STOP-R2-1 … STOP-R2-3 (§T9.2, below). Design: plates r2 (items 1-5), plates r1 where r2 keeps it. Nothing reads I3
before W6 (plates r1 item 1); sealing makes the file's bytes in the tmpfs RAM folder ciphertext, so with active swap only
ciphertext can reach the disk, and another process of the same user that opens it reads ciphertext. It does not seal
the seeds in mr-sitting's own memory (ST-W-01b's case).

**The file.** The plates file `plates` (RAM folder, mode 0600, atomic write, wipe: base §3.5 unchanged) holds exactly
the bytes mnemonic-engrave (me) 8829885's `sysw::pack_deterministic(vec![R1, R2], Some(P), 600_000, salt, iv)` returns
(me `crates/me-cli/src/sysw/mod.rs` L439-538), for the plate p being made:
- R1 = `text:` then the lowercase hex of H, where H is the bytes `payload::write(p)` gives (base §6's
  `refugium-plates 1` file) up to and including the LF that ends its `title` line, without its last line
  `ms1 <ms1>\n`: `refugium-plates 1\nnetwork <net>\n\nplate <…>\ntitle <TITLE>\n`;
- R2 = p's bare ms1 string;
- P = the plates password: its n words joined by one space (lower-case ASCII, already me's normal form).

| offset | bytes | value |
|---|---|---|
| 0 | 8 | `MNEMSYSW` |
| 8 | 1 | 0x01 version |
| 9 | 1 | 0x01 PBKDF2-SHA256 |
| 10 | 1 | 0x01 AES-256-GCM |
| 11 | 1 | 0x00 reserved |
| 12 | 4 | iterations, big-endian: 600,000 = `00 09 27 c0` |
| 16 | 16 | salt, drawn once per session (§T9.2 step 6) |
| 32 | 12 | iv, drawn for every I3 write |
| 44 | 4 | pub_len = len(R1), big-endian |
| 48 | 4 | ct_len = len(R2), big-endian |
| 52 | pub_len | R1 (the public section) |
| 52+pub_len | ct_len + 16 | AES-256-GCM(key, iv, aad = bytes 0 … 52+pub_len, plaintext = R2): the ciphertext, then the 16-byte tag |

key = PBKDF2-HMAC-SHA256(P, salt, 600,000, 32 bytes). No padding and nothing after the tag (W6 pads). The plaintext is
the bare ms1 string, not I3 v1: an `ms1 <ms1>` line classifies `Unknown` on the host and on the device, so the
SeedHammer would open such a file and never offer the plate to Backup Wallet, and `me sysw pack` refuses it. R1
(FreeText, public, bound by the aad) holds the plate, title and network, none of them secret (they are on the plate and
in the plan); R2 is Codex32Secret (secret).

**The reader** (`sealed::open`; tests and W6 only, so it has an error enum and no text): every check before any KDF
work, in me's order: length < 52; magic; version; either section over 32,734 bytes; then the kdf byte, the aead byte,
iterations outside 100,000 ..= 2,000,000; `ct_len == 0` (not sealed) refused; length < 52 + pub_len + ct_len + 16
refused (more is allowed, so a padded region image reads); the public section must be exactly one record (no LF)
starting `text:` with a lowercase-hex body of even length decoding to UTF-8 (H). Then the KDF over me's normalise of the
words given (split on whitespace, lower-case, joined by one space), the tag (fail closed), the plaintext must hold no LF;
then `payload::parse(H ‖ "ms1 " ‖ R2 ‖ "\n")` gives the `Payload` (its refusals as base §6).

**Where it is built.** Re-implemented in mr-codec `sitting::sealed` (§T18 item 19a), pinned to me's bytes by rows
`ms_w1t_plates_sealed_vectors` and `ms_w1t_plates_sealed_open`; rejected: linking me (18 more crates, two ms-codec
versions in one binary, me's `pack` drawing randomness inside mr-codec) and vendoring me's source files (plates r2 item
1).

**Iterations: 600,000** (`PLATES_ITERATIONS`, fixed in the writer; inside me's 100,000 ..= 2,000,000), ruled: 61.8 s per
device unlock at the RP2350's measured 9,715 iterations per second, about 55 ms once per session on the host. The words
give 66 to 132 bits; at an RTX 4090's 14,761 guesses per second at this count, 6 words take about 7.92e7 GPU-years on
average (plates r2 item 2).

**The draws (base §9 with N = 11 × n, for the plates password only; a seed's draws print exactly as today).** The words
are the N bits read 11 at a time, most significant bit first: word k = BIP-39 English word number bits[11(k-1) … 11k)
(0-based in the list); no checksum (me `sysw/passphrase.rs`: a checksum makes most generated lengths unenterable on the
device). Coins: base §9.1 with N (ST-D-11, ST-D-12 with `<N>`; ST-D-16; `H` = 1). Dice, hand-checkable: base §9.2
exactly (the live screen, its keys, ST-D-01 … ST-D-08, ST-D-16) with this N and ST-D-01's `<about>` = round(0.6 × N);
a biased die passes its bias into the bits (ST-D-01 says so). Dice, hashed: base §9.3's drawn rule with N: at least m =
ceil(N / log2 6) rolls (ST-D-09 with `<m>` and `<m+1>`, ST-D-10 with `<m>`); the bits are the first N bits of SHA-256
of the rolls as ASCII digits, whitespace removed. Entropia pills: TOSS_RULE (K4) with its last clause `22 draws` read
as `<n> draws`, then ST-PW-05; exactly n draws, each a word of the BIP-39 English list (ASCII case folded): the draws
are the words (one pill is 11 bits; no flips); refusals by position only, never echoing a draw: `pills: give exactly <n>
draws, you gave <k>`, `pills: draw <k> is not a word of the BIP-39 English list` (`mr root`'s texts, with 22 read as
`<n>`). Every hand source (base §9.5): N bits all equal, dice all one digit (raw), or n equal draws: base Q9's text
`every source gives mixed bits: this input is a test pattern or a mistake`, and the prompt again; ST-D-17 is not
applied. The base texts this generalises are ST-D-01, ST-D-09 … ST-D-12 (§T15.1) and TOSS_RULE's and the pills count
refusal's `22`; with a seed's N they print as the base prints them.

**Base §6** keeps its title ("read by W6"); its text gains: "The file on disk is H and the ms1 string sealed as W1T
§T19.6 says; `payload::write`/`parse` keep the format of H ‖ `ms1 <ms1>`." **Base §11.2 step 1**: the I3 write seals
(§T9.2). **ST-PL-01**: §T15.1's text (plates r1's form (b), P7). Checked and unchanged (each says only "wiped",
"deleted" or "written" of the plates file): ST-RAM-01, ST-PL-01b, ST-HARD-02, ST-HARD-03, ST-START-01, ST-Q-01,
ST-Q-02, ST-END-02, ST-END-03, ST-END-04, and ST-G-E15 (a copy of the plate being made, kept only in RAM: still true of
the sealed copy).

**W6** (plates r2 item 5): the SeedHammer opens this file as it is (its `sysw.ParseHeader` and `sysw.Open`, run on the
host on row `ms_w1t_plates_sealed_vectors`'s three vectors); the holder enters the n words on its word keyboard (up to
24 words, no checksum gate, so every generated word is enterable); its unlock takes 61.8 s; Backup Wallet then offers
the ms1 and engraves it. W6 must add: getting the file into the device's region (padded to 65,536 bytes with 0xFF,
written at 0x10D00000 in BOOTSEL), the payload digest screen's Refugium text (Titles Q4, provisional; the screen is
today's firmware's, and mr prints the digest it shows, ST-PL-21, §T19.8), and the unlock cost per plate (FOLLOWUPS
`w6-plates-device-path`); and the plate's title on steel: the device engraves a codex32 string titled by its id, not
I3's title, which R1 carries but only the device's Text program reads (STOP-R2-3, ruled: a device change, as a
follow-up; FOLLOWUPS `w6-plates-title-device`, with the coordinator's deep-dive architect
`agent-reports/architect-sysw-payload-titles.md`). Ruled on that deep dive (Titles option A, Q1, Q2; Brian 2026-11-18:
"this will all be provisional"): W6 firmware reads the title from R1 and cuts it in place of the id, its confirm
screen gaining a first line `title <TITLE>`; with no usable title it cuts the id, silently. So every W1T text, row or
note about the title an engraving machine cuts from the plates file (ST-PL-01's note and this paragraph)
holds only with W6 firmware, and is provisional; on today's firmware the machine cuts the id `ENTR`.

### T19.7 The bring-your-own-seed warning: I1's `record-seed` blocks (base §4.2, §3.3 step 8, ST-FILE-08)

Ruling (Brian 2026-11-18): "We need warning to users who want to bring their own seeds but not share them with
mr-sitting"; placement in mr-gui (W2, rw) and on mr-sitting's opening screen, once, listing the seats it will not see;
addendum: the warning says this route is less well tested and not recommended ("brought keys" = seats filled from a typed
key record only). Design: BYO's Deliverable 2 (D-1: I1 carries the record seats, since mr-sitting otherwise first knows
them from I8, after every seed is made). I1 stays version 1 (no release ships mr-sitting).

Base §4.2's grammar gains, after the key block lines:

```
record-seed <name>                (zero or more record-seed blocks, after the key blocks, before hot)
role <creator|cosigner|heir|executor>
seat @<j> <path>                  (one or more)
```

`<name>`, `role`, `seat` and `<path>` take the key block's value rules; ST-PLAN-10 (coin), ST-PLAN-16 (a seat given
twice, across the `seat` lines of key and record-seed blocks and `hot-seat`) and ST-PLAN-19 (a record-seed block
cannot share its person and role with a key or another record-seed block; two key blocks may share both) apply to them. A record-seed block is a seat filled from a key record typed in
mr-gui; the sitting reads, makes and plates nothing for it, and shows it only in ST-START-12 (§T9.1; base §3.3 step 8 as
§T9.1 says). ST-FILE-08's plan form is §T15.1's (the hand-back's form unchanged). Code: `mr_codec::sitting::plan::Plan`
gains `records: Vec<RecordSeed { person, role, seats: Vec<Seat> }>`; parse's block switch takes `record-seed` as stage 2
with `hot` moving to 3; `write` writes them after the keys (§T18 item 20). Nothing checks I8's `record` seats against
these blocks (BYO M-2: a hand-edited I8 could fill a seat ST-START-12 did not name; W2's currency rule makes a minted
card's record seats the plan's). Fixture `plan-c-rec.txt` (the build adds it to `crates/mr-sitting/tests/fixtures/`):
base `plan-c.txt`, then an empty line (line 10) and the lines `record-seed extra0`, `role creator`,
`seat @0 m/270028h/1h/0h` (lines 11-13).
A bad `<name>` on a `record-seed` line is ST-FILE-09 with `<rule>`
`record-seed is a name of 1 to 64 bytes with no space, comma, colon, # or =` (the key block's `person` rule, named
by its line's key as the plan's `hot-holder` rule is; build readings 1, ruled by the architect 2026-11-19).

### T19.8 Titles Q3: the Payload Digest mr prints (mr-codec, library only)

> **Erratum E-KD-6** (S3, `design/SPEC_sitting_kit_day.md` §K15): withdrawn with `plate_digest` (S3 §K4.4). The text below is history.

Ruling (Brian 2026-11-18, Titles Q3, option (b)): mr prints its own line after the plates file is written,
ST-PL-21 (its words are the ruling's; §T9.2). Design: Titles §3 ("Payload Digest screen")
and option A's item 6. The engraving machine shows a Payload Digest of a sealed file's public section before it asks
the password (me's downgrade detection); the holder's answer does not gate the load (Titles §3). The digest covers
only the public records, their count and the sealed flag (Titles probe 6), so for a plates file it is a function of R1
(§T19.6) alone: salt, iv, iterations, password and ms1 do not enter it, and mr computes it without the password.

**Library change** (mr-codec `sitting::sealed`, beside item 19a's functions; OS-free; SHA-256 through
`bitcoin::hashes::sha256`, already a dependency, so no new crate): a port of mnemonic-engrave (me) 8829885's
`crates/me-cli/src/sysw/pubhash.rs` L16-45, the same bytes for every input:
- `pub fn public_data_hash(records: &[&str], sealed: bool) -> [u8; 16]`: the first 16 bytes of SHA-256(the 15 ASCII
  bytes `MNEMSYSW/pub/v1` ‖ 0x00 ‖ one byte, 1 if sealed else 0 ‖ one byte, the number of records mod 256 (me's
  `as u8`) ‖ the records joined by one LF);
- `pub fn format_hash(h: &[u8; 16]) -> String`: its 32 lower-case hex digits in eight groups of 4 joined by one space;
- `pub fn plate_digest(p: &Payload) -> Result<String, FileError>`: `format_hash(&public_data_hash(&[r1], true))`, r1
  the R1 `seal` writes for p (§T19.6), with `payload::write`'s title refusal as `seal` has it.

Vectors (row `ms_w1t_plates_digest_vectors`): plate K's three containers of `ms_w1t_plates_sealed_vectors` (100,000
and 600,000 iterations) give `910e 0c53 eca4 876b 816d b27f 09ed bb59`, plate R's `691d 5326 cf64 9e86 73f1 1264
7758 c879`; K's R1 unsealed gives `4481 2205 3e4d d163 dbaa bcec ad90 8b5c`. Recomputed by the fold's author with an
independent Python script, from the containers' bytes and from H; K's also by seedhammer's `sysw.PublicDataHash` and
`FormatHash` (Titles probe 6). The machine's digest screen, and under the Refugium profile its text
(`Compare this against` / `the Payload Digest` / `mr showed:`, Titles Q4), are W6 firmware's and provisional (Titles
Q1); its no-title rule (Titles Q2) is the device's alone. Base `SPEC_mr_sitting.md` gains nothing: ST-PL-21 is W1T's.

### T19.9 The paper-kit facelift (mr#270): the spec follows the build (Erratum E-W1T-9)

Source: mr#270 (`feature/codex-sitting-paper-kit-1204`, Codex delivery) changed the TUI's layout, its key lines, the seed
entry forms, `verify`'s TUI frame, and added the backup viewer and `kit-view`, without a spec change; reviews s1 I-2 and
s2 (`agent-reports/review-mr270-s1-1204.md`, `review-mr270-s2-1204.md`). Ruling (coordinator, under the mr-gui path
speed ruling 2026-12-03): the spec follows the build, with one exception, item S's "not from memory". Echo ruling (Brian
2026-12-04, reaffirming his 2026-12-03 Q3 "KEEP ECHO ... otherwise, they can't verify by keyboard"): see item S. Every item
below is measured from the build at this head (the rows of §T16 and `design/TRACE_mr_sitting.md` run it); §T3.3 items 1 to 4
and 6, §T3.5's round-1 palette notes about the panes, and ST-T-06 are superseded as said here. No holder's refusal, exit
code or secret rule changes: the readback is still mandatory, a passphrase is still never shown (§T4's key table).

**K. Key lines.** ST-T-03 and ST-T-05 read as §T15.1 has them. ST-T-03b is used in place of ST-T-03 when ST-T-03 followed
by ST-T-05 (the body is taller than its rows) is wider than W. ST-T-03 has no `Key: action` form, so it is not styled;
the `Key: action` key lines (ST-T-04, ST-T-08, ST-T-09, ST-T-10, ST-T-14, ST-T-15) still show each key (up to three words
before `: `) cyan and bold with colour on (§T3.5 D3). `verify` shows ST-T-26 on its screens other than the plate form,
whose key line is ST-SF-04's second text. Every key line is cut at W.

**L. Layout, for W >= 80 and H >= 24 (replaces §T3.3 items 1 to 4 and 6).**
1. Row 1: ST-T-23 from column 2 (bold cyan with colour on), and at the right the plan line: ST-T-01's text without its
   leading `mr-sitting: `, with a trailing ` on signet` replaced by `   SIGNET / TEST` (`plan 0000000c   SIGNET / TEST`;
   another network keeps `plan <id> on <network>`); a practice sitting shows none, and its row 2 is the practice banner
   (ST-PR-01 or ST-PR-02, cyan bold with colour on, no reverse video) in place of the rule.
2. Row 2 and row H-F: a rule of W `─` (`-` in the ASCII look), F the practice footer's rows + 1, or 1 (§T3.3 item 6's
   count, the footer's rows wrapped to W, at most 5, on the rows between row H-F and row H); row H is the key line.
3. Rows 3 to H-F-1 (20 rows at 80 x 24 without the footer): the rail, columns 1-20, with `│` (`|`) at column 21: row 4 is
   ST-T-24; from row 6 one row per step (not sub-step) of §T5.1, scrolled so that the current step is shown: the marker `›`
   (`>` in the ASCII look) for the current step, `✓` (`+`) for a done step, any other mark as ST-T-22, a space, then the
   label (ST-T-20; a brought seed's `<person> seed`, a key seed's plate `Check <person>`, End `Finish`), cut at 16 columns.
   The body area is columns 22 to W; its text starts at column 24 (one padding column after the rail's bar), width W-30
   (50 at 80 x 24), wrapped as §T3.3 item 5 says. The task title (ST-T-25) is bold cyan at column 24: on row 4, followed by a blank row, when the body
   starts on row 6; otherwise on row 1, when it fits there before the plan line.
4. The answer: a screen's input line (its answer line, not a choice list, which §T3.5 r2 R2 lays out) is drawn inside a box (`┌─┐ │ │ └─┘`, `+ - |` in ASCII) as wide as
   the body text plus two, below the text; the cursor is at the end of the typed text.
5. Esc (the step list): the rail is replaced by the full list of §T5.1, sub-steps included: columns 1-25 with `│` (`|`) at
   column 26, one row per step from row 3, `<mark> <label>` (sub-steps two spaces in) cut at 24 columns, the chosen row
   in reverse video (`ESC[7m`), the current or chosen row bold cyan, a done row dim, a redo or locked row red with
   colour on; the body's text starts at column 29 (§T3.3 item 5's old columns); the key line is ST-T-04. The marks of
   ST-T-22 stay in the text either way (monochrome keeps them).
6. Overlays (§T3.3 item 7) are drawn as before, centred over the body area: the box at columns 30-77 of an 80-column
   screen (W-32 wide at most 64), the borders of the rail intact on rows 3 to H-F-1 (column 21, or 26 with the list open).
7. `verify` draws the same frame: ST-T-23 with `VERIFY`, ST-T-24 `PLATE CHECK`, no step rows but the one, the key line
   ST-T-26 or the plate form's (item K).
8. A width or height below 80 x 24 is ST-T-02 alone (§T3.2), unchanged.
Exit codes, wrapping and scrolling (§T3.3 item 5: the body opens at its last rows, PgUp/PgDn move it by its height less one)
are unchanged.

**S. The seed forms (`sit` brought seeds, the plate readback of `sit`, `verify`'s plate).** In the TUI the entry of a seed
or plate (base ST-BR-01, ST-PL-03, ST-V-01 and their repeats) is one full-screen form instead of the body text and its
input line (line mode keeps the base texts): the title (ST-SF-05, ST-SF-08, or `verify`'s `Verify a backup plate`), the
instruction (ST-SF-06, ST-SF-09, ST-V-01), the field label ST-SF-01 and the field's box, the help (ST-SF-02, ST-SF-03),
the notice (ST-SF-07, ST-SF-10, or empty), and the key line ST-SF-04. The form is drawn only while a seed is being read
(the lines of the block, `Session::read_block`, `verify`'s plate loop) and only when no overlay is open; Esc opens the step
list and Ctrl-G the glossary as on any screen.
- **Echo (Brian Q3, 2026-12-03 and 2026-12-04; §T4's key table stands: only a passphrase does not echo).** The field's box
  shows what the holder entered: every line already taken in the block, then the line being typed, word-wrapped to the
  box's inside width, as entered. The box grows with the entry and, once it fills the room above the help, shows the newest
  rows; the cursor is at the end of the typed text. A passphrase is never read in this form (it is asked on its own screen,
  where it is not shown, §T4). The earlier build's `<n> characters entered (hidden)` field is withdrawn, and with it the
  "N lines entered" count of review s1 M-3 (the form shows the lines themselves). Rows `ms_w1t_verify_form_echoes_typed_words`,
  `ms_w1t_seed_form_echoes_brought_words`, `ms_walk_tui_plate_words_echo`, `ms_walk_tui_plate_lines_echo`,
  `ms_walk_tui_plate_full_entry_fits` and `ms_walk_tui_plate_pass_hidden` (a passphrase is still hidden).
- **Not from memory (the one place the spec does not follow the build, Brian's ruling 2026-12-04).** The readback
  instruction ST-SF-09 tells the holder to scan the ms1 code or the CompactSeedQR, or type the words, from the paper or steel, not from memory (on the approval -2 route too, SI-7d; a steel plate of the approval route is read by its ms1 string alone, E-SIT-87):
  the readback is a check of the copy, and ST-PL-03's meaning holds (line mode says it as ST-PL-03). Row
  `ms_walk_tui_plate_form_not_from_memory`. ST-PL-03's "(one of the two, not both)" is not repeated by the form: the
  instruction offers "Scan its ms1 or CompactSeedQR ... Or type its words", and a form that mixes both is read as the plate's refusal reads it.
- **The source is cleared before the readback.** After a seed's words screen (and its ST-SW-01 review), the question
  ST-PL-02 and the readback form show none of the words (the screen is redrawn, §T3.4, when the words
  screen is left): row `ms_walk_tui_plate_source_cleared`. A brought seed with its own backup reaches the same review and
  then the readback: row `ms_w1t_brought_backup_review`.

**V. The backup viewer** (`tui/backup.rs`; opened by `Q` on ST-SW-01's screen, by `kit-view`, and, on the approval -2 route, for each public item (a card or key plate part) made by hand on paper, before its "make backup ... now" line, titled `<label> for <kit>` with the description `Copy the complete record onto this backup.`; Esc returns to that line, Ctrl-C or Ctrl-Q asks the stop question, the end of input stops; a printed page, steel and the line UI do not open it; row `ms_r2_public_hand_copy_opens_kit_viewer_tui`). Full-screen, row 1
`REFUGIUM  /  SEED BACKUP` (`KIT BACKUP` for a public record), a rail of the modes `QR code`, `Hand copy`, `Backup text`,
`Decoded`, keys ST-QV-01 and ST-QV-02, Esc returns. Modes: `Q` the QR (a seed: the CompactSeedQR of its entropy, 12 words
a 25 x 25 matrix at error-correction level Q; `F` toggles to the ms1 string's own QR for text scanners; a record: the
record's own text as the QR, ST-QV-03 when no QR holds it); `C` the matrix cell by cell for copying onto a paper template,
`P`/`N` stepping its rows, columns; `T` the exact text (the ms1 string or the record, grouped, scrolled by Up/Down); `D`
the decoded words, or the decoded card. A terminal too small for the QR shows `Full QR needs <c> columns x <r> rows.`
then `C opens hand copy.`, or `Resize to 50 x 10`. The payloads are the spec's (rows
`paper_seed_qr_payloads_are_the_entropy_and_the_ms1_text`, `paper_kit_qr_payload_is_the_record`: the CompactSeedQR payload
is the seed's entropy bytes; the ms1 QR the exact ms1 text; the kit QR the exact record). The viewer reads no secret and
writes none: its buffers are `Zeroizing`, rebuilt for each draw (§T2 secret buffers).
On the approval -2 route a paper copy's record screen also offers P (ST-SW-01b): the page of this seed only, written to
the RAM folder and removed on Enter (FIX_walk_qr3_backups_1212 §W5).

**Kv. `mr-sitting kit-view --kit <file> [--network <network>]`** (mainnet where the kit's key plates are for mainnet; otherwise a kit
with a wallet card needs `--network`: without it exit 2, and one that contradicts the plates exit 8, before the terminal check;
errata E133): reads a public kit (the
`# Refugium public kit v1` file Refugium Wallet exports, refugium-wallet `PublicKit::text`) or a kit payload plan (the
`kit-write` file, `SPEC_sitting_kit_day.md` §K9; `load_plan` is shared with `kit-write`), line 1 deciding which, and shows its
records one at a time in the viewer with the title ST-QV-04 and the decoded card for the record's card
(`Cannot decode wallet for <network>: …` when the network is wrong). `]` and `[` step to the next and previous record
(stopping at the ends), Esc, Ctrl-C and Ctrl-Q leave with exit 0 (review s1 N-1: Ctrl-C and Ctrl-Q exit as Esc does).
Refusals, all before the terminal is taken: an unreadable file exit 32, a refused file or plan or digest exit 2
(ST-QV-06 to ST-QV-10; this is the build's exit; the kit-day spec's §K9.1 says exit 2 for a missing file), no terminal on
stdin or stderr exit 32 (ST-QV-05), nothing on stdout. Rows `ms_kit_view_parts_in_order`, `ms_kit_view_refusals`. The
network is not in the plan file: a mainnet kit shown without `--network main` is decoded as signet (FOLLOWUPS
`mr270-kitview-network-default`).

*The public kit (walk 12-05, F5; rulings in `coordinator/agent-reports/architect-walk1205-rulings.md`).*

1. Line 1 (the bytes up to the first LF, one trailing CR dropped) decides: `refugium-kit-payload 1` is a kit payload plan, read
   exactly as before (ST-KIT-02 to ST-KIT-04's checks, the digest check); `# Refugium public kit v1` is a public kit (rules
   2 to 7); any other line starting `# Refugium public kit v` is ST-QV-08; anything else, an empty file too, is ST-QV-07.
2. A public kit's lines are split on LF, each with one trailing CR dropped and surrounding spaces trimmed. Empty lines and
   lines starting `#` are skipped (they may hold any UTF-8, such as `·` and a holder's name). The file must be UTF-8: a line
   that is not is ST-QV-09 with reason r-unknown.
3. Every other line is one entry, in file order: an `mr1`, `mk1` or `md1` record (after its kind it holds only
   `qpzry9x8gf2tvdw0s3jn54khce6mua7l`, else ST-QV-09 r-chars); `@<s>=mk1…` (`<s>` a decimal from 0 to 255 with no leading
   zero but `0` itself), a seat's key record, the record being the text after `=` (the binding is not part of it), under
   the same character rule; a line starting `card digest:`, `seat key:` or `--seat-check `, a kit line shown as its exact
   text; anything else is ST-QV-09 r-unknown.
4. Consecutive card records of one kind and one seat binding (or none) form one card; a kit line ends the card before it;
   an `mk1` run also splits where the record's string-layer chunk-set id changes (a record with no chunk-set id has none to
   change). An unreadable header has no known id, so it splits from a known id. Part counts describe display groups only and do not establish completeness. Cards are numbered 1, 2, … in file order.
5. A public kit with no entry is ST-QV-10. A public kit holds no digest line, so there is no digest check; checksum faults
   show under D as for a plan (`Cannot decode key: …`, `Cannot decode wallet for <network>: …`).
6. The QR and `T` show the entry's exact text (a seat's key record without `@<s>=`). D shows a card as for a plan (on its
   records without bindings); a kit line shows `Card digest line. T shows its exact text.`, `Public seat key line. T shows
   its exact text.` or `Mint-issued seat check line. T shows its exact text.` `[` and `]` step through all entries in file
   order.
7. The order of checks is unchanged: every file refusal comes before the terminal check (ST-QV-05).

Rows `ms_kit_view_reads_public_kit`, `ms_kit_view_public_kit_parts_in_order`, `ms_kit_view_public_kit_refusals`,
`paper_kit_qr_payload_is_the_record_after_the_seat_binding`.

### T19.10 The seed series' photo: ST-PL-19's one exception (mr#274; Erratum E-W1T-10)

Source: mr#274 (`feature/codex-seed-sheet-1205`, Codex delivery) added `camera` and `photo` to the seed series (the `S` choice
on the first seed backup's screen); review s1 I2 (`agent-reports/review-mr274-s1-1205.md`, coordinator repository). Ruling
(Brian 2026-12-05, "Allow with warning"): `photo` stays on every network; base ST-PL-19b (E-SIT-66) makes `camera` and
`photo` the one exception to ST-PL-19's "photograph neither", and `photo` carries a definite warning. The series is
TUI-only: line mode's `seed_wait_choice` offers no `S`.
1. **Before the path.** `photo` opens the screen `Import a seed sheet`, whose text is `Photo path · `, ST-SS-01, one space,
   then the path instruction. A blank answer goes back to the series with `Photo import canceled.` and no ST-SS-02. Row
   `ms_w1t_series_photo_prompt_warns`.
2. **After the import.** Every `photo` whose path was not blank ends the series' feedback with one space and ST-SS-02,
   whatever its outcome: a seed matched, no seed matched, a key that did not match, or a refusal of the file (it could not
   be opened, is not a regular file, is too large, is not a JPEG or PNG, holds no readable QR or no seed QR, or changed
   size). The feedback shows on the series screen until the next answer replaces it. When the series ends with every
   planned seed matched (`ALL SEED BACKUPS MATCHED` or `PLANNED SEEDS MATCHED · CHECK SHEET`) and a `photo` path was given
   in this series, its result screen shows ST-SS-02 after the banner's lines and before `<m> of <n> matched. Press Enter
   to continue.`; a series that was given no photo path shows no ST-SS-02. ST-SS-02's "now" comes before ST-END-02's
   wait for the wallet check for this one copy: the paper sheet the photo shows still holds every seed. Rows
   `ms_w1t_series_photo_match_warns_delete`, `ms_w1t_series_photo_no_match_warns_delete`,
   `ms_w1t_series_photo_cancel_and_scanner_no_warning`.
3. **`camera`.** Its live preview and the frame that Enter verifies stay in memory and leave no file: no ST-SS-01
   or ST-SS-02. The preview's status line repeats the series' feedback without ST-SS-02 (coordinator ruling
   2026-12-05, option (b) of the mr#274 fold's Q2): a `camera` right after a `photo` shows that photo's outcome
   there, not ST-SS-02. Unit row `series_preview_status_leaves_out_st_ss_02` (`session/seed_series.rs`). With no
   capture device that opens, `camera` gives ST-SS-03, which offers the scanner and says what a photo is before it
   names `photo`. On the mr-sitting-stick, whose kernel has no camera support, every `camera` gives it. Row
   `ms_w1t_series_no_camera_text`.
4. Nothing else changes: §T2's secret rules hold, and every other screen, file and output keeps ST-PL-19 as written.

### T19.11 The seed series asks each brought seed's holder first, and helps hand out the printed pages (Erratum E-W1T-11)

Source: Codex audit 2026-12-05 finding 1 (the series' roster took a brought seed whose ST-PL-12 had no answer, and
could show or print it before its holder decided; FOLLOWUPS `cx1204c-series-unanswered-brought`,
`cx1204cf-series-matched-wording`, `cx1204cf-indices-unguarded`), confirmed by `triage-codex-audit-1205.md` F2.
Rulings (Brian 2026-12-05): R1 "Ask at series open"; R2 (a) a hand-out heading and cut line on each printed page and
(b) a hand-out list on screen after a print; no person's name on any printed page or file (STOP-5 (a)). Decided in
`architect-series-handout-1205.md` (coordinator repository). R1's "Yes: left out (own backup). No: included" is read by
its parenthetical: ST-PL-12's `n` is the own backup and leaves the seed out; its `y` (a new plate) includes it.
1. **The question as the series opens.** `S` opens the series. Before its roster is built, and before any seed is
   shown, printed or read, the series asks every brought key whose ST-PL-12 has no answer yet in this session, base
   §11.1's order, one screen each, named with that key's ST-NAME as ST-PL-12 is on its plate row: ST-SS-04, one space,
   then ST-PL-12. Answers as ST-PL-12's (base §3.7): `y` or `yes` makes the key's `SEED <L>` plate and puts it in the
   series; `n` or `no` is its own backup (base §11.3) and leaves it out of the series. Any other answer: ST-UI-02, then
   ST-PL-12 alone. Esc opens the step list (§T4), and Esc there comes back to the question; a step chosen there unwinds
   as §T6 says, and the answers already taken stay. The end of input is the stop (base §3.5); Ctrl-C and Ctrl-Q the quit
   question. A brought key whose ST-PL-12 was answered earlier in this session (on its plate row, or at an earlier
   opening of the series) is not asked. The plate whose screen offered `S` is never asked: it is not a brought key, or
   its row's ST-PL-12 was `y`. Practice mode fills the answer as it fills ST-PL-12 (ST-PF-17).
2. **The roster.** Every plate that is not ST-PL-13's and not an own backup, after item 1; it is never empty (the plate
   that offered `S` is in it). The series screen lists ST-SS-05 for each brought key whose answer is `n`, base §11.1's
   order, after the unmatched plates' labels. `view` shows the roster's seeds only; `print` prints the roster's only.
3. **A left-out seed read in the series** is not checked and asks no passphrase: the feedback is its ST-SS-05 (not
   `No match in this sitting.`, and it is not counted among the seeds outside this sitting).
4. **Its plate row.** An answer taken at item 1 is the first answer of the key's plate row: when the plate loop reaches
   the row, ST-PL-12 is not asked. `y` goes on to base §11.2 (a seed the series matched: the row is checked, as today);
   `n` goes on to base §11.3. The row entered again later (§T6) asks ST-PL-12 as today, and ST-PL-09's `e` still makes
   the plate (E-SIT-24). No seed is therefore matched in the series before its holder's answer, and no `n` follows a
   series match (`cx1204cf-series-matched-wording` needs no new wording).
5. **The page heading.** Each page of the printed sheet (one `<section>` per roster plate, roster order) begins with
   ST-SS-06, then a dashed cut line, then the page as before: its `<h1>` (the plate's ST-PL-02 `<PLATE>`), then
   `Plan <plan-id> · Private seed backup`, then the two QR codes. The plan's `person` is no longer printed (its grammar
   is `<name>`, base §4.2; STOP-5 (a)). HTML: `<section><p class='handout'>` ST-SS-06 `</p><hr class='cut'><h1>`; the
   style sheet adds `.handout{font-weight:bold;margin:0}.cut{border:0;border-top:1px dashed #000;margin:3mm 0 5mm}`.
   ST-SS-06 is HTML-escaped as the labels are. The cut line separates the line for the creator from the holder's part.
6. **The hand-out list.** A `print` that writes the sheet opens the screen `Hand out the printed pages`: ST-SS-07; the
   series' print line (`Private print sheet: <path>. …`, with its notes); one ST-SS-08 row per page; ST-SS-09; ST-SS-11
   when the last answer was refused; ST-SS-10; then the answer line. A page number (decimal, 1 to the page count,
   spaces at its ends cut) marks that page handed out, or clears its mark; the list is drawn again. Any other non-empty
   answer: the list again with ST-SS-11. An empty answer goes back to the series. Esc, the end of input, Ctrl-C and
   Ctrl-Q as item 1. A `print` that writes no sheet (`Could not write the private print sheet.`, `Printing needs …`)
   opens no list and changes no mark.
7. **`hand` and a re-print.** Once this series has printed, its text ends with ST-SS-13 and `hand` opens the list again
   with its marks and the last print line. Before a print, `hand` is read as a seed (`Could not read a seed. …`). A
   re-print keeps every mark and opens the list again (a marked page's new copy is a spare: ST-SS-09). The marks live
   for one series: leaving it (`single`, or every seed matched) drops them; a series opened again has no list until
   its own print.
8. **Checking a printed page.** While this series has printed, a seed read that matches a roster plate whose page is
   not marked is not checked: no passphrase is asked, nothing is credited, and the feedback is ST-SS-12. Once the page
   is marked the same read is checked as before. Before a print the series checks as before. `view` is not gated, nor
   is a plate's own check, nor `mr-sitting verify` (it has no list).
9. Nothing else changes: the series' photo and camera (§T19.10), its credit rules and the hand-back are as before.

## T20. STOPs (undecided product points; STOP-T1 … STOP-T3 ruled by Brian 2026-11-18, folded in draft 2; STOP-T4 and STOP-T5 ruled by Brian 2026-11-18, folded in the fold of the walk's STOPs; STOP-T6 and STOP-T7 ruled by Brian 2026-11-18, folded in fold T6/T7/BYO; STOP-T8 ruled by Brian 2026-11-18, folded in fold T8/digest)

- **STOP-T1 (R4's draft: "they are never written to disk").** When `mlockall` fails (ST-HARD-01 `lock its memory in
  RAM`, e.g. under the 8 MiB lock limit until W1b), the kernel may write the program's memory to swap, so the clause
  can be untrue. **Ruled:** "Never written to disk if memory lock succeeded, writes them to no file if lock failed".
  Written: ST-W-01 (the draft verbatim) when the lock succeeded, ST-W-01b (the clause "mr-sitting writes them to no
  file") when it failed (§T10.3); row `ms_w1t_wait_text_lock`.
- **STOP-T2 (going back past the closing result).** Draft 1 renamed the closing result and ran the check again.
  **Ruled:** "We should lock with a loud and detailed success message". Written: once ST-CL-06 is printed every row
  before `End` is locked (§T5.3, ST-T-13; draft 1's closing-result cost line and its rename are gone), and a
  pass ends on the success screen (§T9.5, ST-END-05 … ST-END-12: what was proved per seat and root, which files exist
  where, the next steps in order); rows (draft 3) `ms_w1t_locked_while_waiting`'s predecessor, `ms_w1t_success_screen`. Draft 2 locked after a written result
  whatever its value; **ruled again (T2b, Brian 2026-11-18): "Lock only on a pass".** Written: a fail locks nothing
  (§T5.3); the waiting screen stays open with the fail result and its reason (ST-CL-04) and ST-W-07 ("fix it in
  mr-gui"), and checks again by itself when mr-gui writes a new closing file (§T10.3, as the first wait); Skip stays;
  going back stays free. Each run's result file replaces the one before (§T10.2: one file, the last run's). Skip after
  a fail leaves that run's `result fail` file and shows ST-END-01 with `failed`, not ST-CL-02. Row
  `ms_w1t_fail_then_retry`; ST-T-13 and ST-END-12 now say "passed". **Reversed by the W1T walk (Q11, Q11b, Q14):** no
  lock after a pass; the lock runs from the hand-back's write to a result or a Skip (§T5.3, erratum §T19.5).
- **STOP-T3 (where the confirmation comes).** Draft 1 asked at going back. **Ruled:** "Only when an answer changes".
  Written: going to a row is free (§T6); the confirmation shows only when a changed answer would make new words for a
  seed whose words were shown (ST-BK-02), make a plate made in this sitting wrong (ST-BK-03) or replace a written
  hand-back (ST-BK-04), by §T7.3's per-row table; `n` keeps the answer from before. Rows `ms_w1t_back_browse_free`,
  `ms_w1t_back_words_shown_confirm`.
- **STOP-T4 (W1b's M-3: "never written to disk" on a host with swap).** ST-W-01 (Brian's Q1: "your secrets are
  never written to disk") is shown when memory is locked at the `Hand-back` screen (W1b text 4). But the plates file
  (I3: a seed's words and ms1 string, base §6) is a file in the RAM folder, on tmpfs, and tmpfs pages go to swap on a
  host with swap, locked process memory or not (W1b M-3; DESIGN_refugium_os.md:697); the mr-sitting-stick has no swap
  (DESIGN_refugium_os.md:112). So on a host with swap and a RAM folder, ST-W-01's clause can be untrue while memory is
  locked; and ST-W-01b's "this program writes them to no file" is untrue whenever a plates file was written. Not
  decided by the walk; a product choice. Options: (A) a swap probe: ST-W-01 only when memory is locked and either no
  swap is active (`/proc/swaps` lists none) or no plates file was written, else ST-W-01b; (B) one clause for every host
  that is true on each, e.g. naming the plates file as kept in memory only and, with active swap, saying this computer
  can write memory to its disk; (C) keep the texts as ruled in STOP-T1 and accept the gap for a host with swap (the
  stick has none), recording it. **Ruled (Brian 2026-11-18): (A).** Written: §T9.3's swap probe (what is read, when,
  what a failed read means: swap active; what "a plates file was written" means), ST-W-01's and ST-W-01b's conditions,
  rows `ms_w1t_wait_text_lock` (its first leg's `/proc/swaps`) and `ms_w1t_wait_text_swap`. ST-W-01b's own clause is
  STOP-T6.
- **STOP-T5 (Q10/Q12's record-seat check proves no key on mr-gui's cards).** W1T Q10 and Q12 rule the signer
  route for a seat filled from a key record typed in mr-gui (ST-END-13 … ST-END-15): export the key at the seat's path
  and run `mr verify <mr1 strings> --network <net> --keys "@<j>=KEY"`, "no deposit until it matches". But mr-gui's cards
  carry no Pubkeys TLV (§T19.4's finding), so a seat a record (or an mk1 plate) fills is **untied**: a declared
  fingerprint "confirms a seed that has it, never a plate's or record's xpub"
  (crates/mr-codec/src/seating.rs@c4778669f:L1687-1698), and the run ends `verify: passed, but seat @<j> is only filled:
  nothing on this card ties its key to this wallet; …`, exit 0 (crates/mr-codec/src/app/verify.rs@c4778669f:L1084-1088;
  row `ms_w1t_verify_card_passphrase` (2) expects exactly that). So step 5 has no output that says "it matches", and the
  addendum's caveat ("an mk1 plate proves the plate matches the wallet") is untrue on these cards too: a plate is
  untied as a record is. mr verify's success wording, which the brief asks this fold to take from mr, is that `only
  filled` line here, which says the opposite of a match. Not decided by the walk; a product choice. Options: (A) step 5
  accepts the `only filled` line and the screen says what it proves (the record's path and, where checked, its
  fingerprint; not its key); (B) step 2's fingerprint check is the proof and steps 4-5 are dropped; (C) the wallet's
  cards key every seat (mr-gui mints with a chain flag so the Pubkeys TLV is written; a W2 and mr-codec change), after
  which a record seat ties and `verify: passed` is the success line; (D) `--seeds` (Q10's first draft) for a seed with
  no passphrase, which a fingerprint confirms. **Ruled (Brian 2026-11-18): a new option (E).** For a record or mk1
  seat the signer route is (1) the holder compares the seat's fingerprint with her Coldcard's main screen (a mismatch
  means the wrong seed or the wrong passphrase), then (2) registers the wallet on the Coldcard as the key-match proof;
  `mr verify --keys` leaves the route; the mk1 caveat goes. Gated on the coordinator's fact-check
  `agent-reports/factcheck-coldcard-registration.md` (registration proves the device's own key at its stated path, in
  full, and nothing about the other seats or which seat is the holder's; Skip Checks off). Written: ST-END-14's four
  steps and ST-END-15's limit (§T15.1, with the fact-check's cites), §T9.5 item 3's fills, row
  `ms_w1t_success_record_seat`, §T19.3 item 10, and the FOLLOWUPS line `w1t-walk-mr-checklist-signer-first`. `mr
  verify --keys` is not kept as a well-formedness check: the success screen shows only after this sitting's wallet
  check read the card and passed (§T10.2).
- **STOP-T6 (ST-W-01b's "this program writes them to no file" after a plates file was written).** STOP-T4's
  ruling sends ST-W-01b when swap is active and a plates file was written, and STOP-T1's ruling sends it when memory is
  not locked; in both cases, whenever the session wrote I3 (a seed's words and ms1 string, base §6), the clause
  "this program writes them to no file" is untrue. Options were: (A) keep it and accept the gap; (B) a third text naming
  the plates file; (C) reword ST-W-01b. Brian asked whether the plates file is encrypted (it was not: plain text, 0600,
  in a tmpfs folder). **Ruled (Brian 2026-11-18): "Encrypt now, use some kdf with many iterations and strong salt and
  allow weak user passwords"; then P8: reuse SeedHammer's payload format; generated BIP-39 words only, 6-12, from this
  computer's random source by default or coin flips, dice (two forms) or Entropia; its own fixed step; shown and
  written down; the KDF count 600,000; STOP-R2-1 (two words typed wrong: the words shown again; going back: the same
  words shown again), STOP-R2-2 (6-12 only), STOP-R2-3 (the plate title on the device path: a device change, as a
  follow-up).** Written: §T5.1's row, §T7.1, §T9.2's `Plates password` row, §T9.3's ST-W-01c (the cases where
  ST-W-01b's clause was untrue: a plates file written), §T12.2-§T12.3's practice values, §T14, ST-PW-01 … ST-PW-11,
  ST-W-01c, ST-PL-01, ST-D-01, ST-D-09 … ST-D-12, §T16's `ms_w1t_plates_*` rows and the changed wait-text rows, §T17,
  §T18 item 19, §T19.6, and FOLLOWUPS `w1t-stop-t6-plates-sealed`, `w6-plates-device-path`, `w6-plates-title-device`.
- **STOP-T7 (ST-CL-02's passphrased-seed route after a Skip).** ST-CL-02 said a seed with a passphrase "is checked
  from its holder's signer's key record", and §T19.3 item 6 had mr-gui's list carry `mr create`'s `--keys` lines for
  it; on mr-gui's cards, with no Pubkeys TLV, that run ends `only filled` (STOP-T5's finding) and proves no key.
  **Ruled (Brian 2026-11-18): "Same as T5":** after a Skip, a passphrased seed's seat takes STOP-T5's route (the
  fingerprint on the Coldcard's main screen, then the wallet registered on the Coldcard with Skip Checks off); the
  `--keys` run leaves ST-CL-02 and §T19.3 item 6. Written: ST-CL-02, §T19.3 item 6, row `ms_w1t_skip_passphrased`.
- **STOP-T8 (the practice footers of the `Plates password` row).** §T12.5 gives every screen one ST-PF text by
  its kind, with `<case tags>` naming the screen's seed and answer. The row's screens (§T9.2: count, source, a hand
  source's draws, the words, the check, ST-PW-10's screen) are no seed's, and none of the existing texts is true of them:
  ST-PF-21 says nothing is filled in (the count, source and check are); ST-PF-11 ("engrave or keep none of them"; "A
  real holder writes or engraves them now") is a seed's words screen's, while ST-PW-06 asks the holder to keep the paper
  until the session ends; ST-PF-02 and ST-PF-03 name a seed's random bits. The rulings and plates r2 do not word them.
  Options: (A) new ST-PF texts for these screens (their words and `<case tags>` phrase to be ruled); (B) ST-PF-21 on
  them, reworded to cover a filled-in screen; (C) one new text for the whole row. **Ruled (Brian 2026-11-18): (A)**, each
  screen its own ST-PF text in §T12.5's three-part pattern, worded by the fold's author, its `<case tags>` phrase the
  author's (no seed kind phrase unless one is true). Written: ST-PF-22 … ST-PF-27 (count, source, a hand source's
  draws, the words, the check, ST-PW-10's screen), `<case tags>` `plates password` (§T12.5); rows
  `ms_w1t_practice_plates_footers` and the changed `ms_w1t_practice_footer_texts`; §T18 item 19b builds them.

Decided here, not STOPs (technical or by a ruling's words; for the reviewer to check): the library (§T2); the
keys (§T4: Esc for the list, Ctrl-G, Ctrl-Q and Ctrl-C to quit, so that no answer letter is a navigation key); line
mode stays one-way (§T14); renaming to `.replaced-<k>` as R1's "marked replaced" (a hand-back is strict I2, so a
marker inside it would make it unreadable rather than marked); the default closing paths (§T10.3, W2's names); the
`practice` verb, its default folder and the case names and descriptions (§T12); the wider check's two runs, with
a passphrased seed given as a seed and its passphrase (§T10.2; the library-only mr-codec change of §T19.4, I-1); Skip
with no second question (R2: the cost is on the screen, and going back from `End` undoes it: a skip writes no
closing result, so nothing is locked); the success screen's lines and the lock's text (walked: W1T Q10, Q12, Q14).

Decided in the walk fold, not STOPs (for the reviewer to check): line mode keeps the base's hand-back step with no
Enter before the write and no ST-W-09 (its empty line at ST-W-L1 is the Enter; §T9.3, §T14); the found prompt's
keys (W1T Q7's "keys other than Enter/Ctrl-*/PgUp/PgDn ignored", Esc included, §T4); the poll goes on under ST-W-09
(§T10.3); I9 is written before the I8's `.failed` rename, which renames only the inode read and replaces an earlier
`.failed` (§T10.2); ST-W-10 for a failed rename; a failed run's own lines stay above the loud lines (ST-W-08 or
ST-W-11, ST-CL-04, ST-W-07), which come last so the body's bottom rows show them; ST-W-08's form (b) and ST-W-11 for a
fail that names no seat (W1T Q8 gave the seat form only); the after-pass cost renames the I8 too (W1T Q11's "rename
I9 pass and I8"); ST-T-13 drawn over the body (114 characters do not fit the key line); returning to `Wallet check`
after a pass shows the pass and runs nothing; ST-END-14 step (3) and ST-END-15 write the path `m/<path>` (the I8
record has no `m/`); draft 3's "what was proved" heading, file list and four
numbered steps are gone and ST-END-10 is the one Next line (brief item 5).

Decided in fold T6/T7/BYO, not STOPs (for the reviewer to check): a check answer's two tokens in the order asked
(word a, then word b; plates r2 says "equal to words a and b"); entering the `Plates password` row again after the draw
and before ST-PW-09 shows the same words (step 4), since the words never change once drawn (§T7.1; STOP-R2-1's going
back read for the unfinished row); P kept until the KDF has run when the salt draw failed (plates r2 dropped it before
the KDF that its retry needs); rows that need the RNG seam run in process (**seam**, §T16), and binary rows answer the
row with a hand source (the plates answers: coins, so the words and check are known); ST-D-01, ST-D-09 … ST-D-12 as
§T15.1 rewrites (a base text this delta changes is restated there); ST-START-12's addendum sentence's words ("Filling a
seat from a key record is less well tested and is not recommended.", the ruling's words in a definite sentence, placed
after the sentence that says what the sitting cannot do for such a seat); BYO's test rows renamed `ms_w1t_plan_record_seed_*`
(this spec's rows start `ms_w1t_`); ST-END-14 step (3) ("from mr-gui, register") unchanged: under STOP-B1's ruling a
record seat ("Made elsewhere") ships only once mr-gui's step 9 "Register signers" is built, so the text is true at
release (BYO M-1's naming of step 9 is left to the wording walk).

Decided in fold T8/digest, not STOPs (for the reviewer to check): ST-PF-22 … ST-PF-27's words and their `<case tags>`
`plates password` (STOP-T8's ruling leaves both to the author); ST-PF-24 is not ST-PF-03 with new fills (ST-PF-03's
pills fill names coin flips, which the password's pill draw has none of, and an equal text would repeat it);
ST-PF-25's parenthesis (a run whose draws were changed shows words that are not the published ones); ST-PF-26 also on
ST-PW-08 and ST-PW-09 (the check screen's); the id ST-PL-21 (the next free ST-PL id); its place directly after
ST-PL-01 (Titles Q3's "after the plates file is written", and option (b)'s "shown only after the plates file is
written"; ST-PL-01 is that write's line), again after each re-write; its TUI wrap by §T3.3 item 5's rule; §T19.8's
API (`plate_digest` so that mr-sitting builds no R1 of its own); ST-PL-01's printed text unchanged, its note naming W6
(the plates file reaches a machine only through W6 firmware, which must also load it, §T19.6, so the text is true with
W6 and, engraved by hand, without); §T12.2 item 3's ST-PF-10 corrected to ST-PF-11 (ST-PF-10 is the `hot ?` footer).

## T21. What the gate does not cover

`scripts/spec-gate-w1t.sh` checks (its header lists them): every ST id of §T15.1 is defined once and no id is also
withdrawn; every ST id this spec names is defined here or in base §15 (base 4e927cc7-era ids read from Base);
every text of §T15.1 at least 20 characters long occurs once in this spec; no §T15.1 text holds `gloss`, `parentage`,
`SEEDS_YOU_HOLD` or `closing checklist`; §T18's items are numbered 1, 2, … with no gap; every TRACE row name is unique,
starts `ms_w1t_`, has a non-empty expected cell and is not a base row; every `ms_w1t_` name the text names is a row;
§T1 has one line per ruling R1 … R12; every durable cite resolves; §T12.3's four vectors recompute; §T12.6's case
block satisfies §T12.7's coverage rule (51 tags) and its grammar rules (`mismatch yes` only with `passphrase yes`;
`check` exactly with `passphrase`); STOP ids are unique; §T3.3's body rows agree with rows `ms_w1t_layout_80x24` and
`ms_w1t_scroll_hint`; every line §T3.3 does not re-wrap fits 52 columns at W = 80 (widths computed from the layout
rules and the base's texts); row `ms_w1t_glossary_overlay`'s first entries follow §T13.3's rule; §T12.6's extra
seeds' letters recompute (checks 12-15, fold r1).

It does not check: that a text reads well or is the right decision (the wording walk); that the layout fits every
text beyond the not-re-wrapped lines of check 13 (rows `ms_w1t_*` at build); that the seat map check (§T10.2 step
3) can be built from the cited `mr_codec` items as stated, or that the card form passes a swapped card (row
`ms_w1t_wide_check_seat_swapped` does not depend on it); that no extra seed's letter clashes in the hotq shape (known
only once the generator finds the child); that a TRACE row's expected output is achievable (the build's RED/GREEN), in
particular that `mr create` mints each practice case's card (§T12.7's build STOP) and that §T19.4's library change
makes the card form end `verify: passed` on mr-gui's cards (rows `ms_w1t_verify_card_passphrase`,
`ms_w1t_wide_check_passphrased`); §T19.4's finding, read from the code, not run; the W2 errata's line numbers beyond resolving them
(W2 at 2fede9e); short labels and fills (under 20 characters) for duplicates; the toolkit manual; that every base
text this delta should change was found (the author's reading of base §3.7, §5, §7, §8, §15, §18); a quit, a
signal or a real terminal resize during a run on the binary (the run-hold seam is not in the binary, so the
in-flight rows are frame rows; a signal mid-run has no row, and its rule rests on §T10.2's worker rule). The walk fold
adds nothing the gate checks beyond its ids, texts and rows: it does not check that a fold text keeps a ruling's
words (W1T Q7, Q8, Q9, Q11b, Q14 are quoted verbatim; the others are worded within the rulings), that STOP-T5's
finding holds on a card mr-gui mints (read in the code and in row `ms_w1t_verify_card_passphrase` (2)'s expected
cell, not run), that the Coldcard behaviour ST-END-14 and ST-END-15 state holds (the coordinator's fact-check, read in
two firmware commits; not run on a device), that `/proc/swaps`'s format is as §T9.3 reads it, or that `rename(2)`'s inode check of §T10.2 sees mr-gui's atomic write as a new inode (W2's item 3). Fold T6/T7/BYO likewise adds only ids, texts and rows the gate checks: it does not check §T19.6's container bytes,
row `ms_w1t_plates_sealed_vectors`'s vectors, §T12.3's plates values (B(`plates`), the words, the check positions, the
coins, rolls and digits) or ST-D-01's and ST-D-09's `<about>` and `<m>` lists (each recomputed by the fold's author
with an independent Python script, and the vectors by plates r2 with me, Python and seedhammer's Go; not by the gate);
that a SeedHammer opens the file on the device (run on the host only); the time a row bounds ("under 50 ms"); or the
line numbers of the `ms_w1t_plan_record_seed_*` rows (read from today's `plan.rs`, which reports a block's or a seat's
line; not run, since the block does not parse yet). Fold T8/digest likewise adds only ids, texts and rows the gate
checks: it does not check ST-PF-22 … ST-PF-27's widths (at most 3 rows at 80 columns with their longest fills,
computed by the fold's author), §T19.8's digest vectors (recomputed by the fold's author; K's also by seedhammer's Go,
Titles probe 6), ST-PL-21's two-line wrap at 52 columns, or that no base test asserts the line after ST-PL-01 (read,
§T17).
