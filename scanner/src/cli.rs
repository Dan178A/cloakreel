use std::path::PathBuf;

use clap::Parser;

/// Auditoría fail-closed de entregables antes de publicar: texto, metadatos
/// EXIF y etiquetas de video.
#[derive(Debug, Parser)]
#[command(
    name = "cloak-scan",
    version,
    about = "Auditoría fail-closed de entregables (texto, EXIF y etiquetas de video)",
    long_about = None,
    after_help = "Códigos de salida: 0 = limpio, 1 = hallazgos, 2 = error (fail-closed)."
)]
pub struct Cli {
    /// Archivo denylist con los términos prohibidos (obligatorio).
    #[arg(long, value_name = "ARCHIVO")]
    pub denylist: PathBuf,

    /// Directorio o archivo a auditar.
    #[arg(long, value_name = "RUTA")]
    pub target: PathBuf,

    /// Emite el informe en JSON (nunca incluye los términos en claro).
    #[arg(long)]
    pub json: bool,

    /// Elimina metadatos EXIF/XMP del archivo indicado en --target (JPEG o PNG).
    #[arg(long = "strip-exif")]
    pub strip_exif: bool,
}

impl Cli {
    pub fn parse_args() -> Self {
        <Self as Parser>::parse()
    }
}
