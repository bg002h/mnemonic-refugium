//! `mr procedure [<name>]` (spec §7 `mr procedure`, §5d *Kit notes and
//! pages*; fold J, slice J1, O30 = B): one procedure page by its name, or,
//! with no name, the list of pages, from the text `mr --help` prints after
//! its list of verbs ([`mr_codec::error::procedure_pages`]).

use crate::common::{Failure, Report};
use crate::exit_codes::SUCCESS;
use clap::Args;
use mr_codec::chain_text::{UNKNOWN_PROCEDURE, procedure_list_line};
use mr_codec::error::{page_name, procedure_pages};

/// `mr procedure`'s arguments.
#[derive(Args, Debug)]
pub struct ProcedureArgs {
    /// The page's name, as `mr procedure` lists it; none: the list.
    #[arg(value_name = "name")]
    pub name: Option<String>,
}

/// Prints the page `a.name` names (its title, an empty line, its body), or
/// the list of pages ("\<name\>: \<title\>", one line each); an unknown name is
/// a usage error, exit 64 (errata E105).
pub fn run(a: &ProcedureArgs, r: &mut Report) -> Result<u8, Failure> {
    let pages = procedure_pages();
    let Some(want) = a.name.as_deref() else {
        for (title, _) in &pages {
            r.line(procedure_list_line(&page_name(title), title));
        }
        return Ok(SUCCESS);
    };
    let Some((title, body)) = pages.iter().find(|(t, _)| page_name(t) == want) else {
        return Err(Failure::usage(UNKNOWN_PROCEDURE));
    };
    r.line(*title);
    r.line("");
    for l in body.lines() {
        r.line(l);
    }
    Ok(SUCCESS)
}
