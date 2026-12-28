//! `vy-cli weigh`: what each job of a page's loader costs, out of a run of
//! the page, as the table [`vy_sdk::load::Loader::new`] takes.
//!
//! A page built with vy-sdk's feature `spans` marks each job where it
//! begins, and `vy-cli conformance --frames` says what lay between the
//! marks. The weights go by the jobs' names, so a table that is older than
//! the page is right for every job it knows, and one it does not know has a
//! frame of its own.

use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

/// What a job's mark begins with: `job`, the thousandths of it that were
/// done, and its name (`Loader::next`).
const JOB: &str = "job ";
/// So much more than was measured, in per cent: a page's own work beside
/// the job differs a little from one time to the next.
const MORE: u64 = 3;

/// The weights in `frames` (lines of `--frames`), by name: the most each
/// job cost any time it was done, and a little over.
pub fn weights(frames: &str) -> Result<BTreeMap<String, u32>> {
    let mut most: BTreeMap<String, u64> = BTreeMap::new();
    for (n, line) in frames.lines().enumerate() {
        let frame: serde_json::Value =
            serde_json::from_str(line).with_context(|| format!("line {}", n + 1))?;
        let Some(parts) = frame["parts"].as_object() else {
            continue;
        };
        for (part, fuel) in parts {
            let Some((of, name)) = part.strip_prefix(JOB).and_then(|p| p.split_once(' ')) else {
                continue;
            };
            let of: u64 = of
                .parse()
                .ok()
                .filter(|of| (1..=1000).contains(of))
                .with_context(|| format!("line {}: {part:?} is no job's mark", n + 1))?;
            let fuel = fuel.as_u64().unwrap_or(0);
            // A part of a file: the whole costs as much for each thousandth.
            let whole = (fuel * 1000).div_ceil(of);
            let weighs = (whole * (100 + MORE)).div_ceil(100).div_ceil(1000) * 1000;
            let was = most.entry(name.to_string()).or_default();
            *was = weighs.max(*was);
        }
    }
    if most.is_empty() {
        bail!(
            "no job in it: build the page with vy-sdk's feature `spans`, and have its loader do \
             something in the case (docs/SDK.md)"
        );
    }
    let fits = |(name, w): (String, u64)| Ok((name, u32::try_from(w).context("too much fuel")?));
    most.into_iter().map(fits).collect()
}

/// The table as a file of Rust.
pub fn table(weights: &BTreeMap<String, u32>) -> String {
    let mut out = String::from(
        "// Written by `vy-cli weigh` from a run of the page. Do not edit: run it again.\n\n\
         /// What each of the loader's jobs costs, in fuel (`vy_sdk::load::Loader::new`).\n",
    );
    out.push_str(&format!(
        "pub static WEIGHTS: [(&str, u32); {}] = [\n",
        weights.len()
    ));
    for (name, weighs) in weights {
        out.push_str(&format!("    ({name:?}, {}),\n", grouped(*weighs)));
    }
    out.push_str("];\n");
    out
}

/// `1234567` as `1_234_567`, as rustfmt's readers have it.
fn grouped(v: u32) -> String {
    let digits = v.to_string();
    let mut out = String::new();
    for (k, d) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k).is_multiple_of(3) {
            out.push('_');
        }
        out.push(d);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_weighs_the_most_it_cost_and_a_little_over() {
        let frames = concat!(
            r#"{"case":"a","frame":1,"fuel":9,"parts":{"":5,"job 250 town.bin":1000000,"(marks)":3}}"#,
            "\n",
            r#"{"case":"a","frame":2,"fuel":9,"parts":{"job 750 town.bin":2700000,"job 1000 the houses":400000,"grass":7}}"#,
            "\n",
            r#"{"case":"a","frame":3,"fuel":9}"#,
            "\n",
            r#"{"case":"a","frame":4,"fuel":9,"parts":{"job 1000 the houses":380000}}"#,
            "\n",
        );
        let found = weights(frames).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found["town.bin"], 4_120_000);
        assert_eq!(found["the houses"], 412_000);
        let table = table(&found);
        assert!(table.contains("pub static WEIGHTS: [(&str, u32); 2] = ["));
        assert!(table.contains("    (\"the houses\", 412_000),\n    (\"town.bin\", 4_120_000),\n"));
    }

    #[test]
    fn a_run_without_jobs_is_told_of() {
        assert!(weights("").is_err());
        let bare = r#"{"case":"a","frame":1,"fuel":9,"parts":{"":9}}"#;
        assert!(weights(bare).unwrap_err().to_string().contains("spans"));
        assert!(weights("{").is_err());
        assert!(weights(r#"{"parts":{"job 0 a":9}}"#).is_err());
    }
}
