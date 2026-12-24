//! Packs the library, templates, manual and sample games into the program, so one file is the whole
//! application. Development builds read them from the repository instead.
#[path = "src/pack.rs"]
mod pack;
use std::path::Path;

fn main() {
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("builtin.pack");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/pack.rs");
    if std::env::var("PROFILE").as_deref() != Ok("release") {
        std::fs::write(out, []).unwrap();
        return;
    }
    let mut w = pack::Writer::new(Vec::new());
    // Hidden files, bakes and tests of single parts are not worth carrying.
    let skip = |n: &str| n.starts_with('.') || n == "baked";
    for d in ["library", "templates", "docs", "games"] {
        println!("cargo::rerun-if-changed={d}");
        w.add_dir(Path::new(d), d, &skip).unwrap();
    }
    for f in ["AGENTS.md", "CLAUDE.md"] {
        println!("cargo::rerun-if-changed={f}");
        w.add(f, &std::fs::read(f).unwrap()).unwrap();
    }
    std::fs::write(out, w.finish().unwrap()).unwrap();
}
