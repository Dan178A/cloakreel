/// Enmascara un término sensible para no exponerlo en la salida de CI.
///
/// El formato es `primera***última` (por ejemplo `c***e`). Los términos de uno o
/// dos caracteres se sustituyen por completo para no revelar su longitud.
pub fn mask_term(term: &str) -> String {
    let chars: Vec<char> = term.chars().collect();
    if chars.len() <= 2 {
        return "***".to_string();
    }
    format!("{}***{}", chars[0], chars[chars.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::mask_term;

    #[test]
    fn masks_middle_of_a_word() {
        assert_eq!(mask_term("ClienteConfidencial"), "C***l");
        assert_eq!(mask_term("AcmeCorp"), "A***p");
    }

    #[test]
    fn masks_short_terms_completely() {
        assert_eq!(mask_term("ab"), "***");
        assert_eq!(mask_term("a"), "***");
    }

    #[test]
    fn masks_three_character_terms() {
        assert_eq!(mask_term("abc"), "a***c");
    }

    #[test]
    fn masks_unicode_without_panicking() {
        assert_eq!(mask_term("señal"), "s***l");
    }
}
