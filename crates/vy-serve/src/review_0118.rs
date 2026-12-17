//! Granskning 0118 (docs/reviews/0118-vyberweb-utseende.md): VyberWeb's
//! front page and fallback pages for ordinary browsers. Two tests hold:
//! every HTML answer carries a policy that stops scripts and lets through
//! only what the page loads, and the lifted-out pages escape their
//! manifests. One shows fynd 1 and is ignored until it is mended.

use crate::html::{self, Entry, FEATURED};
use crate::tests::{config, get, site_dir};
use crate::{Site, CSP_HTML, PREVIEW_DIR, PREVIEW_PREFIX};

/// The policy's directives: name and sources.
fn directives(policy: &str) -> Vec<(&str, Vec<&str>)> {
    policy
        .split(';')
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(|d| {
            let mut words = d.split_whitespace();
            (words.next().unwrap(), words.collect())
        })
        .collect()
}

/// The attributes of the tags in `page` whose names start with `on`: the
/// names, read past quoted values, so that text in an `alt` is not one.
fn handlers(page: &str) -> Vec<String> {
    let mut found = Vec::new();
    for tag in page.split('<').skip(1) {
        let mut rest = tag.trim_start_matches(|c: char| !c.is_whitespace() && c != '>');
        loop {
            rest = rest.trim_start();
            if rest.is_empty() || rest.starts_with('>') || rest.starts_with("/>") {
                break;
            }
            let end = rest
                .find(|c: char| c == '=' || c == '>' || c.is_whitespace())
                .unwrap_or(rest.len())
                .max(1);
            let name = &rest[..end];
            if name.to_ascii_lowercase().starts_with("on") {
                found.push(name.to_string());
            }
            rest = &rest[end..];
            if let Some(v) = rest.strip_prefix('=') {
                rest = match v.chars().next() {
                    Some(q @ ('"' | '\'')) => v[1..].find(q).map_or("", |i| &v[i + 2..]),
                    _ => v
                        .find(|c: char| c == '>' || c.is_whitespace())
                        .map_or("", |i| &v[i..]),
                };
            }
        }
    }
    found
}

