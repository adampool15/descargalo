//! Guarda las cookies cifradas para que sobrevivan a un reinicio.

/// Windows cifra con la cuenta del usuario (DPAPI): no hay clave que guardar.
#[cfg(windows)]
mod system {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    pub fn apply(data: &[u8], protect: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len().try_into().ok()?, pbData: data.as_ptr() as *mut u8 };
        let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        let null = std::ptr::null_mut();
        // SAFETY: input vive durante la llamada y output lo reserva Windows; se libera abajo.
        unsafe {
            let ok = if protect {
                CryptProtectData(&input, std::ptr::null(), std::ptr::null(), null as _, std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
            } else {
                CryptUnprotectData(&input, null as _, std::ptr::null(), null as _, std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
            };
            if ok == 0 {
                return None;
            }
            let out = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            LocalFree(output.pbData as _);
            Some(out)
        }
    }
    pub fn seal(plain: &[u8]) -> Option<Vec<u8>> {
        apply(plain, true)
    }
    pub fn open(sealed: &[u8]) -> Option<Vec<u8>> {
        apply(sealed, false)
    }
}

/// Mac y Linux: ChaCha20-Poly1305 con una clave aleatoria.
#[cfg(not(windows))]
mod system {
    use chacha20poly1305::aead::{Aead, KeyInit};
    use chacha20poly1305::{ChaCha20Poly1305, Nonce};

    fn random<const N: usize>() -> Option<[u8; N]> {
        let mut b = [0u8; N];
        getrandom::getrandom(&mut b).ok()?;
        Some(b)
    }

    /// En Mac la clave vive en el Llavero.
    #[cfg(target_os = "macos")]
    fn key() -> Option<Vec<u8>> {
        use security_framework::passwords::{get_generic_password, set_generic_password};
        const SERVICE: &str = "pe.diesan.descargalo";
        if let Ok(k) = get_generic_password(SERVICE, "cookies") {
            return Some(k).filter(|k| k.len() == 32);
        }
        let k = random::<32>()?;
        set_generic_password(SERVICE, "cookies", &k).ok()?;
        Some(k.to_vec())
    }

    #[cfg(not(target_os = "macos"))]
    fn key() -> Option<Vec<u8>> {
        let text = crate::security::secret("cookies.clave")?;
        super::unhex(&text)
    }

    pub fn seal(plain: &[u8]) -> Option<Vec<u8>> {
        let cipher = ChaCha20Poly1305::new_from_slice(&key()?).ok()?;
        let nonce = random::<12>()?;
        let mut out = nonce.to_vec();
        out.extend(cipher.encrypt(Nonce::from_slice(&nonce), plain).ok()?);
        Some(out)
    }
    pub fn open(sealed: &[u8]) -> Option<Vec<u8>> {
        if sealed.len() < 12 {
            return None;
        }
        let cipher = ChaCha20Poly1305::new_from_slice(&key()?).ok()?;
        cipher.decrypt(Nonce::from_slice(&sealed[..12]), &sealed[12..]).ok()
    }
}

pub fn seal(plain: &[u8]) -> Option<String> {
    system::seal(plain).map(|d| hex(&d))
}

pub fn open(sealed: &str) -> Option<Vec<u8>> {
    system::open(&unhex(sealed)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cifra_y_descifra_sin_dejar_el_texto_a_la_vista() {
        crate::test_env();
        let secret = b"session=SECRETO-123";
        let sealed = seal(secret).unwrap();
        assert!(!sealed.contains("SECRETO"));
        assert!(!sealed.contains(&super::hex(secret)));
        assert_eq!(open(&sealed).unwrap(), secret);
        // Si alguien cambia un byte, no se acepta.
        let mut broken = sealed.into_bytes();
        let last = broken.len() - 1;
        broken[last] = if broken[last] == b'0' { b'1' } else { b'0' };
        assert!(open(std::str::from_utf8(&broken).unwrap()).is_none());
        assert!(open("zz").is_none());
    }
}

pub fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok()).collect()
}
