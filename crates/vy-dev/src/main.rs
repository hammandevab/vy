//! `vy-dev`: `new`, `build` and `serve` for a page project.

use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use vy_dev::scaffold::{derive_name, lib_name, Scaffold, SdkPin};
use vy_dev::serve::{DEFAULT_PORT, DEFAULT_STUDIO_PORT};
use vy_dev::{build_project, paths, Project, ServeConfig};

fn usage() -> ExitCode {
    eprintln!(
        "usage:\n  \
         vy-dev new <dir> [--game] [--name <page-name>] [--sdk <vy-checkout>]\n  \
         vy-dev build [<dir>] [--key <dev.key>] [--out <page.vyp>]\n  \
         vy-dev upgrade [<dir>] [--over]   (the project gets this vy-dev's SDK)\n  \
         vy-dev build [<dir>] --remote [--to <site>] [--size WxH]   (built by the site: no Rust here)\n  \
         vy-dev serve [<dir>] [--port {DEFAULT_PORT}] [--studio-port {DEFAULT_STUDIO_PORT}] [--key <dev.key>] [--agent-cmd <cmd>] [--studio <studio.vyp>] [--quiet]\n  \
         vy-dev publish [<dir>] [--remote] [--to <site>] [--key <publish.key>]\n  \
         vy-dev publish --save-key\n  \
         vy-dev unpublish <page> [--to <site>]\n  \
         vy-dev host <site> [--data <dir>]   (serves built packages, signed here: docs/RAILWAY.md)\n  \
         vy-dev handbook [--newest] [--out <file.md>]\n  \
         vy-dev import <file.glb|file.gltf> <out-dir> [--triangles <most>] [--name <asset>] [--moves <figure.vyt> [--clips <a,b>]]\n       \
         vy-dev gait <file.vyt> [--hips <joint> --left <thigh,shin,foot> --right <thigh,shin,foot>] [--out <file.rs>]"
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("new") => cmd_new(&args[1..]),
        Some("build") => cmd_build(&args[1..]),
        Some("upgrade") => cmd_upgrade(&args[1..]),
        Some("serve") => cmd_serve(&args[1..]),
        Some("publish") => cmd_publish(&args[1..]),
        Some("unpublish") => cmd_unpublish(&args[1..]),
        Some("host") => cmd_host(&args[1..]),
        Some("handbook") => cmd_handbook(&args[1..]),
        Some("import") => cmd_import(&args[1..]),
        Some("gait") => cmd_gait(&args[1..]),
        _ => return usage(),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

/// Minimal `--flag value` parsing, as in `vy-cli`.
struct Args {
    positional: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(args: &[String], value_flags: &[&str], bool_flags: &[&str]) -> Result<Self> {
        let mut positional = Vec::new();
        let mut flags = Vec::new();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if let Some(name) = a.strip_prefix("--") {
                if value_flags.contains(&name) {
                    let v = it.next().ok_or_else(|| anyhow!("--{name} needs a value"))?;
                    flags.push((name.to_string(), Some(v.clone())));
                } else if bool_flags.contains(&name) {
                    flags.push((name.to_string(), None));
                } else {
                    bail!("unknown flag --{name}");
                }
            } else {
                positional.push(a.clone());
            }
        }
        Ok(Self { positional, flags })
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| v.as_deref())
    }

    fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(n, _)| n == name)
    }

    fn port(&self, name: &str, default: u16) -> Result<u16> {
        match self.value(name) {
            Some(p) => p
                .parse()
                .map_err(|_| anyhow!("--{name} {p:?} is not a port number")),
            None => Ok(default),
        }
    }
}

