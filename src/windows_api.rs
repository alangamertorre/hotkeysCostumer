use serde::{Deserialize, Serialize};

pub const DIRECTORIO_EXPLORADOR: &str = "/actualDirFileManager";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtajoFuente {
    pub atajo: String,
    pub descripcion: String,
    pub win_accion: Option<String>,
    pub linux_accion: Option<String>,
    pub mac_accion: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AtajoCompilado {
    pub atajo: String,
    pub descripcion: String,
    pub win_accion: Option<AccionWindows>,
    pub linux_accion: Option<String>,
    pub mac_accion: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccionWindows {
    pub programa: String,
    pub argumentos: Vec<String>,
    pub usar_directorio_explorador: bool,
    pub abrir_directorio: Option<String>,
}

pub fn compilar_atajos(atajos: Vec<AtajoFuente>) -> Result<Vec<AtajoCompilado>, String> {
    atajos
        .into_iter()
        .enumerate()
        .map(|(index, atajo)| {
            let win_accion = atajo
                .win_accion
                .as_deref()
                .map(parsear_accion_windows)
                .transpose()
                .map_err(|error| {
                    format!(
                        "Error en winAccion del atajo {} ({}): {error}",
                        index + 1,
                        atajo.atajo
                    )
                })?;

            Ok(AtajoCompilado {
                atajo: atajo.atajo,
                descripcion: atajo.descripcion,
                win_accion,
                linux_accion: atajo.linux_accion,
                mac_accion: atajo.mac_accion,
            })
        })
        .collect()
}

fn parsear_accion_windows(action: &str) -> Result<AccionWindows, String> {
    let tokens = separar_tokens(action)?;
    let operacion = tokens
        .first()
        .ok_or("La accion de Windows esta vacia")?
        .as_str();
    let (programa, consumed) = if operacion.eq_ignore_ascii_case("start") {
        extraer_programa_start(&tokens[1..])?
    } else if operacion.eq_ignore_ascii_case("fn") {
        let name = tokens
            .get(1)
            .ok_or("La operacion 'fn' requiere un nombre de funcion")?;
        (resolver_funcion_windows(name)?, 1)
    } else {
        return Err(format!(
            "Operacion de Windows desconocida: {operacion}. Se esperaba 'start' o 'fn'."
        ));
    };
    let mut argumentos = Vec::new();
    let mut usar_directorio_explorador = false;
    let mut abrir_directorio = None;

    for parte in tokens.iter().skip(1 + consumed).map(String::as_str) {
        if parte.eq_ignore_ascii_case(DIRECTORIO_EXPLORADOR) {
            usar_directorio_explorador = true;
        } else if parte
            .get(.."/openDir=".len())
            .map(|prefix| prefix.eq_ignore_ascii_case("/openDir="))
            .unwrap_or(false)
        {
            let path = &parte["/openDir=".len()..];
            if path.is_empty() {
                return Err("El parametro '/openDir=' requiere una ruta".to_owned());
            }
            if abrir_directorio.replace(path.to_owned()).is_some() {
                return Err("El parametro '/openDir=' solo puede aparecer una vez".to_owned());
            }
        } else if parte.eq_ignore_ascii_case("/newWindow") {
            argumentos.push("--new-window".to_owned());
        } else if parte.eq_ignore_ascii_case("/incognito") {
            argumentos.push("--incognito".to_owned());
        } else if parte.eq_ignore_ascii_case("/guest") {
            argumentos.push("--guest".to_owned());
        } else if parte.eq_ignore_ascii_case("/kiosk") {
            argumentos.push("--kiosk".to_owned());
        } else if parte.eq_ignore_ascii_case("/maximize") {
            argumentos.push("--start-maximized".to_owned());
        } else if parte.eq_ignore_ascii_case("/disableExtensions") {
            argumentos.push("--disable-extensions".to_owned());
        } else if parte.eq_ignore_ascii_case("/restoreSession") {
            argumentos.push("--restore-last-session".to_owned());
        } else if let Some(value) = valor_parametro(parte, "/profile=") {
            argumentos.push(format!(
                "--profile-directory={}",
                valor_requerido(value, "/profile=")?
            ));
        } else if let Some(value) = valor_parametro(parte, "/userDataDir=") {
            argumentos.push(format!(
                "--user-data-dir={}",
                valor_requerido(value, "/userDataDir=")?
            ));
        } else if let Some(value) = valor_parametro(parte, "/app=") {
            argumentos.push(format!("--app={}", valor_requerido(value, "/app=")?));
        } else {
            argumentos.push(parte.to_owned());
        }
    }

    Ok(AccionWindows {
        programa,
        argumentos,
        usar_directorio_explorador,
        abrir_directorio,
    })
}

fn extraer_programa_start(tokens: &[String]) -> Result<(String, usize), String> {
    let first = tokens
        .first()
        .ok_or("La operacion 'start' requiere un programa")?;

    if !parece_ruta(first) || tiene_extension_ejecutable(first) {
        return Ok((first.clone(), 1));
    }

    let mut program = first.clone();
    for (index, token) in tokens.iter().enumerate().skip(1) {
        if token.starts_with('/') || token.starts_with("--") {
            break;
        }
        program.push(' ');
        program.push_str(token);
        if tiene_extension_ejecutable(&program) {
            return Ok((program, index + 1));
        }
    }

    Err(format!(
        "No se encontro el archivo ejecutable en la ruta '{program}'. Incluye .exe, .bat o .cmd."
    ))
}

fn parece_ruta(value: &str) -> bool {
    value.contains('\\') || value.contains('/') || value.starts_with('%')
}

fn tiene_extension_ejecutable(value: &str) -> bool {
    let file_name = value.rsplit(['\\', '/']).next().unwrap_or(value);
    [".exe", ".bat", ".cmd", ".com"]
        .iter()
        .any(|extension| file_name.to_ascii_lowercase().ends_with(extension))
}

fn resolver_funcion_windows(name: &str) -> Result<String, String> {
    let program = match name.to_ascii_lowercase().as_str() {
        "chrome" => "chrome.exe",
        "edge" => "msedge.exe",
        "firefox" => "firefox.exe",
        "word" => "WINWORD.EXE",
        "excel" => "EXCEL.EXE",
        "powerpoint" => "POWERPNT.EXE",
        "onenote" => "ONENOTE.EXE",
        "teams" => "ms-teams.exe",
        "zoom" => "Zoom.exe",
        "acrobat" => "Acrobat.exe",
        _ => return Err(format!("Funcion de Windows desconocida: {name}")),
    };
    Ok(program.to_owned())
}

fn valor_parametro<'a>(token: &'a str, parameter: &str) -> Option<&'a str> {
    token
        .get(..parameter.len())
        .filter(|prefix| prefix.eq_ignore_ascii_case(parameter))
        .map(|_| &token[parameter.len()..])
}

