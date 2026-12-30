//! Convierte subtítulos SRT en texto corrido, sin tiempos ni repeticiones.

/// Los subtítulos automáticos repiten cada frase mientras "rueda" el texto:
/// se descarta la línea que ya salió justo antes.
pub fn from_srt(srt: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for raw in srt.trim_start_matches('\u{feff}').lines() {
        let line = raw.trim();
        if line.is_empty() || line.contains("-->") || line.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let text = plain(line);
        if !text.is_empty() && !lines.iter().rev().take(2).any(|l| *l == text) {
            lines.push(text);
        }
    }
    let mut out = String::new();
    let mut paragraph = 0;
    for line in lines {
        if paragraph > 0 {
            out.push(' ');
        }
        paragraph += line.len() + 1;
        let ends = line.ends_with(['.', '?', '!', '…']);
        out.push_str(&line);
        // Párrafos legibles: se corta al final de una frase pasados unos renglones.
        if ends && paragraph > 400 {
            out.push_str("\n\n");
            paragraph = 0;
        }
    }
    out.trim().to_string()
}

/// Quita etiquetas (<i>, <c.colorE5E5E5>, {\an8}) y entidades habituales.
fn plain(line: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;
    for c in line.chars() {
        match c {
            '<' | '{' => depth += 1,
            '>' | '}' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&#39;", "'").replace("&quot;", "\"").replace("&amp;", "&").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quita_tiempos_etiquetas_y_repeticiones() {
        let srt = "\u{feff}1\r\n00:00:00,000 --> 00:00:02,000\r\n<i>Hola a todos.</i>\r\n\r\n2\r\n00:00:02,000 --> 00:00:04,000\r\nHola a todos.\r\nhoy vemos &amp; probamos\r\n\r\n3\r\n00:00:04,000 --> 00:00:06,000\r\nhoy vemos &amp; probamos\r\n{\\an8}algo nuevo\r\n";
        assert_eq!(from_srt(srt), "Hola a todos. hoy vemos & probamos algo nuevo");
        assert_eq!(from_srt(""), "");
    }
}
