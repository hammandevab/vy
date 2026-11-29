//! Where a frame's time goes in the window, for devtools ("Display
//! list"): the time between presented frames, what the main process
//! spent drawing and showing each, and whether the page was drawn by the
//! GPU or by the CPU.
//!
//! A page can say how many frames a second it gets (its `dt_ms`) and
//! nothing about why; the budget of SPEC-5.3.3 is logical time and the
//! same on every machine. This is the other half: wall-clock time on the
//! machine the window is on, which is what SPEC §13 is about and what
//! had only been measured where there is no GPU.
//!
//! The window hands in a [`Sample`] for every frame it presents
//! ([`crate::shell::Shell::presented`]); the meter keeps the last
//! [`KEPT`] and turns them into lines of text once in [`REFRESH`]
//! frames, so that showing the numbers costs a redraw of the panel once
//! a second and not in every frame it measures.

use std::collections::VecDeque;
use std::time::Duration;

/// Frames the meter remembers.
pub const KEPT: usize = 120;
/// Frames between two refreshes of the lines.
pub const REFRESH: usize = 60;
/// A longer time than this between two presents is the page at rest and
/// not a frame's time.
pub const REST: Duration = Duration::from_millis(250);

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
    /// CPU time drawing the page, all of it: its text runs resolved,
    /// what the GPU is handed built, and the GL calls issued; or the CPU
    /// path's picture drawn and uploaded.
    pub took: Duration,
    /// Of `took` when the GPU drew it, building what was handed over:
    /// instances, the clip table and the paths' coverage, which the CPU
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
fn spread(mut all: Vec<Duration>) -> (Duration, Duration) {
    all.sort();
    (all[all.len() / 2], all[(all.len() * 95).div_ceil(100) - 1])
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

    /// What the frames took, a line each; empty before the first frame.
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    fn summary(&self) -> Vec<String> {
        let n = self.samples.len();
        let mut out = vec![format!(
            "Bildtid i fönstret, {n} {}:",
            if n == 1 { "bild" } else { "bilder" }
        )];
        let between: Vec<Duration> = self.samples.iter().filter_map(|s| s.since).collect();
        if between.is_empty() {
            out.push("  mellan bilder: sidan vilar".into());
        } else {
            let sum: Duration = between.iter().sum();
            let mean = sum / between.len() as u32;
            let rate = (between.len() as f64 / sum.as_secs_f64()).round() as u64;
            let (mid, high) = spread(between);
            out.push(format!(
                "  mellan bilder: medel {} ms ({rate} bilder/s), P50 {}, P95 {}",
                ms(mean),
                ms(mid),
                ms(high)
            ));
        }
        let (mid, high) = spread(self.samples.iter().map(|s| s.draw).collect());
        out.push(format!("  rita: P50 {} ms, P95 {}", ms(mid), ms(high)));
        let (mid, high) = spread(self.samples.iter().map(|s| s.show).collect());
        out.push(format!("  visa: P50 {} ms, P95 {}", ms(mid), ms(high)));
        let pages: Vec<PageDraw> = self.samples.iter().filter_map(|s| s.page).collect();
        if let Some(last) = pages.last() {
            let gpu = pages.iter().filter(|p| p.by == Drawer::Gpu).count();
            let cpu = pages.len() - gpu;
            out.push(format!(
                "  sidan, {} × {} px: grafikkortet ritade {gpu} bilder, processorn {cpu}",
                last.width, last.height
            ));
            let (mid, high) = spread(pages.iter().map(|p| p.took).collect());
            let (build, _) = spread(pages.iter().map(|p| p.build).collect());
            out.push(format!(
                "  rita sidan: P50 {} ms, P95 {}, varav bygga instanser och banor {}",
                ms(mid),
                ms(high),
                ms(build)
            ));
            let mut bytes: Vec<usize> = pages.iter().map(|p| p.upload_bytes).collect();
            bytes.sort_unstable();
            out.push(format!(
                "  till grafikkortet: {} kB per bild, {} instanser",
                bytes[bytes.len() / 2].div_ceil(1000),
                last.instances
            ));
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

    fn page(by: Drawer, upload_bytes: usize, build_us: u64) -> PageDraw {
        PageDraw {
            by,
            width: 2560,
            height: 1340,
            upload_bytes,
            instances: 1603,
            took: Duration::from_micros(build_us + 3_000),
            build: Duration::from_micros(build_us),
        }
    }

    /// The lines say the mean time between frames as a page's own
    /// readout would, the spread of what drawing and showing took, and
    /// who drew the page: three frames in four at 16 ms and one at 32
    /// are 20 ms and 50 frames a second.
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
                "Bildtid i fönstret, 1 bild:",
                "  mellan bilder: sidan vilar",
                "  rita: P50 0,9 ms, P95 0,9",
                "  visa: P50 0,1 ms, P95 0,1",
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
            let s = sample(
                Some(since),
                12_000 + i * 100,
                1_250,
                Some(page(by, 5_400_000 + i as usize, 9_000 + i * 10)),
            );
            changed += u32::from(m.add(s));
        }
        assert_eq!(changed, 1, "the lines are made once in {REFRESH} frames");
        assert_eq!(
            m.lines(),
            [
                "Bildtid i fönstret, 61 bilder:",
                "  mellan bilder: medel 20,0 ms (50 bilder/s), P50 16,0, P95 32,0",
                "  rita: P50 14,9 ms, P95 17,6",
                "  visa: P50 1,3 ms, P95 1,3",
                "  sidan, 2560 × 1340 px: grafikkortet ritade 54 bilder, processorn 6",
                "  rita sidan: P50 12,3 ms, P95 12,6, varav bygga instanser och banor 9,3",
                "  till grafikkortet: 5401 kB per bild, 1603 instanser",
            ]
        );
    }

    /// The meter keeps the last [`KEPT`] frames, and a rest empties it: a
    /// time between presents over [`REST`] is not a frame's time.
    #[test]
    fn the_meter_forgets_old_frames_and_rests() {
        let mut m = Meter::default();
        for _ in 0..3 * KEPT {
            m.add(sample(Some(16), 1_000, 100, None));
        }
        assert_eq!(m.samples.len(), KEPT);
        assert!(m.lines()[0].starts_with(&format!("Bildtid i fönstret, {KEPT} bilder")));
        // Two seconds later: the page was at rest.
        m.add(sample(Some(2_000), 1_000, 100, None));
        assert_eq!(m.samples.len(), 1);
        assert_eq!(m.samples[0].since, None);
        for _ in 0..REFRESH {
            m.add(sample(Some(250), 1_000, 100, None));
        }
        assert!(
            m.lines()[1].contains("medel 250,0 ms (4 bilder/s)"),
            "{:?}",
            m.lines()
        );
    }

    /// Times are in milliseconds with one decimal, rounded to nearest.
    #[test]
    fn times_have_one_decimal() {
        assert_eq!(ms(Duration::from_micros(0)), "0,0");
        assert_eq!(ms(Duration::from_micros(49)), "0,0");
        assert_eq!(ms(Duration::from_micros(50)), "0,1");
        assert_eq!(ms(Duration::from_micros(16_666)), "16,7");
        assert_eq!(ms(Duration::from_millis(1234)), "1234,0");
        let all: Vec<Duration> = (1..=100).map(Duration::from_millis).collect();
        assert_eq!(
            spread(all),
            (Duration::from_millis(51), Duration::from_millis(95))
        );
        assert_eq!(
            spread(vec![Duration::from_millis(7)]),
            (Duration::from_millis(7), Duration::from_millis(7))
        );
    }
}
