//! Where a frame's time goes in the window, for devtools ("Bildtid"):
//! the time between presented frames, what the main process spent
//! drawing and showing each, and whether the page was drawn by the GPU
//! or by the CPU.
//!
//! A page can say how many frames a second it gets (its `dt_ms`) and
//! nothing about why; the budget of SPEC-5.3.3 is logical time and the
//! same on every machine. This is the other half: wall-clock time on the
//! machine the window is on, which is what SPEC §13 is about and what
//! had only been measured where there is no GPU.
//!
//! The window hands in a [`Sample`] for every frame it presents
//! (`vy_shell::shell::Shell::presented`); the meter keeps the last
//! [`KEPT`] and turns them into lines of text once in [`REFRESH`]
//! frames. The lines have a pane of their own, whose text changes only
//! then: the panel is drawn again once a second, and not in every frame
//! it measures, as it would be beside a list of ops that changes with
//! every frame of a page that moves (granskning 0025:1).
#![deny(missing_docs)]

pub mod layer_time;

use std::collections::VecDeque;
use std::time::Duration;

/// Frames the meter remembers.
pub const KEPT: usize = 120;
/// Frames between two refreshes of the lines.
pub const REFRESH: usize = 60;
/// A longer time than this between two presents is the page at rest and
/// not a frame's time.
pub const REST: Duration = Duration::from_secs(1);
/// Most characters of a line: what the panel shows of one at its full
/// width (granskning 0025:2).
pub const LINE: usize = 60;

/// What drew the page in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawer {
    /// The GL pipeline: an instance per rectangle, glyph, image and path.
    Gpu,
    /// The CPU path, whose picture was then uploaded: a frame the GL
    /// pipeline does not draw.
    CpuUploaded,
}

/// The page drawn in a frame of the GL path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageDraw {
    /// What drew it.
    pub by: Drawer,
    /// The page canvas in physical pixels.
    pub width: u32,
    /// See `width`.
    pub height: u32,
    /// Bytes handed to the GPU for it.
    pub upload_bytes: usize,
    /// Quads drawn, when the GPU drew it.
    pub instances: usize,
    /// Of them, filled polygons the GPU drew from their edges.
    pub fills: usize,
    /// Of them, paths drawn from coverage the CPU rasterized.
    pub coverage_paths: usize,
    /// CPU time drawing the page, all of it: its text runs resolved,
    /// what the GPU is handed built, and the GL calls issued; or the CPU
    /// path's picture drawn and uploaded.
    pub took: Duration,
    /// Of `took` when the GPU drew it, building what was handed over:
    /// instances, the clip table, the edges of the polygons the shader
    /// fills, and the coverage of the other paths, which the CPU
    /// rasterizes.
    pub build: Duration,
}

/// One presented frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    /// From the end of the last present to the end of this one; `None`
    /// for the first frame and after a rest.
    pub since: Option<Duration>,
    /// Compositing the window and drawing the page where it changed: on
    /// the GL path to the last GL call issued, on the CPU path to the
    /// buffer filled.
    pub draw: Duration,
    /// Showing it: the buffer swap, which waits for the screen where
    /// the driver synchronizes, or handing the buffer to the window
    /// system.
    pub show: Duration,
    /// The page, when the GL path drew it again in this frame.
    pub page: Option<PageDraw>,
}

/// The last frames and the lines that say what they took.
#[derive(Clone, Debug, Default)]
pub struct Meter {
    samples: VecDeque<Sample>,
    lines: Vec<String>,
    /// Samples since the lines were made.
    fresh: usize,
}

/// `d` in milliseconds with one decimal and a decimal comma.
fn ms(d: Duration) -> String {
    let tenths = (d.as_micros() + 50) / 100;
    format!("{},{}", tenths / 10, tenths % 10)
}

/// The middle and the 95th hundredth of `all`, which is not empty.
fn spread<T: Ord + Copy>(mut all: Vec<T>) -> (T, T) {
    all.sort_unstable();
    (all[all.len() / 2], all[(all.len() * 95).div_ceil(100) - 1])
}

/// `n` frames, in words.
fn frames(n: usize) -> String {
    format!("{n} {}", if n == 1 { "bild" } else { "bilder" })
}

