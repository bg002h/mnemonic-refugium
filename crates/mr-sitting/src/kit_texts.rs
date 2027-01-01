//! The texts of `kit-seed` (kits spec 4.9), copied by script from the spec; `ms_kit_seed_texts`
//! compares them with `tests/fixtures/kit-seed-texts.md`.

pub(crate) const KS_01: &str = "Make a second seed plate for a kit. Your wallets are not changed. Whose kit? Type a number or a name:";
pub(crate) const KS_02: &str = "There is no <answer> here. Type a number or a name from the list:";
pub(crate) const KS_03: &str = "<answer> has more than one seed here. Type the number:";
pub(crate) const KS_04: &str = "How do you want the second copy of SEED <L>? Type steel (the SeedHammer cuts it), paper (you write it down), or have (you already have a second copy and want it checked):";
pub(crate) const KS_05: &str = "Steel is not possible on this computer: <why>. Type paper or have, or stop and use the offline stick:";
pub(crate) const KS_06: &str = "Take SEED <L> out of your backup box. Type its words, or its ms1 line, from the plate. Spaces and capitals do not matter. If SEED <L> has no plate of its own and grows from your root plate, type the root plate instead. Then an empty line:";
pub(crate) const KS_07: &str =
    "That does not read as a seed: <reason>. Nothing is wrong yet. Type it again:";
pub(crate) const KS_08: &str = "SEED <L> for <name> matches your wallets. If you entered a root, this is the seed grown from it.";
pub(crate) const KS_09: &str =
    "This is SEED <M>, <other name>, not SEED <L>, <name>. Put it back and take out SEED <L>.";
