//! Render a private camera frame directly to the alternate screen.
use image::GrayImage;
use std::fmt::Write;
use zeroize::Zeroizing;

use super::{Event, Key, Port, Tui};
use crate::net::PreviewAction;

/// Handle queued controls against the image visible while we prepared the
/// replacement. When starting or enlarging a preview, Enter is armed only
/// after the first usable image has been painted.
pub(super) fn present<P: Port>(
    ui: &mut Tui<P>,
    mut previous: Option<GrayImage>,
    next: GrayImage,
    status: &str,
) -> (Option<PreviewAction>, GrayImage) {
    loop {
        let (w, h) = ui.port.size();
        let ready = fits(w, h);
        let rendered = render(&next, status, w, h);
        match pending(ui, &mut previous) {
            Some(PreviewAction::Refresh) => {}
            Some(PreviewAction::Capture) => {
                return (Some(PreviewAction::Capture), previous.unwrap());
            }
            action => return (action, next),
        }
        let painted = ui.port.paint(&rendered);
        // The old full-resolution frame may now be released.
        previous = None;
        loop {
            match ui.port.preview_event() {
                Event::Key(Key::Esc) => return (Some(PreviewAction::Cancel), next),
                Event::Eof => return (None, next),
                Event::Key(Key::Enter) if ready && painted && ui.port.size() == (w, h) => {
                    return (Some(PreviewAction::Capture), next);
                }
                Event::Tick if ready && ui.port.size() == (w, h) => {
                    if painted {
                        return (Some(PreviewAction::Refresh), next);
                    }
                    break;
                }
                Event::Key(Key::CtrlC | Key::CtrlQ) => {
                    if resume_after_quit(ui).is_none() {
                        return (None, next);
                    }
                    break;
                }
                _ if ui.port.size() != (w, h) => break,
                _ => {}
            }
        }
    }
}

pub(super) fn pending<P: Port>(
    ui: &mut Tui<P>,
    previous: &mut Option<GrayImage>,
) -> Option<PreviewAction> {
    loop {
        match ui.port.pending_preview_event() {
            Event::Tick => return Some(PreviewAction::Refresh),
            Event::Key(Key::Enter) if previous.is_some() => {
                let (w, h) = ui.port.size();
                if fits(w, h) {
                    return Some(PreviewAction::Capture);
                }
            }
            Event::Key(Key::Esc) => return Some(PreviewAction::Cancel),
            Event::Eof => return None,
            Event::Key(Key::CtrlC | Key::CtrlQ) => {
                resume_after_quit(ui)?;
                *previous = None;
            }
            _ => {}
        }
    }
}

fn resume_after_quit<P: Port>(ui: &mut Tui<P>) -> Option<()> {
    ui.draw();
    if ui.quit_question()? {
        crate::wipe::typed_stop()
    } else {
        Some(())
    }
}

pub(super) fn fits(cols: u16, rows: u16) -> bool {
    cols >= 32 && rows >= 6
}

