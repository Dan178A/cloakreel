use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::ScanError;

const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
const XMP_JPEG_SIGNATURE: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const XMP_PNG_KEYWORD: &[u8] = b"XML:com.adobe.xmp";

/// Resumen de una operación de limpieza de metadatos.
#[derive(Debug, Clone, Serialize)]
pub struct StripSummary {
    pub path: String,
    pub format: String,
    pub removed_segments: usize,
    pub bytes_removed: usize,
}

/// Resultado interno del stripping sobre memoria.
#[derive(Debug)]
pub struct StripOutcome {
    pub format: &'static str,
    pub removed_segments: usize,
    pub bytes: Vec<u8>,
}

impl StripOutcome {
    pub fn changed(&self) -> bool {
        self.removed_segments > 0
    }
}

/// Elimina metadatos EXIF/XMP de un archivo JPEG o PNG, conservando el resto de
/// la estructura para que la imagen siga siendo decodificable.
///
/// La escritura es atómica dentro del mismo directorio (temporal + renombrado) y
/// solo se realiza si había algo que eliminar.
pub fn strip_file(path: &Path) -> Result<StripSummary, ScanError> {
    if !path.exists() {
        return Err(ScanError::TargetMissing(path.to_path_buf()));
    }
    if !path.is_file() {
        return Err(ScanError::Unsupported {
            path: path.to_path_buf(),
            detail: "el modo --strip-exif requiere un archivo de imagen (JPEG o PNG)".to_string(),
        });
    }

    let original = fs::read(path).map_err(|err| ScanError::Io {
        path: path.to_path_buf(),
        detail: err.to_string(),
    })?;
    let original_len = original.len();
    let outcome = strip_bytes(&original).map_err(|detail| ScanError::Unsupported {
        path: path.to_path_buf(),
        detail,
    })?;

    let removed_bytes = original_len.saturating_sub(outcome.bytes.len());
    if outcome.changed() {
        write_atomically(path, &outcome.bytes)?;
    }

    Ok(StripSummary {
        path: path.display().to_string(),
        format: outcome.format.to_string(),
        removed_segments: outcome.removed_segments,
        bytes_removed: removed_bytes,
    })
}

/// Transforma en memoria. Devuelve error si el formato no es JPEG/PNG o si la
/// estructura está dañada (nunca se escribe un archivo a medias).
pub fn strip_bytes(data: &[u8]) -> Result<StripOutcome, String> {
    if data.starts_with(&[0xFF, 0xD8]) {
        let (bytes, removed) = strip_jpeg(data)?;
        return Ok(StripOutcome {
            format: "JPEG",
            removed_segments: removed,
            bytes,
        });
    }
    if data.starts_with(&PNG_SIGNATURE) {
        let (bytes, removed) = strip_png(data)?;
        return Ok(StripOutcome {
            format: "PNG",
            removed_segments: removed,
            bytes,
        });
    }
    Err("formato no soportado para --strip-exif (se admite JPEG y PNG)".to_string())
}

fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), ScanError> {
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "imagen".to_string());
    let temporary: PathBuf = directory.join(format!(".{file_name}.cloak-strip.tmp"));

    fs::write(&temporary, bytes).map_err(|err| ScanError::Io {
        path: temporary.clone(),
        detail: err.to_string(),
    })?;
    match fs::rename(&temporary, path) {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = fs::remove_file(&temporary);
            Err(ScanError::Io {
                path: path.to_path_buf(),
                detail: err.to_string(),
            })
        }
    }
}

