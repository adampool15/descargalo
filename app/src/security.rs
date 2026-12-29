//! Límites para lo que piden los agentes de IA y token local.
use std::net::{IpAddr, ToSocketAddrs};
use std::path::PathBuf;

/// Solo direcciones de Internet: un agente engañado no debe llegar al router ni a la red interna.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            !(a.is_loopback() || a.is_private() || a.is_link_local() || a.is_broadcast() || a.is_multicast())
                && o[0] != 0
                && !(o[0] == 100 && (64..128).contains(&o[1]))
        }
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(v4) => is_public(IpAddr::V4(v4)),
            None => {
                let s = a.segments()[0];
                !(a.is_loopback() || a.is_unspecified() || a.is_multicast() || (s & 0xfe00) == 0xfc00 || (s & 0xffc0) == 0xfe80)
            }
        },
    }
}

pub fn public_url(url: &url::Url) -> Result<(), String> {
    let refused = || "Solo se permiten direcciones públicas de Internet".to_string();
    if !matches!(url.scheme(), "http" | "https") {
        return Err(refused());
    }
    let host = url.host_str().ok_or_else(refused)?.trim_start_matches('[').trim_end_matches(']');
    let addresses: Vec<_> = (host, url.port_or_known_default().unwrap_or(80)).to_socket_addrs().map_err(|_| refused())?.collect();
    if addresses.is_empty() || !addresses.iter().all(|a| is_public(a.ip())) {
        return Err(refused());
    }
    Ok(())
}

/// Secreto aleatorio guardado junto a la configuración; se crea la primera vez.
pub fn secret(file: &str) -> Option<String> {
    let path: PathBuf = crate::manager::config_path().with_file_name(file);
    if let Ok(t) = std::fs::read_to_string(&path) {
        if t.trim().len() == 64 {
            return Some(t.trim().to_string());
        }
    }
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).ok()?;
    let secret = crate::vault::hex(&bytes);
    std::fs::create_dir_all(path.parent()?).ok()?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    std::io::Write::write_all(&mut options.open(&path).ok()?, secret.as_bytes()).ok()?;
    Some(secret)
}

/// El de los agentes de IA.
pub fn token() -> Option<String> {
    secret("agentes.token")
}

/// Comparación que tarda lo mismo acierte o no.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bloquea_red_interna() {
        for bad in ["127.0.0.1", "10.0.0.1", "192.168.1.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "::1", "fd00::1", "::ffff:127.0.0.1"] {
            assert!(!is_public(bad.parse().unwrap()), "{bad}");
        }
        assert!(is_public("8.8.8.8".parse().unwrap()));
        assert!(public_url(&url::Url::parse("http://localhost/x").unwrap()).is_err());
        assert!(public_url(&url::Url::parse("file:///etc/passwd").unwrap()).is_err());
    }
}
