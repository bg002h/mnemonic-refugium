//! Reference implementation of the Refugium `mr1` card format.
//!
//! Normative source: `design/SPEC_refugium_mr1.md`. Build plan:
//! `design/IMPLEMENTATION_PLAN_mr_v0_1.md`; rule-to-test trace:
//! `design/TRACE_mr_v0_1.md`.

extern crate self as mr_codec;

pub mod api;
#[doc(hidden)]
pub mod app;
pub mod bch;
pub mod bip85;
pub mod card;
pub mod chain;
pub mod chain_text;
pub mod chunked;
pub mod codex32;
pub mod corpus;
pub mod corpus_m10a;
pub mod corpus_m10b;
pub mod corpus_m3;
pub mod corpus_m4;
pub mod corpus_m5;
pub mod corpus_m6;
pub mod corpus_m7;
pub mod corpus_m8;
pub mod corpus_m9;
pub mod cost;
pub mod current;
pub mod describe;
pub mod error;
pub mod eval;
pub mod export;
pub mod guard;
pub mod handout;
pub mod header;
pub mod history;
pub mod hot;
pub mod hotrecord;
pub mod identity;
pub mod kits;
pub mod layout;
pub mod lost;
pub mod lost_text;
pub mod lower;
pub mod network;
pub mod par;
pub mod paths;
mod plan_analysis;
pub mod plates;
pub mod render;
pub mod repair;
pub mod root;
pub mod rows;
pub mod seatcheck;
pub mod seating;
pub mod seatkey;
pub mod seeds;
pub mod shell;
pub mod sitting;
mod spending;
pub mod template;
pub mod ties;
pub mod tip;
pub mod tree;
pub mod unlock;
pub mod upgrade;
pub mod walk;

pub use error::Error;
pub use network::Network;
