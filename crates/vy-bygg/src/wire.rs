//! What goes between `vy-dev`, the site and the build service: JSON, as an
//! assistant gives a page's files and one format serves all three; base64
//! for bytes; and a client for plain HTTP, which is all the site needs to
//! reach the service over the private network.

use crate::files::{is_source, Files, MANIFEST};
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// The version of the request and the answer.
pub const VERSION: u64 = 1;
/// The longest request: the files, base64 for what is not text, and JSON
/// around them.
pub const MAX_REQUEST_BYTES: usize = 16 * 1024 * 1024;
/// The longest answer of the build service: the module and the picture in
/// base64, and the log.
pub const MAX_ANSWER_BYTES: usize = 24 * 1024 * 1024;
/// The largest picture.
pub const MAX_PREVIEW_BYTES: usize = 1024 * 1024;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `bytes` in base64 (RFC 4648, with padding).
pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The bytes of base64 `text` (RFC 4648, with padding); `None` for
/// anything else.
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let text = text.as_bytes();
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for (i, quad) in text.chunks(4).enumerate() {
        let last = i + 1 == text.len() / 4;
        let pad = quad.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &c in &quad[..4 - pad] {
            n = n << 6 | value(c)?;
        }
        n <<= 6 * pad as u32;
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        // Bits under the padding are zero in a canonical encoding.
        if (pad == 1 && bytes[2] != 0) || (pad == 2 && bytes[1] != 0) {
            return None;
        }
        out.extend_from_slice(&bytes[..3 - pad]);
    }
    Some(out)
}

/// How the picture of a built page is drawn (`vy-cli render`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// Logical width.
    pub width: u32,
    /// Logical height.
    pub height: u32,
    /// The most frames run before the picture is taken.
    pub frames: u32,
    /// The capabilities granted, by name (`--grant`).
    pub grant: Vec<String>,
}

impl Default for Preview {
    /// 800 × 600 after up to 30 frames, with `ime`: what `vy-dev new`
    /// says to draw a page with.
    fn default() -> Preview {
        Preview {
            width: 800,
            height: 600,
            frames: 30,
            grant: vec!["ime".into()],
        }
    }
}

impl Preview {
    /// The most of each.
    pub const MAX_WIDTH: u32 = 1920;
    /// See [`Preview::MAX_WIDTH`].
    pub const MAX_HEIGHT: u32 = 1200;
    /// See [`Preview::MAX_WIDTH`].
    pub const MAX_FRAMES: u32 = 120;

    fn from_json(v: &Value) -> Result<Preview, String> {
        let mut p = Preview::default();
        let Some(o) = v.as_object() else {
            return Err("\"preview\" is an object".into());
        };
        for (k, v) in o {
            match k.as_str() {
                "size" => {
                    let (w, h) = v
                        .as_str()
                        .and_then(|s| s.split_once('x'))
                        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                        .ok_or("\"size\" is \"<width>x<height>\"")?;
                    p.width = w;
                    p.height = h;
                }
                "frames" => {
                    p.frames = v
                        .as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .ok_or("\"frames\" is a number")?;
                }
                "grant" => {
                    p.grant = v
                        .as_array()
                        .and_then(|a| {
                            a.iter()
                                .map(|n| n.as_str().map(str::to_string))
                                .collect::<Option<Vec<_>>>()
                        })
                        .ok_or("\"grant\" is a list of capabilities' names")?;
                }
                _ => return Err(format!("\"preview\" has no {k:?}")),
            }
        }
        if !(16..=Self::MAX_WIDTH).contains(&p.width)
            || !(16..=Self::MAX_HEIGHT).contains(&p.height)
        {
            return Err(format!(
                "a picture is 16x16 to {}x{}",
                Self::MAX_WIDTH,
                Self::MAX_HEIGHT
            ));
        }
        if !(1..=Self::MAX_FRAMES).contains(&p.frames) {
            return Err(format!(
                "a picture is taken after 1 to {} frames",
                Self::MAX_FRAMES
            ));
        }
        if p.grant.len() > 8
            || p.grant
                .iter()
                .any(|n| n.is_empty() || n.len() > 16 || !n.bytes().all(|b| b.is_ascii_lowercase()))
        {
            return Err("\"grant\" names at most 8 capabilities, a-z".into());
        }
        Ok(p)
    }

