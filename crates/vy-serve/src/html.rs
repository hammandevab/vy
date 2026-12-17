//! HTML for ordinary browsers: the site's front page for VyberWeb, and
//! each package's fallback, the manifest's `fallback` Markdown rendered
//! with headings and paragraphs only, with an "open in VyberWeb" link and
//! the package identity. No other HTML is ever produced by the server.
//! Every page is one document: its style inline, no script, nothing
//! loaded from another site (the previews are the server's own).

use vy_manifest::{Hash, Manifest};

/// Escape text for an HTML body or attribute.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Render the Markdown subset: `#`–`######` headings and paragraphs
/// separated by blank lines. Everything else is literal text.
pub fn markdown(md: &str) -> String {
    let mut html = String::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let flush = |paragraph: &mut Vec<&str>, html: &mut String| {
        if !paragraph.is_empty() {
            html.push_str("<p>");
            html.push_str(&escape(&paragraph.join(" ")));
            html.push_str("</p>\n");
            paragraph.clear();
        }
    };
    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush(&mut paragraph, &mut html);
            continue;
        }
        let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            flush(&mut paragraph, &mut html);
            let text = trimmed[hashes..].trim();
            html.push_str(&format!("<h{hashes}>{}</h{hashes}>\n", escape(text)));
        } else {
            paragraph.push(trimmed);
        }
    }
    flush(&mut paragraph, &mut html);
    html
}

/// Where the Windows test build of VyberWeb is downloaded: the release
/// `provbygge` on GitHub (docs/notes/vyberweb.md).
pub const DOWNLOAD: &str =
    "https://github.com/hammandevab/vy/releases/download/provbygge/VyberWeb-Windows-provbygge.zip";

/// The project on GitHub: a plain link, nothing loaded from there.
pub const SOURCE: &str = "https://github.com/hammandevab/vy";

/// The pages the front page lifts out, in order, with a line each: those
/// of them the site has (the manifests' summaries are long).
pub const FEATURED: [(&str, &str); 3] = [
    (
        "arena",
        "Lag mot lag i förstaperson, i rum på servern, med låst mus, ljud och bottar som \
         fyller lagen.",
    ),
    (
        "brev",
        "Förseglade brev mellan Vy-ID-konton. Nycklarna och texterna stannar i klienten. Ett prov: krypteringen är inte granskad än, så skriv inget hemligt.",
    ),
    (
        "hopp3d",
        "24 banor med öar i himlen, ritade av klientens 3D-lager med ljus och skuggor.",
    ),
];