/// Elimina los segmentos APP1 de EXIF y XMP de un JPEG.
///
/// Solo se recorre la cabecera hasta el inicio del barrido (`SOS`); a partir de
/// ahí los datos entrópicos se copian tal cual.
fn strip_jpeg(data: &[u8]) -> Result<(Vec<u8>, usize), String> {
    if data.len() < 2 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err("JPEG sin marcador SOI".to_string());
    }
    let mut output = Vec::with_capacity(data.len());
    output.extend_from_slice(&data[..2]);
    let mut cursor = 2usize;
    let mut removed = 0usize;

    while cursor + 1 < data.len() {
        if data[cursor] != 0xFF {
            return Err(format!(
                "estructura JPEG inválida en el byte {cursor}: se esperaba un marcador"
            ));
        }
        let marker = data[cursor + 1];

        if marker == 0xD9 {
            // Fin de imagen.
            output.extend_from_slice(&data[cursor..]);
            return Ok((output, removed));
        }
        if marker == 0xDA {
            // Inicio del barrido: el resto son datos comprimidos opacos.
            output.extend_from_slice(&data[cursor..]);
            return Ok((output, removed));
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            // Marcadores sin longitud (RSTn y TEM).
            output.extend_from_slice(&data[cursor..cursor + 2]);
            cursor += 2;
            continue;
        }

        if cursor + 4 > data.len() {
            return Err("segmento JPEG truncado".to_string());
        }
        let length = u16::from_be_bytes([data[cursor + 2], data[cursor + 3]]) as usize;
        if length < 2 {
            return Err(format!(
                "longitud de segmento JPEG inválida en el byte {cursor}"
            ));
        }
        let segment_end = cursor + 2 + length;
        if segment_end > data.len() {
            return Err("segmento JPEG truncado".to_string());
        }

        let payload = &data[cursor + 4..segment_end];
        let is_metadata = marker == 0xE1
            && (payload.starts_with(b"Exif\0\0") || payload.starts_with(XMP_JPEG_SIGNATURE));
        if is_metadata {
            removed += 1;
        } else {
            output.extend_from_slice(&data[cursor..segment_end]);
        }
        cursor = segment_end;
    }

    Err("JPEG truncado: no se encontró SOS ni EOI".to_string())
}

/// Elimina el chunk `eXIf` y los chunks de texto/XMP de un PNG.
fn strip_png(data: &[u8]) -> Result<(Vec<u8>, usize), String> {
    if !data.starts_with(&PNG_SIGNATURE) {
        return Err("PNG sin firma válida".to_string());
    }
    let mut output = Vec::with_capacity(data.len());
    output.extend_from_slice(&PNG_SIGNATURE);
    let mut cursor = PNG_SIGNATURE.len();
    let mut removed = 0usize;
    let mut saw_iend = false;

    while cursor + 12 <= data.len() {
        let length = u32::from_be_bytes([
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ]) as usize;
        let chunk_type = &data[cursor + 4..cursor + 8];
        let chunk_end = cursor + 12 + length;
        if chunk_end > data.len() {
            return Err("chunk PNG truncado".to_string());
        }
        let payload = &data[cursor + 8..cursor + 8 + length];

        let is_metadata = chunk_type == b"eXIf"
            || (matches_text_chunk(chunk_type)
                && payload
                    .split(|byte| *byte == 0)
                    .next()
                    .is_some_and(|keyword| keyword == XMP_PNG_KEYWORD));

        if is_metadata {
            removed += 1;
        } else {
            output.extend_from_slice(&data[cursor..chunk_end]);
        }
        if chunk_type == b"IEND" {
            saw_iend = true;
        }
        cursor = chunk_end;
    }

    if !saw_iend {
        return Err("PNG sin chunk IEND: estructura incompleta".to_string());
    }
    Ok((output, removed))
}

fn matches_text_chunk(chunk_type: &[u8]) -> bool {
    chunk_type == b"tEXt" || chunk_type == b"iTXt" || chunk_type == b"zTXt"
}

#[cfg(test)]
mod tests {
    use super::{strip_bytes, strip_file, StripOutcome};
    use std::fs;
    use tempfile::tempdir;

    /// Construye un JPEG mínimo y válido con un segmento APP1 EXIF falso.
    ///
    /// Devuelve `(con_exif, sin_exif)`.
    fn jpeg_with_exif() -> (Vec<u8>, Vec<u8>) {
        // JPEG de 1x1: SOI + APP0 JFIF + EOI. No incluye datos de imagen reales,
        // pero la estructura de segmentos es suficiente para el stripper.
        let mut plain: Vec<u8> = vec![
            0xFF, 0xD8, // SOI
            0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01, 0x01, 0x00, 0x00, 0x01,
            0x00, 0x01, 0x00, 0x00, // APP0
        ];
        plain.extend_from_slice(&[0xFF, 0xD9]); // EOI

        let payload = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x0f\0\x02\0\0\0\x04Synthetic\0\0\0\0";
        let mut with_exif = plain[..plain.len() - 2].to_vec();
        with_exif.extend_from_slice(&[0xFF, 0xE1]);
        with_exif.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
        with_exif.extend_from_slice(payload);
        with_exif.extend_from_slice(&[0xFF, 0xD9]); // EOI
        (with_exif, plain)
    }