    /// As a request says it.
    pub fn to_json(&self) -> Value {
        json!({
            "size": format!("{}x{}", self.width, self.height),
            "frames": self.frames,
            "grant": self.grant,
        })
    }
}

/// What is asked of the build service: a page's files and how to draw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// The files.
    pub files: Files,
    /// The picture.
    pub preview: Preview,
}

impl Request {
    /// The request in `json`:
    /// `{"version": 1, "files": {"<path>": "<text>" | {"base64": "…"}, …},
    /// "preview": {"size": "800x600", "frames": 30, "grant": ["ime"]}}`,
    /// `preview` optional. The files must hold ([`Files::new`]).
    pub fn from_json(json: &[u8]) -> Result<Request, String> {
        if json.len() > MAX_REQUEST_BYTES {
            return Err(format!(
                "the request is {} bytes; at most {} MiB",
                json.len(),
                MAX_REQUEST_BYTES >> 20
            ));
        }
        let v: Value =
            serde_json::from_slice(json).map_err(|e| format!("the request is not JSON: {e}"))?;
        let o = v.as_object().ok_or("the request is a JSON object")?;
        if let Some(k) = o
            .keys()
            .find(|k| !matches!(k.as_str(), "version" | "files" | "preview"))
        {
            return Err(format!("the request has no {k:?}"));
        }
        if o.get("version").and_then(Value::as_u64) != Some(VERSION) {
            return Err(format!("the request is \"version\": {VERSION}"));
        }
        let files = o
            .get("files")
            .and_then(Value::as_object)
            .ok_or("the request has \"files\", an object of paths")?;
        Self::over(Vec::new(), files, o.get("preview"))
    }

    /// The files `sent`, as a request's JSON has them, over those of `base`:
    /// one that is sent takes the place of the one there, and one that is
    /// sent as null is left out. They must hold together ([`Files::new`]).
    pub fn over(
        base: Vec<(String, Vec<u8>)>,
        sent: &Map<String, Value>,
        preview: Option<&Value>,
    ) -> Result<Request, String> {
        let mut taken = base;
        for (path, v) in sent {
            let had = taken.iter().position(|(p, _)| p == path);
            if let Some(k) = had {
                taken.swap_remove(k);
            }
            let bytes = match v {
                Value::Null if had.is_some() => continue,
                Value::Null => {
                    return Err(format!("{path}: null leaves a file out, and there is none"))
                }
                Value::String(s) => s.as_bytes().to_vec(),
                Value::Object(b) if b.len() == 1 => b
                    .get("base64")
                    .and_then(Value::as_str)
                    .and_then(from_base64)
                    .ok_or_else(|| format!("{path}: {{\"base64\": \"…\"}} is base64"))?,
                _ => {
                    return Err(format!(
                        "{path}: a file is its text, or {{\"base64\": \"…\"}}"
                    ))
                }
            };
            taken.push((path.clone(), bytes));
        }
        let files = Files::new(taken)?;
        let preview = match preview {
            None => Preview::default(),
            Some(p) => Preview::from_json(p)?,
        };
        Ok(Request { files, preview })
    }

    /// The JSON of the request: the sources and the manifest as text, the
    /// rest in base64.
    pub fn to_json(&self) -> Vec<u8> {
        let mut files = Map::new();
        for (path, bytes) in self.files.all() {
            let v = if path == MANIFEST || is_source(path) {
                Value::String(String::from_utf8_lossy(bytes).into_owned())
            } else {
                json!({ "base64": base64(bytes) })
            };
            files.insert(path.to_string(), v);
        }
        serde_json::to_vec(&json!({
            "version": VERSION,
            "files": files,
            "preview": self.preview.to_json(),
        }))
        .expect("JSON of strings")
    }
}