fn cmd_new(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &["name", "sdk"], &["game"])?;
    let Some(dir) = a.positional.first() else {
        return Ok(usage());
    };
    let dir = PathBuf::from(dir);
    let name = match a.value("name") {
        Some(n) => n.to_string(),
        None => derive_name(
            &std::path::absolute(&dir)?
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        ),
    };
    let scaffold = Scaffold {
        dir: dir.clone(),
        name: name.clone(),
        sdk: a.value("sdk").map(PathBuf::from),
    };
    let game = a.has("game");
    let files = if game {
        scaffold.create_game()?
    } else {
        scaffold.create()?
    };
    for f in files {
        println!("wrote {}", f.display());
    }
    if scaffold.sdk.is_none() {
        println!("{}", SdkPin::this_build().describe());
    }
    println!();
    println!("Next:");
    println!("  cd {}", dir.display());
    println!(
        "  vy-dev serve      # builds on every change, serves vy://localhost:{DEFAULT_PORT}/{name} and Studio"
    );
    if game {
        println!("  cargo test --workspace   # someone plays the rules, and every text has room");
        println!("  vy-dev build");
        println!("  vy-cli shots target/vy-dev/{name}.vyp shots.txt --out bilder");
        println!("CLAUDE.md in the project says where everything is and how to change it.");
        return Ok(ExitCode::SUCCESS);
    }
    println!("or by hand:");
    println!("  cargo build --release --target wasm32-unknown-unknown");
    let wasm = format!(
        "target/wasm32-unknown-unknown/release/{}.wasm",
        lib_name(&name)
    );
    println!("  vy-cli check-abi {wasm}");
    println!("  vy-cli render {wasm} --out preview.png --size 800x600 --grant ime");
    println!("CLAUDE.md in the project has the whole loop.");
    Ok(ExitCode::SUCCESS)
}

/// `vy-dev upgrade`: the project gets the SDK of this `vy-dev`.
fn cmd_upgrade(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &[], &["over"])?;
    let dir = PathBuf::from(a.positional.first().map_or(".", String::as_str));
    for path in vy_dev::kit::upgrade(&dir, a.has("over"))? {
        println!("wrote {}", path.display());
    }
    println!("{}", SdkPin::this_build().describe());
    println!("Build and look at the page before you go on: vy-dev build");
    Ok(ExitCode::SUCCESS)
}

/// `vy-dev host`: the site in a directory, signed and served until the
/// process is stopped. What it says goes to the host's log.
fn cmd_host(args: &[String]) -> Result<ExitCode> {
    use vy_dev::host::{said_of_key, Host, KeyFrom};
    let a = Args::parse(args, &["data"], &["quiet"])?;
    let Some(site) = a.positional.first() else {
        return Ok(usage());
    };
    let mut host = Host::from_env(PathBuf::from(site), |name| {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    })?;
    if let Some(dir) = a.value("data") {
        host.data = Some(PathBuf::from(dir));
    }
    host.log = !a.has("quiet");
    let hosted = host.start()?;
    let name = host
        .host_name
        .clone()
        .unwrap_or_else(|| format!("localhost:{}", hosted.server.port()));
    eprintln!("vy-dev host: {} on port {}", name, hosted.server.port());
    let web = hosted.server.site().web_view();
    for page in &hosted.pages {
        eprintln!("  in Vy:        vy://{name}/{page}");
        if web.as_ref().is_some_and(|(_, pages)| pages.contains(page)) {
            let scheme = if vy_serve::is_loopback_host(&name) {
                "http"
            } else {
                "https"
            };
            eprintln!(
                "  in a browser: {scheme}://{name}{}{page}",
                vy_serve::WEBB_PREFIX
            );
        }
    }
    for (page, why) in hosted.server.site().refused_room_modules() {
        eprintln!("warning: {page}.{}: {why}", vy_serve::ROOM_EXTENSION);
    }
    eprintln!("{}", said_of_key(&hosted.key_from));
    // A record in DNS is for a domain one has: a platform's own name takes
    // none, and a key that is gone tomorrow must not be in one.
    let confirmable = !vy_serve::is_loopback_host(&name)
        && !name.ends_with(".up.railway.app")
        && hosted.key_from != KeyFrom::ThisStart;
    if confirmable {
        eprintln!("to be shown as confirmed, publish at your DNS provider (SPEC-7.4.5):");
        for line in hosted.server.site().dns_zone_lines(&name) {
            eprintln!("  {line}");
        }
    }
    loop {
        std::thread::park();
    }
}

