use std::env;
use std::fs;
use std::path::Path;

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let core_dir = Path::new(&manifest_dir).join("../../mods/core");
    println!("cargo:rerun-if-changed=../../mods/core");

    assert!(core_dir.join("mod.toml").is_file(), "missing mods/core/mod.toml");

    let mut toml_files: Vec<String> = fs::read_dir(&core_dir)
        .expect("read mods/core")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("toml"))
                && p.file_name().is_some_and(|n| n != "mod.toml")
        })
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    toml_files.sort();

    for name in &toml_files {
        println!("cargo:rerun-if-changed=../../mods/core/{name}");
    }
    println!("cargo:rerun-if-changed=../../mods/core/mod.toml");

    let mut out = String::from(
        "pub const EMBEDDED_CORE_MOD_TOML: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../mods/core/mod.toml\"));\n",
    );
    out.push_str("pub const EMBEDDED_CORE_FILES: &[(&str, &str)] = &[\n");
    for name in toml_files {
        out.push_str(&format!(
            "    (\"mods/core/{name}\", include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../mods/core/{name}\"))),\n"
        ));
    }
    out.push_str("];\n");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR");
    fs::write(Path::new(&out_dir).join("embedded_core.rs"), out).expect("write embedded_core.rs");
}