/// What the build service answers: what became of the build.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
    /// The module was built, holds the ABI and the draft holds with it:
    /// it may be published.
    pub ok: bool,
    /// The SDK the page was built against: the commit, or the version.
    pub sdk: String,
    /// cargo's output, and the service's word on what stopped it, at most
    /// [`crate::MAX_LOG_BYTES`].
    pub log: String,
    /// The ABI check (`vy-cli check-abi`), when the module was built.
    pub abi: String,
    /// The draft against the module and its frames against the 8 ms
    /// budget (SPEC-13.4.1), when the module was built.
    pub frames: String,
    /// How long it took.
    pub seconds: f64,
    /// The module, when cargo built one.
    pub module: Option<Vec<u8>>,
    /// The picture, PNG, when the module could be drawn.
    pub preview: Option<Vec<u8>>,
}

impl Built {
    /// The answer as JSON.
    pub fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "version": VERSION,
            "state": if self.ok { "built" } else { "failed" },
            "sdk": self.sdk,
            "log": self.log,
            "abi": self.abi,
            "frames": self.frames,
            "seconds": self.seconds,
            "module": self.module.as_deref().map(base64),
            "preview": self.preview.as_deref().map(base64),
        }))
        .expect("JSON of strings")
    }

    /// The answer in `json`.
    pub fn from_json(json: &[u8]) -> Result<Built, String> {
        let v: Value =
            serde_json::from_slice(json).map_err(|e| format!("the answer is not JSON: {e}"))?;
        if v["version"].as_u64() != Some(VERSION) {
            return Err("the answer is of another version".into());
        }
        let text = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let bytes = |k: &str| -> Result<Option<Vec<u8>>, String> {
            match &v[k] {
                Value::Null => Ok(None),
                Value::String(s) => from_base64(s)
                    .map(Some)
                    .ok_or_else(|| format!("the answer's {k} is not base64")),
                _ => Err(format!("the answer's {k} is not base64")),
            }
        };
        Ok(Built {
            ok: v["state"] == "built",
            sdk: text("sdk"),
            log: text("log"),
            abi: text("abi"),
            frames: text("frames"),
            seconds: v["seconds"].as_f64().unwrap_or(0.0),
            module: bytes("module")?,
            preview: bytes("preview")?,
        })
    }
}

