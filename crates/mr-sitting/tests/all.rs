//! The one test binary of `mr-sitting` (the mr-cli pattern): every test
//! file is listed here by `#[path]`.

#[cfg(target_os = "linux")]
mod common;

#[cfg(target_os = "linux")]
#[path = "rootchild.rs"]
mod rootchild;

#[cfg(target_os = "linux")]
#[path = "closing.rs"]
mod closing;
#[cfg(target_os = "linux")]
#[path = "consent.rs"]
mod consent;
#[cfg(target_os = "linux")]
#[path = "device_advice.rs"]
mod device_advice;
#[cfg(target_os = "linux")]
#[path = "eos_p5.rs"]
mod eos_p5;
#[cfg(target_os = "linux")]
#[path = "harness_send.rs"]
mod harness_send;
#[cfg(target_os = "linux")]
#[path = "kit.rs"]
mod kit;
#[cfg(target_os = "linux")]
#[path = "kit_seed.rs"]
mod kit_seed;
#[cfg(target_os = "linux")]
#[path = "moh_pty.rs"]
mod moh_pty;
#[cfg(target_os = "linux")]
#[path = "net.rs"]
mod net;
#[cfg(target_os = "linux")]
#[path = "output_errors.rs"]
mod output_errors;
#[cfg(target_os = "linux")]
#[path = "parity.rs"]
mod parity;
#[cfg(target_os = "linux")]
#[path = "qr3_pty.rs"]
mod qr3_pty;
#[cfg(target_os = "linux")]
#[path = "restore_prompt.rs"]
mod restore_prompt;
#[cfg(target_os = "linux")]
#[path = "sit_brought.rs"]
mod sit_brought;
#[cfg(target_os = "linux")]
#[path = "sit_core.rs"]
mod sit_core;
#[cfg(target_os = "linux")]
#[path = "sit_draws.rs"]
mod sit_draws;
#[cfg(target_os = "linux")]
#[path = "sit_hot.rs"]
mod sit_hot;
#[cfg(target_os = "linux")]
#[path = "sit_roots.rs"]
mod sit_roots;
#[cfg(target_os = "linux")]
#[path = "start.rs"]
mod start;
#[cfg(target_os = "linux")]
#[path = "stdio_contract.rs"]
mod stdio_contract;
#[cfg(target_os = "linux")]
#[path = "tui.rs"]
mod tui;
#[cfg(target_os = "linux")]
#[path = "verify.rs"]
mod verify;
#[cfg(target_os = "linux")]
#[path = "w1t_line.rs"]
mod w1t_line;
#[cfg(target_os = "linux")]
#[path = "w1t_pty.rs"]
mod w1t_pty;
#[cfg(target_os = "linux")]
#[path = "walk.rs"]
mod walk;
