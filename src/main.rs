#![windows_subsystem = "windows"]

use hotkeys_customer::windows_api::{AccionWindows, AtajoCompilado, AtajoFuente, compilar_atajos};
use rdev::{Event, EventType, listen};
use std::collections::HashSet;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::{format, fs};

mod auto_updater;

fn main() {
    match auto_updater::verify_version() {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => informar_error(&error.to_string()),
    }

    if let Err(error) = run() {
        informar_error(&error.to_string());
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let executable = std::env::current_exe()?;
    let executable_folder = executable
        .parent()
        .ok_or("No se pudo determinar la carpeta del ejecutable")?;
    let executable_data_path = executable_folder.join("data.json");
    let data_path = if executable_data_path.is_file() {
        executable_data_path
    } else {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("dist")
            .join("data.json")
    };
    let raw_content = fs::read_to_string(&data_path)
        .map_err(|error| format!("No se pudo leer {}: {error}", data_path.display()))?;
    let source: Vec<AtajoFuente> = serde_json::from_str(&raw_content)?;
    let json_content: Vec<AtajoCompilado> =
        compilar_atajos(source).map_err(std::io::Error::other)?;

    let (event_sender, event_receiver) = mpsc::channel::<Event>();
    let _worker = thread::Builder::new()
        .name("atajos-eventos".to_owned())
        .spawn(move || {
            let mut teclas_activas: HashSet<String> = HashSet::new();

            for event in event_receiver {
                match event.event_type {
                    EventType::KeyPress(key) => {
                        let tecla = format!("{:?}", key);

                        if teclas_activas.insert(tecla) {
                            for item in &json_content {
                                if coincide_atajo(&item.atajo, &teclas_activas) {
                                    if let Err(error) = ejecutar_comando(item) {
                                        informar_error(&error);
                                    }
                                }
                            }
                        }
                    }
                    EventType::KeyRelease(key) => {
                        let tecla = format!("{:?}", key);
                        teclas_activas.remove(&tecla);
                    }
                    _ => {}
                }
            }
        })?;

    listen(move |event: Event| {
        if matches!(
            &event.event_type,
            EventType::KeyPress(_) | EventType::KeyRelease(_)
        ) && let Err(error) = event_sender.send(event)
        {
            informar_error(&format!("Se detuvo el procesamiento de atajos: {error}"));
            std::process::exit(1);
        }
    })
    .map_err(|error| std::io::Error::other(format!("Error al escuchar eventos: {error:?}")))?;
    Ok(())
}

/// Comprueba si todas las teclas definidas en `atajo` están presionadas al mismo tiempo
fn coincide_atajo(atajo: &str, teclas_activas: &HashSet<String>) -> bool {
    let teclas_requeridas: Vec<&str> = atajo.split(" + ").map(str::trim).collect();

    teclas_requeridas.len() == teclas_activas.len()
        && teclas_requeridas
            .iter()
            .all(|&t| teclas_activas.contains(t))
}

fn ejecutar_comando(item: &AtajoCompilado) -> Result<(), String> {
    if cfg!(target_os = "windows") {
        if let Some(action) = item.win_accion.as_ref() {
            #[cfg(target_os = "windows")]
            return ejecutar_accion_windows(action);
        }
    } else if cfg!(target_os = "macos") {
        if let Some(action) = item.mac_accion.as_deref() {
            return Command::new("sh")
                .arg("-c")
                .arg(action)
                .spawn()
                .map(|_| ())
                .map_err(|error| format!("No se pudo ejecutar la accion: {error}"));
        }
    } else if cfg!(target_os = "linux") {
        if let Some(action) = item.linux_accion.as_deref() {
            return Command::new("sh")
                .arg("-c")
                .arg(action)
                .spawn()
                .map(|_| ())
                .map_err(|error| format!("No se pudo ejecutar la accion: {error}"));
        }
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn ejecutar_accion_windows(action: &AccionWindows) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};

    const CREATE_NEW_CONSOLE: u32 = 0x00000010;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let es_cmd = Path::new(&action.programa)
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.eq_ignore_ascii_case("cmd.exe") || name.eq_ignore_ascii_case("cmd"))
        .unwrap_or(false);
    let programa_expandido = expandir_variables_windows(&action.programa)?;
    let es_script_lote = Path::new(&programa_expandido)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            extension.eq_ignore_ascii_case("bat") || extension.eq_ignore_ascii_case("cmd")
        })
        .unwrap_or(false);

    let directorio = if let Some(path) = action.abrir_directorio.as_deref() {
        Some(PathBuf::from(expandir_variables_windows(path)?))
    } else if action.usar_directorio_explorador {
        let actual = obtener_directorio_explorador()?;
        actual.or_else(|| {
            if es_cmd {
                std::env::var_os("WINDIR")
                    .map(PathBuf::from)
                    .map(|windows_dir| windows_dir.join("System32"))
                    .or_else(|| Some(PathBuf::from(r"C:\Windows\System32")))
            } else {
                None
            }
        })
    } else {
        None
    };

    let executable = resolver_programa_windows(&programa_expandido)?;
    let mut command = if es_script_lote {
        if !action.argumentos.is_empty() {
            return Err("Los archivos .bat y .cmd no admiten argumentos adicionales.".to_owned());
        }
        comando_script_lote(&executable)
    } else {
        let mut app_command = Command::new(&executable);
        app_command.args(&action.argumentos);
        app_command
    };
    if es_cmd && action.argumentos.is_empty() {
        command.arg("/K");
    }
    if let Some(path) = directorio {
        command.current_dir(&path);
        if !es_cmd && !es_script_lote {
            command.arg(path);
        }
    }
    if es_cmd || es_script_lote {
        command.creation_flags(CREATE_NEW_CONSOLE);
    } else if executable.is_absolute() {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    command
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("No se pudo iniciar '{}': {error}", executable.display()))
}

