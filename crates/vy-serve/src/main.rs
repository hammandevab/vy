//! `vy-serve`: serve a directory of `.vyp` packages.
//!
//! Flags override environment: `--dir` (`VY_DIR`, default `.`), `--port`
//! (`PORT`, default 8080; Railway sets `PORT`), `--bind` (`VY_BIND`,
//! default `0.0.0.0`), `--host-name` (`VY_HOST_NAME`, then Railway's
//! `RAILWAY_PUBLIC_DOMAIN`, the host in `vy://` links, default
//! `localhost:<port>`), `--public-key` (`VY_PUBLIC_KEY`, a `vy-key` file
//! served at `/.well-known/vy-key`), `--id-dir` (`VY_ID_DIR`, a directory
//! for accounts: with one, the site is an ID service,
//! docs/identitet/README.md; on Railway only when the directory is on a
//! mounted volume, so that the accounts are not lost at the next
//! deploy), `--behind-proxy` (`VY_BEHIND_PROXY`, on by
//! itself on Railway: the asker's address is the one the proxy in front
//! wrote in `X-Real-IP`), `--brev-relay` (`VY_BREV_RELAY=1`: Brev's relay
//! under `/_vy/brev/` for a site that is an ID service, docs/brev/README.md;
//! off by default, and then 404 there), `--sidor-zone` (`VY_SIDOR_ZONE`:
//! each account of the ID service may publish pages on a host of its own,
//! `<name>.<zone>`, docs/bygg/README.md), `--sidor-dir` (`VY_SIDOR_DIR`,
//! where they are kept; `sidor` beside the ID service's directory when not
//! given, and on Railway only on a mounted volume), `VY_SIDOR_BLOCKED`
//! (account names, separated by spaces, that may not publish and whose
//! pages are not served), `VY_SIDOR_REMOVE` (account names whose pages and
//! keys are removed at start; a deleted account the site blocked goes
//! whole), `VY_SIDOR_OWNERS` (account names that see the register of every
//! page there has been, at `/alla`; docs/registret/README.md), `VY_SIDOR_MAX_MB` (what the whole zone may hold, 2048 when
//! not given; set it to fit the volume beside the accounts and Brev's
//! queues), `--bygg-url` (`VY_BYGG_URL`: the build service, `vy-bygg`, as
//! `http://<host>:<port>` on a private network; with it and users' pages,
//! accounts build pages on the site under `/_vy/bygg/`,
//! docs/bygg/README.md, steg 2), `VY_SMEDJA_URL` and `VY_SMEDJA_KEY` (only
//! in the environment: the smithy's address on the private network and its
//! key, 32 characters or more; with both, and with builds, an assistant
//! forges figures and places from recipes) and `VY_WEBB_ISSUER_KEY` (only in
//! the environment: the web issuer's key as 64 hex digits, which the
//! operator makes with `openssl rand -hex 32`; with it a site that is an
//! ID service pairs browsers from VyberWeb, docs/webb/W4.md step C, and
//! without it the web view runs every page as a guest) and `VY_ID_TRUST`
//! (only in the environment: another ID service's host and key, whose
//! accounts the site takes in place of any of its own, with `--id-dir`
//! for what it keeps for them; docs/identitet/README.md). At startup it prints the DNS TXT
//! records a client's first visit needs (SPEC-7.4.5), which are also
//! served at `/.well-known/vy-dns`.

use std::path::PathBuf;
use std::process::ExitCode;
use vy_serve::{start, Config};

