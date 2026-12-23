//! Turns a game into a folder that runs on its own: the engine renamed after the game, and the
//! game's data beside it.
use std::fs;
use std::path::{Path, PathBuf};

fn copy(from: &Path, to: &Path, n: &mut u64) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)?.flatten() {
        let (a, b) = (e.path(), to.join(e.file_name()));
        if e.file_name().to_string_lossy().starts_with('.') { continue; }
        if a.is_dir() { copy(&a, &b, n)? } else { *n += fs::copy(&a, &b)?; }
    }
    Ok(())
}

pub fn run(root: &Path, game: &str, out: Option<String>) -> Result<String, String> {
    let src = root.join("games").join(game);
    if game.is_empty() || !src.join("game.luau").is_file() {
        return Err(format!("which game? {}", crate::agent::games(root).join(", ")));
    }
    let dir = out.map_or_else(|| root.join("dist").join(game), PathBuf::from);
    let mark = dir.join("data/autoplay");
    // Only ever replace a folder that an earlier export made.
    if dir.exists() && fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some()) && !mark.is_file() {
        return Err(format!("{} already has other files in it; choose an empty folder", dir.display()));
    }
    let io = |e: std::io::Error| format!("could not write the export: {e}");
    let data = dir.join("data");
    if data.exists() { fs::remove_dir_all(&data).map_err(io)?; }
    let mut n = 0;
    copy(&src, &data.join("games").join(game), &mut n).map_err(io)?;
    copy(&crate::script::library(root), &data.join("library"), &mut n).map_err(io)?;
    fs::write(&mark, game).map_err(io)?;
    let exe = std::env::current_exe().map_err(io)?;
    let to = dir.join(format!("{game}{}", std::env::consts::EXE_SUFFIX));
    n += fs::copy(&exe, &to).map_err(io)?;
    let note = if cfg!(debug_assertions) { "\nThis used the development build. For players, run `cargo build --release` first and export with that." } else { "" };
    Ok(format!("exported to {} ({:.0} MB). Run {}{note}", dir.display(), n as f64 / 1e6, to.display()))
}

/// The game to start when this program is an exported game.
pub fn bundled() -> Option<(PathBuf, String)> {
    let data = std::env::current_exe().ok()?.parent()?.join("data");
    let g = fs::read_to_string(data.join("autoplay")).ok()?;
    Some((data, g.trim().into()))
}