#[cfg(target_os = "windows")]
fn comando_script_lote(path: &std::path::Path) -> Command {
    use std::os::windows::process::CommandExt;

    let mut command = Command::new("cmd.exe");
    command.raw_arg(format!("/D /C call \"{}\"", path.display()));
    command
}

#[cfg(target_os = "windows")]
fn expandir_variables_windows(value: &str) -> Result<std::path::PathBuf, String> {
    let decoded = value.replace("%20", " ");
    let mut expanded = String::new();
    let mut remaining = decoded.as_str();

    while let Some(start) = remaining.find('%') {
        expanded.push_str(&remaining[..start]);
        let variable_start = start + 1;
        let end = remaining[variable_start..]
            .find('%')
            .map(|offset| variable_start + offset)
            .ok_or_else(|| format!("Variable de entorno sin cerrar en la ruta '{value}'"))?;
        let variable = &remaining[variable_start..end];
        let value = std::env::var_os(variable)
            .ok_or_else(|| format!("No existe la variable de entorno '%{variable}%'"))?;
        expanded.push_str(&value.to_string_lossy());
        remaining = &remaining[end + 1..];
    }

    expanded.push_str(remaining);
    Ok(std::path::PathBuf::from(expanded))
}

#[cfg(target_os = "windows")]
fn resolver_programa_windows(program: &std::path::Path) -> Result<std::path::PathBuf, String> {
    use std::path::{Path, PathBuf};

    if program.is_absolute() || program.components().count() > 1 {
        return if program.is_file() {
            Ok(program.to_path_buf())
        } else {
            Err(format!(
                "No se encontro el archivo '{}'. Comprueba que la ruta exista.",
                program.display()
            ))
        };
    }

    let program = program.to_string_lossy();
    let program = program.as_ref();
    let program_name = Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(program);
    if matches!(
        program_name.to_ascii_lowercase().as_str(),
        "code" | "code.exe" | "code.cmd"
    ) {
        let standard_locations = [
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .map(|root| {
                    root.join("Programs")
                        .join("Microsoft VS Code")
                        .join("Code.exe")
                }),
            std::env::var_os("PROGRAMFILES")
                .map(PathBuf::from)
                .map(|root| root.join("Microsoft VS Code").join("Code.exe")),
            std::env::var_os("ProgramFiles(x86)")
                .map(PathBuf::from)
                .map(|root| root.join("Microsoft VS Code").join("Code.exe")),
        ];
        if let Some(executable) = standard_locations
            .into_iter()
            .flatten()
            .find(|candidate| candidate.is_file())
        {
            return Ok(executable);
        }

        if let Some(path) = std::env::var_os("PATH") {
            if let Some(executable) = encontrar_code_en_rutas(std::env::split_paths(&path)) {
                return Ok(executable);
            }
        }

        return Err(
            "No se encontro Visual Studio Code. Instala VS Code o anade su carpeta 'bin' al PATH de Windows."
                .to_owned(),
        );
    }

    let roots = [
        std::env::var_os("PROGRAMFILES").map(PathBuf::from),
        std::env::var_os("ProgramFiles(x86)").map(PathBuf::from),
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
        std::env::var_os("APPDATA").map(PathBuf::from),
    ];
    let office_roots = roots.iter().take(2).flatten().flat_map(|root| {
        [
            root.join("Microsoft Office").join("root").join("Office16"),
            root.join("Microsoft Office").join("Office16"),
        ]
    });

    let candidates: Vec<PathBuf> = match program.to_ascii_lowercase().as_str() {
        "chrome.exe" => roots
            .iter()
            .take(3)
            .flatten()
            .map(|root| {
                root.join("Google")
                    .join("Chrome")
                    .join("Application")
                    .join(program)
            })
            .collect(),
        "msedge.exe" => roots
            .iter()
            .take(2)
            .flatten()
            .map(|root| {
                root.join("Microsoft")
                    .join("Edge")
                    .join("Application")
                    .join(program)
            })
            .collect(),
        "firefox.exe" => roots
            .iter()
            .take(2)
            .flatten()
            .map(|root| root.join("Mozilla Firefox").join(program))
            .collect(),
        "winword.exe" | "excel.exe" | "powerpnt.exe" | "onenote.exe" => {
            office_roots.map(|root| root.join(program)).collect()
        }
        "zoom.exe" => roots
            .iter()
            .skip(3)
            .flatten()
            .map(|root| root.join("Zoom").join("bin").join(program))
            .collect(),
        "acrobat.exe" => roots
            .iter()
            .take(2)
            .flatten()
            .flat_map(|root| {
                [
                    root.join("Adobe")
                        .join("Acrobat DC")
                        .join("Acrobat")
                        .join(program),
                    root.join("Adobe")
                        .join("Acrobat Reader DC")
                        .join("Reader")
                        .join("AcroRd32.exe"),
                ]
            })
            .collect(),
        "ms-teams.exe" => roots
            .iter()
            .skip(2)
            .take(1)
            .flatten()
            .map(|root| root.join("Microsoft").join("WindowsApps").join(program))
            .collect(),
        _ => Vec::new(),
    };

    Ok(candidates
        .into_iter()
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| PathBuf::from(program)))
}

