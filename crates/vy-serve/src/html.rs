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
    "https://github.com/hammandevab/vy/releases/download/provbygge/VyberWeb-installera.exe";

/// The same build as a folder, with the example pages and the tools for
/// whoever builds pages.
pub const FOLDER: &str =
    "https://github.com/hammandevab/vy/releases/download/provbygge/VyberWeb-Windows-provbygge.zip";

/// The project on GitHub: a plain link, nothing loaded from there.
pub const SOURCE: &str = "https://github.com/hammandevab/vy";

/// The pages the front page lifts out, in order, with a line each: those
/// of them the site has (the manifests' summaries are long).
pub const FEATURED: [(&str, &str); 5] = [
    (
        "kullen",
        "Fyren på toppen har slocknat, och den vaktas. Ett litet spel i 3D, ensam eller med tre \
         vänner, där varje figur och sten är skriven som kod.",
    ),
    (
        "glantan",
        "En skogsglänta i morgondimma, med en bäck och en hjort som lyssnar när du kommer. Hela \
         platsen är gjord ur ett recept på en sida.",
    ),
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

/// A page the site shows first, large, and that may be on a server of its
/// own: the site says so in [`crate::FLAGSHIPS`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flagship {
    pub name: String,
    pub line: String,
    /// URL path of its picture on this site.
    pub image: String,
    /// `https://`: its web view.
    pub browser: String,
    /// Its `vy://` address.
    pub address: String,
}

/// What the site shows first: its flagships, and which of its own packages
/// come after them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Front {
    pub flagships: Vec<Flagship>,
    pub pages: Vec<String>,
}

