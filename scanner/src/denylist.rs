use std::fs;
use std::path::{Path, PathBuf};

use crate::error::ScanError;

/// Denylist cargada desde disco.
///
/// Formato: un término por línea. Las líneas vacías y las que empiezan por `#`
/// se ignoran. Los términos se comparan sin distinguir mayúsculas y minúsculas.
#[derive(Debug, Clone)]
pub struct Denylist {
    terms: Vec<String>,
    path: PathBuf,
}

impl Denylist {
    /// Carga la denylist aplicando el modo fail-closed.
    ///
    /// - Archivo inexistente -> [`ScanError::DenylistMissing`].
    /// - Sin términos útiles (vacía, solo comentarios o solo espacios) ->
    ///   [`ScanError::DenylistEmpty`].
    /// - Archivo ilegible o no UTF-8 -> [`ScanError::Io`].
    pub fn load(path: &Path) -> Result<Self, ScanError> {
        if !path.exists() {
            return Err(ScanError::DenylistMissing(path.to_path_buf()));
        }
        let raw = fs::read_to_string(path).map_err(|err| ScanError::Io {
            path: path.to_path_buf(),
            detail: err.to_string(),
        })?;

        let mut terms: Vec<String> = Vec::new();
        let mut seen_lower: Vec<String> = Vec::new();
        for line in raw.lines() {
            let term = line.trim();
            if term.is_empty() || term.starts_with('#') {
                continue;
            }
            let lower = term.to_lowercase();
            if seen_lower.iter().any(|existing| existing == &lower) {
                continue;
            }
            seen_lower.push(lower);
            terms.push(term.to_string());
        }

        if terms.is_empty() {
            return Err(ScanError::DenylistEmpty(path.to_path_buf()));
        }

        Ok(Self {
            terms,
            path: path.to_path_buf(),
        })
    }

    /// Construye una denylist en memoria (útil para tests).
    pub fn from_terms<I, S>(terms: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            terms: terms.into_iter().map(Into::into).collect(),
            path: PathBuf::new(),
        }
    }

    pub fn terms(&self) -> &[String] {
        &self.terms
    }

    pub fn len(&self) -> usize {
        self.terms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(test)]
mod tests {
    use super::Denylist;
    use crate::error::ScanError;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn missing_file_fails_closed() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("no-existe.txt");
        let err = Denylist::load(&path).unwrap_err();
        assert!(matches!(err, ScanError::DenylistMissing(_)));
    }

    #[test]
    fn empty_file_fails_closed() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("vacia.txt");
        fs::write(&path, "").unwrap();
        assert!(matches!(
            Denylist::load(&path).unwrap_err(),
            ScanError::DenylistEmpty(_)
        ));
    }

    #[test]
    fn only_comments_and_blank_lines_fails_closed() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("comentarios.txt");
        fs::write(&path, "# solo comentarios\n\n   \n# otra nota\n").unwrap();
        assert!(matches!(
            Denylist::load(&path).unwrap_err(),
            ScanError::DenylistEmpty(_)
        ));
    }

    #[test]
    fn parses_terms_ignoring_comments_and_duplicates() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("ok.txt");
        fs::write(
            &path,
            "# cabecera\nClienteUno\n\n  proyecto-dos  \nclienteuno\nC:\\Users\\\n",
        )
        .unwrap();
        let list = Denylist::load(&path).unwrap();
        assert_eq!(
            list.terms(),
            [
                "ClienteUno".to_string(),
                "proyecto-dos".to_string(),
                "C:\\Users\\".to_string()
            ]
        );
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn in_memory_list_is_supported() {
        let list = Denylist::from_terms(["Acme", "Globex"]);
        assert_eq!(list.len(), 2);
        assert!(!list.is_empty());
    }
}