/// The style of every page: dark, the system's own faces, nothing fetched.
const STYLE: &str = "\
:root{color-scheme:dark;--bg:#0b0d12;--card:#141821;--card2:#1a1f2b;--line:#262c3a;\
--text:#e9ecf3;--muted:#9aa3b5;--accent:#a996ff;--teal:#2dd4bf;--button:#5b3fe0}\
*{box-sizing:border-box}\
body{margin:0;background:radial-gradient(60rem 32rem at 78% -8rem,rgba(109,74,255,.28),transparent 70%),\
radial-gradient(44rem 26rem at -6rem 4rem,rgba(45,212,191,.12),transparent 70%),var(--bg);\
background-repeat:no-repeat;color:var(--text);\
font:16px/1.55 system-ui,-apple-system,\"Segoe UI\",Roboto,\"Helvetica Neue\",Arial,sans-serif}\
a{color:var(--accent)}a:hover{color:#c9bdff}\
a:focus-visible,.button:focus-visible{outline:3px solid var(--teal);outline-offset:3px;border-radius:.4rem}\
.wrap{max-width:74rem;margin-left:auto;margin-right:auto;padding-left:1.25rem;padding-right:1.25rem}\
.skip{position:absolute;left:-999rem}.skip:focus{left:1rem;top:1rem;background:var(--card);padding:.5rem 1rem;z-index:1}\
.top{display:flex;align-items:center;justify-content:space-between;gap:1rem;padding-top:1.25rem;padding-bottom:1.25rem}\
.brand{display:inline-flex;align-items:center;gap:.6rem;color:var(--text);text-decoration:none;\
font-weight:700;font-size:1.2rem;letter-spacing:-.01em}.brand .w{color:var(--accent)}\
.top nav{display:flex;gap:1rem;font-size:.95rem}.top nav a{color:var(--muted);text-decoration:none;white-space:nowrap}\
.top nav a:hover{color:var(--text)}\
.hero{display:grid;gap:2.5rem;align-items:center;padding-top:2.5rem}\
@media(min-width:60rem){.hero{grid-template-columns:1.05fr 1fr;padding-top:4.5rem;margin-bottom:5rem}}\
.eyebrow{display:inline-block;margin:0 0 1rem;padding:.25rem .75rem;border:1px solid var(--line);\
border-radius:99rem;color:var(--muted);font-size:.85rem;background:rgba(20,24,33,.7)}\
h1{margin:0;font-size:clamp(2.75rem,7vw,4.75rem);line-height:1.02;letter-spacing:-.035em}\
.grad{background:linear-gradient(100deg,#fff 10%,#c9bdff 55%,#5eead4);-webkit-background-clip:text;\
background-clip:text;color:transparent}\
.lead{font-size:1.25rem;color:#c8cedb;max-width:34rem;margin:1.25rem 0 2rem}\
.button{display:inline-block;padding:.95rem 1.4rem;border-radius:.8rem;color:#fff;font-weight:700;\
text-decoration:none;background:linear-gradient(135deg,#6d4aff,#4b55f0);\
box-shadow:0 10px 30px -10px rgba(109,74,255,.8),inset 0 1px 0 rgba(255,255,255,.18)}\
.button:hover{color:#fff;filter:brightness(1.1)}\
.fine{color:var(--muted);font-size:.9rem;max-width:34rem;margin:1rem 0 0}\
.facts{list-style:none;padding:0;margin:2rem 0 0;display:flex;flex-wrap:wrap;gap:.5rem}\
.facts li{padding:.35rem .8rem;border-radius:99rem;background:var(--card);border:1px solid var(--line);\
font-size:.85rem;color:#c8cedb}\
.window{border-radius:.9rem;overflow:hidden;border:1px solid #2b3142;background:#0e1016;\
box-shadow:0 30px 80px -20px rgba(0,0,0,.8),0 0 0 1px rgba(169,150,255,.08)}\
.window .strip{display:flex;gap:.4rem;align-items:flex-end;padding:.5rem .6rem 0;background:#0e1016}\
.window .tab{background:#1a1d27;color:var(--text);font-size:.8rem;padding:.4rem .9rem;\
border-radius:.5rem .5rem 0 0;box-shadow:inset 0 2px 0 #8b6cff}\
.window .plus{color:var(--muted);font-size:.85rem;padding:.3rem .5rem}\
.window .row{display:flex;gap:.5rem;align-items:center;padding:.45rem .6rem;background:#1a1d27;\
color:var(--muted);font-size:.8rem}\
.window .field{flex:1;padding:.3rem .8rem;border-radius:99rem;background:#0f1118;border:1px solid #2e3342;\
color:var(--text);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}\
.window img{display:block;width:100%;height:auto}\
main h2{font-size:1.6rem;letter-spacing:-.02em;margin:0 0 .4rem}\
.intro{color:var(--muted);margin:0 0 1.5rem;max-width:44rem}\
section{margin-bottom:4rem}\
.featured,.pages{list-style:none;padding:0;margin:0;display:grid;gap:1.25rem}\
.featured{grid-template-columns:repeat(auto-fill,minmax(19rem,1fr))}\
.pages{grid-template-columns:repeat(auto-fill,minmax(16rem,1fr))}\
.featured li,.pages li{display:flex;flex-direction:column;background:linear-gradient(180deg,var(--card2),var(--card));\
border:1px solid var(--line);border-radius:1rem;padding:.75rem;transition:border-color .15s,transform .15s}\
.featured li:hover,.pages li:hover{border-color:#4a3fa0;transform:translateY(-2px)}\
.featured img,.pages img,.shot{display:block;width:100%;aspect-ratio:16/10;object-fit:cover;\
border-radius:.65rem;background:#0e1016}\
.shot{display:grid;place-items:center;font-size:3rem;font-weight:800;color:#c9bdff;\
background:radial-gradient(circle at 30% 20%,rgba(139,108,255,.45),transparent 60%),#10131b}\
h3{font-size:1.15rem;margin:.85rem .25rem .25rem}h3 a{color:var(--text);text-decoration:none}\
h3 a:hover{color:var(--accent)}\
.featured h3{font-size:1.35rem}\
li p{margin:.25rem .25rem .5rem;color:#c8cedb;font-size:.95rem}\
.pages li>p:not(.open){display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden;\
color:var(--muted);font-size:.9rem}\
.open{margin-top:auto!important;padding-top:.5rem;font-size:.85rem;color:var(--muted)}\
.open a{display:block;overflow-wrap:anywhere;font-family:ui-monospace,\"Cascadia Mono\",Consolas,monospace}\
.featured .open{font-size:.9rem}\
.doc{max-width:46rem;padding-top:1rem;padding-bottom:4rem}\
.doc .card{background:var(--card);border:1px solid var(--line);border-radius:1rem;padding:1.25rem 1.5rem}\
.doc .card>img{display:block;width:100%;height:auto;margin:1rem 0;border-radius:.6rem}\
.doc h1{font-size:2.4rem;margin:1rem 0 .5rem}.doc h2{font-size:1.4rem}\
.doc .open{font-size:1rem;margin:0;padding:0}.doc .open a{display:inline-block;margin-left:.35rem;padding:.4rem .85rem;\
border-radius:.6rem;background:var(--button);color:#fff;text-decoration:none}\
footer{border-top:1px solid var(--line);color:var(--muted);font-size:.9rem;padding-top:1.5rem;padding-bottom:3rem;margin-top:2rem}\
footer p{margin:.3rem 0;overflow-wrap:anywhere}";

