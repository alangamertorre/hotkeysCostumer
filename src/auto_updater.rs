use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Deserialize)]
struct JsonVersion {
    version: String,
}

pub fn verify_version() -> Result<bool, Box<dyn std::error::Error>> {
    let exe_url: String =
        "https://github.com/alangamertorre/hotkeysCostumer/raw/main/dist/hotkeysCustomer.exe"
            .to_string();
    let url = "https://raw.githubusercontent.com/alangamertorre/hotkeysCostumer/main/src/version.json";
    let json_network = reqwest::blocking::get(url)?.error_for_status()?.text()?;
    let network_version: JsonVersion = serde_json::from_str(&json_network)?;
    let local_version: JsonVersion = serde_json::from_str(include_str!("version.json"))?;

    println!(
        "Versión remota: {}; versión local: {}",
        &network_version.version, &local_version.version
    );

    if network_version.version != local_version.version {
        let (downloaded_exe, current_exe) = download_file(&exe_url)?;
        schedule_replacement(&downloaded_exe, &current_exe)?;
        return Ok(true);
    }

    Ok(false)
}

fn download_file(url: &str) -> Result<(PathBuf, PathBuf), Box<dyn std::error::Error>> {
    let mut response = reqwest::blocking::get(url)?.error_for_status()?;
    let current_exe = std::env::current_exe()?;
    let destination = current_exe.with_file_name("hotkeysCustomer_update.exe");
    let mut file = std::fs::File::create(&destination)?;
    std::io::copy(&mut response, &mut file)?;

    Ok((destination, current_exe))
}

fn schedule_replacement(
    downloaded_exe: &Path,
    current_exe: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let process_id = std::process::id();
    let temp_dir = std::env::temp_dir();
    let script_path = temp_dir.join(format!("hotkeysCustomer_update_{process_id}.ps1"));
    let log_path = temp_dir.join(format!("hotkeysCustomer_update_{process_id}.log"));
    let script = r#"
param(
    [int]$ParentProcessId,
    [string]$DownloadedExe,
    [string]$TargetExe,
    [string]$LogPath
)

$ErrorActionPreference = 'Stop'
try {
    while (Get-Process -Id $ParentProcessId -ErrorAction SilentlyContinue) {
        Start-Sleep -Milliseconds 250
    }

    Move-Item -LiteralPath $DownloadedExe -Destination $TargetExe -Force
    Start-Process -FilePath $TargetExe -WorkingDirectory (Split-Path -Path $TargetExe -Parent)
} catch {
    $_.ToString() | Set-Content -LiteralPath $LogPath -Encoding UTF8
} finally {
    Remove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue
}
"#;

    std::fs::write(&script_path, script)?;
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ])
        .arg(&script_path)
        .arg(process_id.to_string())
        .arg(downloaded_exe)
        .arg(current_exe)
        .arg(&log_path)
        .spawn()?;

    println!(
        "Se reemplazará el ejecutable al cerrar y luego se reiniciará. Log de errores: {}",
        log_path.display()
    );
    Ok(())
}
