use crate::i18n::{t, tf};
use std::path::{Path, PathBuf};

/// Convierte un título cualquiera en un nombre de archivo válido en Windows.
pub fn sanitize(name: &str) -> String {
    let mut s: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect();
    s = s.trim().trim_matches('.').trim().to_string();
    if s.chars().count() > 150 {
        let ext = Path::new(&s)
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| e.len() <= 8)
            .map(|e| format!(".{e}"))
            .unwrap_or_default();
        s = s.chars().take(150 - ext.chars().count()).collect::<String>() + &ext;
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    if reserved {
        s = format!("_{s}");
    }
    if s.is_empty() {
        s = "descarga".into();
    }
    s
}

/// Nunca sobrescribe: agrega (1), (2)...
/// Nombre de la subcarpeta según la extensión del archivo.
pub fn category(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "flv" | "m4v" => "Videos",
        "mp3" | "m4a" | "aac" | "ogg" | "opus" | "wav" | "flac" => "Audio",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "avif" | "bmp" => "Imagenes",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "csv" | "epub" => "Documentos",
        "zip" | "rar" | "7z" | "tar" | "gz" | "iso" => "Comprimidos",
        "exe" | "msi" | "apk" | "dmg" => "Programas",
        _ => "Otros",
    }
}

/// Guion de PowerShell para elegir un archivo o carpeta en Windows.
pub fn dialog_script(folder: bool) -> String {
    let (kind, value) = if folder { ("FolderBrowserDialog", "$d.SelectedPath") } else { ("OpenFileDialog", "$d.FileName") };
    format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8; Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.{kind}; if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ {value} }}")
}

/// Aparta un nombre libre creándolo vacío: dos descargas nunca reciben el mismo ni pisan un archivo.
pub fn reserve(dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    for _ in 0..1000 {
        let path = unique_path(dir, name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// La referencia que se puede contar a `target`: completa solo en el mismo origen, sin usuario ni fragmento,
/// solo el origen hacia otros sitios y nada al pasar de HTTPS a HTTP.
pub fn referer_for(referer: &str, target: &str) -> Option<String> {
    let (mut from, to) = (url::Url::parse(referer).ok()?, url::Url::parse(target).ok()?);
    if !matches!(from.scheme(), "http" | "https") || (from.scheme() == "https" && to.scheme() == "http") {
        return None;
    }
    from.set_fragment(None);
    let _ = (from.set_username(""), from.set_password(None));
    if from.origin() == to.origin() {
        Some(from.into())
    } else {
        Some(format!("{}/", from.origin().ascii_serialization()))
    }
}

pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let base = Path::new(name);
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("descarga");
    let ext = base.extension().and_then(|s| s.to_str());
    let mut p = dir.join(name);
    let mut i = 1;
    while p.exists() || part_path(&p).exists() {
        p = dir.join(match ext {
            Some(e) => format!("{stem} ({i}).{e}"),
            None => format!("{stem} ({i})"),
        });
        i += 1;
    }
    p
}

pub fn part_path(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".bjpart");
    PathBuf::from(s)
}

/// Quita contadores de notificaciones y el nombre del sitio del título de una pestaña.
pub fn clean_title(t: &str) -> String {
    let mut s = t.trim();
    if let Some(rest) = s.strip_prefix('(') {
        if let Some((n, after)) = rest.split_once(") ") {
            if !n.is_empty() && n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit() || c == '+') {
                s = after;
            }
        }
    }
    s.strip_suffix(" - YouTube").unwrap_or(s).trim().to_string()
}

/// "90", "1:30" o "1:02:03" a segundos.
pub fn parse_time(t: &str) -> Option<f64> {
    let parts: Vec<&str> = t.trim().split(':').collect();
    if parts.len() > 3 {
        return None;
    }
    parts.iter().try_fold(0.0, |total, p| {
        let v: f64 = p.trim().parse().ok()?;
        (v.is_finite() && v >= 0.0).then_some(total * 60.0 + v)
    })
}

/// Valida un recorte. Devuelve None si no se pidió ninguno.
pub fn section(start: &str, end: &str) -> Result<Option<(f64, Option<f64>)>, String> {
    if start.trim().is_empty() && end.trim().is_empty() {
        return Ok(None);
    }
    let bad = || "Recorte no válido: usa minutos:segundos, por ejemplo 1:30".to_string();
    let a = if start.trim().is_empty() { 0.0 } else { parse_time(start).ok_or_else(bad)? };
    let b = if end.trim().is_empty() { None } else { Some(parse_time(end).ok_or_else(bad)?) };
    if b.is_some_and(|b| b <= a) {
        return Err("El final del recorte debe ser posterior al inicio".into());
    }
    Ok(Some((a, b)))
}

