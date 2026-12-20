//! SPEC-7.4.9: a zone that vouches for the keys of the hosts one level
//! below it (`docs/bygg/README.md`). A host under a wildcard has no TXT
//! record of its own, and its zone names a key at `_vy.<zone>` with which
//! it signs the host's keys.

use super::*;

const HOST: &str = "ada.sidor.exempel.test";
const ZONE: &str = "sidor.exempel.test";

fn address() -> Address {
    Address::parse(&format!("vy://{HOST}/hello")).unwrap()
}

/// A site for `HOST` signed by `publisher`, asking for its own server and
/// storage, that serves `delegation` (when there is one) at the
/// well-known path.
fn site(publisher: &SigningKey, delegation: Option<String>) -> Arc<Mutex<Site>> {
    let site = Site::new(
        asking_package(publisher, &[&format!("https://{HOST}")]),
        Form::Package,
        std::slice::from_ref(publisher),
    );
    {
        let mut s = site.lock().unwrap();
        s.cache_control = None;
        if let Some(text) = delegation {
            s.other.insert(
                vy_manifest::WELL_KNOWN_DELEGATION_PATH.to_string(),
                ("text/plain".into(), text.into_bytes()),
            );
        }
    }
    site
}

/// What a case serves: its name, the delegation file, and the zone's answer.
type Case = (&'static str, Option<String>, Result<Vec<String>, DnsError>);

fn line(zone: &SigningKey, host: &str, key: &SigningKey) -> String {
    vy_manifest::delegation_line(zone, host, &key.public()).unwrap()
}

fn zone_record(zone: &SigningKey) -> Result<Vec<String>, DnsError> {
    Ok(vec![
        "some other record".into(),
        vy_manifest::dns_txt_delegation_record(&zone.public()),
    ])
}

/// SPEC-7.4.9, SPEC-7.4.2, SPEC-7.4.5, SPEC-7.4.4, SPEC-7.6.3: a host with
/// no record whose zone delegates, and no key log: the key that stands both
/// in the host's key file and in a delegation the zone signed for the
/// host is pinned, as one in DNS is, and the page is trusted; the next
/// visit asks DNS nothing.
#[test]
fn spec_7_4_9_a_zone_vouches_for_a_host_without_a_record() {
    let (zone, publisher) = (key(7), key(0));
    let site = site(
        &publisher,
        Some(format!(
            "# vy-delegation\n{}\n",
            line(&zone, HOST, &publisher)
        )),
    );
    let server = serve(&site);
    let dns = FakeResolver::default();
    dns.set(&vy_manifest::dns_txt_name(ZONE), zone_record(&zone));
    let (f, dir) = remote_fetcher("delegated", &server, &dns);
    let a = address();

    let page = f.fetch(&a).unwrap();
    assert!(page.trusted(), "{:?}", page.restriction());
    assert_eq!(page.restriction(), None);
    assert_eq!(page.unconfirmed_key(), None);
    assert_eq!(
        page.grants(),
        [
            ("net", Grant::Auto),
            ("storage", Grant::Auto),
            ("clipboard", Grant::Ask),
            ("ime", Grant::Auto),
        ]
    );
    assert_eq!(
        f.keys().pinned(&a.origin(), &publisher.public().key_id()),
        Some(publisher.public())
    );
    assert_eq!(
        dns.lookups(),
        [
            vy_manifest::dns_txt_name(HOST),
            vy_manifest::dns_txt_name(ZONE)
        ]
    );
    // Pinned: nothing more is asked of DNS, and the zone's word is not
    // needed again.
    site.lock()
        .unwrap()
        .other
        .remove(vy_manifest::WELL_KNOWN_DELEGATION_PATH);
    let again = f.fetch(&a).unwrap();
    assert!(again.trusted());
    assert_eq!(dns.lookups().len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.9, SPEC-7.4.7: a zone with no `d=` record delegates nothing:
/// the host is one DNS says nothing about, and may ask about its own
/// server as before.
#[test]
fn spec_7_4_9_a_zone_that_says_nothing_leaves_the_host_unconfirmed() {
    let publisher = key(0);
    let site = site(&publisher, None);
    let server = serve(&site);
    let dns = FakeResolver::default();
    // The zone's own key is not a delegation.
    dns.set(
        &vy_manifest::dns_txt_name(ZONE),
        Ok(vec![vy_manifest::dns_txt_record(&key(7).public())]),
    );
    let (f, dir) = remote_fetcher("zone-silent", &server, &dns);
    let a = address();
    let page = f.fetch(&a).unwrap();
    assert!(!page.trusted());
    assert_eq!(
        page.restriction(),
        Some(&Restriction::DnsNoRecord {
            name: vy_manifest::dns_txt_name(HOST)
        })
    );
    assert!(page.unconfirmed_key().is_some());
    assert_eq!(page.grants()[0], ("net", Grant::Ask));
    assert!(!f.keys().has_pins(&a.origin()));
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.9: a zone that delegates and does not hold for the host is no
/// silence:
/// restricted, with no question and nothing pinned, whatever is wrong.
#[test]
fn spec_7_4_9_a_delegation_that_does_not_hold_restricts_without_a_question() {
    let (zone, publisher) = (key(7), key(0));
    let cases: [Case; 6] = [
        ("no file", None, zone_record(&zone)),
        (
            "another host",
            Some(line(&zone, "bo.sidor.exempel.test", &publisher)),
            zone_record(&zone),
        ),
        (
            "another zone key",
            Some(line(&key(8), HOST, &publisher)),
            zone_record(&zone),
        ),
        (
            "a key the host does not serve",
            Some(line(&zone, HOST, &key(9))),
            zone_record(&zone),
        ),
        (
            "a record that does not read",
            Some(line(&zone, HOST, &publisher)),
            Ok(vec![format!("v=vy1; d={}", "AB".repeat(32))]),
        ),
        (
            "a record with quotes left in",
            Some(line(&zone, HOST, &publisher)),
            Ok(vec![format!(
                "\"{}\"",
                vy_manifest::dns_txt_delegation_record(&zone.public())
            )]),
        ),
    ];
    for (what, delegation, zone_answer) in cases {
        let site = site(&publisher, delegation);
        let server = serve(&site);
        let dns = FakeResolver::default();
        dns.set(&vy_manifest::dns_txt_name(ZONE), zone_answer);
        let (f, dir) = remote_fetcher("delegation-fails", &server, &dns);
        let a = address();
        let page = f.fetch(&a).unwrap();
        assert!(!page.trusted(), "{what}");
        assert!(
            matches!(
                page.restriction(),
                Some(Restriction::DelegationFailed { name, .. })
                    if *name == vy_manifest::dns_txt_name(ZONE)
            ),
            "{what}: {:?}",
            page.restriction()
        );
        assert_eq!(page.unconfirmed_key(), None, "{what}");
        assert!(
            page.grants().iter().all(|(_, g)| *g == Grant::Denied),
            "{what}: {:?}",
            page.grants()
        );
        assert!(!f.keys().has_pins(&a.origin()), "{what}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// SPEC-7.4.9, SPEC-7.4.8: a lookup of the zone that fails is a lookup
/// that fails: `net` alone may be asked for, as when the host's own lookup
/// fails.
#[test]
fn spec_7_4_9_a_failed_lookup_of_the_zone_asks_about_net_alone() {
    let (zone, publisher) = (key(7), key(0));
    let site = site(&publisher, Some(line(&zone, HOST, &publisher)));
    let server = serve(&site);
    let dns = FakeResolver::default();
    dns.set(&vy_manifest::dns_txt_name(ZONE), Err(DnsError::Timeout));
    let (f, dir) = remote_fetcher("zone-lookup-fails", &server, &dns);
    let a = address();
    let page = f.fetch(&a).unwrap();
    assert!(!page.trusted());
    assert_eq!(
        page.restriction(),
        Some(&Restriction::DnsFailed {
            name: vy_manifest::dns_txt_name(ZONE),
            error: DnsError::Timeout,
        })
    );
    assert!(page.unconfirmed_key().is_some());
    for (cap, grant) in page.grants() {
        let want = if cap == "net" {
            Grant::Ask
        } else {
            Grant::Denied
        };
        assert_eq!(grant, want, "{cap}");
    }
    assert!(!f.keys().has_pins(&a.origin()));
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.9, SPEC-7.4.5: a host with a record of its own is decided by
/// it alone: the zone is
/// never asked, and its delegation counts for nothing, also when the
/// record disagrees with the key file.
#[test]
fn spec_7_4_9_a_host_with_its_own_record_never_asks_the_zone() {
    let (zone, publisher) = (key(7), key(0));
    let site = site(&publisher, Some(line(&zone, HOST, &publisher)));
    let server = serve(&site);
    let dns = FakeResolver::default();
    dns.set(&vy_manifest::dns_txt_name(ZONE), zone_record(&zone));
    dns.set(
        &vy_manifest::dns_txt_name(HOST),
        Ok(vec![vy_manifest::dns_txt_record(&key(9).public())]),
    );
    let (f, dir) = remote_fetcher("own-record", &server, &dns);
    let a = address();
    let page = f.fetch(&a).unwrap();
    assert!(!page.trusted());
    assert_eq!(
        page.restriction(),
        Some(&Restriction::DnsMismatch {
            name: vy_manifest::dns_txt_name(HOST)
        })
    );
    assert_eq!(dns.lookups(), [vy_manifest::dns_txt_name(HOST)]);
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.9: a zone vouches one level down and no further: a host two labels below
/// the zone looks up the name one label up from itself, which delegates
/// nothing, and is one DNS says nothing about.
#[test]
fn spec_7_4_9_a_zone_vouches_one_level_down_only() {
    let (zone, publisher) = (key(7), key(0));
    let deeper = format!("x.{HOST}");
    let site = site(&publisher, Some(line(&zone, &deeper, &publisher)));
    let server = serve(&site);
    let dns = FakeResolver::default();
    dns.set(&vy_manifest::dns_txt_name(ZONE), zone_record(&zone));
    let (f, dir) = remote_fetcher("one-level", &server, &dns);
    let a = Address::parse(&format!("vy://{deeper}/hello")).unwrap();
    let page = f.fetch(&a).unwrap();
    assert!(!page.trusted());
    assert_eq!(
        page.restriction(),
        Some(&Restriction::DnsNoRecord {
            name: vy_manifest::dns_txt_name(&deeper)
        })
    );
    assert_eq!(
        dns.lookups(),
        [
            vy_manifest::dns_txt_name(&deeper),
            vy_manifest::dns_txt_name(HOST)
        ]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.9: a `d=` record that does not read beside one that does is
/// passed over, as among the TXT records at `_vy.<host>`; only a zone
/// whose every such record fails to read restricts the page.
#[test]
fn spec_7_4_9_a_record_that_does_not_read_beside_one_that_does_is_passed_over() {
    let (zone, publisher) = (key(7), key(0));
    let site = site(&publisher, Some(line(&zone, HOST, &publisher)));
    let server = serve(&site);
    let dns = FakeResolver::default();
    dns.set(
        &vy_manifest::dns_txt_name(ZONE),
        Ok(vec![
            format!("v=vy1; d={}", "AB".repeat(32)),
            vy_manifest::dns_txt_delegation_record(&zone.public()),
        ]),
    );
    let (f, dir) = remote_fetcher("delegation-beside", &server, &dns);
    let page = f.fetch(&address()).unwrap();
    assert!(page.trusted(), "{:?}", page.restriction());
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.6.3, SPEC-7.6.2, SPEC-7.4.9: a delegated host that serves a key
/// log is held to it as any other origin: a key the log does not list is
/// not pinned, and one it lists is pinned with the log's head.
#[test]
fn spec_7_6_3_a_delegated_host_with_a_log_is_held_to_it() {
    let (zone, publisher) = (key(7), key(0));
    for (listed, trusted) in [(key(9), false), (key(0), true)] {
        let site = site(&publisher, Some(line(&zone, HOST, &publisher)));
        let mut log = vy_manifest::KeyLog::default();
        log.append(HOST, listed.public(), "2026-12-20");
        site.lock().unwrap().other.insert(
            WELL_KNOWN_LOG_PATH.to_string(),
            ("text/plain".into(), log.text().into_bytes()),
        );
        let server = serve(&site);
        let dns = FakeResolver::default();
        dns.set(&vy_manifest::dns_txt_name(ZONE), zone_record(&zone));
        let (f, dir) = remote_fetcher("delegation-log", &server, &dns);
        let a = address();
        let page = f.fetch(&a).unwrap();
        assert_eq!(page.trusted(), trusted, "{:?}", page.restriction());
        if trusted {
            assert_eq!(f.keys().log_head(&a.origin()), Some((1, log.head())));
        } else {
            assert_eq!(
                page.restriction(),
                Some(&Restriction::NotInLog {
                    key_id: publisher.public().key_id()
                })
            );
            assert!(!f.keys().has_pins(&a.origin()));
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