/// `text` in lines of at most [`LINE`] characters, broken at spaces, the
/// lines after the first indented; a word longer than a line is cut.
pub fn wrap(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        loop {
            let indent = if out.is_empty() { 0 } else { 2 };
            let used = line.chars().count();
            let gap = usize::from(used > indent);
            if used + gap + word.len() <= LINE {
                if gap == 1 {
                    line.push(' ');
                }
                line.extend(word.iter());
                break;
            }
            if used > indent {
                // The word goes on the next line.
                out.push(core::mem::replace(&mut line, "  ".into()));
                continue;
            }
            // A word no line holds: as much of it as this one does.
            let room = LINE - used;
            line.extend(word.drain(..room));
            out.push(core::mem::replace(&mut line, "  ".into()));
        }
    }
    if !line.trim().is_empty() {
        out.push(line);
    }
    out
}

impl Meter {
    /// Take a presented frame in. True when the lines changed.
    pub fn add(&mut self, sample: Sample) -> bool {
        let sample = Sample {
            since: sample.since.filter(|d| *d <= REST),
            ..sample
        };
        // After a rest the frames before it say nothing about the ones
        // that follow.
        if sample.since.is_none() {
            self.samples.clear();
        }
        if self.samples.len() == KEPT {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
        self.fresh += 1;
        if self.fresh >= REFRESH || self.lines.is_empty() {
            self.fresh = 0;
            self.lines = self.summary();
            return true;
        }
        false
    }

    /// What the frames took, a line each of at most [`LINE`] characters;
    /// empty before the first frame.
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    fn summary(&self) -> Vec<String> {
        let n = self.samples.len();
        let mut out = vec![format!("Bildtid i fönstret, {}", frames(n))];
        let between: Vec<Duration> = self.samples.iter().filter_map(|s| s.since).collect();
        if between.is_empty() {
            out.push("mellan bilder: första bilden efter en vila".into());
        } else {
            let sum: Duration = between.iter().sum();
            let mean = sum / between.len() as u32;
            let rate = (between.len() as f64 / sum.as_secs_f64()).round() as u64;
            let (mid, high) = spread(between);
            out.push(format!(
                "mellan bilder: medel {} ms ({rate} bilder/s)",
                ms(mean)
            ));
            out.push(format!("  P50 {} ms, P95 {} ms", ms(mid), ms(high)));
        }
        let (mid, high) = spread(self.samples.iter().map(|s| s.draw).collect());
        out.push(format!("rita: P50 {} ms, P95 {} ms", ms(mid), ms(high)));
        let (mid, high) = spread(self.samples.iter().map(|s| s.show).collect());
        out.push(format!("visa: P50 {} ms, P95 {} ms", ms(mid), ms(high)));
        let pages: Vec<PageDraw> = self.samples.iter().filter_map(|s| s.page).collect();
        let Some(last) = pages.last() else {
            return out;
        };
        let on_gpu: Vec<PageDraw> = pages
            .iter()
            .copied()
            .filter(|p| p.by == Drawer::Gpu)
            .collect();
        out.push(format!("sidan: {} × {} px", last.width, last.height));
        out.push(format!("  grafikkortet ritade {}", frames(on_gpu.len())));
        out.push(format!(
            "  processorn ritade {}",
            frames(pages.len() - on_gpu.len())
        ));
        let (mid, high) = spread(pages.iter().map(|p| p.took).collect());
        out.push(format!(
            "rita sidan: P50 {} ms, P95 {} ms",
            ms(mid),
            ms(high)
        ));
        // What the CPU builds for the GPU, and how many quads the GPU
        // draws, are said of the frames the GPU drew.
        if !on_gpu.is_empty() {
            let (build, _) = spread(on_gpu.iter().map(|p| p.build).collect());
            out.push(format!(
                "  varav bygga instanser och banor: P50 {} ms",
                ms(build)
            ));
        }
        let (bytes, _) = spread(pages.iter().map(|p| p.upload_bytes).collect());
        out.push(format!(
            "till grafikkortet: {} kB per bild (P50)",
            bytes.div_ceil(1000)
        ));
        if !on_gpu.is_empty() {
            let (instances, _) = spread(on_gpu.iter().map(|p| p.instances).collect());
            out.push(format!("  instanser: {instances} (P50)"));
            // Who works out the edges of the page's paths: the GPU for a
            // polygon it fills itself, the CPU for the rest.
            let (fills, _) = spread(on_gpu.iter().map(|p| p.fills).collect());
            let (coverage, _) = spread(on_gpu.iter().map(|p| p.coverage_paths).collect());
            out.push(format!("  polygoner fyllda av kortet: {fills} (P50)"));
            out.push(format!("  banor räknade av processorn: {coverage} (P50)"));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(since_ms: Option<u64>, draw_us: u64, show_us: u64, page: Option<PageDraw>) -> Sample {
        Sample {
            since: since_ms.map(Duration::from_millis),
            draw: Duration::from_micros(draw_us),
            show: Duration::from_micros(show_us),
            page,
        }
    }

    fn page(by: Drawer, n: u64) -> PageDraw {
        PageDraw {
            by,
            width: 2560,
            height: 1000 + n as u32,
            upload_bytes: 5_400_000 + 1000 * n as usize,
            instances: 1600 + n as usize,
            fills: 1500 + n as usize,
            coverage_paths: 40 + (n % 3) as usize,
            took: Duration::from_micros(12_000 + 10 * n),
            build: Duration::from_micros(9_000 + 10 * n),
        }
    }

    /// The lines say the mean time between frames as a page's own
    /// readout would, the spread of what drawing and showing took, and
    /// who drew the page: three frames in four at 16 ms and one at 32
    /// are 20 ms and 50 frames a second. What went to the GPU and what
    /// was built for it are the middle frame's, the canvas the last
    /// frame's.
    #[test]
    fn the_lines_say_where_the_time_went() {
        let mut m = Meter::default();
        assert!(m.lines().is_empty());
        assert!(
            m.add(sample(None, 900, 100, None)),
            "the first frame makes the lines"
        );
        assert_eq!(
            m.lines(),
            [
                "Bildtid i fönstret, 1 bild",
                "mellan bilder: första bilden efter en vila",
                "rita: P50 0,9 ms, P95 0,9 ms",
                "visa: P50 0,1 ms, P95 0,1 ms",
            ]
        );
        let mut changed = 0;
        for i in 0..REFRESH as u64 {
            let since = if i % 4 == 3 { 32 } else { 16 };
            let by = if i % 10 == 0 {
                Drawer::CpuUploaded
            } else {
                Drawer::Gpu
            };
            let s = sample(Some(since), 12_000 + i * 100, 1_250, Some(page(by, i)));
            changed += u32::from(m.add(s));
        }
        assert_eq!(changed, 1, "the lines are made once in {REFRESH} frames");
        assert_eq!(
            m.lines(),
            [
                "Bildtid i fönstret, 61 bilder",
                "mellan bilder: medel 20,0 ms (50 bilder/s)",
                "  P50 16,0 ms, P95 32,0 ms",
                "rita: P50 14,9 ms, P95 17,6 ms",
                "visa: P50 1,3 ms, P95 1,3 ms",
                "sidan: 2560 × 1059 px",
                "  grafikkortet ritade 54 bilder",
                "  processorn ritade 6 bilder",
                "rita sidan: P50 12,3 ms, P95 12,6 ms",
                "  varav bygga instanser och banor: P50 9,3 ms",
                "till grafikkortet: 5430 kB per bild (P50)",
                "  instanser: 1631 (P50)",
                "  polygoner fyllda av kortet: 1531 (P50)",
                "  banor räknade av processorn: 41 (P50)",
            ]
        );
        assert!(m.lines().iter().all(|l| l.chars().count() <= LINE));
    }

    /// Frames the CPU drew say nothing of instances or of building for
    /// the GPU: the lines leave them out, and say what was uploaded.
    #[test]
    fn frames_the_cpu_drew_have_no_instances() {
        let mut m = Meter::default();
        m.add(sample(None, 900, 100, Some(page(Drawer::CpuUploaded, 0))));
        assert_eq!(
            m.lines()[4..],
            [
                "sidan: 2560 × 1000 px",
                "  grafikkortet ritade 0 bilder",
                "  processorn ritade 1 bild",
                "rita sidan: P50 12,0 ms, P95 12,0 ms",
                "till grafikkortet: 5400 kB per bild (P50)",
            ]
        );
    }

    /// The meter keeps the last [`KEPT`] frames, the newest of them, and
    /// a rest empties it: a time between presents over [`REST`] is not a
    /// frame's time.
    #[test]
    fn the_meter_forgets_old_frames_and_rests() {
        let mut m = Meter::default();
        for i in 0..3 * KEPT as u64 {
            m.add(sample(Some(16), 1_000 + i, 100, None));
        }
        assert_eq!(m.samples.len(), KEPT);
        // The oldest went, the newest stayed.
        let draws: Vec<u128> = m.samples.iter().map(|s| s.draw.as_micros()).collect();
        let first = 1_000 + 2 * KEPT as u128;
        assert_eq!(draws, (first..first + KEPT as u128).collect::<Vec<_>>());
        assert_eq!(m.lines()[0], format!("Bildtid i fönstret, {KEPT} bilder"));
        // Two seconds later: the page was at rest.
        m.add(sample(Some(2_000), 1_000, 100, None));
        assert_eq!(m.samples.len(), 1);
        assert_eq!(m.samples[0].since, None);
        // A page that gets two frames a second is slow, not at rest.
        for _ in 0..REFRESH {
            m.add(sample(Some(500), 1_000, 100, None));
        }
        assert_eq!(m.samples.len(), REFRESH + 1);
        assert_eq!(m.lines()[1], "mellan bilder: medel 500,0 ms (2 bilder/s)");
        assert_eq!(REST, Duration::from_secs(1));
    }

    /// Times are in milliseconds with one decimal, rounded to nearest,
    /// and the spread is the middle and the 95th hundredth.
    #[test]
    fn times_have_one_decimal() {
        assert_eq!(ms(Duration::from_micros(0)), "0,0");
        assert_eq!(ms(Duration::from_micros(49)), "0,0");
        assert_eq!(ms(Duration::from_micros(50)), "0,1");
        assert_eq!(ms(Duration::from_micros(16_666)), "16,7");
        assert_eq!(ms(Duration::from_millis(1234)), "1234,0");
        let all: Vec<Duration> = (1..=100).rev().map(Duration::from_millis).collect();
        assert_eq!(
            spread(all),
            (Duration::from_millis(51), Duration::from_millis(95))
        );
        assert_eq!(spread(vec![7usize]), (7, 7));
        assert_eq!(spread(vec![9usize, 3]), (9, 9));
        assert_eq!((frames(1), frames(2)), ("1 bild".into(), "2 bilder".into()));
    }

    /// A long line is broken at spaces into lines the panel shows whole,
    /// the later ones indented; a word no line holds is cut.
    #[test]
    fn a_long_line_is_wrapped() {
        assert_eq!(wrap("raster: OpenGL 4.6"), ["raster: OpenGL 4.6"]);
        assert!(wrap("").is_empty());
        let path = "raster: OpenGL 4.6 (NVIDIA GeForce RTX 3060/PCIe/SSE2; 4.6.0 NVIDIA 566.14), the fast software path for what it does not draw and if it fails";
        let lines = wrap(path);
        assert_eq!(
            lines,
            [
                "raster: OpenGL 4.6 (NVIDIA GeForce RTX 3060/PCIe/SSE2; 4.6.0",
                "  NVIDIA 566.14), the fast software path for what it does",
                "  not draw and if it fails",
            ]
        );
        assert!(lines.iter().all(|l| l.chars().count() <= LINE));
        // Nothing is lost but the spaces the lines were broken at.
        let joined: String = lines.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ");
        assert_eq!(joined, path);
        let long = "å".repeat(2 * LINE + 5);
        let cut = wrap(&long);
        assert_eq!(cut.len(), 3);
        assert_eq!(cut[0].chars().count(), LINE);
        assert_eq!(cut[1].chars().count(), LINE);
        assert_eq!(cut[2], format!("  {}", "å".repeat(7)));
    }
}