/// The style of every page: light, in the manner of a Scandinavian studio.
/// Paper, ink, hairlines on a grid, and one accent (a deep spruce, as in
/// VyberWeb's window) for the download and the `vy://` links. Heavy
/// grotesque headings from the system's own faces (Helvetica Neue on a
/// Mac, Segoe UI on Windows), nothing fetched; no gradient, no shadow.
const STYLE: &str = "\
:root{color-scheme:light;--paper:#fff;--stone:#f0f0ed;--rule:#d4d4cf;--ink:#1a1a18;--muted:#62625c;\
--accent:#1f5f45;--deep:#174a36;\
--sans:\"Helvetica Neue\",\"Segoe UI\",system-ui,-apple-system,Roboto,Arial,sans-serif}\
*{box-sizing:border-box}\
body{margin:0;background:var(--paper);color:var(--ink);font:17px/1.55 var(--sans)}\
a{color:var(--ink);text-decoration-thickness:1px;text-underline-offset:.2em}a:hover{color:var(--accent)}\
a:focus-visible{outline:2px solid var(--accent);outline-offset:3px}\
.wrap{width:min(72rem,100% - 2.5rem);margin-left:auto;margin-right:auto}\
.skip{position:absolute;left:-999rem}.skip:focus{left:1rem;top:1rem;background:var(--paper);padding:.5rem 1rem;z-index:1}\
.top{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:.5rem 2rem;\
padding:1.4rem 0 1.2rem;border-bottom:1px solid var(--rule)}\
.brand{display:inline-flex;align-items:center;gap:.55rem;font-weight:800;font-size:1.15rem;letter-spacing:-.02em;text-decoration:none}\
.top nav{display:flex;gap:clamp(1rem,3vw,1.75rem);font-size:.95rem}.top nav a{text-decoration:none}.top nav a:hover{text-decoration:underline}\
.hero{padding:clamp(2.5rem,8vw,6.5rem) 0 clamp(3rem,7vw,6rem)}\
h1{margin:0 0 0 -.025em;font-size:clamp(3.75rem,15.5vw,12.5rem);line-height:.9;font-weight:800;letter-spacing:-.055em}\
.intro{display:grid;gap:2rem 3rem;margin-top:clamp(2rem,5vw,3.5rem);padding-top:1.5rem;border-top:2px solid var(--ink)}\
@media(min-width:56rem){.intro{grid-template-columns:7fr 5fr}}\
.lead{margin:0;font-size:clamp(1.35rem,2.4vw,1.85rem);line-height:1.3;letter-spacing:-.012em;max-width:30ch}\
.get{margin:.35rem 0 0}\
.button{display:inline-block;padding:1rem 1.35rem;background:var(--accent);color:#fff;font-weight:700;\
text-decoration:none;border-radius:2px}\
.button:hover{background:var(--deep);color:#fff}.button:focus-visible{outline:3px solid var(--ink)}\
.fine{color:var(--muted);font-size:.9rem;margin:1rem 0 0;max-width:30rem}\
.list{padding-bottom:clamp(3rem,7vw,5.5rem)}\
.head{display:grid;gap:.5rem 3rem;padding-top:1.1rem;margin-bottom:2rem;border-top:2px solid var(--ink)}\
@media(min-width:56rem){.head{grid-template-columns:7fr 5fr}}\
h2{margin:0;font-size:clamp(1.6rem,3vw,2.3rem);line-height:1.1;font-weight:800;letter-spacing:-.03em}\
.head p{margin:.2rem 0 0;color:var(--muted);max-width:34rem}\
.featured,.pages{list-style:none;padding:0;margin:0;display:grid;gap:2.75rem 1.5rem}\
.featured{grid-template-columns:repeat(auto-fill,minmax(18rem,1fr))}\
.pages{grid-template-columns:repeat(auto-fill,minmax(14rem,1fr));gap:2.25rem 1.5rem}\
.featured li,.pages li{display:flex;flex-direction:column}\
.featured img,.pages img,.shot{display:block;width:100%;aspect-ratio:16/10;object-fit:cover;\
border:1px solid var(--rule);background:var(--stone)}\
.shot{display:grid;place-items:center;font-size:3.5rem;font-weight:800;letter-spacing:-.04em;color:var(--muted)}\
.pages h2,.featured h2,h3{font-weight:700;font-size:1.2rem;line-height:1.25;letter-spacing:-.01em;margin:1rem 0 .3rem}h3 a,.pages h2 a,.featured h2 a{text-decoration:none}\
.featured h2,.featured h3{font-size:1.45rem}\
li p{margin:0 0 .75rem}\
.pages li>p:not(.open){display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden;\
color:var(--muted);font-size:.92rem}\
.open{margin-top:auto!important;font-size:.85rem;color:var(--muted)}\
.open a{display:block;overflow-wrap:anywhere;color:var(--accent)}\
.first{display:grid;gap:.75rem 3rem;align-items:end;padding:clamp(1.75rem,4vw,3rem) 0 clamp(1.5rem,3vw,2.25rem)}\
@media(min-width:56rem){.first{grid-template-columns:auto 1fr}}\
.first h1{font-size:clamp(3rem,8vw,6.5rem)}.first .lead{max-width:34ch;padding-bottom:.2rem}\
.wide{width:min(110rem,100% - 2.5rem);margin:0 auto}\
.flagships{list-style:none;padding:0;display:grid;gap:3rem clamp(1.25rem,2vw,2rem)}\
@media(min-width:52rem){.flagships{grid-template-columns:repeat(2,1fr)}}\
.flagships img{display:block;width:100%;height:auto;aspect-ratio:16/10;object-fit:cover;background:var(--stone)}\
.flagships h2{font-size:clamp(1.9rem,3.6vw,3.1rem);margin:1.1rem 0 .35rem}.flagships h2 a{text-decoration:none}\
.flagships p{max-width:44ch}.play{display:flex;flex-wrap:wrap;align-items:center;gap:.75rem 1.5rem;margin:1.1rem 0 0!important}\
.play .button{min-width:9rem;text-align:center;font-size:1.1rem}.play a:not(.button){color:var(--accent)}\
.more{display:grid;gap:3rem;margin-top:clamp(3.5rem,8vw,6.5rem);padding-top:1.75rem;border-top:2px solid var(--ink)}\
@media(min-width:52rem){.more{grid-template-columns:repeat(2,1fr)}}\
.more .featured{grid-template-columns:1fr}.more .featured img{max-height:20rem}.more .get,.head .get{margin-top:1.25rem}.head .fine{margin-top:1rem}\
.head h1{font-size:clamp(2.25rem,6vw,3.5rem);line-height:1.05;letter-spacing:-.035em}\
.doc{padding:2.5rem 0 4rem}.doc>*{max-width:46rem}\
.doc h1{font-size:clamp(2.25rem,6vw,3.5rem);line-height:1.05;letter-spacing:-.035em;margin:1.5rem 0 1rem}\
.doc h2{font-size:1.4rem;margin:1.5rem 0 .5rem}\
.doc .card>img{display:block;width:100%;height:auto;margin:1.5rem 0;border:1px solid var(--rule)}\
.doc .open{font-size:1rem;margin:0}.doc .open a{display:inline-block;margin-left:.4rem;padding:.5rem .85rem;\
background:var(--accent);color:#fff;text-decoration:none;border-radius:2px}\
.doc .open.web{margin-top:.6rem}.doc .open.web a{background:var(--paper);color:var(--accent);\
border:1px solid var(--accent);padding:calc(.5rem - 1px) calc(.85rem - 1px)}.doc .open.web a:hover{color:var(--deep)}\
.needs{border-left:3px solid var(--accent);padding:.2rem 0 .2rem 1rem;margin:1.5rem 0}\
footer{border-top:1px solid var(--rule);color:var(--muted);font-size:.9rem;padding:1.5rem 0 3rem;margin-top:1rem;\
display:grid;gap:.4rem 3rem}\
@media(min-width:56rem){footer.wrap{grid-template-columns:repeat(3,1fr)}}\
footer p{margin:0;overflow-wrap:anywhere}footer a{color:var(--muted)}";

