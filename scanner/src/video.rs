use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::error::ScanError;
use crate::matcher::Matcher;
use crate::model::{Finding, Kind};

/// Extensiones de video que se auditan con `ffprobe`.
pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mov", "m4v"];

pub fn has_video_extension(path: &str) -> bool {
    path.rsplit('.')
        .next()
        .is_some_and(|extension| VIDEO_EXTENSIONS.contains(&extension.to_lowercase().as_str()))
}

/// Claves de etiqueta que delatan ubicación o autoría. Se comparan en minúsculas
/// por coincidencia parcial (`com.apple.quicktime.location.ISO6709` -> location).
const SENSITIVE_KEYS: &[&str] = &[
    "location",
    "gps",
    "artist",
    "author",
    "copyright",
    "make",
    "model",
    "comment",
    "description",
    "owner",
    "serial",
];

fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_lowercase();
    SENSITIVE_KEYS.iter().any(|needle| lower.contains(needle))
}

/// Ejecuta `ffprobe` sobre un video y audita las etiquetas de formato y de flujo.
///
/// La herramienta se puede sobrescribir con la variable de entorno
/// `CLOAK_FFPROBE` (útil en entornos donde el binario no está en `PATH`).
pub fn audit(
    path: &Path,
    relative_path: &str,
    matcher: &Matcher,
) -> Result<Vec<Finding>, ScanError> {
    let binary = std::env::var("CLOAK_FFPROBE").unwrap_or_else(|_| "ffprobe".to_string());
    let output = Command::new(&binary)
        .arg("-v")
        .arg("error")
        .arg("-print_format")
        .arg("json")
        .arg("-show_format")
        .arg("-show_streams")
        .arg(path)
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                ScanError::ToolMissing("ffprobe")
            } else {
                ScanError::ToolFailed {
                    path: path.to_path_buf(),
                    detail: format!("no se pudo ejecutar '{binary}': {err}"),
                }
            }
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        let detail = if detail.is_empty() {
            format!("ffprobe terminó con estado {}", output.status)
        } else {
            detail.chars().take(400).collect::<String>()
        };
        return Err(ScanError::ToolFailed {
            path: path.to_path_buf(),
            detail,
        });
    }

    let parsed: Value =
        serde_json::from_slice(&output.stdout).map_err(|err| ScanError::ToolFailed {
            path: path.to_path_buf(),
            detail: format!("ffprobe devolvió un JSON no válido: {err}"),
        })?;

    Ok(audit_json(&parsed, relative_path, matcher))
}

/// Audita un documento JSON de `ffprobe` (función pura, testeable con fixtures).
pub fn audit_json(document: &Value, relative_path: &str, matcher: &Matcher) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut presence: Vec<String> = Vec::new();

    if let Some(format) = document.get("format") {
        audit_tag_object(
            &format["tags"],
            "format.tags",
            relative_path,
            matcher,
            &mut findings,
            &mut presence,
        );
    }
    if let Some(streams) = document["streams"].as_array() {
        for (index, stream) in streams.iter().enumerate() {
            audit_tag_object(
                &stream["tags"],
                &format!("streams[{index}].tags"),
                relative_path,
                matcher,
                &mut findings,
                &mut presence,
            );
        }
    }

    findings
}

fn audit_tag_object(
    tags: &Value,
    label: &str,
    relative_path: &str,
    matcher: &Matcher,
    findings: &mut Vec<Finding>,
    presence: &mut Vec<String>,
) {
    let Some(object) = tags.as_object() else {
        return;
    };
    for (key, value) in object {
        let Some(text) = value.as_str() else {
            continue;
        };
        let detail = format!("etiqueta de video: {label}.{key}");
        if is_sensitive_key(key) && !presence.iter().any(|existing| existing == &detail) {
            presence.push(detail.clone());
            findings.push(Finding::new(relative_path, Kind::Video, detail));
        }
        for hit in matcher.find_all(text) {
            findings.push(
                Finding::new(
                    relative_path,
                    Kind::Video,
                    format!("coincidencia en {label}.{key}"),
                )
                .with_masked(matcher.masked_term(hit.term_index)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{audit_json, has_video_extension};
    use crate::matcher::Matcher;
    use serde_json::json;

    fn matcher(terms: &[&str]) -> Matcher {
        let owned: Vec<String> = terms.iter().map(|term| term.to_string()).collect();
        Matcher::new(&owned).unwrap()
    }

    #[test]
    fn detects_video_extensions_case_insensitively() {
        assert!(has_video_extension("demo.MP4"));
        assert!(has_video_extension("clip.mov"));
        assert!(has_video_extension("extra.m4v"));
        assert!(!has_video_extension("imagen.png"));
        assert!(!has_video_extension("sin-extension"));
    }

    #[test]
    fn parses_fixture_with_sensitive_and_denylisted_tags() {
        let fixture = json!({
            "format": {
                "format_name": "mov,mp4,m4a,3gp,3g2,mj2",
                "tags": {
                    "title": "Demo de ClienteConfidencial",
                    "location": "+40.4168-003.7038/",
                    "encoder": "Lavf60.16.100"
                }
            },
            "streams": [
                { "codec_type": "video", "tags": { "handler_name": "VideoHandler" } },
                { "codec_type": "audio", "tags": { "artist": "Equipo interno" } }
            ]
        });

        let findings = audit_json(&fixture, "demo.mp4", &matcher(&["ClienteConfidencial"]));

        assert!(findings
            .iter()
            .any(|finding| finding.detail == "etiqueta de video: format.tags.location"));
        assert!(findings
            .iter()
            .any(|finding| finding.detail == "etiqueta de video: streams[1].tags.artist"));
        assert!(findings
            .iter()
            .any(|finding| finding.masked.as_deref() == Some("C***l")));
        // `encoder` no es sensible y no contiene términos prohibidos.
        assert!(!findings
            .iter()
            .any(|finding| finding.detail.contains("encoder")));
        assert!(findings
            .iter()
            .any(|finding| finding.detail == "coincidencia en format.tags.title"));
    }

    #[test]
    fn clean_video_has_no_findings() {
        let fixture = json!({
            "format": { "tags": { "encoder": "Lavf60.16.100" } },
            "streams": [{ "tags": { "handler_name": "SoundHandler" } }]
        });
        assert!(audit_json(&fixture, "demo.mp4", &matcher(&["acme"])).is_empty());
    }

    #[test]
    fn missing_sections_do_not_panic() {
        let findings = audit_json(&json!({}), "x.mp4", &matcher(&["acme"]));
        assert!(findings.is_empty());
    }
}
