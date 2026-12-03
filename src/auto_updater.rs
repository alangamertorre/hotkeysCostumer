use std::{fs::File, io};

pub fn verify_version() -> Result<(), Box<dyn std::error::Error>> {
    let url = "https://sitio.com/documento.pdf";

    let mut respuesta = reqwest::blocking::get(url)?.error_for_status()?;
    let mut archivo = File::create("documento.pdf")?;
    io::copy(&mut respuesta, &mut archivo)?;

    println!("Archivo descargado.");
    Ok(())
}
