//! `vy-dev gait`: what the clips of an asset are, as numbers a page has them
//! by (`vy_sdk::gait::Measure`): how far a round of steps brings the body,
//! when each foot comes down, how much the feet slide and how high over the
//! ground the soles are.
//!
//! Without them a page guesses how long its figure's steps are, and then the
//! feet slide over the ground.

use std::fmt::Write as _;

use anyhow::{anyhow, bail, Result};
use vy_sdk::asset::Asset;
use vy_sdk::gait::{measure, Legs, Measure};

/// What was asked for: the joints by name when they are none of the usual.
#[derive(Clone, Debug, Default)]
pub struct Joints<'a> {
    /// The hips.
    pub hips: Option<&'a str>,
    /// Thigh, shin and foot, with a comma between: the left leg's.
    pub left: Option<&'a str>,
    /// The right leg's.
    pub right: Option<&'a str>,
}

/// The legs of `asset`, by the names given or the usual ones.
pub fn legs(asset: &Asset<'_>, by: &Joints<'_>) -> Result<Legs> {
    let have = || {
        let names: Vec<&str> = asset.nodes.iter().map(|n| n.name).collect();
        names.join(", ")
    };
    match (by.hips, by.left, by.right) {
        (None, None, None) => Legs::usual(asset).ok_or_else(|| {
            anyhow!(
                "none of the usual names for legs: say --hips NAME --left THIGH,SHIN,FOOT \
                 --right THIGH,SHIN,FOOT. It has: {}",
                have()
            )
        }),
        (Some(hips), Some(left), Some(right)) => {
            let three = |s: &str| -> Result<[String; 3]> {
                let all: Vec<String> = s.split(',').map(|n| n.trim().to_string()).collect();
                all.try_into()
                    .map_err(|_| anyhow!("{s:?} is not THIGH,SHIN,FOOT"))
            };
            let (left, right) = (three(left)?, three(right)?);
            let by = |a: &[String; 3]| [0, 1, 2].map(|k| a[k].clone());
            let (l, r) = (by(&left), by(&right));
            Legs::find(asset, hips, [&l[0], &l[1], &l[2]], [&r[0], &r[1], &r[2]]).ok_or_else(|| {
                anyhow!(
                    "a joint is not there, or does not hang on the one before it. It has: {}",
                    have()
                )
            })
        }
        _ => bail!("--hips, --left and --right go together"),
    }
}

/// Every clip of `asset`, measured.
pub fn all<'a>(asset: &Asset<'a>, legs: &Legs) -> Vec<(&'a str, Measure)> {
    asset
        .clips
        .iter()
        .filter_map(|c| Some((c.name, measure(asset, c.name, legs)?)))
        .collect()
}

/// A line a clip, to read.
pub fn lines(clips: &[(&str, Measure)]) -> String {
    let wide = clips
        .iter()
        .map(|(n, _)| n.chars().count())
        .max()
        .unwrap_or(0);
    let mut out = String::new();
    for (name, m) in clips {
        let _ = writeln!(
            out,
            "{name:wide$}  {:.3} s  {:.3} m/round ({:.2} m/s)  falls {:.2} {:.2}  \
             slips {:.1} cm/s  sole {:.1}..{:.1} cm",
            m.long,
            m.round,
            m.round / m.long,
            m.falls[0],
            m.falls[1],
            100.0 * m.slips,
            100.0 * m.sole[0],
            100.0 * m.sole[1],
        );
    }
    out
}

/// The same as Rust, for the page: a constant a clip.
pub fn rust(clips: &[(&str, Measure)], file: &str) -> String {
    let mut out = format!(
        "//! What the clips of `{file}` are. Written by `vy-dev gait`: run it again when the\n\
         //! file is another.\n\nuse vy_sdk::gait::Measure;\n"
    );
    let mut had: Vec<String> = Vec::new();
    for (name, m) in clips {
        let mut id: String = name
            .chars()
            .map(|c| match c {
                'å' | 'ä' | 'Å' | 'Ä' => 'A',
                'ö' | 'Ö' => 'O',
                c if c.is_ascii_alphanumeric() => c.to_ascii_uppercase(),
                _ => '_',
            })
            .collect();
        if !id.starts_with(|c: char| c.is_ascii_alphabetic()) {
            id.insert_str(0, "CLIP_");
        }
        while had.contains(&id) {
            id.push('_');
        }
        let _ = write!(
            out,
            "\n/// `{}`.\npub const {id}: Measure = Measure {{\n    long: {:?},\n    round: {:?},\n    \
             falls: [{:?}, {:?}],\n    slips: {:?},\n    sole: [{:?}, {:?}],\n}};\n",
            name.escape_default(),
            m.long,
            m.round,
            m.falls[0],
            m.falls[1],
            m.slips,
            m.sole[0],
            m.sole[1],
        );
        had.push(id);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A swordsman of an example page, whose rules have him run at 4.7
    /// metres a second: what somebody found by eye.
    #[test]
    fn a_figure_is_measured_and_written_down() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../modules/djupet/res/svardsman.vyt"
        );
        let bytes = std::fs::read(path).unwrap();
        let asset = Asset::parse(&bytes).unwrap();
        let legs = legs(&asset, &Joints::default()).unwrap();
        let clips = all(&asset, &legs);
        let of = |name: &str| clips.iter().find(|c| c.0 == name).unwrap().1;
        let runs = of("Spring");
        let speed = runs.round / runs.long;
        assert!((4.2..5.5).contains(&speed), "{speed}");
        assert!((runs.falls[0] - runs.falls[1]).abs() > 0.3, "{runs:?}");
        // On guard he goes nowhere.
        assert!(of("Vakt").round < 0.03);
        assert_eq!(lines(&clips).lines().count(), asset.clips.len());
        let text = rust(&clips, "svardsman.vyt");
        assert!(text.contains("pub const SPRING: Measure") && !text.contains("NaN"));
        // Names of its own do as well, and wrong ones are said to be.
        let named = Joints {
            hips: Some("Hips"),
            left: Some("LeftUpLeg, LeftLeg, LeftFoot"),
            right: Some("RightUpLeg,RightLeg,RightFoot"),
        };
        assert_eq!(super::legs(&asset, &named).unwrap(), legs);
        let wrong = Joints {
            left: Some("LeftFoot,LeftLeg,LeftUpLeg"),
            ..named.clone()
        };
        assert!(super::legs(&asset, &wrong).is_err());
        let half = Joints {
            right: None,
            ..named
        };
        assert!(super::legs(&asset, &half).is_err());
    }
}
