use std::{fmt::Write as _, io::Write as _, path::Path};

/// Packs the languages of the interface into the program, compressed. Each one is a text file in `languages`.
fn languages() {
    let dir = Path::new("../languages");
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    println!("cargo:rerun-if-changed=../languages");
    let mut code = String::from("&[");
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "tsv")).collect();
    files.sort();
    for p in files {
        let id = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default().to_string();
        let text = std::fs::read_to_string(&p).expect("a language file is not UTF-8").replace('\r', "");
        let to = Path::new(&out).join(format!("{id}.z"));
        let mut z = flate2::write::ZlibEncoder::new(std::fs::File::create(&to).expect("OUT_DIR can be written"), flate2::Compression::best());
        z.write_all(text.as_bytes()).and_then(|()| z.finish().map(drop)).expect("OUT_DIR can be written");
        let lines = text.lines().filter(|l| l.contains('\t')).count();
        let _ = write!(code, "({id:?}, {lines}, include_bytes!({:?})),", to.display().to_string());
    }
    std::fs::write(Path::new(&out).join("languages.rs"), code + "]").expect("OUT_DIR can be written");
}
fn main() {
    languages();
    tauri_build::build()
}