    #[test]
    fn removes_exif_app1_from_jpeg() {
        let (with_exif, plain) = jpeg_with_exif();
        let outcome: StripOutcome = strip_bytes(&with_exif).unwrap();
        assert_eq!(outcome.format, "JPEG");
        assert_eq!(outcome.removed_segments, 1);
        assert!(!outcome.bytes.windows(6).any(|window| window == b"Exif\0\0"));
        assert_eq!(outcome.bytes, plain);
    }

    #[test]
    fn leaves_jpeg_without_exif_untouched() {
        let (_, plain) = jpeg_with_exif();
        let outcome = strip_bytes(&plain).unwrap();
        assert_eq!(outcome.removed_segments, 0);
        assert!(!outcome.changed());
        assert_eq!(outcome.bytes, plain);
    }

    #[test]
    fn strips_png_exif_chunk_preserving_crc_ranges() {
        let png = build_png_with_exif_chunk();
        let outcome = strip_bytes(&png).unwrap();
        assert_eq!(outcome.format, "PNG");
        assert_eq!(outcome.removed_segments, 1);
        assert!(!outcome.bytes.windows(4).any(|window| window == b"eXIf"));
        assert!(outcome.bytes.starts_with(&super::PNG_SIGNATURE));
        assert!(outcome
            .bytes
            .ends_with(&[0x00, 0x00, 0x00, 0x00, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]));
    }

    #[test]
    fn rejects_unsupported_formats() {
        let error = strip_bytes(b"GIF89a....").unwrap_err();
        assert!(error.contains("no soportado"));
    }

    #[test]
    fn rejects_truncated_jpeg() {
        let error = strip_bytes(&[0xFF, 0xD8, 0xFF, 0xE1, 0x00]).unwrap_err();
        assert!(error.contains("truncado"));
    }

    #[test]
    fn strip_file_reports_missing_target() {
        let dir = tempdir().unwrap();
        let error = strip_file(&dir.path().join("ausente.jpg")).unwrap_err();
        assert!(matches!(error, crate::error::ScanError::TargetMissing(_)));
    }

    #[test]
    fn strip_file_does_not_rewrite_when_there_is_nothing_to_remove() {
        let dir = tempdir().unwrap();
        let (_, plain) = jpeg_with_exif();
        let path = dir.path().join("limpia.jpg");
        fs::write(&path, &plain).unwrap();
        let before = fs::metadata(&path).unwrap().modified().unwrap();
        let summary = strip_file(&path).unwrap();
        assert_eq!(summary.removed_segments, 0);
        assert_eq!(summary.bytes_removed, 0);
        let after = fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(before, after);
        assert_eq!(fs::read(&path).unwrap(), plain);
    }

    /// PNG mínimo: firma + IHDR + eXIf + IEND, con CRC correcto.
    fn build_png_with_exif_chunk() -> Vec<u8> {
        use crc32fast::Hasher;
        let chunk = |kind: &[u8; 4], payload: &[u8]| -> Vec<u8> {
            let mut result = Vec::new();
            result.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            result.extend_from_slice(kind);
            result.extend_from_slice(payload);
            let mut hasher = Hasher::new();
            hasher.update(kind);
            hasher.update(payload);
            result.extend_from_slice(&hasher.finalize().to_be_bytes());
            result
        };

        let mut png = super::PNG_SIGNATURE.to_vec();
        // IHDR con CRC correcto: 1x1, 8 bits, escala de grises.
        png.extend_from_slice(&chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0]));
        png.extend_from_slice(&chunk(b"eXIf", b"II*\0\x08\0\0\0\0\0\0\0"));
        png.extend_from_slice(&chunk(b"IEND", &[]));
        png
    }
}
