use std::fs;
use std::path::{Path, PathBuf};

use crate::denylist::Denylist;
use crate::exifmeta;
use crate::matcher::Matcher;
use crate::model::Report;
use crate::strip;
use crate::textscan;
use crate::video;
use crate::walk;

/// Opciones de una ejecución del escáner.
#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub denylist_path: PathBuf,
    pub target: PathBuf,
    pub strip_exif: bool,
}

/// Ejecuta el escaneo completo y devuelve un informe listo para imprimir.
///
/// Nunca entra en pánico por datos de entrada: los errores se acumulan en
/// `Report::errors` y el código de salida resultante es 2.
pub fn execute(options: &ScanOptions) -> Report {
    let mut report = Report::new(options.target.display().to_string(), 0);

    let denylist = match Denylist::load(&options.denylist_path) {
        Ok(list) => list,
        Err(err) => {
            report.push_error(err.to_string());
            report.finalize();
            return report;
        }
    };
    report.denylist_entries = denylist.len();

    let matcher = match Matcher::new(denylist.terms()) {
        Ok(matcher) => matcher,
        Err(err) => {
            report.push_error(err.to_string());
            report.finalize();
            return report;
        }
    };
    report.target = matcher.scrub(&report.target);

    if options.strip_exif {
        match strip::strip_file(&options.target) {
            Ok(summary) => {
                report.stripped = Some(summary);
            }
            Err(err) => report.push_error(matcher.scrub(&err.to_string())),
        }
        report.finalize();
        return report;
    }

    let discovery = match walk::discover(&options.target) {
        Ok(discovery) => discovery,
        Err(err) => {
            report.push_error(matcher.scrub(&err.to_string()));
            report.finalize();
            return report;
        }
    };
    for error in &discovery.errors {
        report.push_error(matcher.scrub(error));
    }

    let base = scan_base(&options.target);
    let denylist_canonical = fs::canonicalize(&options.denylist_path).ok();

    for path in discovery.files {
        if is_same_file(&path, denylist_canonical.as_deref()) {
            report.push_skipped(1);
            continue;
        }

        let relative = relative_label(base, &path);
        let safe_relative = matcher.scrub(&relative);

        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                report.push_error(matcher.scrub(&format!("no se pudo leer '{}': {err}", relative)));
                continue;
            }
        };

        for finding in textscan::scan_bytes(&matcher, &safe_relative, &bytes) {
            report.push_finding(finding);
        }

        if exifmeta::has_exif_extension(&relative) {
            match exifmeta::audit(&path, &safe_relative, &matcher) {
                Ok(findings) => {
                    for finding in findings {
                        report.push_finding(finding);
                    }
                }
                Err(err) => report.push_error(matcher.scrub(&err.to_string())),
            }
        }

        if video::has_video_extension(&relative) {
            match video::audit(&path, &safe_relative, &matcher) {
                Ok(findings) => {
                    for finding in findings {
                        report.push_finding(finding);
                    }
                }
                Err(err) => report.push_error(matcher.scrub(&err.to_string())),
            }
        }

        report.scanned_files += 1;
    }

    report.finalize();
    report
}

/// Directorio base para expresar rutas relativas en el informe.
fn scan_base(target: &Path) -> &Path {
    if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or_else(|| Path::new("."))
    }
}

/// Ruta relativa al objetivo con separadores `/` para una salida estable.
fn relative_label(base: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(base).unwrap_or(path);
    let text = relative.to_string_lossy().replace('\\', "/");
    if text.is_empty() {
        path.to_string_lossy().replace('\\', "/")
    } else {
        text
    }
}

fn is_same_file(path: &Path, denylist_canonical: Option<&Path>) -> bool {
    let Some(denylist_canonical) = denylist_canonical else {
        return false;
    };
    fs::canonicalize(path)
        .map(|canonical| canonical == denylist_canonical)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::{execute, relative_label, ScanOptions};
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn missing_denylist_blocks_with_exit_2() {
        let dir = tempdir().unwrap();
        let report = execute(&ScanOptions {
            denylist_path: dir.path().join("no-existe.txt"),
            target: dir.path().to_path_buf(),
            strip_exif: false,
        });
        assert_eq!(report.exit_code(), 2);
        assert!(!report.clean);
        assert!(report.findings.is_empty());
    }

    #[test]
    fn relative_labels_use_forward_slashes() {
        let base = std::path::Path::new("/tmp/base");
        let path = base.join("sub").join("archivo.txt");
        assert_eq!(relative_label(base, &path), "sub/archivo.txt");
    }

    #[test]
    fn denylist_file_itself_is_not_scanned() {
        let dir = tempdir().unwrap();
        let denylist = dir.path().join("denylist.txt");
        fs::write(&denylist, "ClienteSecreto\n").unwrap();
        fs::write(dir.path().join("nota.txt"), "texto publico").unwrap();

        let report = execute(&ScanOptions {
            denylist_path: denylist,
            target: dir.path().to_path_buf(),
            strip_exif: false,
        });
        assert_eq!(report.exit_code(), 0, "errores: {:?}", report.errors);
        assert_eq!(report.skipped_files, 1);
    }
}