/// The mark and word of VyberWeb, drawn here: a rounded square with a V,
/// and the name. Nobody else's mark.
const BRAND: &str = "<a class=\"brand\" href=\"/\" aria-label=\"VyberWeb, förstasidan\">\
<svg width=\"30\" height=\"30\" viewBox=\"0 0 32 32\" aria-hidden=\"true\" focusable=\"false\">\
<defs><linearGradient id=\"vg\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\">\
<stop offset=\"0\" stop-color=\"#8b6cff\"/><stop offset=\"1\" stop-color=\"#2dd4bf\"/></linearGradient></defs>\
<rect width=\"32\" height=\"32\" rx=\"9\" fill=\"url(#vg)\"/>\
<path d=\"M9.5 10.5 16 22.5l6.5-12\" fill=\"none\" stroke=\"#fff\" stroke-width=\"3.4\" \
stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>\
<span>Vyber<span class=\"w\">Web</span></span></a>";

/// A document with `title`, in `lang`, around `body`.
fn document(lang: &str, title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"dark\">\n<title>{title}</title>\n\
         <style>{STYLE}</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        lang = escape(lang),
        title = escape(title),
    )
}

/// The top of every page: the mark, and where else to go.
fn header() -> String {
    format!(
        "<header class=\"wrap top\">\n{BRAND}\n<nav aria-label=\"Sajten\">\
         <a href=\"/#sidor\">Sidor</a><a href=\"{DOWNLOAD}\">Ladda ner</a>\
         <a href=\"{SOURCE}\">GitHub</a></nav>\n</header>\n"
    )
}

/// The `<img>` of a preview of `name` rendered by `vy-cli` at the URL
/// path `src`.
fn preview_img(src: &str, name: &str, lazy: bool) -> String {
    format!(
        "<img src=\"{}\" alt=\"Förhandsvisning av {}, ritad av vy-cli\"{}>\n",
        escape(src),
        escape(name),
        if lazy { " loading=\"lazy\"" } else { "" }
    )
}

/// "Open in VyberWeb" with the page's `vy://` address.
fn open_line(addr: &str) -> String {
    let addr = escape(addr);
    format!("<p class=\"open\">Öppna i VyberWeb: <a href=\"{addr}\">{addr}</a></p>\n")
}