#[cfg(target_os = "windows")]
fn encontrar_code_en_rutas(
    directories: impl IntoIterator<Item = std::path::PathBuf>,
) -> Option<std::path::PathBuf> {
    directories.into_iter().find_map(|directory| {
        [
            directory.join("Code.exe"),
            directory.join("code.exe"),
            directory.join("..").join("Code.exe"),
        ]
        .into_iter()
        .find(|candidate| candidate.is_file())
    })
}

#[cfg(target_os = "windows")]
fn obtener_directorio_explorador() -> Result<Option<std::path::PathBuf>, String> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;

    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let script = r#"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win32 {
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();
}
"@
$hwnd = [Win32]::GetForegroundWindow()
$shell = New-Object -ComObject Shell.Application
foreach ($window in $shell.Windows()) {
    if ($window.HWND -eq $hwnd) {
        $path = $window.Document.Folder.Self.Path
        if ($path) { [Console]::Write($path) }
        break
    }
}
"#;

    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|error| format!("No se pudo consultar la ruta del Explorador: {error}"))?;

    if !output.status.success() {
        return Err(format!(
            "PowerShell no pudo consultar la ruta del Explorador: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Ok((!path.is_empty()).then(|| std::path::PathBuf::from(path)))
}

fn informar_error(error: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                window: *mut std::ffi::c_void,
                text: *const u16,
                caption: *const u16,
                kind: u32,
            ) -> i32;
        }

        let texto: Vec<u16> = OsStr::new(error).encode_wide().chain(Some(0)).collect();
        let titulo: Vec<u16> = OsStr::new("Error en atajos personalizados")
            .encode_wide()
            .chain(Some(0))
            .collect();
        unsafe {
            MessageBoxW(std::ptr::null_mut(), texto.as_ptr(), titulo.as_ptr(), 0x10);
        }
    }
    #[cfg(not(target_os = "windows"))]
    eprintln!("{error}");
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn encuentra_code_exe_junto_a_la_carpeta_bin_del_path() {
        let unique_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let install_dir = std::env::temp_dir().join(format!(
            "atajos-vscode-test-{}-{unique_id}",
            std::process::id()
        ));
        let bin_dir = install_dir.join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let code_exe = install_dir.join("Code.exe");
        fs::write(&code_exe, []).unwrap();

        let resolved = encontrar_code_en_rutas([bin_dir]).unwrap();
        assert!(resolved.is_file());
        assert_eq!(
            fs::canonicalize(resolved).unwrap(),
            fs::canonicalize(&code_exe).unwrap()
        );

        fs::remove_file(code_exe).unwrap();
        fs::remove_dir(install_dir.join("bin")).unwrap();
        fs::remove_dir(install_dir).unwrap();
    }

    #[test]
    fn expande_userprofile_a_la_carpeta_del_usuario_actual() {
        let profile = std::env::var_os("USERPROFILE").unwrap();
        let expanded = expandir_variables_windows(r"%USERPROFILE%\Documents\Clase").unwrap();

        assert_eq!(
            expanded,
            std::path::PathBuf::from(profile)
                .join("Documents")
                .join("Clase")
        );
    }

    #[test]
    fn convierte_porcentaje_20_en_espacio_en_rutas() {
        let profile = std::env::var_os("USERPROFILE").unwrap();
        let expanded =
            expandir_variables_windows(r"%USERPROFILE%\Documents\Mi%20clase\archivo.bat").unwrap();

        assert_eq!(
            expanded,
            std::path::PathBuf::from(profile)
                .join("Documents")
                .join("Mi clase")
                .join("archivo.bat")
        );
    }

    #[test]
    fn ejecuta_bat_con_espacios_en_la_ruta() {
        let unique_id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let test_dir = std::env::temp_dir().join(format!(
            "atajos-bat-test-{}-{unique_id}",
            std::process::id()
        ));
        fs::create_dir_all(&test_dir).unwrap();
        let script = test_dir.join("Set Up Programacion.bat");
        fs::write(&script, b"@echo off\r\nexit /b 0\r\n").unwrap();

        let output = comando_script_lote(&script).output().unwrap();
        assert!(
            output.status.success(),
            "CMD fallo: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        fs::remove_file(script).unwrap();
        fs::remove_dir(test_dir).unwrap();
    }
}
