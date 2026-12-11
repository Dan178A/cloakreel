use serde::Serialize;

use crate::strip::StripSummary;

/// Tipo de hallazgo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Text,
    Exif,
    Video,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Text => "texto",
            Kind::Exif => "exif",
            Kind::Video => "video",
        }
    }
}

/// Ubicación de una coincidencia dentro de un archivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    Line(usize),
    Page(usize),
    Offset(u64),
    None,
}

/// Un hallazgo del escaneo.
///
/// `masked` solo se rellena cuando el hallazgo procede de un término de la
/// denylist. Nunca se incluye el término en claro ni el valor del metadato que
/// lo contenía.
#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub path: String,
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub masked: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    pub detail: String,
}

impl Finding {
    pub fn new(path: impl Into<String>, kind: Kind, detail: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            kind,
            masked: None,
            line: None,
            page: None,
            offset: None,
            detail: detail.into(),
        }
    }

    pub fn with_masked(mut self, masked: Option<String>) -> Self {
        self.masked = masked;
        self
    }

    pub fn at(mut self, location: Location) -> Self {
        match location {
            Location::Line(value) => self.line = Some(value),
            Location::Page(value) => self.page = Some(value),
            Location::Offset(value) => self.offset = Some(value),
            Location::None => {}
        }
        self
    }

    /// Texto legible de la ubicación (sin valores sensibles).
    pub fn location_label(&self) -> String {
        if let Some(line) = self.line {
            return format!("línea {line}");
        }
        if let Some(page) = self.page {
            return format!("página {page}");
        }
        if let Some(offset) = self.offset {
            return format!("byte {offset}");
        }
        "sin ubicación".to_string()
    }

    /// Clave de deduplicación estable.
    pub(crate) fn dedupe_key(
        &self,
    ) -> (
        String,
        Kind,
        Option<String>,
        String,
        Option<usize>,
        Option<usize>,
    ) {
        (
            self.path.clone(),
            self.kind,
            self.masked.clone(),
            self.detail.clone(),
            self.line,
            self.page,
        )
    }
}

/// Informe completo de una ejecución.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub target: String,
    pub scanned_files: usize,
    pub skipped_files: usize,
    pub denylist_entries: usize,
    /// `true` solo si no hay hallazgos y no hubo errores: nunca se declara
    /// "limpio" un escaneo fallido.
    pub clean: bool,
    pub findings: Vec<Finding>,
    pub errors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stripped: Option<StripSummary>,
}

impl Report {
    pub fn new(target: impl Into<String>, denylist_entries: usize) -> Self {
        Self {
            target: target.into(),
            scanned_files: 0,
            skipped_files: 0,
            denylist_entries,
            clean: true,
            findings: Vec::new(),
            errors: Vec::new(),
            stripped: None,
        }
    }

    pub fn push_finding(&mut self, finding: Finding) {
        self.findings.push(finding);
    }

    pub fn push_error(&mut self, message: impl Into<String>) {
        self.errors.push(message.into());
    }

    pub fn push_skipped(&mut self, count: usize) {
        self.skipped_files += count;
    }

    /// Deduplica y ordena los hallazgos para una salida estable.
    pub fn finalize(&mut self) {
        self.findings.sort_by(|left, right| {
            (
                &left.path,
                left.kind,
                left.line,
                left.page,
                left.offset,
                &left.detail,
                &left.masked,
            )
                .cmp(&(
                    &right.path,
                    right.kind,
                    right.line,
                    right.page,
                    right.offset,
                    &right.detail,
                    &right.masked,
                ))
        });
        self.findings
            .dedup_by(|left, right| left.dedupe_key() == right.dedupe_key());
        self.clean = self.findings.is_empty() && self.errors.is_empty();
    }

    /// Código de salida: 0 limpio, 1 hallazgos, 2 error.
    pub fn exit_code(&self) -> i32 {
        if !self.errors.is_empty() {
            2
        } else if !self.findings.is_empty() {
            1
        } else {
            0
        }
    }

    pub fn finding_count(&self) -> usize {
        self.findings.len()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| {
            "{\n  \"clean\": false,\n  \"errors\": [\"no se pudo serializar el informe\"]\n}"
                .to_string()
        })
    }

    /// Salida pensada para humanos. Los hallazgos se escriben en stdout y los
    /// errores en stderr.
    pub fn print_human(&self) {
        println!(
            "cloak-scan: objetivo \"{}\" | archivos: {} | términos en denylist: {}",
            self.target, self.scanned_files, self.denylist_entries
        );
        if let Some(stripped) = &self.stripped {
            println!(
                "cloak-scan: metadatos eliminados en \"{}\" (formato {}, {} bloque(s))",
                stripped.path, stripped.format, stripped.removed_segments
            );
        }
        if self.findings.is_empty() && self.errors.is_empty() {
            println!("cloak-scan: limpio — 0 hallazgos");
        }
        if !self.findings.is_empty() {
            println!(
                "cloak-scan: BLOQUEADO — {} hallazgo(s)",
                self.findings.len()
            );
            for finding in &self.findings {
                let masked = finding
                    .masked
                    .as_deref()
                    .map(|value| format!(" · coincidencia {value}"))
                    .unwrap_or_default();
                println!(
                    "  [{}] {} ({}){}{}",
                    finding.kind.label(),
                    finding.path,
                    finding.location_label(),
                    if finding.detail.is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", finding.detail)
                    },
                    masked
                );
            }
        }
        for error in &self.errors {
            eprintln!("cloak-scan: ERROR: {error}");
        }
        if !self.errors.is_empty() {
            eprintln!("cloak-scan: escaneo fallido (modo fail-closed)");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Finding, Kind, Location, Report};

    #[test]
    fn exit_codes_follow_contract() {
        let mut report = Report::new("x", 1);
        report.finalize();
        assert_eq!(report.exit_code(), 0);
        assert!(report.clean);

        report.push_finding(Finding::new("a.txt", Kind::Text, "").at(Location::Line(1)));
        report.finalize();
        assert_eq!(report.exit_code(), 1);
        assert!(!report.clean);

        report.push_error("boom");
        report.finalize();
        assert_eq!(report.exit_code(), 2);
        assert!(!report.clean);
    }

    #[test]
    fn findings_are_deduplicated_and_sorted() {
        let mut report = Report::new("x", 1);
        report.push_finding(
            Finding::new("b.txt", Kind::Text, "")
                .with_masked(Some("a***e".into()))
                .at(Location::Line(2)),
        );
        report.push_finding(
            Finding::new("a.txt", Kind::Text, "")
                .with_masked(Some("a***e".into()))
                .at(Location::Line(1)),
        );
        report.push_finding(
            Finding::new("b.txt", Kind::Text, "")
                .with_masked(Some("a***e".into()))
                .at(Location::Line(2)),
        );
        report.finalize();
        assert_eq!(report.finding_count(), 2);
        assert_eq!(report.findings[0].path, "a.txt");
        assert_eq!(report.findings[1].path, "b.txt");
    }

    #[test]
    fn json_contains_no_raw_values_beyond_what_was_set() {
        let mut report = Report::new("demo", 2);
        report.push_finding(
            Finding::new("note.md", Kind::Text, "coincidencia en texto")
                .with_masked(Some("c***e".into()))
                .at(Location::Line(7)),
        );
        report.finalize();
        let json = report.to_json();
        assert!(json.contains("\"masked\": \"c***e\""));
        assert!(json.contains("\"line\": 7"));
        assert!(json.contains("\"clean\": false"));
    }
}
