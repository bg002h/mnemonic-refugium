//! Reopen a single creator photo without the original plan, hand-back or session.
use crate::net::Ui;
use crate::{hardening, net, sheet, start};
use mr_codec::{
    Network,
    app::root::EMPTY_LINE,
    seeds::{Seed, SeedLanguage},
};
use serde_json::Value;
use std::{
    io::{IsTerminal, Write},
    path::Path,
};
use zeroize::Zeroizing;

const INVALID: &str =
    "The photo does not contain a complete creator recovery sheet for this network.";

pub(crate) fn public_kit(manifest: &Value, network: Network) -> Result<String, String> {
    if !matches!(
        manifest["scope"].as_str(),
        Some("creator" | "creator-with-external")
    ) || manifest["network"] != network.to_string()
    {
        return Err(INVALID.into());
    }
    let records: Vec<String> =
        serde_json::from_value(manifest["public_records"].clone()).map_err(|_| INVALID)?;
    let cards: Vec<_> = records
        .iter()
        .filter(|s| s.starts_with("mr1"))
        .cloned()
        .collect();
    let keys: Vec<_> = records
        .iter()
        .filter(|s| s.starts_with('@'))
        .cloned()
        .collect();
    if crate::session::wallet_sheet::wallet_records(network, &cards, &keys)? != records {
        return Err("The card, complete seat records, digest and seat checks must agree.".into());
    }
    encode_public(&records, network)
}

fn encode_public(records: &[String], network: Network) -> Result<String, String> {
    let cards = records
        .iter()
        .filter(|s| s.starts_with("mr1"))
        .cloned()
        .collect();
    let keys = records
        .iter()
        .filter(|s| s.starts_with('@'))
        .cloned()
        .collect();
    // The existing desktop importer accepts bound mk1 strings for each seat.
    // A restore's own reading makes untied ones: they vouch for no wallet.
    let plates = mr_codec::api::record_plates(cards, keys, network, mr_codec::api::PlateUse::Read)
        .map_err(|_| INVALID)?;
    let mut text = String::from("# Refugium public kit v1\n# Creator recovery sheet\n");
    for r in records.iter().filter(|s| !s.starts_with('@')) {
        text.push_str(r);
        text.push('\n');
    }
    for plate in plates {
        let (binding, parts) = plate.split_once('=').ok_or(INVALID)?;
        for value in parts.split_whitespace() {
            text.push_str(&format!("{binding}={value}\n"));
        }
    }
    Ok(text)
}

fn save_public(path: &Path, public: &str) -> std::io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(public.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path)?;
    Ok(())
}

fn secret_gate(ui: &mut dyn Ui, checked: &mut start::Checked, network: &str) -> Result<(), String> {
    if let Some(names) = checked
        .retest
        .as_mut()
        .and_then(|rule| rule.check(&net::netnames(Path::new("/"))))
    {
        net::fire(network, &names, ui).map_err(|_| net::NET_STOPPED.to_owned())?;
    }
    if hardening::valve_gate(ui) != hardening::Consent::Given {
        return Err("Stopped before reading or displaying recovery material.".into());
    }
    Ok(())
}

/// The typed `pass` as a reading verb takes it (errata E196); an answer of only
/// spaces sets `refused`, and the run ends with exit 8.
fn passphrase_as_read(
    ui: &mut dyn Ui,
    pass: Zeroizing<String>,
    exact: bool,
    refused: &mut bool,
) -> Result<Zeroizing<String>, String> {
    if exact {
        return Ok(pass);
    }
    let (pass, note) =
        mr_cli::passphrase::read_with_note("the prompt", EMPTY_LINE, pass, &mut false).map_err(
            |f| {
                *refused = true;
                format!("mr-sitting: {}", f.message)
            },
        )?;
    if let Some(note) = note {
        ui.say(&note);
    }
    Ok(pass)
}

