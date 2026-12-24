//! Turns a game into something to give to people: one `.exe` for Windows, an application for Mac, one
//! file for Linux. Any of them can be made on any computer that has the matching player.
//!
//! The game's files travel as a pack at the end of the program (inside the application on Mac). Every
//! scene is loaded once first, so models and light are already built when a player starts.
use crate::agent::mcp::Client;
use crate::pack;
use crate::zip::Zip;
use serde_json::json;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Windows,
    Mac,
    Linux,
}

impl Target {
    pub const ALL: [Target; 3] = [Target::Windows, Target::Mac, Target::Linux];
    pub fn name(self) -> &'static str {
        match self { Target::Windows => "windows", Target::Mac => "mac", Target::Linux => "linux" }
    }
    pub fn here() -> Target {
        if cfg!(windows) { Target::Windows } else if cfg!(target_os = "macos") { Target::Mac } else { Target::Linux }
    }
    fn file(self) -> &'static str {
        if self == Target::Windows { "ultra.exe" } else { "ultra" }
    }
}

/// The engine program for a platform. This computer's own is the running program; the others come in
/// the `players` folder of the full download.
pub fn player(root: &Path, t: Target) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if t == Target::here() { return Some(exe); }
    let near = exe.parent()?;
    [near.join("players"), near.parent().map(|d| d.join("Resources/players")).unwrap_or_default(), root.join(".ultra/players")].into_iter().flat_map(|d| [d.join(format!("{}.gz", t.name())), d.join(t.name()).join(t.file())]).find(|f| f.is_file())
}

fn load(f: &Path) -> std::io::Result<Vec<u8>> {
    let b = fs::read(f)?;
    if f.extension().is_some_and(|e| e == "gz") {
        let mut v = Vec::new();
        flate2::read::GzDecoder::new(&b[..]).read_to_end(&mut v)?;
        return Ok(v);
    }
    Ok(b)
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)?.flatten() {
        if e.file_name().to_string_lossy().starts_with('.') { continue; }
        let b = to.join(e.file_name());
        if e.path().is_dir() { copy(&e.path(), &b)? } else { fs::copy(e.path(), b)?; }
    }
    Ok(())
}

/// Names and version from `game.luau`, read by the engine itself.
struct Info {
    title: String,
    version: [u16; 3],
}

/// Removes its folder when dropped, whatever happened in between.
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Whether a file may be replaced: it is not there, or an earlier export of ours.
fn ours(f: &Path) -> Result<(), String> {
    let old = !f.exists() || pack::attached(f).is_ok_and(|p| p.is_some()) || f.extension().is_some_and(|e| e == "zip") && fs::read(f).is_ok_and(|b| b.windows(9).any(|w| w == b"game.pack"));
    if old { Ok(()) } else { Err(format!("{} already exists and is not an export of a game, so it was left alone. Move it or choose another folder", f.display())) }
}