fn valor_requerido<'a>(value: &'a str, parameter: &str) -> Result<&'a str, String> {
    if value.is_empty() {
        Err(format!("El parametro '{parameter}' requiere un valor"))
    } else {
        Ok(value)
    }
}

fn separar_tokens(input: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut token = String::new();
    let mut dentro_comillas = false;

    for caracter in input.chars() {
        match caracter {
            '"' => dentro_comillas = !dentro_comillas,
            caracter if caracter.is_whitespace() && !dentro_comillas => {
                if !token.is_empty() {
                    tokens.push(std::mem::take(&mut token));
                }
            }
            _ => token.push(caracter),
        }
    }

    if dentro_comillas {
        return Err("La accion contiene comillas sin cerrar".to_owned());
    }
    if !token.is_empty() {
        tokens.push(token);
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compila_acciones_de_cmd_y_vscode() {
        let source = r#"[
            {
                "atajo": "ControlLeft + Alt + KeyT",
                "descripcion": "Abrir terminal",
                "winAccion": "start cmd.exe /actualDirFileManager"
            },
            {
                "atajo": "ControlLeft + Alt + KeyC",
                "descripcion": "Abrir VS Code",
                "winAccion": "start code.exe --new-window /actualDirFileManager"
            }
        ]"#;
        let atajos: Vec<AtajoFuente> = serde_json::from_str(source).unwrap();
        let compiled = compilar_atajos(atajos).unwrap();

        let cmd = compiled[0].win_accion.as_ref().unwrap();
        assert_eq!(cmd.programa, "cmd.exe");
        assert!(cmd.argumentos.is_empty());
        assert!(cmd.usar_directorio_explorador);
        assert_eq!(cmd.abrir_directorio, None);

        let vscode = compiled[1].win_accion.as_ref().unwrap();
        assert_eq!(vscode.programa, "code.exe");
        assert_eq!(vscode.argumentos, ["--new-window"]);
        assert!(vscode.usar_directorio_explorador);
    }

    #[test]
    fn compila_ruta_especifica_incluyendo_espacios() {
        let compiled =
            parsear_accion_windows(r#"start code.exe --new-window /openDir="C:/""#).unwrap();

        assert_eq!(compiled.programa, "code.exe");
        assert_eq!(compiled.argumentos, ["--new-window"]);
        assert_eq!(compiled.abrir_directorio.as_deref(), Some("C:/"));
        assert!(!compiled.usar_directorio_explorador);
    }

    #[test]
    fn acepta_ruta_a_bat_con_espacios_y_variable_de_usuario() {
        let compiled =
            parsear_accion_windows(r#"start %USERPROFILE%\Documents\Mi carpeta\Mi script.bat"#)
                .unwrap();

        assert_eq!(
            compiled.programa,
            r"%USERPROFILE%\Documents\Mi carpeta\Mi script.bat"
        );
        assert!(compiled.argumentos.is_empty());
    }

    #[test]
    fn new_window_es_opcional_en_start() {
        let compiled = parsear_accion_windows("start code.exe").unwrap();
        assert!(compiled.argumentos.is_empty());

        let compiled = parsear_accion_windows("start code.exe /newWindow").unwrap();
        assert_eq!(compiled.argumentos, ["--new-window"]);
    }

    #[test]
    fn fn_reconoce_las_diez_aplicaciones() {
        let aliases = [
            ("chrome", "chrome.exe"),
            ("edge", "msedge.exe"),
            ("firefox", "firefox.exe"),
            ("word", "WINWORD.EXE"),
            ("excel", "EXCEL.EXE"),
            ("powerpoint", "POWERPNT.EXE"),
            ("onenote", "ONENOTE.EXE"),
            ("teams", "ms-teams.exe"),
            ("zoom", "Zoom.exe"),
            ("acrobat", "Acrobat.exe"),
        ];

        for (alias, program) in aliases {
            let compiled = parsear_accion_windows(&format!("fn {alias}")).unwrap();
            assert_eq!(compiled.programa, program);
        }
    }

    #[test]
    fn traduce_utilidades_de_navegador_y_valores_con_espacios() {
        let compiled = parsear_accion_windows(
            r#"fn chrome /newWindow /incognito /guest /kiosk /maximize /disableExtensions /restoreSession /profile="Perfil profesor" /userDataDir="C:/Datos Chrome" /app=https://classroom.google.com"#,
        )
        .unwrap();

        assert_eq!(
            compiled.argumentos,
            [
                "--new-window",
                "--incognito",
                "--guest",
                "--kiosk",
                "--start-maximized",
                "--disable-extensions",
                "--restore-last-session",
                "--profile-directory=Perfil profesor",
                "--user-data-dir=C:/Datos Chrome",
                "--app=https://classroom.google.com",
            ]
        );
    }

    #[test]
    fn fn_desconocida_o_parametro_sin_valor_falla() {
        assert!(parsear_accion_windows("fn aplicacion_inventada").is_err());
        assert!(parsear_accion_windows("fn chrome /profile=").is_err());
        assert!(parsear_accion_windows("fn chrome /app=").is_err());
    }

    #[test]
    fn requiere_una_ruta_para_open_dir() {
        assert!(parsear_accion_windows("start code.exe /openDir=").is_err());
        assert!(parsear_accion_windows(r#"start code.exe /openDir="C:/ruta"#).is_err());
    }

    #[test]
    fn informa_acciones_no_soportadas_con_el_atajo() {
        let source = r#"[
            {
                "atajo": "ControlLeft + Alt + KeyT",
                "descripcion": "Abrir terminal",
                "winAccion": "cmd.exe /c echo hola"
            }
        ]"#;
        let atajos: Vec<AtajoFuente> = serde_json::from_str(source).unwrap();

        let error = match compilar_atajos(atajos) {
            Ok(_) => panic!("Se esperaba un error de compilacion"),
            Err(error) => error,
        };
        assert!(error.contains("ControlLeft + Alt + KeyT"));
        assert!(error.contains("Se esperaba 'start'"));
    }
}
