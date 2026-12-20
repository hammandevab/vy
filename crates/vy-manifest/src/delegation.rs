//! A zone vouching for the keys of the hosts one level below it
//! (SPEC-7.4.9, `docs/bygg/README.md`): the zone's key in a TXT record at
//! `_vy.<zone>` of the form `v=vy1; d=<64 hex digits>`, and, served by
//! each host at [`WELL_KNOWN_DELEGATION_PATH`], one line per key the zone
//! vouches for: the hex of [`DELEGATION_TAG`], the host's name with its
//! length in one byte first, the key (32 bytes), and an Ed25519 signature
//! by the zone's key over all of that.
//!
//! A site that gives each of its users a host of their own under one
//! wildcard (`*.sidor.vyber.se`) cannot publish a TXT record per host:
//! the wildcard answers for every name below the zone. The zone's owner
//! could set any host's record anyway; this lets it say the same thing
//! once, for every host below, with a key.

use crate::manifest::{from_hex, hex};
use crate::sign::{PublicKey, SigningKey, DNS_TXT_LABEL};

/// Where a host serves the delegations of its keys.
pub const WELL_KNOWN_DELEGATION_PATH: &str = "/.well-known/vy-delegation";
/// The largest delegation file a client reads.
pub const MAX_DELEGATION_FILE_BYTES: u64 = 16 * 1024;
/// Start of the TXT record at `_vy.<zone>` that names a zone's key.
pub const DNS_TXT_DELEGATION_PREFIX: &str = "v=vy1; d=";
/// What a delegation starts with: a label of its own, so that a
/// signature made for one purpose never holds for another.
pub const DELEGATION_TAG: &[u8] = b"vy-delegation 1\0";
/// The longest host name a delegation names (RFC 1035, presentation form).
pub const MAX_DELEGATION_HOST: usize = 253;

/// The TXT record naming `key` as the zone's (the one canonical form).
pub fn dns_txt_delegation_record(key: &PublicKey) -> String {
    format!("{DNS_TXT_DELEGATION_PREFIX}{key}")
}

/// The zone's key a TXT record names, or `None` for a record of another
/// form. Surrounding whitespace is ignored; the hex must be lower case
/// and exactly 64 digits.
pub fn parse_dns_txt_delegation(text: &str) -> Option<PublicKey> {
    let hex = text.trim().strip_prefix(DNS_TXT_DELEGATION_PREFIX)?;
    let bytes = from_hex::<32>(hex)?;
    PublicKey::from_bytes(&bytes).ok()
}

/// The zone-file line an operator publishes for the zone's `key`.
pub fn dns_txt_delegation_zone_line(zone: &str, key: &PublicKey) -> String {
    format!(
        "{DNS_TXT_LABEL}.{zone}. IN TXT \"{}\"",
        dns_txt_delegation_record(key)
    )
}

/// The zone of `host`: its name without the first label, when that
/// leaves at least two labels and the host is a DNS name (no port, no IP
/// literal). `ada.sidor.vyber.se` is in `sidor.vyber.se`;
/// `www.vyber.se` would be in `vyber.se`; `vyber.se` is in no zone.
pub fn delegation_zone(host: &str) -> Option<&str> {
    if host.is_empty()
        || host.contains([':', '[', ']'])
        || host.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return None;
    }
    let (_, zone) = host.split_once('.')?;
    (zone.contains('.') && !zone.starts_with('.') && !zone.ends_with('.')).then_some(zone)
}

/// The bytes a zone signs for `host` and `key`.
fn signed_part(host: &str, key: &PublicKey) -> Option<Vec<u8>> {
    if host.is_empty() || host.len() > MAX_DELEGATION_HOST {
        return None;
    }
    let mut out = Vec::with_capacity(DELEGATION_TAG.len() + 1 + host.len() + 32);
    out.extend_from_slice(DELEGATION_TAG);
    out.push(host.len() as u8);
    out.extend_from_slice(host.as_bytes());
    out.extend_from_slice(&key.to_bytes());
    Some(out)
}

/// A line of the delegation file: `zone` vouches that `key` is a key of
/// `host` (a lower-case DNS name without port). `None` for a host name
/// that does not fit.
pub fn delegation_line(zone: &SigningKey, host: &str, key: &PublicKey) -> Option<String> {
    let mut bytes = signed_part(host, key)?;
    let sig = zone.sign_bytes(&bytes);
    bytes.extend_from_slice(&sig);
    Some(hex(&bytes))
}

