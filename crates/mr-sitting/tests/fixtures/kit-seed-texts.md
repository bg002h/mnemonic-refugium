<!-- Copied by script from the kits spec, section 4.9 (the KS table and its fill forms). -->
| KS-01 | Make a second seed plate for a kit. Your wallets are not changed. Whose kit? Type a number or a name: |
| KS-02 | There is no <answer> here. Type a number or a name from the list: |
| KS-03 | <answer> has more than one seed here. Type the number: |
| KS-04 | How do you want the second copy of SEED <L>? Type steel (the SeedHammer cuts it), paper (you write it down), or have (you already have a second copy and want it checked): |
| KS-05 | Steel is not possible on this computer: <why>. Type paper or have, or stop and use the offline stick: |
| KS-06 | Take SEED <L> out of your backup box. Type its words, or its ms1 line, from the plate. Spaces and capitals do not matter. If SEED <L> has no plate of its own and grows from your root plate, type the root plate instead. Then an empty line: |
| KS-07 | That does not read as a seed: <reason>. Nothing is wrong yet. Type it again: |
| KS-08 | SEED <L> for <name> matches your wallets. If you entered a root, this is the seed grown from it. |
| KS-09 | This is SEED <M>, <other name>, not SEED <L>, <name>. Put it back and take out SEED <L>. |
| KS-10 | This looks like your root plate. If the root has a passphrase, type it now (not shown). If it has none, press Enter: |
| KS-11 | SEED <L> does not match without a passphrase. Type the passphrase <name> uses with this seed (not shown). It is not engraved and not stored. If there is none, press Enter: |
| KS-12 | That passphrase does not match. Capitals matter, and so do spaces inside it. Type it again, or press Enter to give up: |
| KS-13 | This is not shown to be SEED <L>, <name>. If the seed has a passphrase, check that first: without it this plate cannot be checked against your wallets, and no second plate is made. It may be another person's seed, a root plate or your phone wallet's seed. Do not throw the plate away. |
| KS-14 | Put the plate you just typed back in your backup box now. Keep the new copy separate. A root plate and the seed grown from it are different. Type away when it is done: |
| KS-15 | Write these six words on paper. They lock the seed on its way to the SeedHammer. Show them to nobody, and keep the paper until this run ends: <six words>. Then type them back: |
| KS-16 | Those are not the six words. Look at the paper again. |
| KS-17 | Loading replaces a locked seed that is still on the SeedHammer. If a sitting left one there that you have not cut yet, stop here and cut it first. Hold the SeedHammer's BOOTSEL button while you plug it into this computer, and unplug every other board. Press Enter when it is connected, or type paper to write the seed down instead: |
| KS-18 | The SeedHammer is loaded. Unplug it, connect it to its own power, open Sealed Payload and type the six words. It then works for about 80 seconds. Cut SEED <L>: DEVICE. When it is cut, type its ms1 line here, read from the new steel and from no other copy, then an empty line: |
| KS-19 | The copy of SEED <L> you typed matches. |
| KS-20 | Type your second copy of SEED <L>, words or ms1 line, not the one you just put back. This program cannot tell two equal copies apart. Then an empty line: |
| KS-21 | The new copy is not right: <reason>. Type a to type it again<choices>, or press Ctrl-C to stop: |
| KS-22 | The check file could not be written to <path>: <why>. Press Enter to try again, or type another path that does not exist yet, with its folder (./name puts it in the folder this program was started in): |
| KS-23 | The check file is written: <path>. It holds no secret. Write this check code on paper: <code>. Refugium Wallet asks for it. |
| KS-24 | Type the check code from your paper: |
| KS-25 | That is not the code. It is on the screen above. |
| KS-26 | Done. Put the new SEED <L> copy in an envelope marked <NAME>, SECRET, and keep it apart from your backup box until you pack the kit. Take the check file and the code to Refugium Wallet. For the next person, run this command with a new --check file name. |
| KS-27 | If the SeedHammer cut a new SEED <L> plate in this run, that plate still holds readable parts of the seed. Destroy that plate only, never a plate that was not cut in this run: cut through every line. Type destroyed when it is done, or none if nothing was cut: |
| KS-27a | The plate you typed is SEED <M>, <other name>, so this run did not cut it. It may be the only plate of that seed: do not destroy it. Put it back where it came from. If the SeedHammer also cut a new SEED <L> plate in this run, cut through every line of that one. Type destroyed when it is done, or none if nothing was cut: |
| KS-28 | The SeedHammer was not erased and may still hold SEED <L>, locked with the six words. Destroy the paper with the six words now. Keep the SeedHammer with you until mr-sitting erase-sealed says it is blank. If somebody could have both the SeedHammer and that paper, treat SEED <L> as stolen: in Refugium Wallet open Kits and choose This kit is gone. |
| KS-28a | The SeedHammer was not erased and may still hold the locked seed of an earlier run. If you still have the paper with its six words, destroy it now. Keep the SeedHammer with you until mr-sitting erase-sealed says it is blank. If somebody could have both the SeedHammer and that paper, treat that seed as stolen: in Refugium Wallet open Kits and choose This kit is gone. |
| KS-29 | The SeedHammer is erased. Now destroy the paper with the six words. Type destroyed when it is done: |
| KS-30 | A kit sitting on this computer stopped while the SeedHammer may still have held a locked seed. It must be erased before this run can go on. Plates that were answered matches are good. Cut through every line of any second plate cut in that stopped run and not answered matches. If a later sitting loaded the SeedHammer and you have not cut all of its plates yet, type stop and cut them first. Otherwise connect the SeedHammer with BOOTSEL held and type erase, or type gone if you no longer have it: |
| KS-30a | This computer cannot erase it now: <why>. Type stop and start again once that is put right, or use the offline stick. |
| KS-31 | Is the SeedHammer lost, or was it already erased with mr-sitting erase-sealed? If it is lost, destroy the old paper with the six words. Go on without erasing? (y/n) |
| KS-32 | This computer cannot remember that the SeedHammer is loaded. If this run stops, run mr-sitting erase-sealed before anything else. |
| KS-33 | Write this down exactly, with the title. Seen by no one, no photo. Press Enter when it is written; this program then clears the screen. |
| KS-34 | Stopped. Nothing was put on the SeedHammer in this run. An earlier load may still be on it. No check file was written. Your wallets and your backup are as they were. If you wrote a new copy on paper in this run and it was not answered matches, destroy that new paper only. Keep every plate and paper you had before this run. |
| KS-35 | Stopped. Your wallets and your backup are as they were, but the SeedHammer may still hold SEED <L>, locked. Connect it with BOOTSEL held and run: mr-sitting erase-sealed. Then destroy the paper with the six words. A new plate that was not answered matches: cut through every line. |
| KS-36 | Stopped. The copy matched, but no check file was written. Keep the matching copy safe. Run this command again and choose have. |
| KS-37 | Stopped after the check file was written: <path>. Its code is <code>. The new copy is good. |
| KS-38 | Stopped. The SeedHammer holds nothing and no check file was written. Your wallets and your backup are as they were. Cut through every line of any new plate that was not answered matches, and destroy any new paper copy written in this run. Keep every plate and paper you had before this run. |
| KS-39 | Stopped. The SeedHammer has not read back blank: it may still hold a locked seed from an earlier run. If a later sitting loaded it, cut and check its plates first. Then connect it with BOOTSEL held and run: mr-sitting erase-sealed. No check file was written. Your wallets and your backup are as they were. If you wrote a new copy on paper in this run and it was not answered matches, destroy that new paper only. Keep every plate and paper you had before this run. |
| KS-40 | the kit request <path> cannot be read: <os error> |
| KS-41 | <path> line <n> is not a kit request this program reads: <reason>. Save the request again from Refugium Wallet (Kits, Save the kit request) |
| KS-42 | <path> was written for a different version (line 1 is <line 1>). Use a Refugium Wallet and an offline stick of the same release |
| KS-43 | the check file <path> cannot be used: <it already exists; name a new file, or its folder does not exist> |
| KS-44 | Type it back from the paper, its words or its ms1 line, then an empty line: |
| KS-45 | This window may still hold the seed that was typed or shown in it. Write down what you still need from this screen, then close this window. |
| KS-46 | kit-seed shows and reads a seed, so it runs only in a terminal. Start it again there, and redirect neither its input nor its messages |
`<choices>`: steel `, e to cut it again, w to load the SeedHammer again, p for paper instead`; paper `, e to see it again`; have: nothing.
`<why>` in KS-05, and its first two forms in KS-30a: `no RAM-only folder was found (XDG_RUNTIME_DIR <is not set, is not on tmpfs or ramfs, or holds refugium-sitting, a folder of another user>)`, `the RAM-only folder <path> cannot be made: <os error>`, `picotool cannot be used: <the reason of its own check>`, or `this computer's random source failed (<os error>)`.
`<why>` in KS-22: the system's own text of the failure, or `it read back different bytes`.
`<reason>` in KS-07 and `<why>` in KS-21, the reader's refusal without "type it again" (`plate_reason` in `mr/crates/mr-sitting/src/brought.rs`, but for the number of words): `word <n> is not a word of the BIP-39 English list`, `word <n> is the start of more than one BIP-39 English word: give at least its first 4 letters`, `a seed has 12 or 24 words; this has <n>`, `the words' checksum fails: a word is mistyped, or two are swapped`, `the ms1 string does not read as a seed: a character is mistyped`.
`<reason>` in KS-21: `it does not read as a seed (<why>)`, `it is SEED <M>, <other name>`, `it is a seed, but not SEED <L>`.