pub fn duration(secs: f64) -> String {
    let s = secs.round() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// "Video · 1080p", "MP3", "Imagen"...
pub fn quality_label(kind: &str, quality: &str, height: Option<u32>, name: &str) -> String {
    if kind == "convert" {
        return crate::convert::label(quality);
    }
    let ext = std::path::Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_uppercase();
    match kind {
        "gallery" => crate::i18n::t("Galería").into(),
        "audio" if quality == "mp3" => "MP3".into(),
        "audio" if !quality.is_empty() => quality.to_uppercase(),
        "audio" => t("Audio original").into(),
        "transcript" => t("Transcripción").into(),
        "text" => t("Texto").into(),
        "video" => match height.map(|h| h.to_string()).or_else(|| (!quality.is_empty()).then(|| quality.to_string())) {
            Some(h) => format!("Video {h}p"),
            None => t("Video, mejor calidad").into(),
        },
        _ if ["JPG", "JPEG", "PNG", "WEBP", "GIF", "AVIF", "SVG"].contains(&ext.as_str()) => tf("Imagen {}", &[&ext]),
        _ if !ext.is_empty() && ext.len() <= 5 => tf("Archivo {}", &[&ext]),
        _ => t("Archivo").into(),
    }
}

pub fn human(bytes: f64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes;
    let mut u = 0;
    while v >= 1024.0 && u < units.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{v:.0} {}", units[u]) } else { format!("{v:.1} {}", units[u]) }
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
            if let Some(v) = hex {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_selector_compara_con_ok() {
        for folder in [false, true] {
            assert!(dialog_script(folder).contains("-eq [System.Windows.Forms.DialogResult]::OK)"));
        }
    }

    #[test]
    fn la_referencia_no_sale_completa_de_su_sitio() {
        let page = "https://u:p@curso.example/clase?t=secreto#x";
        assert_eq!(referer_for(page, "https://curso.example/a.mp4").unwrap(), "https://curso.example/clase?t=secreto");
        assert_eq!(referer_for(page, "https://cdn.example/a.mp4").unwrap(), "https://curso.example/");
        assert_eq!(referer_for(page, "http://curso.example/a.mp4"), None);
    }

    #[test]
    fn dos_reservas_del_mismo_nombre_no_coinciden() {
        let dir = std::env::temp_dir().join(format!("dl-reserve-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_ne!(reserve(&dir, "a.txt").unwrap(), reserve(&dir, "a.txt").unwrap());
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn titulos_y_etiquetas() {
        assert_eq!(clean_title("(3) Mi canción - YouTube"), "Mi canción");
        assert_eq!(clean_title("(2024) Película"), "(2024) Película");
        assert_eq!(duration(3725.0), "1:02:05");
        assert_eq!(quality_label("video", "720", None, ""), "Video 720p");
    }
    #[test]
    fn nombres_seguros() {
        assert!(!sanitize("..\\..\\x/y").contains(['\\', '/']));
        assert_eq!(sanitize("CON.txt"), "_CON.txt");
        assert_eq!(sanitize("..."), "descarga");
        assert!(sanitize(&format!("{}.mp4", "a".repeat(400))).ends_with(".mp4"));
    }
    #[test]
    fn recortes() {
        assert_eq!(parse_time("1:02:03"), Some(3723.0));
        assert_eq!(parse_time("90"), Some(90.0));
        assert_eq!(parse_time("a:1"), None);
        assert!(section("2:00", "1:00").is_err());
        assert_eq!(section("", "").unwrap(), None);
        assert_eq!(section("", "10").unwrap(), Some((0.0, Some(10.0))));
    }
}

#[cfg(test)]
mod category_tests {
    #[test]
    fn por_extension_y_limite() {
        assert_eq!(super::category("a.MP4"), "Videos");
        assert_eq!(super::category("foto.jpeg"), "Imagenes");
        assert_eq!(super::category("sin_extension"), "Otros");
        let job = crate::job::Job::new(1, Default::default());
        job.limit.store(100_000, std::sync::atomic::Ordering::SeqCst);
        let start = std::time::Instant::now();
        for _ in 0..5 {
            job.throttle(10_000);
        }
        let t = start.elapsed().as_secs_f64();
        // El tope es amplio: las máquinas de compilación compartidas pueden ir lentas.
        assert!((0.45..3.0).contains(&t), "{t}");
    }
}
