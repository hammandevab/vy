//! How near a page is to each limit a client holds it to.
//!
//! A page over a limit is refused, or stands still, on the day it gets
//! there and not before; by then it takes days to come back. So every build
//! says how much room there is left, in one place, and warns in time.

use crate::FrameCost;
use vy_manifest::{
    Package, MAX_MANIFEST_BYTES, MAX_MODULE_BYTES, MAX_RESOURCES_BYTES, MAX_RESOURCE_BYTES,
};
use vy_runtime::{check_abi_bytes, compile_limit, FRAME_BUDGET_FUEL};

/// The share of a limit, in per cent, from which it is warned of.
pub const WARN_AT: u64 = 85;

/// Bytes of an instance's living models (SPEC-D.4.4).
const MODELS: u64 = vy_abi::m3::MAX_MODELS_BYTES;

/// One limit, and how much of it a page takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    /// What there is a limit of.
    pub what: &'static str,
    /// What the page has.
    pub used: u64,
    /// What it may have.
    pub most: u64,
    /// The unit, and how both numbers are written.
    unit: Unit,
    /// What happens above it, and what to do.
    pub then: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Count(&'static str),
    Bytes,
}

impl Limit {
    /// How much of it is taken, in whole per cent, never rounded down to a
    /// limit that is passed.
    pub fn percent(&self) -> u64 {
        self.used.saturating_mul(100).div_ceil(self.most.max(1))
    }

    /// Whether it is time to do something about it.
    pub fn is_near(&self) -> bool {
        self.used.saturating_mul(100) >= self.most.saturating_mul(WARN_AT)
    }

    /// `module 5.1 of 8.0 MB (64 %)`.
    pub fn line(&self) -> String {
        let (used, most, percent) = (self.used, self.most, self.percent());
        match self.unit {
            Unit::Count(unit) => format!("{} {used} of {most}{unit} ({percent} %)", self.what),
            // Small ones in KB: a manifest is never a megabyte.
            Unit::Bytes if most < 1 << 20 => format!(
                "{} {:.1} of {:.0} KB ({percent} %)",
                self.what,
                used as f64 / 1024.0,
                most as f64 / 1024.0
            ),
            Unit::Bytes => format!(
                "{} {:.1} of {:.0} MB ({percent} %)",
                self.what,
                used as f64 / f64::from(1 << 20),
                most as f64 / f64::from(1 << 20)
            ),
        }
    }
}

