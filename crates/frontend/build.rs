use std::env;
use std::fs;
use std::path::Path;

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let sprites_dir = Path::new(&manifest_dir).join("../../mods/core/sprites");
    println!("cargo:rerun-if-changed=../../mods/core/sprites");

    let mut png_files: Vec<(String, String)> = fs::read_dir(&sprites_dir)
        .expect("read mods/core/sprites")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
        .filter_map(|p| {
            let file = p.file_name()?.to_string_lossy().into_owned();
            let stem = p.file_stem()?.to_string_lossy().into_owned();
            Some((stem, file))
        })
        .collect();
    png_files.sort();

    for (_, file) in &png_files {
        println!("cargo:rerun-if-changed=../../mods/core/sprites/{file}");
    }

    let mut out = String::from("pub const EMBEDDED_CORE_SPRITES: &[(&str, &[u8])] = &[\n");
    for (stem, file) in png_files {
        out.push_str(&format!(
            "    (\"{stem}\", include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../mods/core/sprites/{file}\"))),\n"
        ));
    }
    out.push_str("];\n");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR");
    fs::write(Path::new(&out_dir).join("embedded_sprites.rs"), out).expect("write embedded_sprites.rs");
}
