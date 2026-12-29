//! Lista lo que hay dentro de un ZIP remoto leyendo solo su índice.
use crate::job::Request;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub encrypted: bool,
}

#[derive(Debug, Clone)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// Bytes que ocupa el ZIP.
    pub archive: u64,
}

const MAX_INDEX: u64 = 8 << 20;
const MAX_ENTRIES: usize = 10_000;
const BROKEN: &str = "El ZIP está dañado o incompleto";

fn u16le(d: &[u8], at: usize) -> Option<u64> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?) as u64)
}
fn u32le(d: &[u8], at: usize) -> Option<u64> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as u64)
}
fn u64le(d: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(d.get(at..at + 8)?.try_into().ok()?))
}

/// Dónde está el índice: posición final (absoluta) y tamaño.
fn index_position(req: &Request, tail: &[u8], start: u64) -> Result<(u64, u64), String> {
    let end = (0..tail.len().saturating_sub(21))
        .rev()
        .find(|&i| tail[i..].starts_with(b"PK\x05\x06") && u16le(tail, i + 20) == Some((tail.len() - i - 22) as u64))
        .ok_or("No parece un archivo ZIP")?;
    let size = u32le(tail, end + 12).ok_or(BROKEN)?;
    // ZIP64: el dato real está en otro registro, señalado justo antes del final.
    if end >= 20 && tail[end - 20..].starts_with(b"PK\x06\x07") {
        let at = u64le(tail, end - 12).ok_or(BROKEN)?;
        let record = match at.checked_sub(start) {
            Some(i) if (i as usize) < tail.len() => tail[i as usize..].to_vec(),
            _ => crate::http::range(req, at, at.checked_add(55).ok_or(BROKEN)?)?.0,
        };
        if !record.starts_with(b"PK\x06\x06") {
            return Err(BROKEN.into());
        }
        return Ok((at, u64le(&record, 40).ok_or(BROKEN)?));
    }
    Ok((start + end as u64, size))
}

fn entries(index: &[u8]) -> Result<Vec<Entry>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < index.len() && out.len() < MAX_ENTRIES {
        if !index[at..].starts_with(b"PK\x01\x02") {
            return Err(BROKEN.into());
        }
        let field = |o| u16le(index, at + o).map(|v| v as usize).ok_or(BROKEN);
        let (flags, name_len, extra_len, comment_len) = (field(8)?, field(28)?, field(30)?, field(32)?);
        let name = index.get(at + 46..at + 46 + name_len).ok_or(BROKEN)?;
        let extra = index.get(at + 46 + name_len..at + 46 + name_len + extra_len).ok_or(BROKEN)?;
        let mut size = u32le(index, at + 24).ok_or(BROKEN)?;
        if size == u32::MAX as u64 {
            let mut e = 0;
            while e + 4 <= extra.len() {
                let len = u16le(extra, e + 2).ok_or(BROKEN)? as usize;
                if u16le(extra, e) == Some(1) {
                    size = u64le(extra, e + 4).ok_or(BROKEN)?;
                    break;
                }
                e += 4 + len;
            }
        }
        // Solo para mostrar: sin caracteres de control que confundan la pantalla.
        let name = String::from_utf8_lossy(name).chars().filter(|c| !c.is_control()).collect();
        out.push(Entry { name, size, encrypted: flags & 1 != 0 });
        at += 46 + name_len + extra_len + comment_len;
    }
    Ok(out)
}

pub fn list(req: &Request) -> Result<Listing, String> {
    let (_, archive) = crate::http::range(req, 0, 0)?;
    if archive < 22 {
        return Err("No parece un archivo ZIP".into());
    }
    // El registro final mide 22 bytes más un comentario de hasta 65 535.
    let start = archive.saturating_sub(22 + 65_535 + 20 + 56);
    let (tail, _) = crate::http::range(req, start, archive - 1)?;
    let (end, size) = index_position(req, &tail, start)?;
    if size == 0 {
        return Ok(Listing { entries: Vec::new(), archive });
    }
    if size > MAX_INDEX {
        return Err("El índice del ZIP es demasiado grande para previsualizarlo".into());
    }
    let from = end.checked_sub(size).ok_or(BROKEN)?;
    let index = match from.checked_sub(start) {
        Some(i) => tail.get(i as usize..(i + size) as usize).ok_or(BROKEN)?.to_vec(),
        None => crate::http::range(req, from, end - 1)?.0,
    };
    Ok(Listing { entries: entries(&index)?, archive })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn remote(data: &[u8]) -> Result<Listing, String> {
        let url = crate::http::tests::serve(Arc::new(Mutex::new((data.to_vec(), "\"z\""))));
        list(&Request { url, ..Default::default() })
    }

    #[test]
    fn lista_un_zip_normal() {
        let data = include_bytes!("../tests/datos/muestra.zip");
        let l = remote(data).unwrap();
        let names: Vec<_> = l.entries.iter().map(|e| (e.name.as_str(), e.size)).collect();
        assert_eq!(names, [("leeme.txt", 1000), ("fotos/", 0), ("fotos/niño.jpg", 5000)]);
        assert_eq!(l.archive, data.len() as u64);
    }

    #[test]
    fn lista_un_zip64() {
        let l = remote(include_bytes!("../tests/datos/zip64.zip")).unwrap();
        assert_eq!(l.entries.iter().map(|e| e.size).collect::<Vec<_>>(), [100, 200]);
    }

    #[test]
    fn rechaza_lo_que_no_es_zip_o_esta_roto() {
        assert!(remote(&vec![7u8; 100_000]).is_err());
        let data = include_bytes!("../tests/datos/muestra.zip");
        // Cortado o con un índice imposible: error, nunca pánico.
        for cut in [1, 10, 30, 200] {
            assert!(remote(&data[..data.len() - cut]).is_err(), "{cut}");
        }
        let mut bad = data.to_vec();
        let end = bad.windows(4).rposition(|w| w == b"PK\x05\x06").unwrap();
        bad[end + 12..end + 16].copy_from_slice(&0x00ff_0000u32.to_le_bytes());
        assert!(remote(&bad).is_err());
    }
}
