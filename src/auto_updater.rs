use serde::Deserialize;
use std::io::Write;
use std::process::{Command, exit};

#[derive(Deserialize)]
struct JsonVersion {
    version: String,
}

pub fn verify_version() -> Result<bool, Box<dyn std::error::Error>> {
    let exe_url = "https://raw.githubusercontent.com/alangamertorre/hotkeysCostumer/main/dist/hotkeysCustomer.exe";
    let url =
        "https://raw.githubusercontent.com/alangamertorre/hotkeysCostumer/main/src/version.json";

    // Leer versión remota y versión incrustada en el .exe
    let json_network = reqwest::blocking::get(url)?.error_for_status()?.text()?;
    let json_local = include_str!("version.json");

    let network_version: JsonVersion = serde_json::from_str(&json_network)?;
    let local_version: JsonVersion = serde_json::from_str(json_local)?;

    if network_version.version != local_version.version {
        actualizar_y_reiniciar(exe_url)?;
        return Ok(true);
    }

    Ok(false)
}

fn actualizar_y_reiniciar(url_nuevo_exe: &str) -> Result<(), Box<dyn std::error::Error>> {
    // 1. Descargar validando que la respuesta HTTP sea 200 OK
    let bytes = reqwest::blocking::get(url_nuevo_exe)?
        .error_for_status()?
        .bytes()?;

    // 2. Escribir en temporal y cerrar el archivo antes de reemplazar
    let mut temp_file = tempfile::NamedTempFile::new()?;
    temp_file.write_all(&bytes)?;
    temp_file.flush()?;
    let temp_path = temp_file.into_temp_path();

    // 3. Reemplazar el ejecutable actual
    self_replace::self_replace(&temp_path)?;

    // 4. Relanzar la nueva versión y cerrar la actual
    let exe_actual = std::env::current_exe()?;
    Command::new(exe_actual).spawn()?;
    exit(0);
}