/// SPEC-7.3.2 and the note's promise: the front page, a package's
/// fallback (with and without a picture) and the page for an address
/// without a package all carry `CSP_HTML`. The policy names no script
/// source, so `default-src 'none'` stops every script; it names no other
/// site. What the pages load is what it lets through: one inline
/// `<style>`, no style attribute, and images that this server answers at
/// `/_previews/`. No tag has an event handler, no `<link>`, no frame.
#[test]
fn review_0118_every_html_answer_has_a_policy_that_stops_scripts() {
    let (dir, _, _) = site_dir();
    // Arena with a picture: the window in the hero and a lifted-out card.
    std::fs::copy(dir.join("hello.vyp"), dir.join("arena.vyp")).unwrap();
    std::fs::copy(
        dir.join(PREVIEW_DIR).join("hello.png"),
        dir.join(PREVIEW_DIR).join("arena.png"),
    )
    .unwrap();
    let site = Site::open(&config(&dir)).unwrap();
    let policy = directives(CSP_HTML);
    let sources = |name: &str| {
        policy
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, s)| s.clone())
            .unwrap_or_else(|| panic!("{name}: {CSP_HTML}"))
    };
    assert_eq!(sources("default-src"), ["'none'"]);
    assert_eq!(sources("img-src"), ["'self'"]);
    assert_eq!(sources("form-action"), ["'none'"]);
    assert_eq!(sources("frame-ancestors"), ["'none'"]);
    assert_eq!(sources("base-uri"), ["'none'"]);
    for (name, list) in &policy {
        assert!(!name.starts_with("script"), "{name}");
        for s in list {
            assert!(
                !s.contains(':') && !s.contains('*') && !s.contains('.'),
                "{name} {s}: no other site"
            );
        }
    }
    for url in ["/", "/arena", "/hello", "/docs/intro", "/nope"] {
        let r = get(&site, url, "text/html,*/*;q=0.8");
        assert_eq!(
            r.get("content-type"),
            Some("text/html; charset=utf-8"),
            "{url}"
        );
        assert_eq!(r.get("content-security-policy"), Some(CSP_HTML), "{url}");
        let page = String::from_utf8(r.body).unwrap();
        assert_eq!(page.matches("<style>").count(), 1, "{url}");
        assert!(!page.contains(" style="), "{url}");
        for never in [
            "<script", "<link", "<iframe", "<object", "<embed", "<form", "@import",
        ] {
            assert!(!page.contains(never), "{url}: {never}");
        }
        assert_eq!(handlers(&page), Vec::<String>::new(), "{url}");
        // `url(` only for the mark's own gradient, in the page.
        for (i, _) in page.match_indices("url(") {
            assert!(
                page[i..].starts_with("url(#"),
                "{url}: {}",
                &page[i..i + 20]
            );
        }
        for src in page.split(" src=\"").skip(1) {
            let src = src.split('"').next().unwrap();
            assert!(src.starts_with(PREVIEW_PREFIX), "{url}: {src}");
            let img = get(&site, src, "image/avif,image/webp,*/*");
            assert_eq!(img.status, 200, "{url}: {src}");
            assert_eq!(img.get("content-type"), Some("image/png"), "{src}");
        }
    }
    let front = String::from_utf8(get(&site, "/", "text/html").body).unwrap();
    assert!(
        front.contains("<span class=\"field\">vy://vy.example/arena</span>"),
        "the window in the hero is drawn"
    );
    assert_eq!(front.matches("src=\"/_previews/arena.png\"").count(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The lifted-out cards and the window in the hero take the manifest's
/// name and the host as text: nothing of them is markup, also where the
/// card has no picture and shows the name's first character.
#[test]
fn review_0118_the_lifted_out_pages_escape_their_manifests() {
    let draft =
        vy_manifest::Draft::from_json(include_str!("../../../conformance/manifests/hello.json"))
            .unwrap();
    let mut d = draft.clone();
    d.name = "<img src=x onerror=alert(1)> \"Arena\" & 'co'".into();
    d.summary = "</p><script>alert(2)</script>".into();
    let hostile = d.finish(&[], &[]);
    let entries = [
        Entry {
            name: "arena",
            manifest: &hostile,
            preview: Some("/_previews/arena.png".into()),
        },
        Entry {
            name: "brev",
            manifest: &hostile,
            preview: None,
        },
    ];
    let page = html::index("vy.example\"><script>", &entries);
    assert!(!page.contains("<script"), "{page}");
    assert!(!page.contains("<img src=x"));
    assert_eq!(handlers(&page), Vec::<String>::new());
    let name = "&lt;img src=x onerror=alert(1)&gt; &quot;Arena&quot; &amp; &#39;co&#39;";
    assert!(page.contains(&format!("<span class=\"tab\">{name}</span>")));
    assert!(page.contains(&format!("<h3><a href=\"/arena\">{name}</a></h3>")));
    assert!(page.contains("<span class=\"shot\">&lt;</span>"));
    assert!(page.contains("vy://vy.example&quot;&gt;&lt;script&gt;/arena"));
    let fallback = html::page(&hostile, "vy://vy.example/arena", &hostile.identity(), None);
    assert!(!fallback.contains("<script") && !fallback.contains("<img src=x"));
}

/// Fynd 1: the front page lifts Brev out for everybody who comes to the
/// site, and says that the keys and the texts stay in the client. Brev's
/// protocol has not been reviewed by a cryptographer, which is to happen
/// before a public launch (docs/brev/README.md, beslut 4: "Inget här
/// skyddar ett riktigt meddelande än"). The card says that it is a test.
#[test]
#[ignore = "fynd 1"]
fn review_0118_the_front_page_says_that_brev_is_a_test() {
    let (_, line) = FEATURED
        .iter()
        .find(|(name, _)| *name == "brev")
        .expect("Brev is lifted out");
    let line = line.to_lowercase();
    assert!(
        line.contains("prov") || line.contains("granska"),
        "the card says that Brev is a test: {line}"
    );
}