pub(super) fn render(image: &GrayImage, status: &str, cols: u16, rows: u16) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::from("\x1b[0m\x1b[2J\x1b[H"));
    if !fits(cols, rows) {
        out.push_str("Enlarge terminal or press Esc");
        return out;
    }
    let width = u32::from(cols - 1);
    let height = u32::from(rows - 3);
    let (iw, ih) = image.dimensions();
    // A terminal cell is roughly twice as tall as it is wide.
    let w = width.min(((2 * u64::from(height) * u64::from(iw) / u64::from(ih)) as u32).max(1));
    let h = height.min(((u64::from(w) * u64::from(ih) / (2 * u64::from(iw))) as u32).max(1));
    out.push_str("Camera  Enter: verify  Esc: back");
    out.push_str("\x1b[2;1H");
    out.extend(
        status
            .chars()
            .filter(|c| !c.is_control())
            .take(width as usize),
    );
    // Average samples per cell so dense printed codes remain visible at a distance.
    let shades = b" .:-=+*#%@";
    for y in 0..h {
        write!(out, "\x1b[{};{}H", 3 + y, 1 + (width - w) / 2).unwrap();
        for x in 0..w {
            let mut sum = 0u32;
            for sy in 0..4u64 {
                for sx in 0..4u64 {
                    let px = ((u64::from(x) * 8 + 2 * sx + 1) * u64::from(iw) / (8 * u64::from(w)))
                        as u32;
                    let py = ((u64::from(y) * 8 + 2 * sy + 1) * u64::from(ih) / (8 * u64::from(h)))
                        as u32;
                    sum += u32::from(image.get_pixel(px, py)[0]);
                }
            }
            out.push(shades[(sum * 9 / (16 * 255)) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Ui;
    use image::Luma;
    use std::collections::VecDeque;

    struct Terminal {
        events: VecDeque<Event>,
        pending: VecDeque<Event>,
        size: (u16, u16),
        enlarge_on_enter: bool,
        last: String,
    }

    impl Port for Terminal {
        fn size(&mut self) -> (u16, u16) {
            self.size
        }
        fn write(&mut self, frame: &Zeroizing<String>) {
            self.last = frame.to_string();
        }
        fn event(&mut self) -> Event {
            let event = self.events.pop_front().unwrap_or(Event::Eof);
            if self.enlarge_on_enter && matches!(event, Event::Key(Key::Enter)) {
                self.size = (80, 24);
            }
            event
        }
        fn pending_preview_event(&mut self) -> Event {
            self.pending.pop_front().unwrap_or(Event::Tick)
        }
    }

    #[test]
    fn queued_capture_uses_displayed_frame_and_escape_clears_it() {
        let terminal = Terminal {
            events: [Event::Tick, Event::Key(Key::Esc)].into(),
            pending: [Event::Key(Key::Enter), Event::Tick, Event::Key(Key::Enter)].into(),
            size: (80, 24),
            enlarge_on_enter: false,
            last: String::new(),
        };
        let mut ui = Tui::with_port(terminal, false);
        let paper = GrayImage::from_pixel(640, 480, Luma([255]));
        let (action, displayed) = present(&mut ui, None, paper, "1 of 2 matched");
        assert_eq!(action, Some(PreviewAction::Refresh));
        assert!(ui.port.last.contains("@@@@@@@@@@"));
        assert!(ui.port.last.contains("1 of 2 matched"));
        let (action, verified) = present(&mut ui, Some(displayed), GrayImage::new(640, 480), "");
        assert_eq!(action, Some(PreviewAction::Capture));
        assert!(verified.as_raw().iter().all(|&p| p == 255));
        let (action, _) = present(&mut ui, None, verified, "");
        assert_eq!(action, Some(PreviewAction::Cancel));
        ui.screen();
        assert!(!ui.port.last.contains("@@@@@@@@@@"));
    }

    #[test]
    fn stalled_camera_accepts_escape_before_first_frame_and_enter_on_displayed_frame() {
        let terminal = Terminal {
            events: VecDeque::new(),
            pending: [
                Event::Key(Key::Enter),
                Event::Key(Key::Esc),
                Event::Key(Key::Enter),
            ]
            .into(),
            size: (80, 24),
            enlarge_on_enter: false,
            last: String::new(),
        };
        let mut ui = Tui::with_port(terminal, false);
        assert_eq!(ui.camera_wait(&mut None), Some(PreviewAction::Cancel));
        let mut shown = Some(GrayImage::new(64, 48));
        assert_eq!(ui.camera_wait(&mut shown), Some(PreviewAction::Capture));
        assert!(shown.is_some());
    }

    #[test]
    fn enlargement_requires_a_new_enter_after_the_first_paint() {
        let terminal = Terminal {
            events: [Event::Key(Key::Enter), Event::Key(Key::Esc)].into(),
            pending: VecDeque::new(),
            size: (20, 5),
            enlarge_on_enter: true,
            last: String::new(),
        };
        let mut ui = Tui::with_port(terminal, false);
        let (action, _) = present(
            &mut ui,
            None,
            GrayImage::from_pixel(64, 48, Luma([255])),
            "",
        );
        assert_eq!(action, Some(PreviewAction::Cancel));
        assert!(ui.port.last.contains("@@@@@@@@@@"));
    }

    /// Triage mrc-3: the real fd-2 writer onto a full non-blocking pipe cannot paint; Enter
    /// must not then verify the frame the holder has not seen.
    #[test]
    fn enter_is_refused_when_the_frame_was_not_painted() {
        struct Fd2Port(Terminal);
        impl Port for Fd2Port {
            fn size(&mut self) -> (u16, u16) {
                self.0.size()
            }
            fn write(&mut self, frame: &Zeroizing<String>) {
                crate::tui::Fd2Writer.write_frame(frame);
            }
            fn paint(&mut self, frame: &Zeroizing<String>) -> bool {
                crate::tui::Fd2Writer.write_frame(frame)
            }
            fn event(&mut self) -> Event {
                self.0.event()
            }
        }
        let mut fds = [0i32; 2];
        // SAFETY: a valid two-int out array; fd 2 is saved and restored below.
        let saved = unsafe {
            assert_eq!(libc::pipe(fds.as_mut_ptr()), 0);
            libc::fcntl(fds[1], libc::F_SETFL, libc::O_NONBLOCK);
            let junk = [b'x'; 4096];
            while libc::write(fds[1], junk.as_ptr().cast(), junk.len()) > 0 {}
            let saved = libc::dup(2);
            libc::dup2(fds[1], 2);
            saved
        };
        let terminal = Terminal {
            events: [Event::Key(Key::Enter), Event::Key(Key::Esc)].into(),
            pending: VecDeque::new(),
            size: (80, 24),
            enlarge_on_enter: false,
            last: String::new(),
        };
        let mut ui = Tui::with_port(Fd2Port(terminal), false);
        let (action, _) = present(
            &mut ui,
            None,
            GrayImage::from_pixel(640, 480, Luma([255])),
            "",
        );
        // SAFETY: restores the saved fd 2.
        unsafe {
            libc::dup2(saved, 2);
            libc::close(saved);
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
        assert_ne!(
            action,
            Some(PreviewAction::Capture),
            "Enter verified an unpainted frame"
        );
    }

    #[test]
    fn rr_enter_arms_after_a_retry_paint() {
        struct Slow(Terminal, u32);
        impl Port for Slow {
            fn size(&mut self) -> (u16, u16) {
                self.0.size()
            }
            fn write(&mut self, f: &Zeroizing<String>) {
                self.0.write(f)
            }
            fn paint(&mut self, f: &Zeroizing<String>) -> bool {
                self.0.write(f);
                self.1 += 1;
                self.1 > 1
            }
            fn event(&mut self) -> Event {
                self.0.event()
            }
        }
        let terminal = Terminal {
            events: [
                Event::Tick,
                Event::Tick,
                Event::Key(Key::Enter),
                Event::Key(Key::Esc),
            ]
            .into(),
            pending: VecDeque::new(),
            size: (80, 24),
            enlarge_on_enter: false,
            last: String::new(),
        };
        let mut ui = Tui::with_port(Slow(terminal, 0), false);
        let (action, _) = present(
            &mut ui,
            None,
            GrayImage::from_pixel(640, 480, Luma([255])),
            "",
        );
        assert_ne!(
            action,
            Some(PreviewAction::Cancel),
            "stuck unarmed after a partial paint"
        );
    }

    fn preview_port(size: (u16, u16), events: Vec<Event>, pending: Vec<Event>) -> Tui<Terminal> {
        Tui::with_port(
            Terminal {
                events: events.into(),
                pending: pending.into(),
                size,
                enlarge_on_enter: false,
                last: String::new(),
            },
            false,
        )
    }

    #[test]
    fn preview_small_screen_ignores_enter_and_tick() {
        let mut ui = preview_port(
            (31, 6),
            vec![Event::Key(Key::Enter), Event::Tick, Event::Key(Key::Esc)],
            vec![Event::Key(Key::Enter)],
        );
        let (action, _) = present(
            &mut ui,
            Some(GrayImage::new(2, 2)),
            GrayImage::new(2, 2),
            "",
        );
        assert_eq!(action, Some(PreviewAction::Cancel));
    }

    #[test]
    fn preview_eof_ends_pending_and_displayed_frames() {
        let mut ui = preview_port((80, 24), vec![Event::Eof], vec![Event::Eof]);
        assert_eq!(pending(&mut ui, &mut None), None);
        assert_eq!(present(&mut ui, None, GrayImage::new(2, 2), "").0, None);
    }

    #[test]
    fn preview_resize_between_usable_sizes_needs_another_enter() {
        let mut ui = preview_port(
            (64, 20),
            vec![Event::Key(Key::Enter), Event::Key(Key::Esc)],
            vec![Event::Tick, Event::Key(Key::Enter)],
        );
        ui.port.enlarge_on_enter = true;
        let old = Some(GrayImage::new(2, 2));
        assert_eq!(
            present(&mut ui, old, GrayImage::new(2, 2), "").0,
            Some(PreviewAction::Cancel)
        );
    }

    #[test]
    fn preview_declining_quit_discards_the_old_image() {
        let mut ui = preview_port(
            (80, 24),
            vec![Event::Key(Key::Byte(b'n'))],
            vec![Event::Key(Key::CtrlC), Event::Key(Key::Enter)],
        );
        let mut old = Some(GrayImage::new(2, 2));
        assert_eq!(pending(&mut ui, &mut old), Some(PreviewAction::Refresh));
        assert!(old.is_none());
    }

    #[test]
    fn preview_status_is_bounded_and_has_no_controls() {
        let status = format!("a\x1b[2J{}", "b".repeat(50));
        let frame = render(&GrayImage::new(2, 2), &status, 32, 6);
        assert!(frame.contains(&format!("a[2J{}", "b".repeat(27))));
        assert!(!frame.contains(&"b".repeat(28)));
        assert!(!frame.contains("a\x1b"));
    }

    #[test]
    fn preview_at_the_minimum_size_and_one_cell_short() {
        let image = GrayImage::new(2, 2);
        for (w, h) in [(31, 6), (32, 5)] {
            assert!(!fits(w, h));
            assert!(render(&image, "test", w, h).contains("Enlarge terminal"));
        }
        assert!(fits(32, 6));
        assert!(render(&image, "test", 32, 6).contains("Enter: verify"));
    }

    #[test]
    fn whole_frame_fits_in_landscape_and_portrait() {
        for (w, h) in [(5, 1), (1, 5)] {
            let image = GrayImage::from_fn(w, h, |x, y| {
                Luma([if x + y == 0 || x + y == w + h - 2 {
                    255
                } else {
                    0
                }])
            });
            let rendered = render(&image, "", 80, 24);
            let picture = rendered.split("2;1H").nth(1).unwrap();
            assert!(picture.matches('@').count() >= 2);
            assert!(picture.contains(' '));
        }
        assert!(render(&GrayImage::new(4, 4), "", 20, 5).contains("Enlarge"));
    }
}