/// The mark (`assets/logga/vy.svg`, drawn by `tools/logga/gor.py`), served
/// at [`ICON_PATH`].
pub const ICON: &str = include_str!("../../../assets/logga/vy.svg");
/// Where the mark is, for the browser's tab and for the top of each page.
pub const ICON_PATH: &str = "/favicon.svg";

/// The one `<link>` of a page: the mark, from this site.
const ICON_LINK: &str = "<link rel=\"icon\" href=\"/favicon.svg\" type=\"image/svg+xml\">";
/// The mark in [`BRAND`]. The word after it says what it is.
#[cfg(test)]
const MARK: &str = "<img src=\"/favicon.svg\" alt=\"\" width=\"26\" height=\"26\">";

/// `page` without the mark, for what the tests say of everything else.
#[cfg(test)]
pub(crate) fn unmarked(page: &str) -> String {
    page.replacen(ICON_LINK, "", 1).replacen(MARK, "", 1)
}

/// The name of VyberWeb after its mark, linking home. The picture says
/// nothing the word does not.
const BRAND: &str = "<a class=\"brand\" href=\"/\" aria-label=\"VyberWeb, förstasidan\">\
     <img src=\"/favicon.svg\" alt=\"\" width=\"26\" height=\"26\">VyberWeb</a>";

/// A document with `title`, in `lang`, around `body`.
fn document(lang: &str, title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"light\">\n{ICON_LINK}\n<title>{title}</title>\n\
         <style>{STYLE}</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        lang = escape(lang),
        title = escape(title),
    )
}

/// The top of every page: the mark, and where else to go.
fn header() -> String {
    header_with("")
}

