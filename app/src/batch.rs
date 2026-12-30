//! Lotes: varios enlaces, rangos numerados y huellas SHA-256.

pub const MAX: usize = 500;

const FILES: [&str; 29] = ["mp4", "mkv", "webm", "mov", "mp3", "m4a", "flac", "zip", "rar", "7z", "gz", "xz", "tar", "iso", "exe", "msi", "dmg", "apk", "deb", "pdf", "jpg", "jpeg", "png", "webp", "gif", "csv", "json", "bin", "epub"];

/// ¿La dirección termina en un archivo conocido?
pub fn is_file(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    path.rsplit_once('.').is_some_and(|(_, e)| FILES.contains(&e))
}

#[derive(Debug, PartialEq)]
pub struct Item {
    pub url: String,
    /// Vacío si la línea no trae huella.
    pub sha256: String,
}

pub fn is_sha256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// "foto[01-03].jpg" son tres enlaces. Los corchetes de una IPv6 no tienen guion y se respetan.
fn expand(url: &str, out: &mut Vec<String>) {
    let mut from = 0;
    while let Some(open) = url[from..].find('[').map(|i| i + from) {
        let Some(close) = url[open..].find(']').map(|i| i + open) else { break };
        let range = url[open + 1..close].split_once('-').filter(|(a, b)| {
            [a, b].iter().all(|s| !s.is_empty() && s.len() <= 9 && s.bytes().all(|c| c.is_ascii_digit()))
        });
        if let Some((a, b)) = range {
            let width = if a.starts_with('0') { a.len() } else { 0 };
            let (a, b): (u64, u64) = (a.parse().unwrap_or(0), b.parse().unwrap_or(0));
            for n in a..=b {
                if out.len() >= MAX {
                    return;
                }
                expand(&format!("{}{n:0width$}{}", &url[..open], &url[close + 1..]), out);
            }
            return;
        }
        from = close + 1;
    }
    if out.len() < MAX {
        out.push(url.to_string());
    }
}

/// Acepta texto pegado o el contenido de un .txt. Ignora lo que no sea un enlace.
pub fn parse(text: &str) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut seen = std::collections::HashMap::new();
    let mut previous = None;
    for token in text.split_whitespace() {
        if token.starts_with("http://") || token.starts_with("https://") {
            let mut urls = Vec::new();
            expand(token, &mut urls);
            for url in urls {
                previous = seen.get(&url).copied();
                if previous.is_none() && items.len() < MAX {
                    previous = Some(items.len());
                    seen.insert(url.clone(), items.len());
                    items.push(Item { url, sha256: String::new() });
                }
            }
        } else if is_sha256(token) {
            // La huella acompaña al enlace que tiene justo antes.
            if let Some(last) = previous.and_then(|i| items.get_mut(i)) {
                last.sha256 = token.to_ascii_lowercase();
            }
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rangos_huellas_y_repetidos() {
        let urls: Vec<String> = parse("https://a.pe/f[08-10].jpg\nhttps://a.pe/f09.jpg texto").into_iter().map(|i| i.url).collect();
        assert_eq!(urls, ["https://a.pe/f08.jpg", "https://a.pe/f09.jpg", "https://a.pe/f10.jpg"]);
        let h = "A".repeat(64);
        assert_eq!(parse(&format!("https://a.pe/x.zip {h}"))[0].sha256, "a".repeat(64));
        let repeated = parse(&format!("https://a.pe/a https://a.pe/b https://a.pe/a {h}"));
        assert_eq!((repeated[0].sha256.len(), repeated[1].sha256.len()), (64, 0));
        assert_eq!(parse("http://[::1]/a")[0].url, "http://[::1]/a");
        assert_eq!(parse("https://a.pe/[1-999999].png").len(), MAX);
    }
}