pub(super) fn run(
    path: Option<&Path>,
    network: Network,
    out: Option<&Path>,
    show: bool,
    holder: bool,
    exact: bool,
) -> u8 {
    use mr_cli::exit_codes::{INVALID as BAD, IO, REFUSED};
    let terminal = std::io::stdin().is_terminal() && std::io::stderr().is_terminal();
    if (show || path.is_none()) && !terminal {
        eprintln!("Scanning codes or displaying seeds requires a local interactive terminal.");
        return REFUSED;
    }
    // E-OS-1.5: the signal set is installed before step 4 (E-SIT-70).
    crate::wipe::install_signals_bare();
    let mut preflight = net::HostPrompts::new(terminal);
    let network_name = network.to_string();
    let mut checked = match start::host_checks_code(&network_name, &mut preflight) {
        Ok(state) => state,
        Err(code) => {
            if crate::wipe::stop_requested() && !crate::hardening::q7_stopped() {
                return crate::wipe::stop_code();
            }
            eprintln!("{}", start::refused_text());
            return code;
        }
    };
    let mut ui = net::LineUi;
    let mut read = || -> Result<String, (u8, String)> {
        let frame = if let Some(path) = path {
            let input = sheet::photo(path).map_err(|e| {
                // Default mode, the probe refused: ST-HARD-11, exit 32 (E-SIT-71).
                if e == sheet::PROBE_REFUSED {
                    (IO, crate::valve::st_hard_11_now(true))
                } else {
                    (IO, e.to_owned())
                }
            })?;
            input
                .read_after(|| secret_gate(&mut ui, &mut checked, &network_name))
                .map_err(|e| (REFUSED, e))?
                .map_err(|e| (BAD, e.to_owned()))?
        } else {
            secret_gate(&mut ui, &mut checked, &network_name).map_err(|e| (REFUSED, e))?;
            let mut screen = crate::tui::Tui::start(true);
            screen
                .scan_batch(if holder {
                    net::ScanScope::Holder
                } else {
                    net::ScanScope::Creator
                })
                .flatten()
                .ok_or_else(|| (mr_cli::exit_codes::STOPPED, "Scan cancelled.".to_owned()))?
        };
        secret_gate(&mut ui, &mut checked, &network_name).map_err(|e| (REFUSED, e))?;
        let frame = frame.resolve_photo();
        let frame = if terminal && path.is_some() && frame.needs_more() {
            let mut screen = crate::tui::Tui::start(true);
            screen
                .complete_scan(
                    if holder {
                        net::ScanScope::Holder
                    } else {
                        net::ScanScope::Creator
                    },
                    &frame,
                )
                .flatten()
                .ok_or_else(|| (mr_cli::exit_codes::STOPPED, "Scan cancelled.".to_owned()))?
        } else {
            frame
        };
        let mut frame = frame;
        while frame.native() && !holder {
            let mut refused = false;
            let recovered = crate::native_restore::recover(&frame, network, |prompt| {
                secret_gate(&mut ui, &mut checked, &network_name)
                    .inspect_err(|_| refused = true)?;
                if !terminal {
                    return Err("Enter the required passphrase or independent seat check in a local terminal.".into());
                }
                let password = matches!(prompt, crate::native_restore::Prompt::Password(_));
                let message = match prompt {
                    crate::native_restore::Prompt::Password(label) => {
                        format!("Passphrase for {label} (hidden; Enter for none):")
                    }
                    crate::native_restore::Prompt::SeatCheck { seat, set } => format!(
                        "Independent seat check for @{seat} of set {set}. Scan the previously confirmed value from the holder or kit notes. If your kit gives none for this seat (kits of a card without fingerprints give none for their own seats), press Enter twice to stop and run `mr export` with the same card, seeds and plates and `--accept-unconfirmed-seeds`:"
                    ),
                };
                ui.say(&message);
                let typed = ui.read_hidden(true).ok_or("Input cancelled.")?;
                if password {
                    passphrase_as_read(&mut ui, typed, exact, &mut refused)
                } else {
                    Ok(typed)
                }
            });
            let result = match recovered {
                Ok(value) => value,
                Err(reason) if refused => return Err((REFUSED, reason)),
                Err(reason) if terminal => {
                    ui.say(&reason);
                    ui.say("Type add to keep these scans and add or edit records. Enter stops recovery.");
                    if ui.ask().is_none_or(|s| s.trim() != "add") {
                        return Err((BAD, reason));
                    }
                    secret_gate(&mut ui, &mut checked, &network_name).map_err(|e| (REFUSED, e))?;
                    frame = crate::tui::Tui::start(true)
                        .complete_scan(net::ScanScope::Creator, &frame)
                        .flatten()
                        .ok_or_else(|| {
                            (mr_cli::exit_codes::STOPPED, "Scan cancelled.".to_owned())
                        })?;
                    continue;
                }
                Err(reason) => return Err((BAD, reason)),
            };
            let public = encode_public(&result.records, network).map_err(|e| (BAD, e))?;
            if let Some(dest) = out {
                save_public(dest, &public)
                    .map_err(|e| (IO, format!("Could not create the public kit: {e}")))?;
            }
            if show {
                let mut screen = crate::tui::Tui::start(true);
                for (i, entropy) in frame.seeds.iter().enumerate() {
                    secret_gate(&mut screen, &mut checked, &network_name)
                        .map_err(|e| (REFUSED, e))?;
                    let record = Zeroizing::new(
                        mr_codec::root::entropy_plate_string(entropy)
                            .map_err(|_| (BAD, INVALID.into()))?,
                    );
                    let words = Seed::from_entropy(SeedLanguage::English, entropy, "")
                        .map_err(|_| (BAD, INVALID.into()))?
                        .words_text();
                    screen
                        .seed_wait(&format!("Scanned MS1 {}", i + 1), &record, &words, entropy)
                        .ok_or_else(|| (REFUSED, "Stopped displaying seeds.".into()))?;
                }
            }
            let status = if result.public_only.is_empty() {
                format!(
                    "Wallet recovered on {network} from native plates. Signing keys for every wallet seat were reproduced."
                )
            } else {
                format!(
                    "Public wallet recovered on {network}. Private signing backups unverified for seats {:?}.",
                    result.public_only
                )
            };
            return Ok(match result.warning {
                Some(w) => format!("{status} {w}"),
                None => status,
            });
        }
        let json = frame.creator_manifest().map_err(|e| (BAD, e.to_owned()))?;
        let manifest: Value = serde_json::from_str(&json).map_err(|_| (BAD, INVALID.to_owned()))?;
        let mut refused = false;
        let password = |slot: &str| {
            secret_gate(&mut ui, &mut checked, &network_name)?;
            if !terminal {
                return Err("Type the seed passphrase in a local interactive terminal.".into());
            }
            ui.say(&format!("Passphrase for {slot} (hidden; Enter for none):"));
            let typed = ui
                .read_hidden(true)
                .ok_or("Could not read a hidden passphrase from the terminal.")?;
            passphrase_as_read(&mut ui, typed, exact, &mut refused)
        };
        let (public, summary) = if holder {
            crate::holder_restore::verify(&manifest, &frame, network, password)
                .map_err(|e| (if refused { REFUSED } else { BAD }, e))?
        } else {
            let public = public_kit(&manifest, network).map_err(|e| (BAD, e))?;
            crate::creator_verify::verify(&manifest, &frame, password)
                .map_err(|e| (if refused { REFUSED } else { BAD }, e))?;
            let summary = if manifest["scope"] == "creator-with-external" {
                format!(
                    "The wallet and all seeds in this sitting matched. External signing seats {} still require their separately held private backups.",
                    manifest["external_seats"]
                )
            } else {
                "Creator recovery sheet verified. Every seed, signing key and wallet record matched.".into()
            };
            (public, summary)
        };
        if let Some(id) = manifest["public_result_sha256"].as_str() {
            if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err((BAD, INVALID.into()));
            }
            ui.say(&format!(
                "Result check recorded on this sheet: {}",
                crate::offline::group(id)
            ));
        }
        if let Some(dest) = out {
            if public.is_empty() {
                return Err((
                    BAD,
                    "This holder kit has no public records to export.".into(),
                ));
            }
            save_public(dest, &public)
                .map_err(|e| (IO, format!("Could not create the public kit: {e}")))?;
        }
        if show {
            let slots = manifest["seeds"]
                .as_array()
                .ok_or_else(|| (BAD, INVALID.into()))?;
            let hashes = slots
                .iter()
                .map(|s| s["ms1_sha256"].as_str().unwrap_or_default().to_owned())
                .collect::<Vec<_>>();
            let seeds = frame.bind_seeds(&hashes).map_err(|e| (BAD, e.to_owned()))?;
            let mut screen = crate::tui::Tui::start(true);
            for (info, entropy) in slots.iter().zip(seeds) {
                secret_gate(&mut screen, &mut checked, &network_name).map_err(|e| (REFUSED, e))?;
                let record = Zeroizing::new(
                    mr_codec::root::entropy_plate_string(entropy)
                        .map_err(|_| (BAD, INVALID.into()))?,
                );
                let words = Seed::from_entropy(SeedLanguage::English, entropy, "")
                    .map_err(|_| (BAD, INVALID.into()))?
                    .words_text();
                screen
                    .seed_wait(
                        info["slot"].as_str().ok_or_else(|| (BAD, INVALID.into()))?,
                        &record,
                        &words,
                        entropy,
                    )
                    .ok_or_else(|| (REFUSED, "Stopped displaying seeds.".into()))?;
            }
        }
        Ok(summary)
    };
    let outcome = read();
    // The run is marked stopping (E-OS-1.3): no result, ST-HARD-11, exit 32.
    if crate::valve::stopping() {
        drop(outcome);
        eprintln!("{}", crate::valve::st_hard_11_now(false));
        return IO;
    }
    // A signal is the stop (E-SIT-70): nothing more prints; the run ends by it.
    if crate::wipe::stop_requested() {
        return crate::wipe::stop_code();
    }
    match outcome {
        Ok(summary) => {
            eprintln!("{summary}");
            0
        }
        Err((code, reason)) => {
            eprintln!("{reason}");
            code
        }
    }
}
