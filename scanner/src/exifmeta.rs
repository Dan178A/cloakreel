use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use crate::error::ScanError;
use crate::matcher::Matcher;
use crate::model::{Finding, Kind};

/// Etiquetas EXIF que identifican a una persona, equipo o flujo de trabajo.
/// Su mera presencia ya se reporta como hallazgo (auditoría previa a publicar).
const SENSITIVE_TAGS: &[&str] = &[
    "Make",
    "Model",
    "LensMake",
    "LensModel",
    "LensSerialNumber",
    "SerialNumber",
    "BodySerialNumber",
    "CameraOwnerName",
    "OwnerName",
    "Artist",
    "Copyright",
    "Software",
    "ProcessingSoftware",
    "HostComputer",
    "ImageDescription",
    "UserComment",
    "XPAuthor",
    "XPComment",
    "ImageUniqueID",
    "MakerNote",
];

/// Extensiones con contenedor EXIF soportado para detección.
pub const EXIF_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "tif", "tiff", "webp"];

pub fn has_exif_extension(path: &str) -> bool {
    path.rsplit('.')
        .next()
        .is_some_and(|extension| EXIF_EXTENSIONS.contains(&extension.to_lowercase().as_str()))
}

/// Audita los metadatos EXIF de un archivo.
///
/// - Si el contenedor no tiene EXIF -> sin hallazgos.
/// - Si el contenedor está dañado y no se puede leer -> error (fail-closed).
/// - Cualquier etiqueta GPS presente -> un hallazgo agregado.
/// - Etiquetas sensibles (cámara, autor, software...) -> hallazgo por etiqueta.
/// - Cualquier término de la denylist dentro de un valor -> hallazgo enmascarado.
pub fn audit(
    path: &Path,
    relative_path: &str,
    matcher: &Matcher,
) -> Result<Vec<Finding>, ScanError> {
    let file = File::open(path).map_err(|err| ScanError::Io {
        path: path.to_path_buf(),
        detail: err.to_string(),
    })?;
    let mut reader = BufReader::new(file);
    let exif = match exif::Reader::new().read_from_container(&mut reader) {
        Ok(exif) => exif,
        Err(exif::Error::NotFound(_)) => return Ok(Vec::new()),
        Err(err) => {
            return Err(ScanError::Unsupported {
                path: path.to_path_buf(),
                detail: format!("no se pudo interpretar el contenedor: {err}"),
            })
        }
    };

    let mut findings: Vec<Finding> = Vec::new();
    let mut gps_tags: Vec<String> = Vec::new();
    let mut reported_tags: Vec<String> = Vec::new();

    for field in exif.fields() {
        let tag_name = field.tag.to_string();
        let value = field.display_value().with_unit(&exif).to_string();

        if field.tag.context() == exif::Context::Gps {
            if !gps_tags.iter().any(|tag| tag == &tag_name) {
                gps_tags.push(tag_name.clone());
            }
        } else if SENSITIVE_TAGS.contains(&tag_name.as_str())
            && !reported_tags.iter().any(|tag| tag == &tag_name)
        {
            reported_tags.push(tag_name.clone());
            findings.push(Finding::new(
                relative_path,
                Kind::Exif,
                format!("metadato sensible presente: {tag_name}"),
            ));
        }

        for hit in matcher.find_all(&value) {
            findings.push(
                Finding::new(
                    relative_path,
                    Kind::Exif,
                    format!("coincidencia en metadato EXIF: {tag_name}"),
                )
                .with_masked(matcher.masked_term(hit.term_index)),
            );
        }
    }

    if !gps_tags.is_empty() {
        findings.push(Finding::new(
            relative_path,
            Kind::Exif,
            format!("GPS presente ({} etiqueta(s))", gps_tags.len()),
        ));
    }

    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::{has_exif_extension, SENSITIVE_TAGS};

    #[test]
    fn detects_exif_extensions_case_insensitively() {
        assert!(has_exif_extension("foto.JPG"));
        assert!(has_exif_extension("captura.png"));
        assert!(has_exif_extension("escaneo.tiff"));
        assert!(!has_exif_extension("nota.md"));
        assert!(!has_exif_extension("video.mp4"));
        assert!(!has_exif_extension("sin-extension"));
    }

    #[test]
    fn gps_is_not_in_the_plain_tag_list() {
        assert!(!SENSITIVE_TAGS.contains(&"GPSLatitude"));
        assert!(SENSITIVE_TAGS.contains(&"Make"));
        assert!(SENSITIVE_TAGS.contains(&"Artist"));
    }
}
