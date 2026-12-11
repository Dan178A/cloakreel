use crate::matcher::Matcher;
use crate::model::{Finding, Kind, Location};

/// Analiza el contenido de un archivo como texto.
///
/// El contenido se interpreta como UTF-8 con reemplazo de secuencias inválidas,
/// de modo que también se auditan archivos binarios (por ejemplo, cadenas
/// incrustadas en un PNG o en un PDF). Los términos se buscan sin distinguir
/// mayúsculas y minúsculas.
///
/// Para PDF se informa una página aproximada contando objetos `/Type /Page`
/// anteriores a la coincidencia; para el resto, la línea real.
pub fn scan_bytes(matcher: &Matcher, relative_path: &str, bytes: &[u8]) -> Vec<Finding> {
    if matcher.is_empty() || bytes.is_empty() {
        return Vec::new();
    }

    let content = String::from_utf8_lossy(bytes);
    let content_bytes = content.as_bytes();
    let newlines = newline_offsets(content_bytes);
    let pages = if has_pdf_extension(relative_path) {
        Some(page_markers(content_bytes))
    } else {
        None
    };

    let mut findings = Vec::new();
    for hit in matcher.find_all(&content) {
        let location = match &pages {
            Some(markers) => {
                Location::Page(markers.partition_point(|&marker| marker < hit.offset) + 1)
            }
            None => Location::Line(newlines.partition_point(|&newline| newline < hit.offset) + 1),
        };
        findings.push(
            Finding::new(relative_path, Kind::Text, "coincidencia en texto")
                .with_masked(matcher.masked_term(hit.term_index))
                .at(location),
        );
    }
    findings
}

fn newline_offsets(bytes: &[u8]) -> Vec<usize> {
    bytes
        .iter()
        .enumerate()
        .filter_map(|(index, byte)| (*byte == b'\n').then_some(index))
        .collect()
}

fn has_pdf_extension(path: &str) -> bool {
    path.rsplit('.')
        .next()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
}

/// Busca marcadores `/Type /Page` (excluyendo `/Pages`) y devuelve sus offsets.
fn page_markers(bytes: &[u8]) -> Vec<usize> {
    let mut markers = Vec::new();
    let mut index = 0usize;
    while index + 10 <= bytes.len() {
        if &bytes[index..index + 5] == b"/Type" {
            let mut cursor = index + 5;
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if cursor + 5 <= bytes.len() && &bytes[cursor..cursor + 5] == b"/Page" {
                let next = bytes.get(cursor + 5).copied().unwrap_or(b' ');
                if !next.is_ascii_alphanumeric() {
                    markers.push(index);
                }
            }
        }
        index += 1;
    }
    markers
}

#[cfg(test)]
mod tests {
    use super::{page_markers, scan_bytes};
    use crate::matcher::Matcher;

    fn matcher(terms: &[&str]) -> Matcher {
        let owned: Vec<String> = terms.iter().map(|term| term.to_string()).collect();
        Matcher::new(&owned).unwrap()
    }

    #[test]
    fn reports_line_numbers_for_each_hit() {
        let findings = scan_bytes(
            &matcher(&["ClienteSecreto"]),
            "notas.md",
            b"linea uno\nlinea dos con clientesecreto\nlinea tres\n",
        );
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].line, Some(2));
        assert_eq!(findings[0].masked.as_deref(), Some("C***o"));
        assert_eq!(findings[0].kind, crate::model::Kind::Text);
    }

    #[test]
    fn reports_one_finding_per_occurrence_and_line() {
        let findings = scan_bytes(
            &matcher(&["acme"]),
            "a.txt",
            b"acme en la 1\nnada\nACME en la 3\n",
        );
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].line, Some(1));
        assert_eq!(findings[1].line, Some(3));
    }

    #[test]
    fn scans_binary_content_without_panicking() {
        let mut payload = vec![0u8, 159, 146, 150, 10];
        payload.extend_from_slice(b"Globex");
        let findings = scan_bytes(&matcher(&["globex"]), "bin.dat", &payload);
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn pdf_hits_report_pages_not_lines() {
        let pdf = b"%PDF-1.4\n1 0 obj << /Type /Page >> endobj\n2 0 obj << /Type /Page >> endobj\n(ClienteSecreto)";
        let findings = scan_bytes(&matcher(&["clientesecreto"]), "doc.pdf", pdf);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].page, Some(3));
        assert_eq!(findings[0].line, None);
    }

    #[test]
    fn page_markers_ignore_pages_tree() {
        let markers = page_markers(b"<</Type /Pages>> <</Type /Page>> <</Type/Page>>");
        assert_eq!(markers.len(), 2);
    }

    #[test]
    fn clean_text_has_no_findings() {
        let findings = scan_bytes(&matcher(&["acme"]), "ok.txt", b"todo publico");
        assert!(findings.is_empty());
    }
}