/// `method` of `path` at `base` (`http://<host>[:<port>]`, nothing after
/// it), with `headers` and `body`: the status and the body of the answer,
/// which may be at most `most` bytes, all of it within `timeout`. Plain HTTP only: the site
/// reaches the build service over the private network, which is its own
/// encryption. One request a connection.
pub fn http(
    method: &str,
    base: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    most: usize,
    timeout: Duration,
) -> Result<(u16, Vec<u8>), String> {
    let deadline = Instant::now() + timeout;
    let host = base
        .strip_prefix("http://")
        .filter(|h| {
            !h.is_empty() && !h.contains(['/', '?', '#', '@']) && !h.contains(char::is_whitespace)
        })
        .ok_or_else(|| format!("{base:?} is not http://<host>[:<port>]"))?;
    let with_port = if host
        .rsplit_once(':')
        .is_some_and(|(_, p)| p.parse::<u16>().is_ok())
        && (!host.starts_with('[') || host.contains("]:"))
    {
        host.to_string()
    } else {
        format!("{host}:80")
    };
    let addrs: Vec<_> = with_port
        .to_socket_addrs()
        .map_err(|e| format!("{host}: {e}"))?
        .collect();
    let mut stream = None;
    let mut last = format!("{host}: no address");
    for a in addrs {
        let left = deadline.saturating_duration_since(Instant::now());
        match TcpStream::connect_timeout(
            &a,
            left.min(Duration::from_secs(10))
                .max(Duration::from_millis(1)),
        ) {
            Ok(s) => {
                stream = Some(s);
                break;
            }
            Err(e) => last = format!("{host}: {e}"),
        }
    }
    let mut stream = stream.ok_or(last)?;
    let left = || {
        deadline
            .saturating_duration_since(Instant::now())
            .max(Duration::from_millis(1))
    };
    stream
        .set_write_timeout(Some(left()))
        .map_err(|e| e.to_string())?;
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (name, value) in headers {
        if name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']) {
            return Err(format!("{name}: not a header"));
        }
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body))
        .map_err(|e| format!("{host}: {e}"))?;
    let mut got = Vec::new();
    let mut chunk = [0u8; 64 * 1024];
    let limit = most + 16 * 1024;
    loop {
        if Instant::now() >= deadline {
            return Err(format!("{host}: no answer in {} s", timeout.as_secs()));
        }
        stream
            .set_read_timeout(Some(left()))
            .map_err(|e| e.to_string())?;
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                got.extend_from_slice(&chunk[..n]);
                if got.len() > limit {
                    return Err(format!("{host}: the answer is larger than {most} bytes"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(format!("{host}: {e}")),
        }
    }
    let end = got
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| format!("{host}: no answer"))?;
    let head = String::from_utf8_lossy(&got[..end]).into_owned();
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| format!("{host}: no status"))?;
    let mut body = got[end + 4..].to_vec();
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.eq_ignore_ascii_case("transfer-encoding") {
            return Err(format!("{host}: an answer in chunks"));
        }
        if name.eq_ignore_ascii_case("content-length") {
            let n: usize = value
                .trim()
                .parse()
                .map_err(|_| format!("{host}: a bad length"))?;
            if body.len() < n {
                return Err(format!("{host}: the answer was cut short"));
            }
            body.truncate(n);
        }
    }
    if body.len() > most {
        return Err(format!("{host}: the answer is larger than {most} bytes"));
    }
    Ok((status, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_both_ways() {
        for (plain, coded) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg=="),
            (b"fooba", "Zm9vYmE="),
            (b"foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(plain), coded);
            assert_eq!(from_base64(coded).as_deref(), Some(plain));
        }
        let all: Vec<u8> = (0..=255).collect();
        assert_eq!(from_base64(&base64(&all)), Some(all));
        for bad in [
            "Zg=", "Zg==Zg==", "Z===", "Zh==", "Zm9=", "Zm9v!A==", "Zm 9v",
        ] {
            assert_eq!(from_base64(bad), None, "{bad}");
        }
    }

    fn request() -> Request {
        let draft = r#"{"abi": "1.0", "name": "Prov", "summary": "Ett prov.", "lang": "sv", "memory_max": 32, "published": "2026-12-20", "resources": [{"path": "bilder/a.png"}]}"#;
        Request {
            files: Files::new(vec![
                ("src/lib.rs".into(), b"pub fn x() {}\n".to_vec()),
                ("manifest.json".into(), draft.as_bytes().to_vec()),
                ("bilder/a.png".into(), vec![0x89, b'P', 0, 0xff]),
                ("res/data.bin".into(), vec![1, 2, 3]),
            ])
            .unwrap(),
            preview: Preview::default(),
        }
    }

    #[test]
    fn a_request_goes_there_and_back() {
        let r = request();
        let json = r.to_json();
        assert_eq!(Request::from_json(&json).unwrap(), r);
        let v: Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(v["files"]["src/lib.rs"], "pub fn x() {}\n");
        assert_eq!(v["files"]["bilder/a.png"]["base64"], "iVAA/w==");
        assert_eq!(v["preview"]["size"], "800x600");
    }

    #[test]
    fn a_request_says_what_is_wrong() {
        let cases: [(&str, &str); 9] = [
            ("[]", "a JSON object"),
            ("{\"version\": 2, \"files\": {}}", "\"version\": 1"),
            ("{\"version\": 1}", "\"files\""),
            ("{\"version\": 1, \"files\": {}, \"x\": 1}", "no \"x\""),
            (
                "{\"version\": 1, \"files\": {\"src/lib.rs\": 1}}",
                "a file is its text",
            ),
            (
                "{\"version\": 1, \"files\": {\"src/lib.rs\": {\"base64\": \"!\"}}}",
                "is base64",
            ),
            (
                "{\"version\": 1, \"files\": {\"Cargo.toml\": \"[package]\"}}",
                "writes Cargo.toml itself",
            ),
            (
                "{\"version\": 1, \"files\": {\"src/lib.rs\": \"\"}}",
                "no manifest.json",
            ),
            ("{", "not JSON"),
        ];
        for (json, said) in cases {
            let why = Request::from_json(json.as_bytes()).unwrap_err();
            assert!(why.contains(said), "{json}: {why}");
        }
        let mut r = request();
        r.preview.width = 5000;
        let why = Request::from_json(&r.to_json()).unwrap_err();
        assert!(why.contains("16x16 to 1920x1200"), "{why}");
        let big = vec![b' '; MAX_REQUEST_BYTES + 1];
        assert!(Request::from_json(&big)
            .unwrap_err()
            .contains("at most 16 MiB"));
    }

    #[test]
    fn an_answer_goes_there_and_back() {
        let b = Built {
            ok: true,
            sdk: "0123".into(),
            log: "Compiling page\n".into(),
            abi: "ABI 1.0: OK".into(),
            frames: "2 frames".into(),
            seconds: 1.5,
            module: Some(vec![0, b'a', b's', b'm']),
            preview: None,
        };
        assert_eq!(Built::from_json(&b.to_json()).unwrap(), b);
        let failed = Built {
            log: "error[E0425]".into(),
            ..Built::default()
        };
        let back = Built::from_json(&failed.to_json()).unwrap();
        assert!(!back.ok && back.module.is_none());
    }

    #[test]
    fn http_is_plain_and_to_a_host() {
        for bad in [
            "https://x",
            "http://",
            "http://x/y",
            "http://a@b",
            "ftp://x",
            "x:80",
        ] {
            assert!(
                http("GET", bad, "/", &[], b"", 10, Duration::from_secs(1))
                    .unwrap_err()
                    .contains("is not http://"),
                "{bad}"
            );
        }
        // An answer read whole, by its length.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            // The whole request, head and body, however many reads it
            // takes: the client writes them apart.
            let mut got = Vec::new();
            let mut buf = [0u8; 1024];
            let whole = |got: &[u8]| {
                let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") else {
                    return false;
                };
                let head = String::from_utf8_lossy(&got[..end]).to_ascii_lowercase();
                let length: usize = head
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .map_or(0, |v| v.trim().parse().unwrap());
                got.len() >= end + 4 + length
            };
            while !whole(&got) {
                let n = s.read(&mut buf).unwrap();
                assert!(n > 0, "the client closed before its request was whole");
                got.extend_from_slice(&buf[..n]);
            }
            s.write_all(b"HTTP/1.1 202 Accepted\r\nContent-Length: 5\r\n\r\nhello")
                .unwrap();
            String::from_utf8_lossy(&got).into_owned()
        });
        let (status, body) = http(
            "POST",
            &format!("http://127.0.0.1:{port}"),
            "/build",
            &[("Authorization", "Bearer x")],
            b"{}",
            100,
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!((status, body.as_slice()), (202, &b"hello"[..]));
        let asked = server.join().unwrap();
        assert!(asked.starts_with("POST /build HTTP/1.1\r\n"), "{asked}");
        assert!(asked.contains("Content-Length: 2\r\n") && asked.ends_with("{}"));
        assert!(asked.contains("\r\nAuthorization: Bearer x\r\n"));
    }
}
