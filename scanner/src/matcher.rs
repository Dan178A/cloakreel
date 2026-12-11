use aho_corasick::{AhoCorasick, AhoCorasickBuilder, MatchKind};

use crate::error::ScanError;
use crate::mask::mask_term;

/// Coincidencia bruta dentro de un texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermHit {
    /// Índice del término en la denylist original.
    pub term_index: usize,
    /// Desplazamiento en bytes sobre el texto original (no normalizado).
    pub offset: usize,
}

/// Buscador de términos insensible a mayúsculas y minúsculas.
///
/// Se normaliza el texto a minúsculas manteniendo un mapa de bytes para poder
/// informar la posición original (y con ella la línea real). Además de ASCII,
/// la normalización cubre Unicode (`to_lowercase` por carácter), por lo que
/// `SEÑAL` y `señal` coinciden.
pub struct Matcher {
    automaton: AhoCorasick,
    terms: Vec<String>,
}

impl Matcher {
    pub fn new(terms: &[String]) -> Result<Self, ScanError> {
        let folded: Vec<String> = terms.iter().map(|term| term.to_lowercase()).collect();
        let automaton = AhoCorasickBuilder::new()
            .match_kind(MatchKind::Standard)
            .ascii_case_insensitive(false)
            .build(folded)
            .map_err(|err| ScanError::Internal(format!("aho-corasick: {err}")))?;
        Ok(Self {
            automaton,
            terms: terms.to_vec(),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    pub fn term(&self, index: usize) -> Option<&str> {
        self.terms.get(index).map(String::as_str)
    }

    /// Devuelve el término original ya enmascarado.
    pub fn masked_term(&self, index: usize) -> Option<String> {
        self.terms.get(index).map(|term| mask_term(term))
    }

    /// Busca todas las coincidencias (no solapadas) sobre el texto original.
    pub fn find_all(&self, haystack: &str) -> Vec<TermHit> {
        if self.terms.is_empty() || haystack.is_empty() {
            return Vec::new();
        }
        let (folded, byte_map) = fold_case(haystack);
        let mut hits = Vec::new();
        for found in self.automaton.find_iter(&folded) {
            let folded_offset = found.start();
            let original_offset = byte_map
                .get(folded_offset)
                .copied()
                .unwrap_or(haystack.len());
            hits.push(TermHit {
                term_index: found.pattern().as_usize(),
                offset: original_offset,
            });
        }
        hits
    }

    /// Indica si el texto contiene al menos un término.
    pub fn contains_any(&self, haystack: &str) -> bool {
        !self.find_all(haystack).is_empty()
    }

    /// Sustituye cada término por su versión enmascarada.
    ///
    /// Se usa para limpiar las rutas que aparecen en el informe: si un
    /// directorio lleva el nombre de un cliente, el log tampoco debe revelarlo.
    pub fn scrub(&self, haystack: &str) -> String {
        if self.terms.is_empty() || haystack.is_empty() {
            return haystack.to_string();
        }
        let (folded, byte_map) = fold_case(haystack);
        let mut spans: Vec<(usize, usize, String)> = Vec::new();
        for found in self.automaton.find_iter(&folded) {
            let start = byte_map
                .get(found.start())
                .copied()
                .unwrap_or(haystack.len());
            let mut end = byte_map.get(found.end()).copied().unwrap_or(haystack.len());
            let masked = self
                .masked_term(found.pattern().as_usize())
                .unwrap_or_else(|| "***".to_string());
            if start >= haystack.len() {
                continue;
            }
            if end <= start {
                end = haystack[start..]
                    .chars()
                    .next()
                    .map(|character| start + character.len_utf8())
                    .unwrap_or(start);
            }
            spans.push((start, end.min(haystack.len()), masked));
        }
        if spans.is_empty() {
            return haystack.to_string();
        }
        spans.sort_by_key(|(start, end, _)| (*start, *end));

        let mut output = String::with_capacity(haystack.len());
        let mut cursor = 0usize;
        for (start, end, masked) in spans {
            if start < cursor {
                continue;
            }
            output.push_str(&haystack[cursor..start]);
            output.push_str(&masked);
            cursor = end;
        }
        output.push_str(&haystack[cursor..]);
        output
    }
}

/// Normaliza a minúsculas y devuelve, por cada byte normalizado, el
/// desplazamiento del carácter original que lo produjo.
fn fold_case(input: &str) -> (String, Vec<usize>) {
    let mut folded = String::with_capacity(input.len());
    let mut byte_map: Vec<usize> = Vec::with_capacity(input.len());
    for (original_offset, character) in input.char_indices() {
        let mut buffer = [0u8; 8];
        for lower in character.to_lowercase() {
            let encoded: &str = lower.encode_utf8(&mut buffer);
            folded.push_str(encoded);
            for _ in 0..encoded.len() {
                byte_map.push(original_offset);
            }
        }
    }
    (folded, byte_map)
}

#[cfg(test)]
mod tests {
    use super::{fold_case, Matcher};

    fn matcher(terms: &[&str]) -> Matcher {
        let owned: Vec<String> = terms.iter().map(|term| term.to_string()).collect();
        Matcher::new(&owned).unwrap()
    }

    #[test]
    fn matches_case_insensitively() {
        let m = matcher(&["ClienteConfidencial"]);
        let hits = m.find_all("informe de CLIENTECONFIDENCIAL listo");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].offset, "informe de ".len());
    }

    #[test]
    fn matches_unicode_case_folding() {
        let m = matcher(&["SeñalInterna"]);
        let hits = m.find_all("texto SEÑALINTERNA final");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].offset, "texto ".len());
    }

    #[test]
    fn reports_original_offsets_after_expanding_folds() {
        // 'İ' se normaliza a dos caracteres; el mapa debe devolver el offset original.
        let m = matcher(&["cliente"]);
        let hits = m.find_all("İİİ cliente");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].offset, "İİİ ".len());
    }

    #[test]
    fn finds_multiple_terms_and_occurrences() {
        let m = matcher(&["acme", "globex"]);
        let hits = m.find_all("ACME y Globex; acme otra vez");
        assert_eq!(hits.len(), 3);
        let masked: Vec<String> = hits
            .iter()
            .map(|hit| m.masked_term(hit.term_index).unwrap())
            .collect();
        assert_eq!(masked, ["a***e", "g***x", "a***e"]);
    }

    #[test]
    fn empty_input_has_no_hits() {
        let m = matcher(&["acme"]);
        assert!(m.find_all("").is_empty());
    }

    #[test]
    fn fold_case_keeps_map_in_sync() {
        let (folded, map) = fold_case("AÑb");
        assert_eq!(folded, "añb");
        assert_eq!(map.len(), folded.len());
        assert_eq!(map, vec![0, 1, 1, 3]);
    }

    #[test]
    fn scrub_masks_terms_inside_paths() {
        let m = matcher(&["ClienteConfidencial"]);
        assert_eq!(
            m.scrub("exports/ClienteConfidencial/demo.md"),
            "exports/C***l/demo.md"
        );
        assert_eq!(m.scrub("sin terminos"), "sin terminos");
    }

    #[test]
    fn scrub_handles_unicode_expansions() {
        let m = matcher(&["señal"]);
        assert_eq!(m.scrub("carpeta/SEÑAL/x"), "carpeta/s***l/x");
    }
}