/// The same with a link more, first.
fn header_with(more: &str) -> String {
    format!(
        "<header class=\"wrap top\">\n{BRAND}\n<nav aria-label=\"Sajten\">\
         {more}<a href=\"/#sidor\">Sidor</a><a href=\"{DOWNLOAD}\">Ladda ner</a>\
         <a href=\"{SOURCE}\">Källkod</a></nav>\n</header>\n"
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

/// "Open in VyberWeb" with the page's `vy://` address, and beside it
/// "Open in the browser" with the web view's address (docs/webb/W2.md)
/// when the web view runs the page.
fn open_lines(addr: &str, browser: Option<&str>) -> String {
    let addr = escape(addr);
    let mut lines =
        format!("<p class=\"open\">Öppna i VyberWeb: <a href=\"{addr}\">{addr}</a></p>\n");
    if let Some(href) = browser {
        lines.push_str(&format!(
            "<p class=\"open web\">Utan VyberWeb: <a href=\"{}\">Öppna i webbläsaren</a></p>\n",
            escape(href)
        ));
    }
    lines
}

/// The whole fallback page for a package at `vy_address`; `preview` is
/// the URL path of its preview image when one exists, `browser` the web
/// view's address for it when the web view runs it.
pub fn page(
    manifest: &Manifest,
    vy_address: &str,
    identity: &Hash,
    preview: Option<&str>,
    browser: Option<&str>,
) -> String {
    fallback(
        manifest,
        &open_lines(vy_address, browser),
        identity,
        preview,
    )
}

/// What the web view's address shows for a page it does not run
/// (docs/webb/W2.md): the fallback page, and above it why the page needs
/// VyberWeb, with where to download it.
pub fn needs_vyberweb(
    manifest: &Manifest,
    vy_address: &str,
    identity: &Hash,
    preview: Option<&str>,
    why: &str,
) -> String {
    let top = format!(
        "<p class=\"needs\">Den här sidan behöver VyberWeb: {}. \
         <a href=\"{DOWNLOAD}\">Ladda ner VyberWeb för Windows</a></p>\n{}",
        escape(why),
        open_lines(vy_address, None)
    );
    fallback(manifest, &top, identity, preview)
}

/// The fallback page with `top` above the preview and the text.
fn fallback(manifest: &Manifest, top: &str, identity: &Hash, preview: Option<&str>) -> String {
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
         <p>Paket: {identity}</p>\n<p><a href=\"/\">Till första sidan</a></p>\n\
         <p><a href=\"{DOWNLOAD}\">Ladda ner VyberWeb för Windows</a></p>\n\
         </footer>\n</main>\n",
        header = header(),
        open = top,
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
    /// The web view's address for the package when it runs it
    /// (docs/webb/W2.md).
    pub browser: Option<String>,
}

/// A card of one package: its preview or a ground with its initial, its
/// name over `text`, and "open in VyberWeb".
fn card(host: &str, e: &Entry<'_>, text: &str, lazy: bool, h: &str) -> String {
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
        "<li lang=\"{lang}\">\n{shot}<{h}><a href=\"{href}\">{title}</a></{h}>\n<p>{text}</p>\n{open}</li>\n",
        lang = escape(&e.manifest.lang),
        text = escape(text),
        open = open_lines(&format!("vy://{host}/{}", e.name), e.browser.as_deref()),
    )
}

/// A flagship: its picture as wide as there is room, and one thing to do.
fn flagship(f: &Flagship) -> String {
    let (name, web, vy) = (escape(&f.name), escape(&f.browser), escape(&f.address));
    format!(
        "<li>\n<a href=\"{web}\"><img src=\"{image}\" alt=\"{name}\" width=\"1440\" height=\"900\"></a>\n\
         <h2><a href=\"{web}\">{name}</a></h2>\n<p>{line}</p>\n\
         <p class=\"play\"><a class=\"button\" href=\"{web}\" aria-label=\"Spela {name}\">Spela</a>\
         <a href=\"{vy}\" aria-label=\"Öppna i VyberWeb: {name}\">Öppna i VyberWeb</a></p>\n</li>\n",
        image = escape(&f.image),
        line = escape(&f.line),
    )
}

/// The front page of a site with flagships: they come first, then the
/// packages the site names, how one gets a key and builds a page of one's
/// own, and the download. Every package is on [`EXAMPLES`].
pub fn front(host: &str, front: &Front, entries: &[Entry<'_>], builds: bool) -> String {
    let flagships: String = front.flagships.iter().map(flagship).collect();
    let named = front.pages.iter();
    let own: String = named
        .filter_map(|name| {
            let line = FEATURED.iter().find(|(n, _)| n == name).map(|(_, l)| *l);
            let e = entries.iter().find(|e| e.name == name)?;
            Some(card(
                host,
                e,
                line.unwrap_or(&e.manifest.summary),
                true,
                "h2",
            ))
        })
        .collect();
    let own = match own.is_empty() {
        true => own,
        false => format!("<ul class=\"featured\">\n{own}</ul>\n"),
    };
    let build = if builds {
        "<div>\n<h2 id=\"bygg\">Bygg en egen</h2>\n\
         <p>Berätta för Claude vad du vill ha: ett spel, en sida, ett verktyg. Claude bygger det och lägger ut \
         det på en länk du kan skicka till vem som helst.</p>\n\
         <p class=\"get\"><a class=\"button\" href=\"/bygg\">Hämta din nyckel</a></p>\n\
         <p class=\"fine\">Den kostar inget. Du behöver ett Vy-ID, som tar ett par sekunder att skapa, och ett \
         konto hos Claude.</p>\n</div>\n"
    } else {
        ""
    };
    let main = format!(
        "<a class=\"skip\" href=\"#sidor\">Till spelen</a>\n{header}<main>\n\
         <section class=\"wrap first\" aria-labelledby=\"rubrik\">\n\
         <h1 id=\"rubrik\">VyberWeb</h1>\n\
         <p class=\"lead\">Spel och sidor som ritar sig själva. Inget att installera: tryck Spela.</p>\n\
         </section>\n\
         <ul class=\"wide flagships\" id=\"sidor\">\n{flagships}</ul>\n\
         <section class=\"wrap list more\">\n{own}{build}</section>\n\
         <section class=\"wrap list\" aria-labelledby=\"klienten\">\n<div class=\"head\">\
         <h2 id=\"klienten\">Ladda ner VyberWeb</h2>\n<div>\n\
         <p>Med programmet når du också Brev, och spelen ritas direkt på grafikkortet utan en webbläsare emellan.</p>\n\
         <p class=\"get\"><a class=\"button\" href=\"{DOWNLOAD}\">För Windows</a></p>\n\
         <p class=\"fine\">Det är inte signerat än, så Windows kan varna: välj Mer information och sedan Kör ändå. \
         Hellre en mapp med exempel och verktyg? <a href=\"{FOLDER}\">Ladda ner zip-filen</a>.</p>\n\
         </div>\n</div>\n</section>\n</main>\n\
         <footer class=\"wrap\">\n<p><a href=\"{EXAMPLES}\">Exempelsidor</a> för den som bygger</p>\n\
         <p>Källkoden: <a href=\"{SOURCE}\">{SOURCE}</a></p>\n\
         <p>Utgivarnyckel: <a href=\"/.well-known/vy-key\">/.well-known/vy-key</a></p>\n</footer>\n",
        header = header_with(match builds {
            true => "<a href=\"/bygg\">Hämta nyckel</a>",
            false => "",
        }),
    );
    document("sv", "VyberWeb", &main)
}

/// Where a site with flagships has the list of all its packages.
pub const EXAMPLES: &str = "/exempel";

/// Every package of a site that has its own front page ([`front`]).
pub fn examples(host: &str, entries: &[Entry<'_>]) -> String {
    let main = format!(
        "{header}<main>\n{list}</main>\n<footer class=\"wrap\">\n<p><a href=\"/\">Till första sidan</a></p>\n\
         <p>Källkoden: <a href=\"{SOURCE}\">{SOURCE}</a></p>\n</footer>\n",
        header = header(),
        list = every(host, entries, "h1"),
    );
    document("sv", &format!("Exempelsidor på {host}"), &main)
}

/// The list of every package, under a heading that is an `h` element.
fn every(host: &str, entries: &[Entry<'_>], h: &str) -> String {
    let mut items = String::new();
    let under = if h == "h1" { "h2" } else { "h3" };
    for e in entries {
        items.push_str(&card(host, e, &e.manifest.summary, true, under));
    }
    format!(
        "<section class=\"wrap list\" aria-labelledby=\"sidor\">\n<div class=\"head\">\
         <{h} id=\"sidor\">Alla sidor</{h}>\n\
         <p>{count} sidor på {host}. Varje sida är en WebAssembly-modul som ritar sig \
         själv i VyberWeb; webbläsaren visar förhandsvisningen och reservtexten ur manifestet.</p></div>\n\
         <ul class=\"pages\">\n{items}</ul>\n</section>\n",
        count = entries.len(),
        host = escape(host),
    )
}

/// The front page of a site without flagships: VyberWeb, what it is and
/// where it is downloaded, the [`FEATURED`] pages the site has, and every
/// package with its name, summary, "open in VyberWeb" link and preview, for
/// the host `host` of the `vy://` links.
pub fn index(host: &str, entries: &[Entry<'_>], builds: bool) -> String {
    let featured: Vec<(&Entry<'_>, &str)> = FEATURED
        .iter()
        .filter_map(|(name, line)| entries.iter().find(|e| e.name == *name).map(|e| (e, *line)))
        .collect();
    let mut lifted = String::new();
    for (e, line) in &featured {
        lifted.push_str(&card(host, e, line, false, "h3"));
    }
    let lifted = if lifted.is_empty() {
        lifted
    } else {
        format!(
            "<section class=\"wrap list\" aria-labelledby=\"prova\">\n<div class=\"head\">\
             <h2 id=\"prova\">Prova först</h2>\n\
             <p>Öppna adressen i VyberWeb, eller läs reservtexten här.</p></div>\n\
             <ul class=\"featured\">\n{lifted}</ul>\n</section>\n"
        )
    };
    let build = if builds {
        "<section class=\"wrap list\" aria-labelledby=\"bygg\">\n<div class=\"head\">\
         <h2 id=\"bygg\">Bygg en egen</h2>\n\
         <p>Berätta för Claude vad du vill ha. Claude bygger det och lägger ut det här, på en länk du kan \
         skicka till vem som helst.</p></div>\n\
         <p class=\"get\"><a class=\"button\" href=\"/bygg\">Bygg med Claude</a></p>\n</section>\n"
    } else {
        ""
    };
    let main = format!(
        "<a class=\"skip\" href=\"#sidor\">Till alla sidor</a>\n{header}<main>\n\
         <section class=\"wrap hero\" aria-labelledby=\"rubrik\">\n\
         <h1 id=\"rubrik\">VyberWeb</h1>\n<div class=\"intro\">\n\
         <p class=\"lead\">Webben utan HTML, CSS och JavaScript. Sidorna är små program som ritar \
         sig själva och körs i en sandlåda.</p>\n<div>\n\
         <p class=\"get\"><a class=\"button\" href=\"{DOWNLOAD}\">Ladda ner VyberWeb för Windows</a></p>\n\
         <p class=\"fine\">Ett provbygge, som installeras på några sekunder och bara för dig. Det är inte \
         signerat än, så Windows kan varna: välj Mer information och sedan Kör ändå. Hellre en mapp med \
         exempel och verktyg? <a href=\"{FOLDER}\">Ladda ner zip-filen</a>.</p>\n\
         </div>\n</div>\n</section>\n{lifted}{build}\
         {every}</main>\n\
         <footer class=\"wrap\">\n<p>Utgivarnyckel: <a href=\"/.well-known/vy-key\">/.well-known/vy-key</a></p>\n\
         <p>Källkoden: <a href=\"{SOURCE}\">{SOURCE}</a></p>\n\
         <p>Sajten har ingen spårning och hämtar inget från andra sajter.</p>\n</footer>\n",
        header = header(),
        every = every(host, entries, "h2"),
    );
    document("sv", &format!("VyberWeb – sidor på {host}"), &main)
}

/// What the viewer's page says of the package it shows.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub manifest: &'a Manifest,
    /// Where its text is on the site, after the first `/`.
    pub href: &'a str,
    /// Its `vy://` address, when it has one.
    pub address: Option<&'a str>,
    /// Where the viewer's files are.
    pub assets: &'a str,
    /// The host of the site's ID service, in `<meta name="vy-id">`.
    pub id_host: Option<&'a str>,
    /// Whose accounts the site takes, in `<meta name="vy-id-home">`.
    pub home: Option<&'a str>,
    /// The account that published it, when it is a user's page.
    pub by: Option<&'a str>,
}

/// The web view's page for package `name` (docs/webb/W2.md): one row
/// with the site's mark, the page's name, what the viewer says, how to
/// leave the canvas with the keyboard and the page's `vy://` address,
/// and the canvas below it, with a line that the stylesheet shows when
/// the script has not started after a while (granskning 0133). Nothing inline: the stylesheet and the
/// script are the viewer's files under `assets` (`/webb/assets/<v>/`),
/// and the script reads the page's name from the address. `id_host`, when
/// the site is an ID service that pairs browsers (SPEC-7.2.7), is said in
/// `<meta name="vy-id">` for the script, and `home`, the service it takes its
/// accounts from when they are another's, in `<meta name="vy-id-home">`.
pub fn viewer(view: &View<'_>) -> String {
    let View {
        manifest,
        href,
        address,
        assets,
        id_host,
        home,
        by,
    } = *view;
    let title = escape(&manifest.name);
    let lang = escape(&manifest.lang);
    let meta = |name: &str, host: Option<&str>| {
        host.map_or(String::new(), |h| {
            format!("<meta name=\"{name}\" content=\"{}\">\n", escape(h))
        })
    };
    let id = meta("vy-id", id_host) + &meta("vy-id-home", home);
    let open = address.map_or(String::new(), |a| {
        format!(
            "<a class=\"open\" href=\"{}\">Öppna i VyberWeb</a>\n",
            escape(a)
        )
    });
    // Whose page it is, where it cannot draw: the site has not looked at it.
    let by = by.map_or(String::new(), |by| {
        format!(
            "<a class=\"by\" href=\"/{href}\" title=\"Webbplatsen har inte granskat sidan. Här kan du anmäla den.\">av {by}</a>\n",
            href = escape(href),
            by = escape(by),
        )
    });
    format!(
        "<!doctype html>\n<html lang=\"sv\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"light\">\n{id}\
         <title>{title} – VyberWeb i webbläsaren</title>\n\
         {ICON_LINK}\n\
         <link rel=\"stylesheet\" href=\"{assets}webb.css\">\n\
         <script type=\"module\" src=\"{assets}viewer.mjs\"></script>\n</head>\n\
         <body data-state=\"loading\">\n<header class=\"bar\">\n{BRAND}\n\
         <span class=\"name\" lang=\"{lang}\">{title}</span>\n{by}\
         <p id=\"vy-status\" role=\"status\">Laddar sidan …</p>\n\
         <p class=\"exit\" id=\"vy-exit\">F6 eller Ctrl+L (Cmd+L på Mac) tar dig ut ur sidan</p>\n\
         {open}</header>\n\
         <main>\n<canvas id=\"vy\" tabindex=\"0\" lang=\"{lang}\" \
         aria-label=\"{title}, en Vy-sida ritad i webbläsaren\"></canvas>\n\
         <p class=\"stuck\">Startar inte sidan? Webbvisningen behöver JavaScript och \
         WebAssembly, i en ny Chrome eller Edge. Utan dem finns \
         <a href=\"/{href}\">sidans reservtext</a>.</p>\n\
         <noscript><p>Webbvisningen kör sidan med JavaScript och WebAssembly. Utan dem finns \
         <a href=\"/{href}\">sidans reservtext</a>.</p></noscript>\n</main>\n</body>\n</html>\n",
        assets = escape(assets),
        href = escape(href),
    )
}

/// The page where a person logs in, or sees what their account has
/// (docs/identitet/README.md, "I webbläsaren"): its words are the script's,
/// for they depend on whether somebody is logged in here.
pub fn account(page: crate::webb::Account, assets: &str, host: &str) -> String {
    use crate::webb::Account;
    let (title, name, script) = match page {
        Account::LogIn => ("Logga in med Vy-ID", "logga-in", "konto"),
        Account::Mine => ("Ditt Vy-ID", "konto", "konto"),
        Account::Bygg => ("Bygg en egen", "bygg", "bygg"),
        Account::Alla => ("Alla sidor och spel", "alla", "bygg"),
    };
    format!(
        "<!doctype html>\n<html lang=\"sv\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"color-scheme\" content=\"light\">\n\
         <meta name=\"vy-id\" content=\"{host}\">\n\
         <meta name=\"robots\" content=\"noindex\">\n\
         <title>{title}</title>\n\
         {ICON_LINK}\n\
         <link rel=\"stylesheet\" href=\"{assets}konto.css\">\n\
         <script type=\"module\" src=\"{assets}{script}.mjs\"></script>\n</head>\n\
         <body data-page=\"{name}\">\n<header class=\"wrap top\">\n{BRAND}\n</header>\n\
         <main id=\"{script}\" class=\"wrap\">\n<h1>{title}</h1>\n\
         <p id=\"vad\" role=\"status\">Ett ögonblick …</p>\n\
         <noscript><p>Inloggningen behöver JavaScript.</p></noscript>\n</main>\n</body>\n</html>\n",
        host = escape(host),
        assets = escape(assets),
    )
}

/// A short HTML page for an address that has no package.
pub fn not_found(path: &str) -> String {
    let main = format!(
        "{header}<main class=\"wrap doc\">\n<h1>Ingen sida här</h1>\n\
         <p>Det finns inget Vy-paket på <code>{}</code>.</p>\n<p><a href=\"/\">Till första sidan</a></p>\n</main>\n",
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
                browser: None,
            },
            Entry {
                name: "docs/x",
                manifest: &hostile,
                preview: None,
                browser: None,
            },
        ];
        let html = unmarked(&index("vy.example:8443", &entries, false));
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
        let page = unmarked(&page(
            &plain,
            "vy://vy.example/hello",
            &plain.identity(),
            None,
            None,
        ));
        assert!(!page.contains("<img"));
        let page = page_with_preview(&plain);
        assert!(page.contains("<img src=\"/_previews/hello.png\""));
    }

    /// The front page of a site with flagships: they come first, each with
    /// its picture from this site, what it is and where it is played; then
    /// the packages the site names, the way to a key and the download. The
    /// list of every package is on a page of its own. No script, and nothing
    /// is loaded from the flagships' servers.
    #[test]
    fn flagships_come_first() {
        let draft = vy_manifest::Draft::from_json(include_str!(
            "../../../conformance/manifests/hello.json"
        ))
        .unwrap();
        let (hello, brev) = (draft.clone().finish(&[], &[]), draft.finish(&[], &[]));
        let entry = |name, manifest| Entry {
            name,
            manifest,
            preview: None,
            browser: None,
        };
        let entries = [entry("hello", &hello), entry("brev", &brev)];
        let said = Front {
            flagships: vec![Flagship {
                name: "Stad & <natt>".into(),
                line: "En stad.".into(),
                image: "/_previews/stad.webp".into(),
                browser: "https://spel.example/webb/stad".into(),
                address: "vy://spel.example/stad".into(),
            }],
            pages: vec!["brev".into(), "nope".into()],
        };
        let html = front("www.vyber.se", &said, &entries, true);
        let at = |what: &str| html.find(what).unwrap_or_else(|| panic!("{what}"));
        assert!(at("src=\"/_previews/stad.webp\"") < at("vy://www.vyber.se/brev"));
        assert!(at("vy://www.vyber.se/brev") < at("id=\"klienten\""));
        at("Stad &amp; &lt;natt&gt;");
        at("<a class=\"button\" href=\"https://spel.example/webb/stad\"");
        at("href=\"vy://spel.example/stad\"");
        at("<a class=\"button\" href=\"/bygg\">Hämta din nyckel</a>");
        at("<a href=\"/exempel\">");
        assert!(!html.contains("www.vyber.se/hello") && !html.contains("<script"));
        assert!(!html.contains("src=\"https:") && !html.contains("url("));
        assert!(!front("www.vyber.se", &said, &entries, false).contains("/bygg"));

        let list = examples("www.vyber.se", &entries);
        assert!(list.contains("vy://www.vyber.se/hello") && list.contains("2 sidor på"));
        assert!(list.contains("<h1 id=\"sidor\">"));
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
                browser: None,
            },
            Entry {
                name: "brev",
                manifest: &brev,
                preview: None,
                browser: None,
            },
            Entry {
                name: "arena",
                manifest: &arena,
                preview: Some("/_previews/arena.png".into()),
                browser: None,
            },
        ];
        let html = unmarked(&index("www.vyber.se", &entries, true));
        assert!(html.contains("<h1 id=\"rubrik\">VyberWeb</h1>"));
        assert!(html.contains("Webben utan HTML, CSS och JavaScript."));
        assert!(html.contains("sandlåda"));
        assert!(html.contains(&format!(
            "<a class=\"button\" href=\"{DOWNLOAD}\">Ladda ner VyberWeb för Windows</a>"
        )));
        let (_, lifted) = html.split_once("<ul class=\"featured\">").unwrap();
        let (lifted, _) = lifted.split_once("</ul>").unwrap();
        let a = lifted.find("vy://www.vyber.se/arena").unwrap();
        let b = lifted.find("vy://www.vyber.se/brev").unwrap();
        assert!(a < b, "in the order of FEATURED");
        assert!(!lifted.contains("/hello"), "hello is not lifted out");
        assert!(lifted.contains("<span class=\"shot\">B</span>"));
        for (name, line) in FEATURED {
            let there = ["arena", "brev"].contains(&name);
            assert_eq!(lifted.contains(line), there, "{name}");
        }
        // No picture in the hero, and no window drawn around one: the
        // pictures are the pages' own, in the lists.
        assert!(!html.contains("class=\"window\"") && !html.contains("alt=\"\""));
        assert_eq!(html.matches("src=\"/_previews/arena.png\"").count(), 2);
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
            outside
                .iter()
                .all(|h| [DOWNLOAD, FOLDER, SOURCE].contains(h)),
            "{outside:?}"
        );
        assert!(html.contains("ingen spårning"));
    }

    /// `rgb` or `rrggbb` as `0xRRGGBB`.
    fn rgb(hex: &str) -> u32 {
        let six: String = if hex.len() == 3 {
            hex.chars().flat_map(|c| [c, c]).collect()
        } else {
            hex.to_string()
        };
        u32::from_str_radix(&six, 16).unwrap()
    }

    /// Relative luminance of `0xRRGGBB` (WCAG 2.2).
    fn luminance(v: u32) -> f64 {
        let channel = |shift: u32| {
            let c = f64::from((v >> shift) & 0xFF) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    /// The look the owner chose (docs/notes/vyberweb-utseende.md): light,
    /// paper and ink with hairlines and one accent, the system's own faces.
    /// No gradient, no shadow, no glow, no blur, no picture drawn by the
    /// style; every text colour reads at WCAG AA (4.5:1) on the paper and
    /// on the stone, and white on the accent; no hue but the accent's.
    #[test]
    fn the_pages_are_light_and_plain() {
        assert!(STYLE.contains("color-scheme:light") && !STYLE.contains("dark"));
        for never in [
            "gradient",
            "shadow",
            "blur",
            "filter",
            "url(",
            "@import",
            "@font-face",
            "opacity",
        ] {
            assert!(!STYLE.contains(never), "{never}");
        }
        let hex = |s: &'static str| -> &'static str {
            &s[..s.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(s.len())]
        };
        let colour = |name: &str| {
            let at = STYLE.find(&format!("--{name}:#")).unwrap() + name.len() + 4;
            luminance(rgb(hex(&STYLE[at..])))
        };
        let ratio = |a: f64, b: f64| (a.max(b) + 0.05) / (a.min(b) + 0.05);
        for text in ["ink", "muted", "accent"] {
            for ground in ["paper", "stone"] {
                let r = ratio(colour(text), colour(ground));
                assert!(r >= 4.5, "{text} on {ground}: {r:.2}");
            }
        }
        for ground in ["accent", "deep"] {
            assert!(
                ratio(luminance(0xFF_FFFF), colour(ground)) >= 4.5,
                "{ground}"
            );
        }
        let hued: Vec<&str> = STYLE
            .match_indices('#')
            .map(|(i, _)| hex(&STYLE[i + 1..]))
            .filter(|h| {
                let v = rgb(h);
                let c = [v >> 16, (v >> 8) & 0xFF, v & 0xFF];
                c.iter().max().unwrap() - c.iter().min().unwrap() > 16
            })
            .collect();
        assert_eq!(hued, ["1f5f45", "174a36"], "the accent and its hover");
    }

    fn page_with_preview(m: &Manifest) -> String {
        page(
            m,
            "vy://vy.example/hello",
            &m.identity(),
            Some("/_previews/hello.png"),
            None,
        )
    }
}
