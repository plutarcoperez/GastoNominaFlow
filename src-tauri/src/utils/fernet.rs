//! Descifrado de tokens Fernet (AES-128-CBC + HMAC-SHA256).
//!
//! Formato del token (base64url):
//! `versión (1) | timestamp (8) | IV (16) | cifrado | HMAC-SHA256 (32)`.
//! La llave de 32 bytes se parte en llave de firma (16) y de cifrado (16).

use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha256;

type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;
type HmacSha256 = Hmac<Sha256>;

const VERSION: u8 = 0x80;
const HEADER_LEN: usize = 1 + 8 + 16;
const MAC_LEN: usize = 32;

fn decode_base64url(value: &str) -> Result<Vec<u8>, String> {
    URL_SAFE_NO_PAD
        .decode(value.trim().trim_end_matches('='))
        .map_err(|_| "no es base64url válido".to_string())
}

/// Descifra un token Fernet y devuelve el texto plano.
pub fn decrypt(token: &str, key: &str) -> Result<String, String> {
    let key_bytes = decode_base64url(key)?;
    if key_bytes.len() != 32 {
        return Err("la llave FERNET_KEY debe tener 32 bytes".to_string());
    }

    let raw = decode_base64url(token)?;
    if raw.len() < HEADER_LEN + 16 + MAC_LEN {
        return Err("el token está incompleto".to_string());
    }
    if raw[0] != VERSION {
        return Err("versión de token no soportada".to_string());
    }

    let (signing_key, encryption_key) = key_bytes.split_at(16);
    let body = &raw[..raw.len() - MAC_LEN];
    let mac = &raw[raw.len() - MAC_LEN..];

    let mut hmac =
        HmacSha256::new_from_slice(signing_key).map_err(|_| "llave HMAC inválida".to_string())?;
    hmac.update(body);
    hmac.verify_slice(mac)
        .map_err(|_| "la firma del token no coincide".to_string())?;

    let iv = &raw[9..25];
    let ciphertext = &raw[HEADER_LEN..raw.len() - MAC_LEN];
    let mut buffer = ciphertext.to_vec();
    let plain = Aes128CbcDec::new_from_slices(encryption_key, iv)
        .map_err(|_| "no se pudo inicializar AES".to_string())?
        .decrypt_padded_mut::<Pkcs7>(&mut buffer)
        .map_err(|_| "no se pudo descifrar el contenido".to_string())?;

    String::from_utf8(plain.to_vec())
        .map_err(|_| "el contenido descifrado no es texto UTF-8".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vector de prueba generado con una llave aleatoria; no es una credencial real.
    const TEST_KEY: &str = "sBcaM6qvLhcPHHbzYLqCPjH0uYFzszjrNUr4WStpPlI=";
    const TEST_TOKEN: &str = "gAAAAABrICvHcEcyZ2ydpZKUUp6SZtKfVJuAeeFzk0FAp8jf5Qs6QV_xVvWGEugrpaTihuDiEFE3QFxoU4RW_sR51ByT-NWjNg==";

    #[test]
    fn descifra_token_fernet() {
        assert_eq!(decrypt(TEST_TOKEN, TEST_KEY).unwrap(), "clave-de-prueba");
    }

    #[test]
    fn rechaza_llave_incorrecta() {
        let otra = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        assert!(decrypt(TEST_TOKEN, otra).is_err());
    }

    #[test]
    fn rechaza_token_invalido() {
        assert!(decrypt("no-es-un-token", TEST_KEY).is_err());
        assert!(decrypt(TEST_TOKEN, "corta").is_err());
    }
}