pub(crate) const KS_10: &str = "This looks like your root plate. If the root has a passphrase, type it now (not shown). If it has none, press Enter:";
pub(crate) const KS_11: &str = "SEED <L> does not match without a passphrase. Type the passphrase <name> uses with this seed (not shown). It is not engraved and not stored. If there is none, press Enter:";
pub(crate) const KS_12: &str = "That passphrase does not match. Capitals matter, and so do spaces inside it. Type it again, or press Enter to give up:";
pub(crate) const KS_13: &str = "This is not shown to be SEED <L>, <name>. If the seed has a passphrase, check that first: without it this plate cannot be checked against your wallets, and no second plate is made. It may be another person's seed, a root plate or your phone wallet's seed. Do not throw the plate away.";
pub(crate) const KS_14: &str = "Put the plate you just typed back in your backup box now. Keep the new copy separate. A root plate and the seed grown from it are different. Type away when it is done:";
pub(crate) const KS_15: &str = "Write these six words on paper. They lock the seed on its way to the SeedHammer. Show them to nobody, and keep the paper until this run ends: <six words>. Then type them back:";
pub(crate) const KS_16: &str = "Those are not the six words. Look at the paper again.";
pub(crate) const KS_17: &str = "Loading replaces a locked seed that is still on the SeedHammer. If a sitting left one there that you have not cut yet, stop here and cut it first. Hold the SeedHammer's BOOTSEL button while you plug it into this computer, and unplug every other board. Press Enter when it is connected, or type paper to write the seed down instead:";
pub(crate) const KS_18: &str = "The SeedHammer is loaded. Unplug it, connect it to its own power, open Sealed Payload and type the six words. It then works for about 80 seconds. Cut SEED <L>: DEVICE. When it is cut, type its ms1 line here, read from the new steel and from no other copy, then an empty line:";
pub(crate) const KS_19: &str = "The copy of SEED <L> you typed matches.";
pub(crate) const KS_20: &str = "Type your second copy of SEED <L>, words or ms1 line, not the one you just put back. This program cannot tell two equal copies apart. Then an empty line:";
pub(crate) const KS_21: &str = "The new copy is not right: <reason>. Type a to type it again<choices>, or press Ctrl-C to stop:";
pub(crate) const KS_22: &str = "The check file could not be written to <path>: <why>. Press Enter to try again, or type another path that does not exist yet, with its folder (./name puts it in the folder this program was started in):";
pub(crate) const KS_23: &str = "The check file is written: <path>. It holds no secret. Write this check code on paper: <code>. Refugium Wallet asks for it.";
pub(crate) const KS_24: &str = "Type the check code from your paper:";
pub(crate) const KS_25: &str = "That is not the code. It is on the screen above.";
pub(crate) const KS_26: &str = "Done. Put the new SEED <L> copy in an envelope marked <NAME>, SECRET, and keep it apart from your backup box until you pack the kit. Take the check file and the code to Refugium Wallet. For the next person, run this command with a new --check file name.";
pub(crate) const KS_27: &str = "If the SeedHammer cut a new SEED <L> plate in this run, that plate still holds readable parts of the seed. Destroy that plate only, never a plate that was not cut in this run: cut through every line. Type destroyed when it is done, or none if nothing was cut:";
pub(crate) const KS_27A: &str = "The plate you typed is SEED <M>, <other name>, so this run did not cut it. It may be the only plate of that seed: do not destroy it. Put it back where it came from. If the SeedHammer also cut a new SEED <L> plate in this run, cut through every line of that one. Type destroyed when it is done, or none if nothing was cut:";
pub(crate) const KS_28: &str = "The SeedHammer was not erased and may still hold SEED <L>, locked with the six words. Destroy the paper with the six words now. Keep the SeedHammer with you until mr-sitting erase-sealed says it is blank. If somebody could have both the SeedHammer and that paper, treat SEED <L> as stolen: in Refugium Wallet open Kits and choose This kit is gone.";
pub(crate) const KS_28A: &str = "The SeedHammer was not erased and may still hold the locked seed of an earlier run. If you still have the paper with its six words, destroy it now. Keep the SeedHammer with you until mr-sitting erase-sealed says it is blank. If somebody could have both the SeedHammer and that paper, treat that seed as stolen: in Refugium Wallet open Kits and choose This kit is gone.";
pub(crate) const KS_29: &str = "The SeedHammer is erased. Now destroy the paper with the six words. Type destroyed when it is done:";
pub(crate) const KS_30: &str = "A kit sitting on this computer stopped while the SeedHammer may still have held a locked seed. It must be erased before this run can go on. Plates that were answered matches are good. Cut through every line of any second plate cut in that stopped run and not answered matches. If a later sitting loaded the SeedHammer and you have not cut all of its plates yet, type stop and cut them first. Otherwise connect the SeedHammer with BOOTSEL held and type erase, or type gone if you no longer have it:";
pub(crate) const KS_30A: &str = "This computer cannot erase it now: <why>. Type stop and start again once that is put right, or use the offline stick.";
pub(crate) const KS_31: &str = "Is the SeedHammer lost, or was it already erased with mr-sitting erase-sealed? If it is lost, destroy the old paper with the six words. Go on without erasing? (y/n)";
pub(crate) const KS_32: &str = "This computer cannot remember that the SeedHammer is loaded. If this run stops, run mr-sitting erase-sealed before anything else.";
pub(crate) const KS_33: &str = "Write this down exactly, with the title. Seen by no one, no photo. Press Enter when it is written; this program then clears the screen.";
pub(crate) const KS_34: &str = "Stopped. Nothing was put on the SeedHammer in this run. An earlier load may still be on it. No check file was written. Your wallets and your backup are as they were. If you wrote a new copy on paper in this run and it was not answered matches, destroy that new paper only. Keep every plate and paper you had before this run.";
pub(crate) const KS_35: &str = "Stopped. Your wallets and your backup are as they were, but the SeedHammer may still hold SEED <L>, locked. Connect it with BOOTSEL held and run: mr-sitting erase-sealed. Then destroy the paper with the six words. A new plate that was not answered matches: cut through every line.";
pub(crate) const KS_36: &str = "Stopped. The copy matched, but no check file was written. Keep the matching copy safe. Run this command again and choose have.";
pub(crate) const KS_37: &str =
    "Stopped after the check file was written: <path>. Its code is <code>. The new copy is good.";
pub(crate) const KS_38: &str = "Stopped. The SeedHammer holds nothing and no check file was written. Your wallets and your backup are as they were. Cut through every line of any new plate that was not answered matches, and destroy any new paper copy written in this run. Keep every plate and paper you had before this run.";
pub(crate) const KS_39: &str = "Stopped. The SeedHammer has not read back blank: it may still hold a locked seed from an earlier run. If a later sitting loaded it, cut and check its plates first. Then connect it with BOOTSEL held and run: mr-sitting erase-sealed. No check file was written. Your wallets and your backup are as they were. If you wrote a new copy on paper in this run and it was not answered matches, destroy that new paper only. Keep every plate and paper you had before this run.";
pub(crate) const KS_40: &str = "the kit request <path> cannot be read: <os error>";
pub(crate) const KS_41: &str = "<path> line <n> is not a kit request this program reads: <reason>. Save the request again from Refugium Wallet (Kits, Save the kit request)";
pub(crate) const KS_42: &str = "<path> was written for a different version (line 1 is <line 1>). Use a Refugium Wallet and an offline stick of the same release";
pub(crate) const KS_43: &str = "the check file <path> cannot be used: <it already exists; name a new file, or its folder does not exist>";
pub(crate) const KS_44: &str =
    "Type it back from the paper, its words or its ms1 line, then an empty line:";
