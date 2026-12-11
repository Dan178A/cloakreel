use std::fmt;
use std::path::PathBuf;

/// Errores del escáner. Todos ellos implican código de salida 2 (fail-closed).
///
/// Los mensajes solo contienen rutas y detalles técnicos; nunca términos de la
/// denylist ni valores de metadatos, para no duplicar la fuga en los logs.
#[derive(Debug)]
pub enum ScanError {
    /// La denylist no existe en la ruta indicada.
    DenylistMissing(PathBuf),
    /// La denylist existe pero no contiene ningún término útil.
    DenylistEmpty(PathBuf),
    /// Error de E/S al leer o escribir un archivo concreto.
    Io { path: PathBuf, detail: String },
    /// El objetivo del escaneo no existe.
    TargetMissing(PathBuf),
    /// El objetivo no es un directorio ni un archivo regular.
    TargetNotAnalyzable(PathBuf),
    /// Falta una herramienta externa obligatoria (por ejemplo `ffprobe`).
    ToolMissing(&'static str),
    /// Una herramienta externa falló o devolvió datos no interpretables.
    ToolFailed { path: PathBuf, detail: String },
    /// El archivo no se puede analizar con las capacidades actuales.
    Unsupported { path: PathBuf, detail: String },
    /// Error interno inesperado.
    Internal(String),
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScanError::DenylistMissing(path) => write!(
                f,
                "denylist no encontrada en '{}': modo fail-closed activado",
                path.display()
            ),
            ScanError::DenylistEmpty(path) => write!(
                f,
                "denylist vacía en '{}' (sin términos útiles): modo fail-closed activado",
                path.display()
            ),
            ScanError::Io { path, detail } => {
                write!(f, "error de E/S en '{}': {detail}", path.display())
            }
            ScanError::TargetMissing(path) => {
                write!(f, "el objetivo '{}' no existe", path.display())
            }
            ScanError::TargetNotAnalyzable(path) => write!(
                f,
                "el objetivo '{}' no es un directorio ni un archivo regular",
                path.display()
            ),
            ScanError::ToolMissing(tool) => write!(
                f,
                "herramienta obligatoria '{tool}' no disponible: modo fail-closed activado"
            ),
            ScanError::ToolFailed { path, detail } => {
                write!(f, "'{}' no pudo analizarse: {detail}", path.display())
            }
            ScanError::Unsupported { path, detail } => {
                write!(f, "'{}' no es analizable: {detail}", path.display())
            }
            ScanError::Internal(detail) => write!(f, "error interno: {detail}"),
        }
    }
}

impl std::error::Error for ScanError {}
