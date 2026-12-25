//! Show one frame whenever possible, otherwise numbered camera-ready pages. Every code retains a four-module quiet border.
use super::{Event, Key, Port};
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};
use std::fmt::{self, Write};
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Close,
    Quit,
    Print,
    Photo,
    Camera,
    Scan,
    Next,
    Native,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SheetMode {
    Preview,
    CreatorRequired,
    OwnerHeir { printer: bool },
    CreatorVerified,
    Holder,
}

pub(crate) struct Tile<'a> {
    pub(crate) label: String,
    pub(crate) text: &'a str,
}

struct Matrix {
    side: usize,
    modules: Zeroizing<Vec<u8>>,
}

impl Matrix {
    fn new(text: &str) -> Result<Self, String> {
        let max = Version::MAX;
        let mut input = Zeroizing::new(vec![0; max.buffer_len()]);
        let mut output = Zeroizing::new(vec![0; max.buffer_len()]);
        input
            .get_mut(..text.len())
            .ok_or("A recovery record exceeds the QR capacity.")?
            .copy_from_slice(text.as_bytes());
        let q = QrCode::encode_binary(
            &mut input,
            text.len(),
            &mut output,
            QrCodeEcc::Low,
            Version::MIN,
            max,
            None,
            false,
        )
        .map_err(|_| "A recovery record exceeds the QR capacity.")?;
        let side = q.size() as usize;
        let mut modules = Zeroizing::new(vec![0u8; side * side]);
        for y in 0..side {
            for x in 0..side {
                modules[y * side + x] = u8::from(q.get_module(x as i32, y as i32));
            }
        }
        Ok(Self { side, modules })
    }

    fn dark(&self, x: usize, y: usize) -> bool {
        x >= 4
            && y >= 4
            && x < self.side + 4
            && y < self.side + 4
            && self.modules[(y - 4) * self.side + x - 4] != 0
    }
}

trait ModuleSize {
    fn matrix(&self) -> &Matrix;
}
impl ModuleSize for Matrix {
    fn matrix(&self) -> &Matrix {
        self
    }
}
impl ModuleSize for (String, Matrix) {
    fn matrix(&self) -> &Matrix {
        &self.1
    }
}

fn place(width: usize, matrices: &[impl ModuleSize]) -> Option<(Vec<(usize, usize)>, usize)> {
    // Place the largest matrices first so several short seed tiles can share
    // the remaining space. Store positions in original record order.
    let mut order = (0..matrices.len()).collect::<Vec<_>>();
    order.sort_by_key(|&i| std::cmp::Reverse(matrices[i].matrix().side));
    let mut shelves: Vec<(usize, usize, usize)> = Vec::new();
    let mut positions = vec![(0, 0); matrices.len()];
    let mut rows = 0;
    for i in order {
        let side = matrices[i].matrix().side + 8;
        if side > width {
            return None;
        }
        let height = side.div_ceil(2) + 1;
        let shelf = if let Some(n) = shelves
            .iter()
            .position(|&(x, _, h)| x + side <= width && h >= height)
        {
            n
        } else {
            shelves.push((0, rows, height));
            rows += height;
            shelves.len() - 1
        };
        let (x, y, _) = &mut shelves[shelf];
        positions[i] = (*x, *y);
        *x += side + 1;
    }
    Some((positions, rows))
}