pub(crate) const KS_45: &str = "This window may still hold the seed that was typed or shown in it. Write down what you still need from this screen, then close this window.";
pub(crate) const KS_46: &str = "kit-seed shows and reads a seed, so it runs only in a terminal. Start it again there, and redirect neither its input nor its messages";

/// Every text with its id, for the test.
#[cfg(test)]
pub(crate) const ALL: &[(&str, &str)] = &[
    ("KS-01", KS_01),
    ("KS-02", KS_02),
    ("KS-03", KS_03),
    ("KS-04", KS_04),
    ("KS-05", KS_05),
    ("KS-06", KS_06),
    ("KS-07", KS_07),
    ("KS-08", KS_08),
    ("KS-09", KS_09),
    ("KS-10", KS_10),
    ("KS-11", KS_11),
    ("KS-12", KS_12),
    ("KS-13", KS_13),
    ("KS-14", KS_14),
    ("KS-15", KS_15),
    ("KS-16", KS_16),
    ("KS-17", KS_17),
    ("KS-18", KS_18),
    ("KS-19", KS_19),
    ("KS-20", KS_20),
    ("KS-21", KS_21),
    ("KS-22", KS_22),
    ("KS-23", KS_23),
    ("KS-24", KS_24),
    ("KS-25", KS_25),
    ("KS-26", KS_26),
    ("KS-27", KS_27),
    ("KS-27a", KS_27A),
    ("KS-28", KS_28),
    ("KS-28a", KS_28A),
    ("KS-29", KS_29),
    ("KS-30", KS_30),
    ("KS-30a", KS_30A),
    ("KS-31", KS_31),
    ("KS-32", KS_32),
    ("KS-33", KS_33),
    ("KS-34", KS_34),
    ("KS-35", KS_35),
    ("KS-36", KS_36),
    ("KS-37", KS_37),
    ("KS-38", KS_38),
    ("KS-39", KS_39),
    ("KS-40", KS_40),
    ("KS-41", KS_41),
    ("KS-42", KS_42),
    ("KS-43", KS_43),
    ("KS-44", KS_44),
    ("KS-45", KS_45),
    ("KS-46", KS_46),
];

/// KS-21's `<choices>` for steel and for paper (`have` has none).
pub(crate) const CHOICES_STEEL: &str =
    ", e to cut it again, w to load the SeedHammer again, p for paper instead";
pub(crate) const CHOICES_PAPER: &str = ", e to see it again";

/// KS-05's and KS-30a's `<why>`.
pub(crate) const WHY_NO_FOLDER: &str = "no RAM-only folder was found (XDG_RUNTIME_DIR {})";
pub(crate) const WHY_NO_FOLDER_UNSET: &str = "is not set";
pub(crate) const WHY_NO_FOLDER_NOT_RAM: &str = "is not on tmpfs or ramfs";
pub(crate) const WHY_NO_FOLDER_FOREIGN: &str = "holds refugium-sitting, a folder of another user";
pub(crate) const WHY_FOLDER: &str = "the RAM-only folder {path} cannot be made: {e}";
pub(crate) const WHY_PICOTOOL: &str = "picotool cannot be used: {}";
pub(crate) const WHY_RNG: &str = "this computer's random source failed ({})";

/// KS-22's `<why>` for a read-back that differs.
pub(crate) const WHY_READ_BACK: &str = "it read back different bytes";

/// KS-07's `<reason>` and KS-21's `<why>` for a number of words.
pub(crate) const REASON_COUNT: &str = "a seed has 12 or 24 words; this has {}";

/// KS-21's `<reason>` forms.
pub(crate) const REASON_UNREAD: &str = "it does not read as a seed ({})";
pub(crate) const REASON_OTHER: &str = "it is SEED {M}, {other}";
pub(crate) const REASON_NOT: &str = "it is a seed, but not SEED {}";

/// KS-43's two reasons.
pub(crate) const K43_EXISTS: &str = "it already exists; name a new file";
pub(crate) const K43_NO_FOLDER: &str = "its folder does not exist";