/// The whole fallback page for a package at `vy_address`; `preview` is
/// the URL path of its preview image when one exists.
pub fn page(
    manifest: &Manifest,
    vy_address: &str,
    identity: &Hash,
    preview: Option<&str>,
) -> String {
    let body = match &manifest.fallback {
        Some(md) => markdown(md),
        None => format!(
            "<h1>{}</h1>\n<p>{}</p>\n",
            escape(&manifest.name),
            escape(&manifest.summary)
        ),
    };
    let preview = preview
        .map(|src| preview_img(src, &manifest.name, false))
        .unwrap_or_default();
    let main = format!(
        "{header}<main class=\"wrap doc\">\n<div class=\"card\">\n{open}{preview}{body}</div>\n\
         <footer>\n<p>Det här är en Vy-sida: en WebAssembly-modul som ritar sig själv i VyberWeb. \
         Webbläsaren visar reservtexten ur manifestet.</p>\n\
         <p>Paket: {identity}</p>\n<p><a href=\"/\">Alla sidor</a> · \
         <a href=\"{DOWNLOAD}\">Ladda ner VyberWeb för Windows (provbygge)</a></p>\n\
         </footer>\n</main>\n",
        header = header(),
        open = open_line(vy_address),
        identity = identity,
    );
    document(&manifest.lang, &manifest.name, &main)
}

/// One package on the index page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    /// Package name: the request path without the leading slash.
    pub name: &'a str,
    /// The manifest, for its `name`, `summary` and `lang`.
    pub manifest: &'a Manifest,
    /// URL path of the preview image when one exists.
    pub preview: Option<String>,
}

/// A card of one package: its preview or a ground with its initial, its
/// name over `text`, and "open in VyberWeb".
fn card(host: &str, e: &Entry<'_>, text: &str, lazy: bool) -> String {
    let href = escape(&format!("/{}", e.name));
    let title = escape(&e.manifest.name);
    let shot = match e.preview.as_deref() {
        Some(src) => format!(
            "<a href=\"{href}\">{}</a>\n",
            preview_img(src, &e.manifest.name, lazy)
        ),
        None => {
            let initial: String = e.manifest.name.chars().take(1).collect();
            format!(
                "<a href=\"{href}\" tabindex=\"-1\" aria-hidden=\"true\">\
                 <span class=\"shot\">{}</span></a>\n",
                escape(&initial)
            )
        }
    };
    format!(
        "<li lang=\"{lang}\">\n{shot}<h3><a href=\"{href}\">{title}</a></h3>\n<p>{text}</p>\n{open}</li>\n",
        lang = escape(&e.manifest.lang),
        text = escape(text),
        open = open_line(&format!("vy://{host}/{}", e.name)),
    )
}