/// Makes the exports and returns the files. `say` hears about progress.
pub fn run(root: &Path, game: &str, targets: &[Target], out: Option<PathBuf>, say: &mut dyn FnMut(&str)) -> Result<Vec<PathBuf>, String> {
    let src = root.join("games").join(game);
    if game.is_empty() || !src.join("game.luau").is_file() { return Err(format!("which game? {}", crate::agent::games(root).join(", "))); }
    let io = |e: std::io::Error| format!("could not write the export: {e}");
    let missing: Vec<&str> = targets.iter().filter(|t| player(root, **t).is_none()).map(|t| t.name()).collect();
    if !missing.is_empty() { return Err(format!("this copy of Ultra Maker has no player for {}. The full download has players for every system in its `players` folder; or put one in {}", missing.join(" and "), root.join(".ultra/players").display())); }

    let stage = Temp(root.join(format!(".ultra/export-{}-{}", game, std::process::id())));
    let st = &stage.0;
    say("Collecting files");
    copy(&src, &st.join("games").join(game)).map_err(io)?;
    copy(&crate::script::library(root), &st.join("library")).map_err(io)?;
    // Start from what this computer has already built, and keep only what the game really uses.
    let (old, cache) = (root.join(".ultra/cache"), st.join(".ultra/cache"));
    fs::create_dir_all(&cache).map_err(io)?;
    let past = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    for e in fs::read_dir(&old).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "mesh")) {
        let to = cache.join(e.file_name());
        if fs::copy(e.path(), &to).is_ok() { let _ = fs::File::options().write(true).open(&to).and_then(|f| f.set_modified(past)); }
    }
    let mut c = Client::new(st);
    let scenes = crate::agent::scenes(st, game);
    let mut problems = Vec::new();
    let mut info = Info { title: game.into(), version: [1, 0, 0] };
    let mut start = String::from("main");
    for (i, s) in scenes.iter().enumerate() {
        say(&format!("Building scene {} of {}: {s}", i + 1, scenes.len()));
        let r = c.call("exec", json!({"game": game, "scene": s, "code": "return 0", "run": 0.2}));
        let t = r["text"].as_str().unwrap_or_default();
        if r["error"] == true || t.contains("ERROR") { problems.push(format!("scene {s}: {t}")); }
    }
    let r = c.call("exec", json!({"game": game, "code": "local g = __engine.load(\"\", \"game\") return (g.title or \"\") .. \"\\n\" .. tostring(g.version or \"\") .. \"\\n\" .. (g.start or \"main\")"}));
    if r["error"] != true && let Some(t) = r["text"].as_str().and_then(|t| t.trim().strip_prefix('"')?.strip_suffix('"')) {
        let mut l = t.split('\n');
        let (a, b) = (l.next().unwrap_or(""), l.next().unwrap_or(""));
        start = l.next().unwrap_or("main").into();
        if !a.trim().is_empty() { info.title = a.trim().into(); }
        for (i, n) in b.split('.').take(3).enumerate() { info.version[i] = n.trim().parse().unwrap_or(0); }
        if b.trim().is_empty() { info.version = [1, 0, 0]; }
    }
    if !problems.is_empty() { return Err(format!("the game has errors, so it was not exported:\n{}", problems.join("\n"))); }

    let own = src.join("icon.png");
    if !own.is_file() {
        say("Taking a picture for the icon");
        let r = c.call("look", json!({"game": game, "scene": start, "fresh": true, "size": [512, 512]}));
        use base64::Engine as _;
        let pic = r["images"][0].as_str().and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()).and_then(|b| image::load_from_memory(&b).ok()).unwrap_or_else(|| image::load_from_memory(include_bytes!("icon.png")).expect("built-in icon"));
        rounded(pic.to_rgba8()).save(&own).map_err(|e| format!("could not write icon.png: {e}"))?;
        let _ = fs::copy(&own, st.join("games").join(game).join("icon.png"));
    }
    drop(c);
    let icon = image::open(&own).map_err(|e| format!("games/{game}/icon.png: {e}"))?;

    say("Packing");
    let mut w = pack::Writer::new(Vec::new());
    let skip = |n: &str| n.starts_with('.') || n.ends_with(".tmp");
    let mut fill = || -> std::io::Result<()> {
        w.add("game", game.as_bytes())?;
        w.add_dir(&st.join("library"), "library", &skip)?;
        w.add_dir(&st.join("games"), "games", &skip)?;
        for e in fs::read_dir(&cache)?.flatten() {
            if e.metadata()?.modified()? > past + std::time::Duration::from_secs(60) && e.path().extension().is_some_and(|x| x == "mesh") { w.add(&format!(".ultra/cache/{}", e.file_name().to_string_lossy()), &fs::read(e.path())?)?; }
        }
        Ok(())
    };
    fill().map_err(io)?;
    let data = w.finish().map_err(io)?;

    let dir = out.unwrap_or_else(|| root.join("dist"));
    fs::create_dir_all(&dir).map_err(io)?;
    // A name that is safe as a file on every system.
    let safe: String = info.title.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect::<String>().trim().into();
    let safe = if safe.is_empty() { game.to_string() } else { safe };
    let mut made = Vec::new();
    for t in targets {
        say(&format!("Writing the {} version", match t { Target::Windows => "Windows", Target::Mac => "Mac", Target::Linux => "Linux" }));
        let exe = load(&player(root, *t).unwrap()).map_err(io)?;
        match t {
            Target::Windows => {
                let f = dir.join(format!("{safe}.exe"));
                ours(&f)?;
                let mut b = windows(&exe, &icon, &info)?;
                pack::attach(&mut b, &data).map_err(io)?;
                fs::write(&f, b).map_err(io)?;
                made.push(f);
            }
            Target::Linux => {
                let f = dir.join(safe.replace(' ', "-").to_lowercase() + "-linux");
                ours(&f)?;
                let mut b = exe;
                pack::attach(&mut b, &data).map_err(io)?;
                fs::write(&f, b).map_err(io)?;
                runnable(&f).map_err(io)?;
                made.push(f);
            }
            Target::Mac => { ours(&dir.join(format!("{safe} (Mac).zip")))?; made.push(mac(&dir, &safe, game, &info, &exe, &data, &icon).map_err(io)?) }
        }
    }
    Ok(made)
}