/// Reproduce the actual ANSI frame as square modules for the optical tests.
/// Read its cursor coordinates and upper/lower blocks, including the white
/// quiet zone, rather than generating another set of QR code matrices.
#[cfg(test)]
pub(crate) fn fixture_frame(tiles: &[Tile<'_>]) -> image::GrayImage {
    let matrices = tiles
        .iter()
        .map(|t| Matrix::new(t.text).unwrap())
        .collect::<Vec<_>>();
    let w = 320;
    let h = place(w, &matrices).unwrap().1 + 3;
    let frame = qr_frame(
        "Creator recovery sheet",
        tiles,
        &matrices,
        w,
        h,
        "Enter continue",
    );
    let scale: usize = 4;
    let mut img = image::GrayImage::from_pixel(
        (w * scale) as u32,
        (h * 2 * scale) as u32,
        image::Luma([255]),
    );
    let mut pos = 0;
    for escape in frame.split("\x1b[").skip(1) {
        let cursor = escape
            .split_once('H')
            .and_then(|(v, _)| v.split_once(';'))
            .and_then(|(y, x)| Some((y.parse::<usize>().ok()?, x.parse::<usize>().ok()?)));
        if let Some((y, x)) = cursor {
            pos = (y - 1) * w + x - 1;
        }
        if let Some(strip) = escape.strip_prefix("30;107m") {
            let (x, y) = (pos % w, pos / w);
            for (col, c) in strip.chars().enumerate() {
                for (half, dark) in [(0, matches!(c, '█' | '▀')), (1, matches!(c, '█' | '▄'))]
                {
                    if dark {
                        for i in 0..scale {
                            for j in 0..scale {
                                img.put_pixel(
                                    ((x + col) * scale + i) as u32,
                                    ((2 * y + half) * scale + j) as u32,
                                    image::Luma([0]),
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    img
}

fn title_line(f: &mut String, row: usize, text: &str, width: usize) {
    let _ = write!(f, "\x1b[{row};1H");
    for c in text.chars().take(width) {
        f.push(if c.is_control() { ' ' } else { c });
    }
}

fn qr_frame(
    title: &str,
    tiles: &[Tile<'_>],
    matrices: &[impl ModuleSize],
    w: usize,
    h: usize,
    help: &str,
) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity((4 * w + 40) * h + 256));
    out.push_str("\x1b[0m\x1b[2J\x1b[H");
    title_line(&mut out, 1, title, w);
    if let Some((origins, used)) = place(w, matrices).filter(|(_, used)| used + 3 <= h) {
        for ((tile, m), (x, y)) in tiles.iter().zip(matrices).zip(origins) {
            let m = m.matrix();
            let side = m.side + 8;
            let _ = write!(out, "\x1b[{};{}H", y + 2, x + 1);
            for c in tile.label.chars().take(side) {
                out.push(if c.is_control() { ' ' } else { c });
            }
            for r in 0..side.div_ceil(2) {
                let _ = write!(out, "\x1b[{};{}H\x1b[30;107m", y + r + 3, x + 1);
                for col in 0..side {
                    out.push(match (m.dark(col, r * 2), m.dark(col, r * 2 + 1)) {
                        (true, true) => '█',
                        (true, false) => '▀',
                        (false, true) => '▄',
                        _ => ' ',
                    });
                }
                out.push_str("\x1b[0m");
            }
        }
        title_line(
            &mut out,
            used + 2,
            &format!("All {} QR codes are in this frame.", tiles.len()),
            w,
        );
    } else {
        let width = w.max(
            matrices
                .iter()
                .map(|m| m.matrix().side + 8)
                .max()
                .unwrap_or(1),
        );
        // Zooming a terminal grows both dimensions. Suggest a frame with
        // approximately this window's proportions instead of a very tall
        // single column of QR codes.
        let best = (width..=1024).step_by(4).find_map(|cols| {
            let (_, rows) = place(cols, matrices)?;
            let rows = rows + 3;
            (rows <= 512 && rows * w <= cols * h).then_some((cols, rows))
        });
        title_line(
            &mut out,
            2,
            if help.contains("P ") {
                "P: view/print the entire sheet on one page."
            } else {
                "Enlarge the terminal or use T for text."
            },
            w,
        );
        title_line(
            &mut out,
            3,
            &best.map_or_else(
                || "Use the one-page layout for this many records.".into(),
                |(cols, rows)| {
                    format!("Zoom out to at least {cols} columns by {rows} rows for one QR frame.")
                },
            ),
            w,
        );
    }
    title_line(&mut out, h, help, w);
    out
}

fn text_frame(
    title: &str,
    tiles: &[Tile<'_>],
    w: usize,
    h: usize,
    help: &str,
) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity((w + 30) * h + 256));
    out.push_str("\x1b[0m\x1b[2J\x1b[H");
    title_line(&mut out, 1, title, w);
    let count: usize = tiles
        .iter()
        .map(|t| 1 + t.text.lines().map(|l| l.len().div_ceil(w)).sum::<usize>())
        .sum();
    if count + 2 <= h {
        let mut y = 2;
        for t in tiles {
            title_line(&mut out, y, &t.label, w);
            y += 1;
            for l in t.text.lines() {
                for ch in l.as_bytes().chunks(w) {
                    title_line(
                        &mut out,
                        y,
                        std::str::from_utf8(ch).expect("ASCII records"),
                        w,
                    );
                    y += 1;
                }
            }
        }
    } else {
        title_line(
            &mut out,
            2,
            &format!(
                "All text needs {} rows at this width. Zoom out or press P.",
                count + 2
            ),
            w,
        );
    }
    title_line(&mut out, h, help, w);
    out
}

pub(super) fn view<P: Port>(
    port: &mut P,
    title: &str,
    tiles: &[Tile<'_>],
    mode: SheetMode,
    holders: bool,
) -> Option<Action> {
    let mut text = false;
    let mut help = String::new();
    let print = !matches!(mode, SheetMode::OwnerHeir { printer: false });
    let required = matches!(
        mode,
        SheetMode::CreatorRequired | SheetMode::OwnerHeir { .. }
    );
    let creator = matches!(
        mode,
        SheetMode::CreatorRequired | SheetMode::CreatorVerified
    );
    let verify = mode != SheetMode::Preview;
    if creator {
        help.push_str("N native/full | ");
    }
    if verify {
        help.push_str("S scan codes | F photo | C camera | ");
    }
    if print {
        help.push_str("P print | ");
    }
    help.push_str(if required {
        "T text | Enter verify backup"
    } else {
        "T text | Enter done"
    });
    if holders {
        help.push_str(" | H next kit");
    }
    let mut page = 0;
    let mut previous = None;
    let mut prepared = Vec::new();
    let mut pages = Vec::new();
    loop {
        let size = port.size();
        let w = usize::from(size.0).clamp(1, 1024);
        let h = usize::from(size.1).clamp(1, 512);
        if previous != Some(size) {
            previous = Some(size);
            prepared.clear();
            pages.clear();
            page = 0;
            let fits = |m: &Matrix| m.side + 8 <= w && (m.side + 8).div_ceil(2) + 4 <= h;
            for tile in tiles {
                let Ok(matrix) = Matrix::new(tile.text) else {
                    prepared.clear();
                    break;
                };
                if fits(&matrix) {
                    prepared.push((tile.label.clone(), matrix));
                } else {
                    let hash = crate::session::sha256_hex(tile.text.as_bytes());
                    let Some(len) = [512, 384, 320, 256, 192, 128, 96, 64, 32, 16, 8, 4]
                        .into_iter()
                        .find(|&n| {
                            tile.text
                                .as_bytes()
                                .chunks(n)
                                .enumerate()
                                .all(|(i, bytes)| {
                                    let sample = crate::sheet::fragments::slice(
                                        &hash[..16],
                                        tile.text.len(),
                                        i * n,
                                        bytes,
                                    );
                                    Matrix::new(&sample).is_ok_and(|m| fits(&m))
                                })
                        })
                    else {
                        prepared.clear();
                        break;
                    };
                    for (i, part) in tile.text.as_bytes().chunks(len).enumerate() {
                        let chunk = crate::sheet::fragments::slice(
                            &hash[..16],
                            tile.text.len(),
                            i * len,
                            part,
                        );
                        let matrix = Matrix::new(&chunk).expect("fragment fits a QR");
                        prepared.push((
                            format!(
                                "{} {}/{} {}",
                                tile.label,
                                i + 1,
                                tile.text.len().div_ceil(len),
                                &hash[..16]
                            ),
                            matrix,
                        ));
                    }
                }
            }
            let mut start = 0;
            while start < prepared.len() {
                let mut end = start + 1;
                while end < prepared.len()
                    && place(w, &prepared[start..=end]).is_some_and(|(_, used)| used + 3 <= h)
                {
                    end += 1
                }
                pages.push(start..end);
                start = end;
            }
        }
        let frame = if text {
            text_frame(title, tiles, w, h, &help)
        } else if let Some(range) = pages.get(page) {
            let cells = &prepared[range.clone()];
            let labels: Vec<_> = cells
                .iter()
                .map(|(label, _)| Tile {
                    label: label.clone(),
                    text: "",
                })
                .collect();
            let heading = if pages.len() == 1 {
                title.to_owned()
            } else {
                format!("Page {}/{} | {title}", page + 1, pages.len())
            };
            let keys = if pages.len() == 1 {
                help.clone()
            } else {
                format!("[ previous | ] next | {help}")
            };
            let mut frame = qr_frame(&heading, &labels, cells, w, h, &keys);
            if pages.len() > 1 {
                let (_, used) = place(w, cells).expect("page fits");
                let _ = write!(frame, "\x1b[{};1H\x1b[2K", used + 2);
                title_line(
                    &mut frame,
                    used + 2,
                    &format!("Capture all {} pages. Repeated scans are OK.", pages.len()),
                    w,
                );
            }
            frame
        } else {
            Zeroizing::new(
                "\x1b[2J\x1b[HEnlarge the terminal or reduce the font to display a scannable QR."
                    .into(),
            )
        };
        port.write(&frame);
        let action = loop {
            match port.event() {
                Event::Eof => {
                    port.write(&Zeroizing::new("\x1b[0m\x1b[2J\x1b[H".into()));
                    return None;
                }
                Event::Key(Key::CtrlC | Key::CtrlQ) => break Some(Action::Quit),
                Event::Tick if port.size() != size => break None,
                Event::Key(Key::Byte(b']') | Key::Right | Key::PgDn) if page + 1 < pages.len() => {
                    page += 1;
                    break None;
                }
                Event::Key(Key::Byte(b'[') | Key::Left | Key::PgUp) if page > 0 => {
                    page -= 1;
                    break None;
                }
                Event::Key(Key::Enter) if required => {
                    break Some(Action::Scan);
                }
                Event::Key(Key::Esc | Key::Enter) => break Some(Action::Close),
                Event::Key(Key::Byte(b't' | b'T')) => {
                    text = !text;
                    break None;
                }
                Event::Key(Key::Byte(b'p' | b'P')) if print => break Some(Action::Print),
                Event::Key(Key::Byte(b'n' | b'N')) if creator => break Some(Action::Native),
                Event::Key(Key::Byte(b'f' | b'F')) if verify => break Some(Action::Photo),
                Event::Key(Key::Byte(b's' | b'S')) if verify => break Some(Action::Scan),
                Event::Key(Key::Byte(b'c' | b'C')) if verify => break Some(Action::Camera),
                Event::Key(Key::Byte(b'h' | b'H')) if holders => break Some(Action::Next),
                _ => {}
            }
        };
        if action.is_some() {
            port.write(&Zeroizing::new("\x1b[0m\x1b[2J\x1b[H".into()));
            return action;
        }
    }
}

fn escape(out: &mut impl Write, text: &str) -> fmt::Result {
    for c in text.chars() {
        match c {
            '&' => out.write_str("&amp;")?,
            '<' => out.write_str("&lt;")?,
            '>' => out.write_str("&gt;")?,
            _ => out.write_char(c)?,
        }
    }
    Ok(())
}

// A single SVG scales as one unit to the chosen paper. Unlike a paginated
// series, a browser cannot split a holder or QR across two physical pages.
fn document(out: &mut impl Write, title: &str, tiles: &[Tile<'_>], ms: &[Matrix]) -> fmt::Result {
    // Fit the actual symbol sizes to landscape paper. Labels and quiet borders
    // travel with their symbol; long metadata strings don't set row heights.
    let largest = ms.iter().map(|m| m.side + 8).max().unwrap_or(1);
    let area: usize = ms.iter().map(|m| (m.side + 10) * (m.side + 14)).sum();
    let upper = largest + 2 * (area as f64).sqrt().ceil() as usize;
    let (width, height, origins) = (largest..=upper)
        .step_by(2)
        .filter_map(|width| {
            let (points, _) = place(width, ms)?;
            // Leave room for a printed caption above each four-module quiet zone.
            let mut shelves = points.iter().map(|(_, y)| *y).collect::<Vec<_>>();
            shelves.sort_unstable();
            shelves.dedup();
            let points = points
                .into_iter()
                .map(|(x, y)| {
                    (
                        x,
                        2 * y + 4 * shelves.binary_search(&y).expect("placed shelf"),
                    )
                })
                .collect::<Vec<_>>();
            let height = points
                .iter()
                .zip(ms)
                .map(|((_, y), m)| 13 + y + m.side + 8)
                .max()?;
            Some((width, height, points))
        })
        .min_by_key(|(w, h, _)| std::cmp::max(2 * w, 3 * h))
        .expect("nonempty sheet");
    write!(
        out,
        "<!doctype html><meta charset='utf-8'><title>Private recovery sheet</title><style>@page{{size:landscape;margin:8mm}}body{{margin:0}}body>svg{{display:block;width:100%;height:96vh}}@media print{{details{{display:none}}body>svg{{position:fixed;inset:0;height:100%}}}}</style><svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {width} {height}'><rect width='100%' height='100%' fill='white'/><g fill='black' font-family='monospace'><text x='1' y='5' font-size='3'>"
    )?;
    escape(out, title)?;
    out.write_str("</text>")?;
    for (i, (t, m)) in tiles.iter().zip(ms).enumerate() {
        let (x, row) = origins[i];
        let y = 8 + row;
        write!(
            out,
            "<g transform='translate({x},{y})'><clipPath id='label{i}'><rect width='{}' height='4'/></clipPath><text clip-path='url(#label{i})' y='3' font-size='2.6'>",
            m.side + 8
        )?;
        escape(out, &t.label)?;
        out.write_str("</text><path transform='translate(0,5)' shape-rendering='crispEdges' d='")?;
        for row in 0..m.side {
            let mut col = 0;
            while col < m.side {
                if m.modules[row * m.side + col] == 0 {
                    col += 1;
                    continue;
                }
                let left = col;
                while col < m.side && m.modules[row * m.side + col] != 0 {
                    col += 1;
                }
                let len = col - left;
                write!(out, "M{} {}h{len}v1h-{len}z", left + 4, row + 4)?;
            }
        }
        out.write_str("'/>")?;
        out.write_str("</g>")?;
    }
    out.write_str("</g></svg><details><summary>Record text</summary><pre>")?;
    for t in tiles {
        escape(out, &t.label)?;
        out.write_char('\n')?;
        escape(out, t.text)?;
        out.write_char('\n')?;
    }
    out.write_str("</pre></details>")
}

pub(crate) fn html(title: &str, tiles: &[Tile<'_>]) -> Result<Zeroizing<String>, String> {
    if tiles.is_empty() {
        return Err("An empty recovery sheet cannot be printed.".into());
    }
    let ms = tiles
        .iter()
        .map(|t| Matrix::new(t.text))
        .collect::<Result<Vec<_>, _>>()?;
    // Size first, so a growing String never leaves unzeroed seed or QR data in
    // abandoned allocator buffers.
    struct Size(usize);
    impl Write for Size {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            self.0 += s.len();
            Ok(())
        }
    }
    let mut size = Size(0);
    document(&mut size, title, tiles, &ms).expect("infallible count");
    let mut page = Zeroizing::new(String::with_capacity(size.0));
    document(&mut *page, title, tiles, &ms).expect("String write");
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_ms1_and_manifest_survive_the_ansi_frame() {
        let records = [0, 42].map(|v| mr_codec::root::entropy_plate_string(&[v; 32]).unwrap());
        let contents = "x".repeat(469);
        let digest = crate::session::sha256_hex(contents.as_bytes());
        let meta = format!("refugium-sheet-v1 {digest} 1/1\n{contents}");
        let tiles = [
            Tile {
                label: "creator".into(),
                text: &records[0],
            },
            Tile {
                label: "holder".into(),
                text: &records[1],
            },
            Tile {
                label: "wallet".into(),
                text: &meta,
            },
        ];
        let decoded = crate::sheet::decode(fixture_frame(&tiles)).unwrap();
        assert_eq!(decoded.symbols, 3);
        assert_eq!(decoded.creator_manifest().unwrap().as_str(), contents);
        let bindings = records
            .iter()
            .map(|s| crate::session::sha256_hex(s.as_bytes()))
            .collect::<Vec<_>>();
        assert_eq!(
            decoded.bind_seeds(&bindings).unwrap(),
            vec![&[0; 32][..], &[42; 32][..]]
        );
    }

    #[test]
    fn small_screen_never_displays_a_partial_sheet() {
        let records = ["r".repeat(512), "x".repeat(33)];
        let tiles = records
            .iter()
            .map(|text| Tile {
                label: "Record".into(),
                text,
            })
            .collect::<Vec<_>>();
        let ms = tiles
            .iter()
            .map(|t| Matrix::new(t.text).unwrap())
            .collect::<Vec<_>>();
        let narrow = qr_frame("Creator", &tiles, &ms, 80, 24, "P view/print one page");
        assert!(narrow.contains("P: view/print"));
        assert!(!narrow.contains("30;107m"));
        assert!(!narrow.contains("are in this frame"));
        let large = qr_frame("Creator", &tiles, &ms, 200, 80, "P view/print one page");
        assert!(large.contains("All 2 QR codes are in this frame."));
        let text = text_frame("Creator", &tiles, 110, 50, "");
        assert!(text.contains(&"r".repeat(110)));
    }

    #[test]
    fn single_print_page_preserves_text_and_qr_for_each_record() {
        let record = mr_codec::root::entropy_plate_string(&[42; 16]).unwrap();
        let sheet = html(
            "Creator <&>",
            &[
                Tile {
                    label: "root 1".into(),
                    text: &record,
                },
                Tile {
                    label: "data 1/1".into(),
                    text: "metadata & data",
                },
            ],
        )
        .unwrap();
        assert_eq!(sheet.matches("<svg ").count(), 1);
        assert_eq!(sheet.matches("<path ").count(), 2);
        assert!(sheet.contains(&record));
        assert!(sheet.contains("metadata &amp; data"));
        assert!(sheet.contains("Creator &lt;&amp;&gt;"));
    }

    struct Cap(Vec<String>);
    impl Port for Cap {
        fn size(&mut self) -> (u16, u16) {
            (100, 40)
        }
        fn write(&mut self, f: &Zeroizing<String>) {
            self.0.push(f.to_string());
        }
        fn event(&mut self) -> Event {
            Event::Eof
        }
    }

    #[test]
    fn ms_qr_label_control_inert() {
        let mut cap = Cap(Vec::new());
        let tiles = [Tile {
            label: "dave\x1b[2JPWNED".into(),
            text: "HELLO",
        }];
        let _ = view(&mut cap, "title", &tiles, SheetMode::Preview, false);
        assert!(!cap.0[0].contains("\x1b[2JPWNED"), "{:?}", cap.0[0]);
        assert!(
            cap.0[0].contains("\x1b[2;1Hdave [2JPWNED"),
            "{:?}",
            cap.0[0]
        );
    }
}