/// `vy-dev import`: a glTF 2.0 file into an asset and its images
/// (`vy_dev::gltf`), and the manifest's lines for the images.
fn cmd_import(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &["triangles", "name", "moves", "clips"], &[])?;
    let [file, out] = a.positional.as_slice() else {
        return Ok(usage());
    };
    let (file, out) = (Path::new(file), Path::new(out));
    let triangles = match a.value("triangles") {
        Some(n) => Some(
            n.parse::<usize>()
                .ok()
                .filter(|&n| n > 0)
                .ok_or_else(|| anyhow!("--triangles {n:?} is not a number of triangles"))?,
        ),
        None => None,
    };
    let name = a.value("name");
    if name.is_some_and(|n| n.is_empty() || n.contains(['/', '\\', ':'])) {
        bail!("--name is the asset's name, without a folder");
    }
    let clips: Option<Vec<&str>> = a.value("clips").map(|c| {
        c.split(',')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .collect()
    });
    let moves = a.value("moves").map(Path::new);
    if clips.is_some() && moves.is_none() {
        bail!("--clips says which of the clips that --moves lends");
    }
    if clips.as_ref().is_some_and(Vec::is_empty) {
        bail!("--clips names no clip: write them with commas between, as Ga,Snurr");
    }
    let ways = vy_dev::gltf::Ways {
        triangles,
        name,
        moves,
        clips: clips.as_deref(),
    };
    let got = vy_dev::gltf::import_file_as(file, out, &ways)?;
    let s = got.summary;
    let stem = match name {
        Some(n) => n.into(),
        None => file.file_stem().unwrap_or_default().to_string_lossy(),
    };
    println!(
        "wrote {}: {} parts, {} vertices, {} triangles, {} nodes, {} skins with {} joints, {} clips",
        out.join(format!("{stem}.vyt")).display(),
        s.parts,
        s.vertices,
        s.triangles,
        s.nodes,
        s.skins,
        s.joints,
        s.clips
    );
    for note in &got.notes {
        println!("note: {note}");
    }
    if !got.images.is_empty() {
        println!("images, as resources in the manifest draft (paths relative to the draft):");
        for (name, _, side) in &got.images {
            println!(
                "  {{\"path\": \"{}\", \"mime\": \"image/png\", \"w\": {side}, \"h\": {side}}}",
                out.join(name).display()
            );
        }
    }
    println!(
        "the asset, in the module with include_bytes!, or as a resource after them, which a page \
         of ABI 1.9 reads with vy_sdk::res:"
    );
    println!(
        "  {{\"path\": \"{}\", \"mime\": \"application/octet-stream\"}}",
        out.join(format!("{stem}.vyt")).display()
    );
    Ok(ExitCode::SUCCESS)
}