fn runnable(_f: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    fs::set_permissions(_f, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    Ok(())
}

fn rounded(mut im: image::RgbaImage) -> image::RgbaImage {
    let (w, h) = (im.width() as f32, im.height() as f32);
    let r = w.min(h) * 0.22;
    for (x, y, p) in im.enumerate_pixels_mut() {
        let (dx, dy) = ((x as f32 + 0.5 - w / 2.0).abs() - (w / 2.0 - r), (y as f32 + 0.5 - h / 2.0).abs() - (h / 2.0 - r));
        let d = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() - r;
        p[3] = ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
    }
    im
}

/// Gives a Windows program its icon and name, and stops it from opening a console window.
fn windows(exe: &[u8], icon: &image::DynamicImage, info: &Info) -> Result<Vec<u8>, String> {
    icons(exe, icon, info, true)
}

fn icons(exe: &[u8], icon: &image::DynamicImage, info: &Info, quiet: bool) -> Result<Vec<u8>, String> {
    let bad = |e: &dyn std::fmt::Display| format!("could not edit the Windows program: {e}");
    let mut im = editpe::Image::parse(exe).map_err(|e| bad(&e))?;
    use editpe::{ResourceData, ResourceDirectory, ResourceEntry, ResourceEntryName as Name, ResourceTable};
    // Resources are found by kind, number and language. Every piece is padded to four bytes, because
    // that is where Windows expects the next one to begin.
    let put = |t: &mut ResourceTable, id: u32, data: Vec<u8>| {
        let mut data = data;
        data.resize(data.len().next_multiple_of(4), 0);
        let mut d = ResourceData::default();
        d.set_data(data);
        let mut lang = ResourceTable::default();
        lang.insert(Name::ID(0x0409), ResourceEntry::Data(d));
        t.insert(Name::ID(id), ResourceEntry::Table(lang));
    };
    let (mut pictures, mut group, mut about, mut manifest) = (ResourceTable::default(), ResourceTable::default(), ResourceTable::default(), ResourceTable::default());
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut list: Vec<u8> = [0u16, 1, sizes.len() as u16].iter().flat_map(|v| v.to_le_bytes()).collect();
    for (i, n) in sizes.into_iter().enumerate() {
        let b = png(icon, n);
        // A size of 256 is written as zero.
        list.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        list.extend((b.len().next_multiple_of(4) as u32).to_le_bytes());
        list.extend((i as u16 + 1).to_le_bytes());
        put(&mut pictures, i as u32 + 1, b);
    }
    put(&mut group, 1, list);
    let mut v = editpe::VersionInfo::default();
    let n = info.version;
    let text = format!("{}.{}.{}.0", n[0], n[1], n[2]);
    v.info.file_version = editpe::types::VersionU32 { major: (n[0] as u32) << 16 | n[1] as u32, minor: (n[2] as u32) << 16 };
    v.info.product_version = v.info.file_version;
    // US English, Unicode.
    v.vars.push(editpe::types::VersionU16 { major: 0x0409, minor: 0x04b0 });
    let mut t = editpe::VersionStringTable { key: "040904b0".into(), strings: Default::default() };
    for (k, s) in [("ProductName", info.title.as_str()), ("FileDescription", &info.title), ("FileVersion", &text), ("ProductVersion", &text)] { t.strings.insert(k.into(), s.into()); }
    v.strings.push(t);
    put(&mut about, 1, v.try_build().map_err(|e| bad(&e))?);
    let mut m = include_bytes!("windows.manifest").to_vec();
    // Padded with spaces: zeros would make it unreadable, and then Windows refuses to start the program.
    m.resize(m.len().next_multiple_of(4), b' ');
    put(&mut manifest, 1, m);
    let mut r = ResourceDirectory::default();
    for (kind, t) in [(3, pictures), (14, group), (16, about), (24, manifest)] { r.root_mut().insert(Name::ID(kind), ResourceEntry::Table(t)); }
    im.set_resource_directory(r).map_err(|e| bad(&e))?;
    if quiet { im.set_subsystem(2); }
    Ok(im.data().to_vec())
}

fn png(icon: &image::DynamicImage, n: u32) -> Vec<u8> {
    let mut b = std::io::Cursor::new(Vec::new());
    icon.resize_exact(n, n, image::imageops::FilterType::Lanczos3).write_to(&mut b, image::ImageFormat::Png).expect("encoding to memory");
    b.into_inner()
}

/// Apple's icon file: a list of PNG pictures by size.
fn icns(icon: &image::DynamicImage) -> Vec<u8> {
    let mut body = Vec::new();
    for (kind, n) in [(b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024)] {
        let png = png(icon, n);
        body.extend(kind);
        body.extend((png.len() as u32 + 8).to_be_bytes());
        body.extend(png);
    }
    let mut out = b"icns".to_vec();
    out.extend((body.len() as u32 + 8).to_be_bytes());
    out.extend(body);
    out
}

/// What macOS reads to know an application.
fn plist(title: &str, id: &str, exe: &str, info: &Info, kind: &str) -> String {
    let xml = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let v = format!("{}.{}.{}", info.version[0], info.version[1], info.version[2]);
    let mut t = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n");
    for (k, x) in [("CFBundleName", title), ("CFBundleDisplayName", title), ("CFBundleIdentifier", id), ("CFBundleExecutable", exe), ("CFBundleIconFile", "icon"), ("CFBundlePackageType", "APPL"), ("CFBundleVersion", &v), ("CFBundleShortVersionString", &v), ("LSMinimumSystemVersion", "11.0"), ("LSApplicationCategoryType", kind)] {
        t += &format!("<key>{k}</key><string>{}</string>\n", xml(x));
    }
    t + "<key>NSHighResolutionCapable</key><true/>\n</dict></plist>\n"
}

fn mac(dir: &Path, safe: &str, game: &str, info: &Info, exe: &[u8], data: &[u8], icon: &image::DynamicImage) -> std::io::Result<PathBuf> {
    let id: String = game.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let plist = plist(&info.title, &format!("game.ultramaker.{id}"), &id, info, "public.app-category.games");
    let mut payload = Vec::new();
    pack::attach(&mut payload, data)?;
    let app = format!("{safe}.app");
    let files: [(String, &[u8], bool); 4] = [(format!("{app}/Contents/Info.plist"), plist.as_bytes(), false), (format!("{app}/Contents/MacOS/{id}"), exe, true), (format!("{app}/Contents/Resources/icon.icns"), &icns(icon), false), (format!("{app}/Contents/Resources/game.pack"), &payload, false)];
    if cfg!(target_os = "macos") {
        // On a Mac the application itself is what people want, signed so that macOS will start it.
        let at = dir.join(&app);
        if at.join("Contents/Resources/game.pack").is_file() { fs::remove_dir_all(&at)?; }
        for (n, b, x) in &files {
            let f = dir.join(n);
            fs::create_dir_all(f.parent().unwrap())?;
            fs::write(&f, b)?;
            if *x { runnable(&f)?; }
        }
        let _ = std::process::Command::new("codesign").args(["--force", "--deep", "--sign", "-"]).arg(&at).output();
        return Ok(at);
    }
    let f = dir.join(format!("{safe} (Mac).zip"));
    let mut z = Zip::new(std::io::BufWriter::new(fs::File::create(&f)?));
    for (n, b, x) in &files { z.add(n, b, *x)?; }
    z.finish()?.flush()?;
    Ok(f)
}

/// Assembles the downloads of Ultra Maker itself from the program built on each system. Every one of
/// them carries the other two, so that a game can be exported for all systems from any of them.
/// `ultra package <folder with windows.exe, mac and linux> <folder>`
pub fn package(from: &Path, to: &Path) -> Result<String, String> {
    let io = |e: std::io::Error| format!("could not package: {e}");
    let read = |n: &str| fs::read(from.join(n)).map_err(|e| format!("{}: {e}", from.join(n).display()));
    let (win, osx, lin) = (read("windows.exe")?, read("mac")?, read("linux")?);
    let icon = image::load_from_memory(include_bytes!("icon.png")).expect("built-in icon");
    let mut info = Info { title: "Ultra Maker".into(), version: [0; 3] };
    for (i, n) in env!("CARGO_PKG_VERSION").split('.').take(3).enumerate() { info.version[i] = n.parse().unwrap_or(0); }
    let gz = |b: &[u8]| -> std::io::Result<Vec<u8>> { let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best()); e.write_all(b)?; e.finish() };
    let all = [("windows", gz(&win).map_err(io)?), ("mac", gz(&osx).map_err(io)?), ("linux", gz(&lin).map_err(io)?)];
    fs::create_dir_all(to).map_err(io)?;
    // Keeps its console: the same program is also the command line tool.
    let win = icons(&win, &icon, &info, false)?;
    let plist = plist("Ultra Maker", "com.ultramaker.app", "ultra", &info, "public.app-category.developer-tools");
    let m = "Ultra Maker.app/Contents";
    let sets: [(&str, &str, String, Vec<(String, &[u8], bool)>); 3] = [
        ("Windows", "windows", "Ultra Maker/players".into(), vec![("Ultra Maker/Ultra Maker.exe".into(), &win, true)]),
        ("Mac", "mac", format!("{m}/Resources/players"), vec![(format!("{m}/Info.plist"), plist.as_bytes(), false), (format!("{m}/MacOS/ultra"), &osx, true)]),
        ("Linux", "linux", "Ultra Maker/players".into(), vec![("Ultra Maker/ultra-maker".into(), &lin, true)]),
    ];
    let icns = icns(&icon);
    let mut said = String::new();
    for (name, own, players, files) in sets {
        let f = to.join(format!("Ultra-Maker-{name}.zip"));
        let mut z = Zip::new(std::io::BufWriter::new(fs::File::create(&f).map_err(io)?));
        for (n, b, x) in files { z.add(&n, b, x).map_err(io)?; }
        if name == "Mac" { z.add(&format!("{m}/Resources/icon.icns"), &icns, false).map_err(io)?; }
        for (t, b) in &all { if *t != own { z.add(&format!("{players}/{t}.gz"), b, false).map_err(io)?; } }
        z.finish().and_then(|mut w| w.flush()).map_err(io)?;
        said += &format!("{} ({:.0} MB)\n", f.display(), fs::metadata(&f).map_err(io)?.len() as f64 / 1e6);
    }
    Ok(said)
}

/// The command line form: `ultra export <game> [windows mac linux all] [folder]`.
pub fn command(root: &Path, args: &[String]) -> Result<String, String> {
    let game = args.first().cloned().unwrap_or_default();
    let (mut targets, mut out) = (Vec::new(), None);
    for a in args.iter().skip(1) {
        match Target::ALL.into_iter().find(|t| t.name() == a.to_lowercase()) {
            Some(t) => targets.push(t),
            None if a == "all" => targets.extend(Target::ALL),
            None => out = Some(PathBuf::from(a)),
        }
    }
    if targets.is_empty() { targets.push(Target::here()); }
    targets.dedup();
    let made = run(root, &game, &targets, out, &mut |s| eprintln!("{s}..."))?;
    let mut t = String::new();
    for f in made {
        let n = if f.is_dir() { String::new() } else { format!(" ({:.0} MB)", fs::metadata(&f).map_or(0, |m| m.len()) as f64 / 1e6) };
        t += &format!("{}{n}\n", f.display());
    }
    if cfg!(debug_assertions) { t += "This used the development build of the engine, which is slow. Use a release build for players.\n"; }
    Ok(t)
}