/// The front page: VyberWeb, what it is and where it is downloaded, the
/// [`FEATURED`] pages the site has, and every package with its name,
/// summary, "open in VyberWeb" link and preview, for the host `host` of
/// the `vy://` links.
pub fn index(host: &str, entries: &[Entry<'_>]) -> String {
    let featured: Vec<(&Entry<'_>, &str)> = FEATURED
        .iter()
        .filter_map(|(name, line)| entries.iter().find(|e| e.name == *name).map(|e| (e, *line)))
        .collect();
    // The window in the hero shows the first lifted-out page that has a
    // picture; the same page has a card below, so the picture is
    // decoration here.
    let window = featured
        .iter()
        .find_map(|(e, _)| e.preview.as_deref().map(|src| (e, src)))
        .map(|(e, src)| {
            format!(
                "<div class=\"window\" aria-hidden=\"true\">\n<div class=\"strip\">\
                 <span class=\"tab\">{title}</span><span class=\"plus\">+</span></div>\n\
                 <div class=\"row\"><span>‹ › ↻</span><span class=\"field\">vy://{host}/{name}\
                 </span></div>\n<img src=\"{src}\" alt=\"\">\n</div>\n",
                title = escape(&e.manifest.name),
                host = escape(host),
                name = escape(e.name),
                src = escape(src),
            )
        })
        .unwrap_or_default();
    let mut lifted = String::new();
    for (e, line) in &featured {
        lifted.push_str(&card(host, e, line, false));
    }
    let lifted = if lifted.is_empty() {
        lifted
    } else {
        format!(
            "<section class=\"wrap\" aria-labelledby=\"prova\">\n<h2 id=\"prova\">Prova först</h2>\n\
             <p class=\"intro\">Öppna adressen i VyberWeb, eller läs reservtexten här.</p>\n\
             <ul class=\"featured\">\n{lifted}</ul>\n</section>\n"
        )
    };
    let mut items = String::new();
    for e in entries {
        items.push_str(&card(host, e, &e.manifest.summary, true));
    }
    let main = format!(
        "<a class=\"skip\" href=\"#sidor\">Till alla sidor</a>\n{header}<main>\n\
         <section class=\"wrap hero\" aria-labelledby=\"rubrik\">\n<div>\n\
         <p class=\"eyebrow\">Provbygge för Windows</p>\n\
         <h1 id=\"rubrik\"><span class=\"grad\">VyberWeb</span></h1>\n\
         <p class=\"lead\">Webben utan HTML, CSS och JavaScript. Sidorna är små program som ritar \
         sig själva och körs i en sandlåda.</p>\n\
         <p><a class=\"button\" href=\"{DOWNLOAD}\">Ladda ner VyberWeb för Windows (provbygge)</a></p>\n\
         <p class=\"fine\">En zip-fil från GitHub. Packa upp den och starta en av filerna i mappen \
         VyberWeb. Programmet är inte signerat, så Windows kan fråga först.</p>\n\
         <ul class=\"facts\"><li>Sidor i WebAssembly</li>\
         <li>Ritar sig själva</li><li>Bara det du tillåter</li></ul>\n\
         </div>\n{window}</section>\n{lifted}\
         <section class=\"wrap\" aria-labelledby=\"sidor\">\n<h2 id=\"sidor\">Alla sidor</h2>\n\
         <p class=\"intro\">{count} sidor på {host}. Varje sida är en WebAssembly-modul som ritar sig \
         själv i VyberWeb; webbläsaren visar förhandsvisningen och reservtexten ur manifestet.</p>\n\
         <ul class=\"pages\">\n{items}</ul>\n</section>\n</main>\n\
         <footer class=\"wrap\">\n<p>Utgivarnyckel: <a href=\"/.well-known/vy-key\">/.well-known/vy-key</a></p>\n\
         <p>Källkoden: <a href=\"{SOURCE}\">{SOURCE}</a></p>\n\
         <p>Sajten har ingen spårning och hämtar inget från andra sajter.</p>\n</footer>\n",
        header = header(),
        count = entries.len(),
        host = escape(host),
    );
    document("sv", &format!("VyberWeb – sidor på {host}"), &main)
}

/// A short HTML page for an address that has no package.
pub fn not_found(path: &str) -> String {
    let main = format!(
        "{header}<main class=\"wrap doc\">\n<h1>Ingen sida här</h1>\n\
         <p>Det finns inget Vy-paket på <code>{}</code>.</p>\n<p><a href=\"/\">Alla sidor</a></p>\n</main>\n",
        escape(path),
        header = header(),
    );
    document("sv", "Ingen sida", &main)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_subset() {
        let html = markdown("# Rubrik\n\nEtt stycke\npå två rader.\n\n## Under <b>\n\nSista.");
        assert_eq!(
            html,
            "<h1>Rubrik</h1>\n<p>Ett stycke på två rader.</p>\n<h2>Under &lt;b&gt;</h2>\n<p>Sista.</p>\n"
        );
        assert_eq!(markdown("#hashtag"), "<p>#hashtag</p>\n");
        assert_eq!(markdown("   "), "");
    }

    #[test]
    fn escapes_everything() {
        assert_eq!(
            escape("<a href=\"x\">&'"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
        assert!(not_found("/<script>").contains("&lt;script&gt;"));
    }

    /// The index escapes every manifest field and the host, links each
    /// package both ways and shows a preview only where one exists.
    #[test]
    fn index_escapes_and_links() {
        let draft = vy_manifest::Draft::from_json(include_str!(
            "../../../conformance/manifests/hello.json"
        ))
        .unwrap();
        let mut hostile = draft.clone();
        hostile.name = "<b>Namn</b> & \"citat\"".into();
        hostile.summary = "<script>alert(1)</script>".into();
        let plain = draft.finish(&[], &[]);
        let hostile = hostile.finish(&[], &[]);
        let entries = [
            Entry {
                name: "hello",
                manifest: &plain,
                preview: Some("/_previews/hello.png".into()),
            },
            Entry {
                name: "docs/x",
                manifest: &hostile,
                preview: None,
            },
        ];
        let html = index("vy.example:8443", &entries);
        assert!(html.contains("<title>VyberWeb – sidor på vy.example:8443</title>"));
        assert!(html.contains("2 sidor"));
        assert!(html.contains("<h3><a href=\"/hello\">Hej från Vy</a></h3>"));
        assert!(html.contains("href=\"vy://vy.example:8443/hello\""));
        assert!(html.contains("href=\"vy://vy.example:8443/docs/x\""));
        assert!(html.contains("<a href=\"/hello\"><img src=\"/_previews/hello.png\""));
        assert_eq!(html.matches("<img").count(), 1, "no preview for docs/x");
        assert!(html.contains("&lt;b&gt;Namn&lt;/b&gt; &amp; &quot;citat&quot;"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("<b>"));
        assert!(
            !html.contains("class=\"featured\""),
            "none of FEATURED here"
        );
        let page = page(&plain, "vy://vy.example/hello", &plain.identity(), None);
        assert!(!page.contains("<img"));
        let page = page_with_preview(&plain);
        assert!(page.contains("<img src=\"/_previews/hello.png\""));
    }

    /// The front page for browsers: VyberWeb, what it is, the download of
    /// the test build, and the lifted-out pages the site has, each with
    /// its `vy://` address and picture (or a ground for want of one), in
    /// the order of [`FEATURED`]. One document: no script, no `<link>`,
    /// nothing from another site but the two plain links to GitHub.
    #[test]
    fn the_front_page_is_vyberweb() {
        let draft = vy_manifest::Draft::from_json(include_str!(
            "../../../conformance/manifests/hello.json"
        ))
        .unwrap();
        let named = |name: &str| {
            let mut d = draft.clone();
            d.name = name.into();
            d.finish(&[], &[])
        };
        let (arena, brev, hello) = (named("Arena"), named("Brev"), named("Hej"));
        let entries = [
            Entry {
                name: "hello",
                manifest: &hello,
                preview: Some("/_previews/hello.png".into()),
            },
            Entry {
                name: "brev",
                manifest: &brev,
                preview: None,
            },
            Entry {
                name: "arena",
                manifest: &arena,
                preview: Some("/_previews/arena.png".into()),
            },
        ];
        let html = index("www.vyber.se", &entries);
        assert!(html.contains("<h1 id=\"rubrik\"><span class=\"grad\">VyberWeb</span></h1>"));
        assert!(html.contains("Webben utan HTML, CSS och JavaScript."));
        assert!(html.contains("sandlåda"));
        assert!(html.contains(&format!(
            "<a class=\"button\" href=\"{DOWNLOAD}\">Ladda ner VyberWeb för Windows (provbygge)</a>"
        )));
        let (_, lifted) = html.split_once("<ul class=\"featured\">").unwrap();
        let (lifted, _) = lifted.split_once("</ul>").unwrap();
        let a = lifted.find("vy://www.vyber.se/arena").unwrap();
        let b = lifted.find("vy://www.vyber.se/brev").unwrap();
        assert!(a < b, "in the order of FEATURED");
        assert!(!lifted.contains("/hello"), "hello is not lifted out");
        assert!(lifted.contains("<span class=\"shot\">B</span>"));
        assert!(lifted.contains(FEATURED[0].1) && lifted.contains(FEATURED[1].1));
        // The window in the hero shows Arena, as decoration.
        assert!(html.contains("<span class=\"field\">vy://www.vyber.se/arena</span>"));
        assert!(html.contains("<img src=\"/_previews/arena.png\" alt=\"\">"));
        assert!(html.contains("3 sidor på www.vyber.se"));
        for page in ["hello", "brev", "arena"] {
            let open = format!(
                "Öppna i VyberWeb: <a href=\"vy://www.vyber.se/{page}\">vy://www.vyber.se/{page}</a>"
            );
            assert!(html.matches(&open).count() >= 1, "{page}");
        }
        for never in [
            "<script",
            "<link",
            "@import",
            "url(http",
            "src=\"http",
            "<iframe",
        ] {
            assert!(!html.contains(never), "{never}");
        }
        let outside: Vec<&str> = html
            .split("href=\"")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .filter(|h| h.starts_with("http"))
            .collect();
        assert!(
            outside.iter().all(|h| *h == DOWNLOAD || *h == SOURCE),
            "{outside:?}"
        );
        assert!(html.contains("ingen spårning"));
    }

    fn page_with_preview(m: &Manifest) -> String {
        page(
            m,
            "vy://vy.example/hello",
            &m.identity(),
            Some("/_previews/hello.png"),
        )
    }
}