/// `vy-dev gait`: how far each clip's steps bring the body, and when the feet
/// come down (`vy_dev::gait`).
fn cmd_gait(args: &[String]) -> Result<ExitCode> {
    use anyhow::Context;
    let a = Args::parse(args, &["hips", "left", "right", "out"], &[])?;
    let [file] = a.positional.as_slice() else {
        return Ok(usage());
    };
    let bytes = std::fs::read(file).with_context(|| format!("read {file}"))?;
    let asset = vy_sdk::asset::Asset::parse(&bytes)
        .map_err(|e| anyhow!("{file} is not an asset of vy-dev import: {}", e.0))?;
    let joints = vy_dev::gait::Joints {
        hips: a.value("hips"),
        left: a.value("left"),
        right: a.value("right"),
    };
    let legs = vy_dev::gait::legs(&asset, &joints)?;
    let clips = vy_dev::gait::all(&asset, &legs);
    print!("{}", vy_dev::gait::lines(&clips));
    if let Some(out) = a.value("out") {
        let name = Path::new(file).file_name().unwrap_or_default();
        let text = vy_dev::gait::rust(&clips, &name.to_string_lossy());
        std::fs::write(out, text).with_context(|| format!("write {out}"))?;
        println!("wrote {out}");
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_build(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &["key", "out", "to", "size"], &["remote"])?;
    let dir = a.positional.first().map(String::as_str).unwrap_or(".");
    let project = Project::open(Path::new(dir))?;
    if a.has("remote") {
        if a.value("key").is_some() || a.value("out").is_some() {
            bail!(
                "--remote takes no --key or --out: the module and its picture go to target/vy-dev/"
            );
        }
        return cmd_build_remote(&a, &project);
    }
    if a.value("to").is_some() || a.value("size").is_some() {
        bail!("--to and --size are for --remote");
    }
    let key_path = paths::key_path(a.value("key").map(Path::new))?;
    let (key, created) = paths::load_or_create_key(&key_path)?;
    if created {
        eprintln!("new developer key: {}", key_path.display());
    }
    let out = a
        .value("out")
        .map(PathBuf::from)
        .unwrap_or_else(|| project.scratch_dir().join(format!("{}.vyp", project.name)));
    let outcome = build_project(&project, &key, &out, &mut |line| println!("{line}"));
    if outcome.ok() {
        println!("wrote {}", out.display());
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

/// The site and the publishing key for it, from `--to`.
fn site_and_token(a: &Args) -> Result<(String, [u8; vy_serve::SIDOR_TOKEN])> {
    use vy_dev::publish;
    let site = publish::site_url(a.value("to").unwrap_or(publish::DEFAULT_SITE))?;
    let Some(token) = publish::read_token(&publish::token_path()?, &site)? else {
        bail!("{}", publish::no_token_help(&site));
    };
    Ok((site, token))
}

/// Build `project` on the site: what it said, and the job.
fn build_remote(
    a: &Args,
    project: &Project,
    site: &str,
    token: &[u8; vy_serve::SIDOR_TOKEN],
) -> Result<vy_dev::remote::Remote> {
    let mut preview = vy_bygg::wire::Preview::default();
    if let Some(size) = a.value("size") {
        let (w, h) = size
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
            .ok_or_else(|| anyhow!("--size is WxH, as 800x600"))?;
        preview.width = w;
        preview.height = h;
    }
    let remote = vy_dev::remote::build(site, token, project, preview, &mut |line| {
        eprintln!("{line}")
    })?;
    let say = |k: &str| remote.state[k].as_str().unwrap_or_default().to_string();
    for k in ["log", "abi", "frames"] {
        let text = say(k);
        if !text.trim().is_empty() {
            println!("{}", text.trim_end());
        }
    }
    println!(
        "{} on {site} in {:.1} s, against vy-sdk {}",
        if remote.ok { "built" } else { "FAILED" },
        remote.state["seconds"].as_f64().unwrap_or(0.0),
        say("sdk")
    );
    Ok(remote)
}

fn cmd_build_remote(a: &Args, project: &Project) -> Result<ExitCode> {
    let (site, token) = site_and_token(a)?;
    let remote = build_remote(a, project, &site, &token)?;
    let (wasm, png) = vy_dev::remote::outputs(project);
    if let Some(module) = &remote.module {
        vy_dev::build::write_atomically(&wasm, module)?;
        println!("module: {}", wasm.display());
    }
    if let Some(picture) = &remote.preview {
        vy_dev::build::write_atomically(&png, picture)?;
        println!("picture: {}", png.display());
    }
    Ok(if remote.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn cmd_serve(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(
        args,
        &["port", "studio-port", "key", "agent-cmd", "studio"],
        &["quiet"],
    )?;
    let dir = a.positional.first().map(String::as_str).unwrap_or(".");
    let config = ServeConfig {
        project_dir: PathBuf::from(dir),
        port: a.port("port", DEFAULT_PORT)?,
        studio_port: a.port("studio-port", DEFAULT_STUDIO_PORT)?,
        key_path: a.value("key").map(PathBuf::from),
        target_dir: None,
        agent_cmd: a.value("agent-cmd").map(String::from),
        studio_package: a.value("studio").map(PathBuf::from),
        log: !a.has("quiet"),
    };
    let handle = vy_dev::start(config)?;
    if handle.key_created {
        eprintln!(
            "new developer key: {} (keep it; its .pub is served at /.well-known/vy-key)",
            handle.key_path.display()
        );
    }
    let project = &handle.dev.project;
    eprintln!("vy-dev: {} in {}", project.name, project.dir.display());
    eprintln!("  page:   {}", handle.address());
    match &handle.studio_package {
        Some(p) => eprintln!("  studio: {}   ({})", handle.studio_address(), p.display()),
        None => eprintln!(
            "  studio: no studio.vyp next to this binary or one directory up; build one with tools/build_studio.sh or pass --studio (the dev API answers anyway)"
        ),
    }
    eprintln!("  api:    {}", handle.api_url("/_dev/state"));
    eprintln!(
        "  key:    {} ({})",
        handle.key_id,
        handle.key_path.display()
    );
    let agent = handle.dev.agent_command();
    eprintln!(
        "  agent:  {} ({})",
        agent.program,
        agent.resolved_program().display()
    );
    eprintln!("  listening on 127.0.0.1 only; Ctrl+C stops");
    // The threads run until the process is stopped.
    loop {
        std::thread::park();
    }
}

/// `vy-dev publish`: build the project, sign it with the publishing
/// signing key, and upload it to the site's users' pages; or, with
/// `--save-key`, keep the publishing key read from standard input.
fn cmd_publish(args: &[String]) -> Result<ExitCode> {
    use vy_dev::publish;
    let a = Args::parse(args, &["to", "key"], &["save-key", "remote"])?;
    let to = a.value("to").unwrap_or(publish::DEFAULT_SITE);
    let site = publish::site_url(to)?;
    let token_path = publish::token_path()?;
    if a.has("save-key") {
        eprintln!(
            "Paste the publishing key from {} (it is not shown) and press Enter:",
            publish::publicera_address(&site)
        );
        let line = publish::read_secret_line()?;
        publish::save_token(&line, &site, &token_path)?;
        println!("kept in {}, for {site}", token_path.display());
        return Ok(ExitCode::SUCCESS);
    }
    let Some(token) = publish::read_token(&token_path, &site)? else {
        bail!("{}", publish::no_token_help(&site));
    };
    let dir = a.positional.first().map(String::as_str).unwrap_or(".");
    let project = Project::open(Path::new(dir))?;
    let key_path = publish::signing_key_path(a.value("key").map(Path::new))?;
    if a.has("remote") {
        let remote = build_remote(&a, &project, &site, &token)?;
        if !remote.ok {
            return Ok(ExitCode::FAILURE);
        }
        // The account's own key, never a new one (granskning 0149, fynd 9).
        let key = || vy_dev::remote::own_key(&key_path);
        match vy_dev::remote::publish(&site, &token, &project, &remote, &key)? {
            vy_dev::remote::Published::BySite(address) => {
                println!("signed by {site}, with the key it keeps for your account");
                println!("published: {address}");
            }
            vy_dev::remote::Published::Here(address) => {
                println!(
                    "signing key: {} in {}: {}",
                    key()?.public().key_id(),
                    key_path.display(),
                    publish::KEEP_THE_KEY
                );
                println!("published: {address}");
            }
        }
        return Ok(ExitCode::SUCCESS);
    }
    let (key, created) = paths::load_or_create_key(&key_path)?;
    if created {
        eprintln!(
            "new signing key for publishing: {} ({})",
            key_path.display(),
            publish::KEEP_THE_KEY
        );
    }
    let out = project
        .scratch_dir()
        .join(format!("{}.publish.vyp", project.name));
    let outcome = build_project(&project, &key, &out, &mut |line| println!("{line}"));
    if !outcome.ok() {
        return Ok(ExitCode::FAILURE);
    }
    let package = std::fs::read(&out).with_context(|| format!("reading {}", out.display()))?;
    let address = publish::upload(&site, &project.name, &token, &key, &package)?;
    println!(
        "signing key: {} in {}: {}",
        key.public().key_id(),
        key_path.display(),
        publish::KEEP_THE_KEY
    );
    println!("published: {address}");
    Ok(ExitCode::SUCCESS)
}

/// `vy-dev unpublish <page>`: remove a page from the site's users' pages.
fn cmd_unpublish(args: &[String]) -> Result<ExitCode> {
    use vy_dev::publish;
    let a = Args::parse(args, &["to"], &[])?;
    let Some(page) = a.positional.first() else {
        return Ok(usage());
    };
    let to = a.value("to").unwrap_or(publish::DEFAULT_SITE);
    let site = publish::site_url(to)?;
    let Some(token) = publish::read_token(&publish::token_path()?, &site)? else {
        bail!("{}", publish::no_token_help(&site));
    };
    publish::unpublish(&site, page, &token)?;
    println!("removed {page}");
    Ok(ExitCode::SUCCESS)
}

/// `vy-dev handbook`: the build handbook to standard out, or to a file;
/// with `--newest`, the edition that has what is under work.
fn cmd_handbook(args: &[String]) -> Result<ExitCode> {
    use std::io::Write;
    let (newest, args) = match args {
        [flag, rest @ ..] if flag == "--newest" => (true, rest),
        _ => (false, args),
    };
    let text = if newest {
        vy_dev::handbook::newest()
    } else {
        vy_dev::handbook::handbook()
    };
    match args {
        // A reader that stops reading (`| head`) is no error (granskning
        // 0098, fynd 7).
        [] => match std::io::stdout().lock().write_all(text.as_bytes()) {
            Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => return Err(e.into()),
            _ => {}
        },
        [flag, path] if flag == "--out" => {
            std::fs::write(path, &text).with_context(|| format!("writing {path}"))?
        }
        _ => bail!("usage: vy-dev handbook [--newest] [--out <file.md>]"),
    }
    Ok(ExitCode::SUCCESS)
}
