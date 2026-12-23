use crate::app::common::{Failure, Report};
use crate::app::request::{GuardRequest, TipRequest};
use mr_codec::Network;
use mr_codec::eval::{Lead, Tip};
use mr_codec::handout::Consents;
use mr_codec::tip::{self, TipMode};

impl TipRequest {
    /// The tip.
    pub fn tip(&self) -> Tip {
        Tip {
            height: i64::from(self.height),
            time: i64::from(self.time),
        }
    }

    /// Runs the tip check (spec §7) and prints its line: "tip = …; this must
    /// be the current tip" as the first output line, anything else it finds
    /// as warnings. `refuse` false only warns (`export`'s mode; `member
    /// --for-spend` runs no check and prints only the line).
    pub fn check(
        &self,
        network: Network,
        refuse: bool,
        info: &mut Vec<String>,
        r: &mut Report,
    ) -> Result<Tip, Failure> {
        let tip = self.tip();
        let mode = if refuse {
            TipMode::Refuse
        } else {
            TipMode::WarnOnly
        };
        let v = tip::check_tip(network, tip, mode)?;
        let lines = tip::accept_tip_given(v.apply(self.accept_tip)?, self.accept_tip);
        let mut it = lines.into_iter();
        if let Some(first) = it.next() {
            info.push(first);
        }
        for l in it {
            r.warn(l);
        }
        Ok(tip)
    }
}

impl GuardRequest {
    /// The consents.
    pub fn consents(&self) -> Consents {
        Consents {
            open_slot: self.open_slot,
            accept_clamped: self.accept_clamped,
            reorder_slot: self.reorder_slot,
            lockup_slot: self.lockup_slot,
            lockup_no_window: self.lockup_no_window,
            accept_deadline: self.accept_deadline,
            beyond_horizon: self.beyond_horizon,
        }
    }

    /// `--min-lead` as a lead.
    pub fn lead(&self) -> Lead {
        Lead::from_days(self.min_lead)
    }
}