/// Every limit of `package`, with what the frames in `costs`
/// ([`crate::try_frames`]) came to. Those of the frames are only what was
/// seen there: a page that has more places than its first is measured in
/// all of them with `vy-cli conformance --frames`.
pub fn room_left(package: &Package, costs: &[FrameCost]) -> Vec<Limit> {
    let bytes = |what, used, most, then: &str| Limit {
        what,
        used,
        most,
        unit: Unit::Bytes,
        then: then.into(),
    };
    let count = |what, unit, used, most, then: String| Limit {
        what,
        used,
        most,
        unit: Unit::Count(unit),
        then,
    };
    let resources: u64 = package.resources.iter().map(|r| r.len() as u64).sum();
    let mut all =
        vec![
        bytes(
            "resources",
            resources,
            MAX_RESOURCES_BYTES,
            "above it the package is refused (SPEC-4.1.5): smaller images and models, or fewer",
        ),
        bytes(
            "largest resource",
            package.resources.iter().map(|r| r.len() as u64).max().unwrap_or(0),
            MAX_RESOURCE_BYTES,
            "above it the package is refused (SPEC-4.1.5): make two of it",
        ),
        bytes(
            "manifest",
            package.manifest.encode().map_or(0, |b| b.len() as u64),
            MAX_MANIFEST_BYTES as u64,
            "above it the package is refused (SPEC-4.1.3): every resource takes a row of it, so \
             put many small files in one and read it in parts (vy_sdk::res::read_at)",
        ),
        bytes(
            "module",
            package.module.len() as u64,
            MAX_MODULE_BYTES as u64,
            "above it the package is refused (SPEC-4.1.4): opt-level = \"s\" and lto make it \
             smaller, and data belongs in resources",
        ),
    ];
    if let Ok(report) = check_abi_bytes(&package.module) {
        let found = &report.branches;
        let largest = compile_limit::largest(found, &package.module);
        let then = |what: &str| {
            let mut then = format!("above it a client refuses the page (SPEC-9.3.9): {what}");
            if !largest.is_empty() {
                then.push_str(&format!(
                    ". The functions with the most: {}",
                    largest.join(", ")
                ));
                if largest[0].starts_with("function ") {
                    then.push_str(
                        " (strip = false under [profile.release] in Cargo.toml gives their names)",
                    );
                }
            }
            then
        };
        all.push(count(
            "branches",
            "",
            found.total,
            compile_limit::MAX_MODULE_BRANCHES,
            then("less code, or the same code called instead of copied"),
        ));
        all.push(count(
            "branches in one function",
            "",
            found.most,
            compile_limit::MAX_FUNCTION_BRANCHES,
            then("split the function"),
        ));
        all.push(count(
            "branches squared",
            "",
            found.squared,
            compile_limit::MAX_MODULE_BRANCHES_SQUARED,
            then("split the largest functions"),
        ));
    }
    let worst = |of: fn(&FrameCost) -> u64| costs.iter().map(of).max();
    if let Some(fuel) = worst(|c| c.fuel) {
        all.push(count(
            "frame",
            " fuel",
            fuel,
            FRAME_BUDGET_FUEL,
            "two frames in a row above it stop the page for a while (SPEC-5.3.3): \
             vy-cli conformance --frames says what each part costs"
                .into(),
        ));
    }
    if let Some(pages) = worst(|c| c.memory_pages) {
        all.push(count(
            "memory",
            " pages",
            pages,
            u64::from(package.manifest.memory_max),
            "above it the page stops: \"memory_max\" in manifest.json may be raised (SPEC-8.1.3)"
                .into(),
        ));
    }
    if let Some(models) = worst(|c| c.model_bytes).filter(|b| *b > 0) {
        all.push(count(
            "living models",
            "",
            worst(|c| u64::from(c.models)).unwrap_or(0),
            u64::from(vy_abi::m3::MAX_MODELS),
            "above it m3_model answers E_QUOTA (SPEC-D.4.4): put what stands together in one \
             (vy_sdk::m3::RawModel::add), and draw many of the same with one model"
                .into(),
        ));
        all.push(bytes(
            "bytes of models",
            models,
            MODELS,
            "above it m3_model answers E_QUOTA (SPEC-D.4.4): drop what no place near needs \
             before the next is loaded",
        ));
    }
    all
}

/// What a build says of them: one line with all of them, and a warning for
/// each that is near.
pub fn said(limits: &[Limit]) -> Vec<String> {
    let all: Vec<String> = limits.iter().map(Limit::line).collect();
    let mut lines = vec![format!("room left: {}", all.join(", "))];
    for near in limits.iter().filter(|l| l.is_near()) {
        lines.push(format!("warning: {}; {}", near.line(), near.then));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limit(used: u64, most: u64, unit: Unit) -> Limit {
        Limit {
            what: "it",
            used,
            most,
            unit,
            then: "so".into(),
        }
    }

    #[test]
    fn a_limit_is_warned_of_in_time() {
        let bare = Unit::Count("");
        assert!(!limit(84_999, 100_000, bare).is_near());
        assert!(limit(85_000, 100_000, bare).is_near());
        // One over is never called 100 %.
        assert_eq!(limit(131_073, 131_072, bare).percent(), 101);
        assert_eq!(limit(0, 0, bare).percent(), 0);
        let said = said(&[limit(1, 100, bare), limit(90, 100, Unit::Count(" pages"))]);
        assert_eq!(
            said,
            [
                "room left: it 1 of 100 (1 %), it 90 of 100 pages (90 %)",
                "warning: it 90 of 100 pages (90 %); so"
            ]
        );
        assert_eq!(
            limit(1536, 65_536, Unit::Bytes).line(),
            "it 1.5 of 64 KB (3 %)"
        );
        assert_eq!(
            limit(3 << 19, 8 << 20, Unit::Bytes).line(),
            "it 1.5 of 8 MB (19 %)"
        );
    }
}
