//! Execute legacy tests' own printed advice, preserving argv and quoted values.
//! Existing fixtures keep their original networks; no new seed data lives here.

use crate::fj1_common::shell_words;
use crate::m11_common::{all, code, mr, out};
use std::process::Output;

/// Extract the offered query, fill its deliberate lead placeholder, and run it.
pub fn printed_current(output: &Output, lead: &str, tip: Option<(i64, i64)>) -> Output {
    let text = all(output);
    let command = text
        .split('`')
        .find(|s| s.starts_with("mr current ") && s.contains("--network"))
        .unwrap_or_else(|| panic!("an actual printed current query:\n{text}"));
    let args: Vec<_> = shell_words(command)
        .into_iter()
        .skip(1)
        .map(|w| match w.as_str() {
            "L" | "LEAD" => lead.into(),
            "HEIGHT" => tip.expect("deliberate public height").0.to_string(),
            "TIME" => tip.expect("deliberate public time").1.to_string(),
            "MR1_CARD" => {
                let strings = crate::m13a_common::card_strings(output);
                assert!(
                    !strings.is_empty(),
                    "current query uses this run's minted card"
                );
                strings.join(" ")
            }
            _ => w,
        })
        .collect();
    let result = mr(&args);
    code(&result, 0);
    result
}

/// The descriptor and policy reruns from this admitted spending recipe.
/// Fill the original numbered public seed inputs; retain all other MR argv.
/// Capture stdout directly instead of applying the printed shell redirection.
pub fn printed_members(output: &Output, given_seeds: &str) -> Vec<Output> {
    let text = all(output);
    let segments: Vec<&str> = text.split('`').collect();
    // Each command, with the names its closing "(at its seeds prompt, …)"
    // gives (errata E92): the seeds typed at the prompt, in that order.
    let commands: Vec<(&str, Vec<String>)> = segments
        .iter()
        .enumerate()
        .filter(|(_, s)| s.starts_with("mr member "))
        .map(|(i, s)| {
            let after = segments.get(i + 1).copied().unwrap_or("");
            let names = after
                .strip_prefix(" (at its seeds prompt, ")
                .and_then(|r| r.split_once(')'))
                .map(|(n, _)| n.split(',').map(str::to_owned).collect())
                .unwrap_or_default();
            (*s, names)
        })
        .collect();
    assert_eq!(commands.len(), 2, "both recipe reruns");
    let original: serde_json::Value = serde_json::from_str(&out(output)).unwrap();
    let mut results = Vec::new();
    let mut forms = Vec::new();
    for (command, names) in commands {
        let mut args: Vec<_> = shell_words(command).into_iter().skip(1).collect();
        // `--seeds -`: the seeds its placeholders name, typed at the prompt.
        if let Some(at) = args.iter().position(|w| w == "--seeds") {
            assert_eq!(args[at + 1], "-", "{args:?}");
            let given: Vec<&str> = given_seeds.split(',').collect();
            let typed: Vec<&str> = names
                .iter()
                .map(|n| {
                    let k: usize = n
                        .strip_prefix("GIVEN_SEED_")
                        .expect("a seed placeholder")
                        .parse()
                        .expect("its number");
                    given[k - 1]
                })
                .collect();
            args[at + 1] = typed.join(",");
        }
        if let Some(at) = args.iter().position(|w| w == ">") {
            assert_eq!(&args[at..], [">", "import.json"]);
            args.truncate(at);
        }
        let form = args[args.iter().position(|w| w == "--as").unwrap() + 1].clone();
        forms.push(form.clone());
        let result = mr(&args);
        code(&result, 0);
        if form == "descriptor" {
            let actual: serde_json::Value = serde_json::from_str(&out(&result)).unwrap();
            assert_eq!(actual, original, "printed rerun retains source policy/keys");
        } else {
            assert_eq!(form, "policy");
            assert!(out(&result).contains("policy (for registration"));
        }
        results.push(result);
    }
    assert_eq!(
        forms,
        ["descriptor", "policy"],
        "recipe reruns, in step order"
    );
    results
}
