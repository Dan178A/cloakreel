use std::process;

/// Enmascara un término sensible para no exponerlo en logs de CI.
pub fn mask_term(term: &str) -> String {
    let chars: Vec<char> = term.chars().collect();
    if chars.len() <= 2 {
        return "***".to_string();
    }
    format!("{}***{}", chars[0], chars[chars.len() - 1])
}

/// Escanea texto contra una lista de términos prohibidos (fail-closed si la lista está vacía).
pub fn scan_text(content: &str, denylist: &[String]) -> Result<Vec<String>, &'static str> {
    if denylist.is_empty() {
        return Err("denylist vacía: modo fail-closed activado");
    }
    let lower = content.to_lowercase();
    let mut hits = Vec::new();
    for term in denylist {
        let t = term.trim().to_lowercase();
        if !t.is_empty() && lower.contains(&t) {
            hits.push(mask_term(term.trim()));
        }
    }
    Ok(hits)
}

fn main() {
    let sample_denylist = vec!["ClienteSecreto".to_string()];
    match scan_text("Archivo limpio para demo publica", &sample_denylist) {
        Ok(hits) if hits.is_empty() => println!("cloak-scan: 0 hallazgos."),
        Ok(hits) => {
            eprintln!("cloak-scan: hallazgos detectados {:?}", hits);
            process::exit(1);
        }
        Err(err) => {
            eprintln!("cloak-scan error: {}", err);
            process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{mask_term, scan_text};

    #[test]
    fn fails_closed_when_denylist_is_empty() {
        let res = scan_text("hola mundo", &[]);
        assert!(res.is_err());
    }

    #[test]
    fn detects_and_masks_term() {
        let list = vec!["AcmeCorp".to_string()];
        let hits = scan_text("Reporte interno de acmecorp", &list).unwrap();
        assert_eq!(hits, vec!["A***p".to_string()]);
    }

    #[test]
    fn masks_short_terms() {
        assert_eq!(mask_term("ab"), "***");
    }
}
