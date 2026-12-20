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
         vy-dev new <dir> [--name <page-name>] [--sdk <vy-checkout>]\n  \
         vy-dev build [<dir>] [--key <dev.key>] [--out <page.vyp>]\n  \
         vy-dev serve [<dir>] [--port {DEFAULT_PORT}] [--studio-port {DEFAULT_STUDIO_PORT}] [--key <dev.key>] [--agent-cmd <cmd>] [--studio <studio.vyp>] [--quiet]\n  \
         vy-dev publish [<dir>] [--to <site>] [--key <publish.key>]\n  \
         vy-dev publish --save-key\n  \
         vy-dev unpublish <page> [--to <site>]\n  \
         vy-dev handbook [--out <file.md>]\n  \
         vy-dev import <file.glb|file.gltf> <out-dir>"
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("new") => cmd_new(&args[1..]),
        Some("build") => cmd_build(&args[1..]),
        Some("serve") => cmd_serve(&args[1..]),
        Some("publish") => cmd_publish(&args[1..]),
        Some("unpublish") => cmd_unpublish(&args[1..]),
        Some("handbook") => cmd_handbook(&args[1..]),
        Some("import") => cmd_import(&args[1..]),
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
    let a = Args::parse(args, &["name", "sdk"], &[])?;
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
    for f in scaffold.create()? {
        println!("wrote {}", f.display());
    }
    if scaffold.sdk.is_none() {
        let pin = SdkPin::this_build();
        match pin {
            SdkPin::Commit(_) => println!("{}", pin.describe()),
            SdkPin::Tag => eprintln!("warning: {}", pin.describe()),
        }
    }
    println!();
    println!("Next:");
    println!("  cd {}", dir.display());
    println!(
        "  vy-dev serve      # builds on every change, serves vy://localhost:{DEFAULT_PORT}/{name} and Studio"
    );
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

/// `vy-dev import`: a glTF 2.0 file into an asset and its images
/// (`vy_dev::gltf`), and the manifest's lines for the images.
fn cmd_import(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &[], &[])?;
    let [file, out] = a.positional.as_slice() else {
        return Ok(usage());
    };
    let (file, out) = (Path::new(file), Path::new(out));
    let got = vy_dev::gltf::import_file(file, out)?;
    let s = got.summary;
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    println!(
        "wrote {}: {} parts, {} vertices, {} triangles, {} nodes, {} skins with {} joints, {} clips",
        out.join(format!("{stem}.vya")).display(),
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
    Ok(ExitCode::SUCCESS)
}

fn cmd_build(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &["key", "out"], &[])?;
    let dir = a.positional.first().map(String::as_str).unwrap_or(".");
    let project = Project::open(Path::new(dir))?;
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
    let a = Args::parse(args, &["to", "key"], &["save-key"])?;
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

/// `vy-dev handbook`: the build handbook to standard out, or to a file.
fn cmd_handbook(args: &[String]) -> Result<ExitCode> {
    use std::io::Write;
    let text = vy_dev::handbook::handbook();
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
        _ => bail!("usage: vy-dev handbook [--out <file.md>]"),
    }
    Ok(ExitCode::SUCCESS)
}
