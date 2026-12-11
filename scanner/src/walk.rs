use std::path::{Path, PathBuf};

use ignore::WalkBuilder;

use crate::error::ScanError;

/// Resultado del descubrimiento de archivos.
#[derive(Debug, Default)]
pub struct Discovery {
    pub files: Vec<PathBuf>,
    pub errors: Vec<String>,
}

/// Descubre los archivos a analizar.
///
/// - Si `target` es un archivo, se analiza directamente (sin reglas de
///   `.gitignore`, porque la intención del usuario es explícita).
/// - Si es un directorio, se recorre recursivamente respetando `.gitignore`,
///   `.ignore` y `.git/info/exclude`. No se exige que el directorio sea un
///   repositorio git (`require_git(false)`), de modo que funciona también en
///   carpetas de exportación como `.output/public`.
/// - Los archivos y directorios ocultos (incluido `.git`) se omiten.
///
/// Cualquier error de lectura del árbol es fail-closed: se acumula como error
/// y el escaneo termina con código 2.
pub fn discover(target: &Path) -> Result<Discovery, ScanError> {
    if !target.exists() {
        return Err(ScanError::TargetMissing(target.to_path_buf()));
    }
    if target.is_file() {
        return Ok(Discovery {
            files: vec![target.to_path_buf()],
            errors: Vec::new(),
        });
    }
    if !target.is_dir() {
        return Err(ScanError::TargetNotAnalyzable(target.to_path_buf()));
    }

    let mut builder = WalkBuilder::new(target);
    builder
        .hidden(true)
        .follow_links(false)
        .git_ignore(true)
        .git_global(false)
        .git_exclude(true)
        .parents(true)
        .require_git(false);

    let mut discovery = Discovery::default();
    for entry in builder.build() {
        match entry {
            Ok(entry) => {
                if entry.file_type().is_some_and(|kind| kind.is_file()) {
                    discovery.files.push(entry.into_path());
                }
            }
            Err(err) => discovery
                .errors
                .push(format!("no se pudo recorrer el árbol de archivos: {err}")),
        }
    }
    discovery.files.sort();
    Ok(discovery)
}

#[cfg(test)]
mod tests {
    use super::discover;
    use crate::error::ScanError;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn missing_target_fails_closed() {
        let dir = tempdir().unwrap();
        let err = discover(&dir.path().join("no-existe")).unwrap_err();
        assert!(matches!(err, ScanError::TargetMissing(_)));
    }

    #[test]
    fn single_file_target_is_returned_directly() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("nota.txt");
        fs::write(&file, "hola").unwrap();
        let discovery = discover(&file).unwrap();
        assert_eq!(discovery.files, vec![file]);
    }

    #[test]
    fn recursion_respects_gitignore_without_git_repository() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join(".gitignore"), "ignorado/\n*.tmp\n").unwrap();
        fs::create_dir_all(dir.path().join("publico")).unwrap();
        fs::create_dir_all(dir.path().join("ignorado")).unwrap();
        fs::write(dir.path().join("publico").join("visible.txt"), "ok").unwrap();
        fs::write(dir.path().join("ignorado").join("oculto.txt"), "no").unwrap();
        fs::write(dir.path().join("borrador.tmp"), "no").unwrap();

        let discovery = discover(dir.path()).unwrap();
        let names: Vec<String> = discovery
            .files
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"visible.txt".to_string()));
        assert!(!names.contains(&"oculto.txt".to_string()));
        assert!(!names.contains(&"borrador.tmp".to_string()));
        assert!(discovery.errors.is_empty());
    }

    #[test]
    fn dotfiles_and_git_directory_are_skipped() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        fs::write(dir.path().join(".git").join("config"), "x").unwrap();
        fs::write(dir.path().join(".env"), "x").unwrap();
        fs::write(dir.path().join("visible.txt"), "ok").unwrap();

        let discovery = discover(dir.path()).unwrap();
        assert_eq!(discovery.files.len(), 1);
        assert!(discovery.files[0].ends_with("visible.txt"));
    }
}