fn usage() -> ExitCode {
    eprintln!(
        "usage: vy-serve [--dir <dir>] [--port <n>] [--bind <addr>] [--host-name <host[:port]>] [--public-key <dev.key.pub>] [--id-dir <dir>] [--behind-proxy] [--brev-relay] [--sidor-zone <zone>] [--sidor-browser] [--sidor-dir <dir>] [--bygg-url http://<host>:<port>] [--quiet]"
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let mut dir = env("VY_DIR").unwrap_or_else(|| ".".into());
    let mut port = env("PORT").unwrap_or_else(|| "8080".into());
    let mut bind = env("VY_BIND").unwrap_or_else(|| "0.0.0.0".into());
    let mut host_name = env("VY_HOST_NAME").or_else(|| env("RAILWAY_PUBLIC_DOMAIN"));
    let mut public_key = env("VY_PUBLIC_KEY");
    let mut id_dir = env("VY_ID_DIR");
    // Railway's edge replaces `X-Real-IP` on every request it forwards,
    // and nothing else reaches a service's public port.
    let mut behind_proxy =
        env("VY_BEHIND_PROXY").is_some_and(|v| v != "0") || env("RAILWAY_PUBLIC_DOMAIN").is_some();
    // Brev's relay is off unless it is asked for by name (granskning
    // 0109): an ID service is no relay by itself.
    let mut brev_relay = env("VY_BREV_RELAY").is_some_and(|v| v == "1");
    let mut sidor_zone = env("VY_SIDOR_ZONE");
    // Users' pages in a browser, at /~<name>/ on the site itself.
    let mut sidor_in_browser = env("VY_SIDOR_BROWSER").is_some_and(|v| v == "1");
    let mut bygg_url = env("VY_BYGG_URL");
    let mut sidor_dir = env("VY_SIDOR_DIR");
    let names = |var: &str| -> Vec<String> {
        env(var)
            .map(|v| v.split_whitespace().map(str::to_string).collect())
            .unwrap_or_default()
    };
    let sidor_blocked = names("VY_SIDOR_BLOCKED");
    let sidor_removed = names("VY_SIDOR_REMOVE");
    let sidor_owners = names("VY_SIDOR_OWNERS");
    let sidor_max_bytes = match env("VY_SIDOR_MAX_MB").map(|v| v.parse::<u64>()) {
        None => None,
        Some(Ok(mb)) => Some(mb.saturating_mul(1024 * 1024)),
        Some(Err(_)) => {
            eprintln!("error: VY_SIDOR_MAX_MB is not a number");
            return usage();
        }
    };
    // The smithy's address and key: the environment's, and never said. One
    // without the other is a mistake, and there is no smithy then.
    let smedja_key = env("VY_SMEDJA_KEY").map(|k| vy_serve::SmedjaKey::new(&k));
    let smedja = match (env("VY_SMEDJA_URL"), smedja_key) {
        (Some(url), Some(Some(key))) => Some((url, key)),
        (None, None) => None,
        (_, Some(None)) => {
            eprintln!(
                "smedja: VY_SMEDJA_KEY is not 32 to 256 characters without spaces: no smithy"
            );
            None
        }
        (None, _) => {
            eprintln!("smedja: VY_SMEDJA_KEY without VY_SMEDJA_URL: no smithy");
            None
        }
        (_, None) => {
            eprintln!("smedja: VY_SMEDJA_URL without VY_SMEDJA_KEY: no smithy");
            None
        }
    };
    // The web issuer's key (SPEC-7.2.7): the environment's, never a flag,
    // which every process on the machine could read, and never said: a
    // value that is no key is named by its variable only.
    let webb_issuer_key = match env("VY_WEBB_ISSUER_KEY") {
        None => None,
        Some(text) => match vy_serve::WebbIssuerKey::from_hex(&text) {
            Some(key) => Some(key),
            None => {
                eprintln!(
                    "id: VY_WEBB_ISSUER_KEY is not 64 hex digits (openssl rand -hex 32 makes one): no web certificates"
                );
                None
            }
        },
    };
    // Whose accounts the site takes when it has none of its own. One that
    // cannot be read is no reason to give accounts instead: not started.
    let id_trust = match env("VY_ID_TRUST").map(|t| vy_serve::IdTrust::parse(&t)) {
        None => None,
        Some(Some(t)) => Some(t),
        Some(None) => {
            eprintln!("error: VY_ID_TRUST is not a host and its key, as https://<host>/.well-known/vy-id says them");
            return ExitCode::from(2);
        }
    };
    let mut quiet = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().cloned();
        match a.as_str() {
            "--dir" => dir = value().unwrap_or_default(),
            "--port" => port = value().unwrap_or_default(),
            "--bind" => bind = value().unwrap_or_default(),
            "--host-name" => host_name = value(),
            "--public-key" => public_key = value(),
            "--id-dir" => id_dir = value(),
            "--behind-proxy" => behind_proxy = true,
            "--brev-relay" => brev_relay = true,
            "--sidor-zone" => sidor_zone = value(),
            "--sidor-browser" => sidor_in_browser = true,
            "--sidor-dir" => sidor_dir = value(),
            "--bygg-url" => bygg_url = value(),
            "--quiet" => quiet = true,
            _ => return usage(),
        }
    }
    let Ok(port) = port.parse::<u16>() else {
        eprintln!("error: port {port:?} is not a number");
        return usage();
    };
    // On Railway a directory that is not on a volume is new at every
    // deploy: an ID service there would lose its key and every account
    // each time, and every name would be free for anyone again. Railway
    // names the volume it has mounted; without one, the site is served
    // and is no ID service.
    if let (Some(dir), true) = (&id_dir, env("RAILWAY_PUBLIC_DOMAIN").is_some()) {
        let mounted = env("RAILWAY_VOLUME_MOUNT_PATH")
            .is_some_and(|mount| std::path::Path::new(dir).starts_with(mount.trim_end()));
        if !mounted {
            eprintln!(
                "id: NOT an ID service: {dir} is not on a volume (Railway mounts none there), and accounts kept there would be gone at the next deploy. Mount a volume that holds {dir}."
            );
            id_dir = None;
        }
    }
    // The users' pages likewise: kept where a deploy does not take them.
    let sidor_dir = sidor_dir.map(PathBuf::from).or_else(|| {
        id_dir
            .as_deref()
            .and_then(|d| std::path::Path::new(d).parent())
            .map(|p| p.join("sidor"))
    });
    if let (Some(dir), true, true) = (
        &sidor_dir,
        sidor_zone.is_some() || sidor_in_browser,
        env("RAILWAY_PUBLIC_DOMAIN").is_some(),
    ) {
        let mounted =
            env("RAILWAY_VOLUME_MOUNT_PATH").is_some_and(|mount| dir.starts_with(mount.trim_end()));
        if !mounted {
            eprintln!(
                "sidor: NO users' pages: {} is not on a volume, and pages kept there would be gone at the next deploy",
                dir.display()
            );
            sidor_zone = None;
            sidor_in_browser = false;
        }
    }
    let config = Config {
        dir: PathBuf::from(dir),
        bind,
        port,
        host_name,
        public_key_file: public_key.map(PathBuf::from),
        id_dir: id_dir.map(PathBuf::from),
        behind_proxy,
        brev_relay,
        webb_issuer_key,
        id_trust,
        id_fleeting: false,
        sidor_zone,
        sidor_in_browser,
        sidor_dir,
        sidor_blocked,
        sidor_removed,
        sidor_owners,
        sidor_max_bytes,
        bygg_url,
        smedja,
    };
    let handle = match start(config.clone(), !quiet) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let packages = handle.site().packages();
    eprintln!(
        "vy-serve: {} package(s) from {} on {}:{} as vy://{}",
        packages.len(),
        config.dir.display(),
        config.bind,
        handle.port(),
        config
            .host_name
            .clone()
            .unwrap_or_else(|| format!("localhost:{}", handle.port()))
    );
    for p in packages {
        eprintln!("  /{p}");
    }
    // The web view (docs/webb/W2.md): the pages a browser can run under
    // /webb/, or that the site was published without it.
    match handle.site().web_view() {
        Some((version, pages)) => eprintln!(
            "web view {version} under {}: {}",
            vy_serve::WEBB_PREFIX,
            pages.join(", ")
        ),
        None => eprintln!(
            "no web view: {} has no {}/",
            config.dir.display(),
            vy_serve::WEBB_DIR
        ),
    }
    // Pages with a room module beside their package have rooms
    // (docs/multiplayer/README.md); one whose module was refused is
    // served without, and the reason is also at /_vy/room/<page>.
    let rooms = handle.site().pages_with_rooms();
    if !rooms.is_empty() {
        eprintln!("rooms for: {}", rooms.join(", "));
    }
    // A page finds its rooms only at an address it was signed to reach
    // (`vy-publish build --origin`): said here, to be compared with the
    // address this server is reached at.
    for page in &rooms {
        eprintln!("{page} may reach: {}", handle.site().page_reaches(page));
    }
    for (page, why) in handle.site().refused_room_modules() {
        eprintln!("warning: {page}.{}: {why}", vy_serve::ROOM_EXTENSION);
    }
    // An ID service (docs/identitet/README.md): the key is the public
    // one, which a server that trusts this service is given.
    if let Some(key) = handle.site().id_key() {
        let host = config
            .host_name
            .clone()
            .unwrap_or_else(|| format!("localhost:{}", handle.port()));
        eprintln!(
            "id: this site is an ID service; it signs as {host} with the key {key} ({})",
            vy_id::WELL_KNOWN
        );
        if config.host_name.is_none() {
            eprintln!("id: no --host-name: the certificates are for {host} and hold nowhere else");
        }
        match handle.site().webb_issuer() {
            Some(issuer) => eprintln!(
                "id: browsers are paired from VyberWeb (vy://{host}/koppla); their certificates are by {issuer}"
            ),
            None => eprintln!(
                "id: no VY_WEBB_ISSUER_KEY: no browser is paired, and the web view runs every page as a guest"
            ),
        }
        if config.brev_relay {
            eprintln!("brev: the relay is on under {}", vy_serve::BREV_PREFIX);
        } else {
            eprintln!(
                "brev: the relay is off ({} answers 404; VY_BREV_RELAY=1 turns it on)",
                vy_serve::BREV_PREFIX
            );
        }
    }
    // The DNS half of the trust chain (SPEC-7.4.2, SPEC-7.4.5) is the
    // operator's to publish; without it every first visit is restricted.
    let host = config
        .host_name
        .clone()
        .unwrap_or_else(|| format!("localhost:{}", handle.port()));
    let lines = handle.site().dns_zone_lines(&host);
    if lines.is_empty() {
        eprintln!("no --public-key: every page runs in restricted mode (SPEC-7.4.3)");
    } else if vy_serve::is_loopback_host(&host) {
        eprintln!("DNS: none needed for {host}, loopback has no DNS (SPEC-7.4.5)");
    } else {
        eprintln!(
            "DNS TXT record(s) to publish at the DNS provider for {host} (SPEC-7.4.5; also at /.well-known/vy-dns);"
        );
        eprintln!("without them a client's first visit runs every page in restricted mode:");
        for l in lines {
            eprintln!("  {l}");
        }
        if host.ends_with(".up.railway.app") {
            eprintln!(
                "note: {host} is a platform subdomain whose DNS you cannot change; serve the site \
                 under a domain you control (VY_HOST_NAME) and publish the record there"
            );
        }
    }
    // The key log (SPEC-7.6.1) is optional in 1.0 (SPEC-7.6.3); a broken
    // one is served as is, and clients will refuse it (SPEC-7.6.2).
    match handle.site().key_log() {
        None => eprintln!(
            "no {} in the site directory: no key log is served (SPEC-7.6.1)",
            vy_serve::LOG_FILE_NAME
        ),
        Some(Ok(log)) => eprintln!(
            "key log: {} entr{} at {}, head {}",
            log.entries.len(),
            if log.entries.len() == 1 { "y" } else { "ies" },
            vy_serve::WELL_KNOWN_LOG_PATH,
            vy_manifest::hex(&log.head())
        ),
        Some(Err(e)) => eprintln!(
            "warning: {}: {e}; clients will refuse it",
            vy_serve::LOG_FILE_NAME
        ),
    }
    // The workers run until the process is stopped.
    loop {
        std::thread::park();
    }
}
