use hotkeys_customer::windows_api::{AtajoCompilado, AtajoFuente, compilar_atajos};
use std::fs;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let project_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let source_path = project_root.join("src").join("data.json");
    let output_path = project_root.join("src").join("data_compilada.json");

    let source = fs::read_to_string(&source_path)?;
    let atajos: Vec<AtajoFuente> = serde_json::from_str(&source)?;
    let compiled = compilar_atajos(atajos).map_err(std::io::Error::other)?;
    let output = serde_json::to_string_pretty::<Vec<AtajoCompilado>>(&compiled)?;

    fs::write(&output_path, output)?;
    println!(
        "Se compilaron {} atajos en {}",
        compiled.len(),
        output_path.display()
    );

    Ok(())
}