/// The keys of `host` that a delegation file vouches for with one of
/// `zone_keys`: every line that decodes, names exactly `host` and is
/// signed by one of them. Comments (`#`) and blank lines are skipped;
/// a line that does not hold is passed over, not an error, so a file can
/// hold the lines of a zone key that is being replaced.
pub fn delegated_keys(text: &str, host: &str, zone_keys: &[PublicKey]) -> Vec<PublicKey> {
    let mut out: Vec<PublicKey> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(key) = verify_line(line, host, zone_keys) else {
            continue;
        };
        if !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

/// The key one line vouches for, when it holds for `host`.
fn verify_line(line: &str, host: &str, zone_keys: &[PublicKey]) -> Option<PublicKey> {
    if !line.len().is_multiple_of(2)
        || !line.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return None;
    }
    let bytes: Vec<u8> = (0..line.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&line[i..i + 2], 16))
        .collect::<Result<_, _>>()
        .ok()?;
    let rest = bytes.strip_prefix(DELEGATION_TAG)?;
    let (&len, rest) = rest.split_first()?;
    let named = rest.get(..usize::from(len))?;
    if named != host.as_bytes() {
        return None;
    }
    let rest = &rest[usize::from(len)..];
    if rest.len() != 32 + 64 {
        return None;
    }
    let key = PublicKey::from_bytes(&<[u8; 32]>::try_from(&rest[..32]).ok()?).ok()?;
    let sig = <[u8; 64]>::try_from(&rest[32..]).ok()?;
    let signed = &bytes[..bytes.len() - 64];
    zone_keys
        .iter()
        .any(|z| z.verify_bytes(signed, &sig))
        .then_some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(seed: u8) -> SigningKey {
        SigningKey::from_seed(&[seed; 32])
    }

    /// SPEC-7.4.9: the line's form, and what it holds for.
    #[test]
    fn spec_7_4_9_a_delegation_holds_for_its_host_and_zone_key_only() {
        let zone = key(1);
        let user = key(2).public();
        let line = delegation_line(&zone, "ada.sidor.example", &user).unwrap();
        let text = format!("# a comment\n\n{line}\n");
        assert_eq!(
            delegated_keys(&text, "ada.sidor.example", &[zone.public()]),
            [user]
        );
        // Another host, another zone key, a changed byte: nothing.
        assert!(delegated_keys(&text, "bo.sidor.example", &[zone.public()]).is_empty());
        assert!(delegated_keys(&text, "ada.sidor.exampl", &[zone.public()]).is_empty());
        assert!(delegated_keys(&text, "ada.sidor.example", &[key(3).public()]).is_empty());
        let mut flipped = line.clone().into_bytes();
        let last = flipped.len() - 1;
        flipped[last] = if flipped[last] == b'0' { b'1' } else { b'0' };
        let flipped = String::from_utf8(flipped).unwrap();
        assert!(delegated_keys(&flipped, "ada.sidor.example", &[zone.public()]).is_empty());
        // Upper-case hex is not the form, nor is a line cut short.
        assert!(
            delegated_keys(&line.to_uppercase(), "ada.sidor.example", &[zone.public()]).is_empty()
        );
        assert!(delegated_keys(
            &line[..line.len() - 2],
            "ada.sidor.example",
            &[zone.public()]
        )
        .is_empty());
        // A line of another zone key beside one that holds: the one that holds.
        let other = delegation_line(&key(4), "ada.sidor.example", &key(5).public()).unwrap();
        assert_eq!(
            delegated_keys(
                &format!("{other}\n{line}\n{line}\n"),
                "ada.sidor.example",
                &[zone.public()]
            ),
            [user]
        );
        // A signature made for something else is not a delegation.
        let mut not_tagged = b"vy-delegation 2\0".to_vec();
        not_tagged.push(17);
        not_tagged.extend_from_slice(b"ada.sidor.example");
        not_tagged.extend_from_slice(&user.to_bytes());
        let sig = zone.sign_bytes(&not_tagged);
        not_tagged.extend_from_slice(&sig);
        assert!(
            delegated_keys(&hex(&not_tagged), "ada.sidor.example", &[zone.public()]).is_empty()
        );
    }

    /// SPEC-7.4.9: `v=vy1; d=<64 lower-case hex digits>`.
    #[test]
    fn spec_7_4_9_the_zone_record_has_one_form() {
        let zone = key(1).public();
        let record = dns_txt_delegation_record(&zone);
        assert_eq!(record, format!("v=vy1; d={zone}"));
        assert_eq!(parse_dns_txt_delegation(&record), Some(zone));
        assert_eq!(
            parse_dns_txt_delegation(&format!("  {record} ")),
            Some(zone)
        );
        assert_eq!(parse_dns_txt_delegation(&record.to_uppercase()), None);
        assert_eq!(parse_dns_txt_delegation(&format!("v=vy1; k={zone}")), None);
        assert_eq!(parse_dns_txt_delegation("v=vy1; d=00"), None);
        assert_eq!(
            dns_txt_delegation_zone_line("sidor.example", &zone),
            format!("_vy.sidor.example. IN TXT \"v=vy1; d={zone}\"")
        );
    }

    /// SPEC-7.4.9: the zone is the name one label up, of two labels or more.
    #[test]
    fn spec_7_4_9_a_zone_is_one_label_up_and_has_two() {
        assert_eq!(
            delegation_zone("ada.sidor.vyber.se"),
            Some("sidor.vyber.se")
        );
        assert_eq!(delegation_zone("www.vyber.se"), Some("vyber.se"));
        assert_eq!(delegation_zone("vyber.se"), None);
        assert_eq!(delegation_zone("localhost"), None);
        assert_eq!(delegation_zone("10.0.0.1"), None);
        assert_eq!(delegation_zone("[::1]"), None);
        assert_eq!(delegation_zone("ada.sidor.vyber.se:8443"), None);
        assert_eq!(delegation_zone("a..b"), None);
        assert_eq!(delegation_zone(""), None);
    }
}
