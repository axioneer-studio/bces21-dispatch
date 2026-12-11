//! Chiffrement Fernet (spécification de `cryptography.fernet`), utilisé pour
//! le JSON du compte de service Google stocké sur S3.
//!
//! Implémentation compatible octet pour octet : un fichier chiffré par
//! l'ancienne API se déchiffre ici, et inversement.
//! Jeton : base64url(0x80 ‖ horodatage BE 64 bits ‖ IV 128 bits ‖ AES-128-CBC
//! PKCS7 ‖ HMAC-SHA256 des champs précédents).

use aes::Aes128;
use base64::Engine;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use cbc::cipher::block_padding::Pkcs7;
use cbc::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::Sha256;

type Encryptor = cbc::Encryptor<Aes128>;
type Decryptor = cbc::Decryptor<Aes128>;

const VERSION: u8 = 0x80;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FernetError {
    #[error("clé Fernet invalide")]
    InvalidKey,
    #[error("jeton Fernet invalide")]
    InvalidToken,
}

#[derive(Clone)]
pub struct Fernet {
    signing_key: [u8; 16],
    encryption_key: [u8; 16],
}

fn decode_base64(text: &[u8]) -> Option<Vec<u8>> {
    let trimmed: Vec<u8> = text
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    URL_SAFE
        .decode(&trimmed)
        .or_else(|_| {
            URL_SAFE_NO_PAD.decode(
                trimmed
                    .iter()
                    .copied()
                    .filter(|b| *b != b'=')
                    .collect::<Vec<_>>(),
            )
        })
        .ok()
}

impl Fernet {
    /// Clé de 32 octets encodée en base64 url-safe (comme `Fernet.generate_key()`).
    pub fn new(key: &str) -> Result<Self, FernetError> {
        let raw = decode_base64(key.trim().as_bytes()).ok_or(FernetError::InvalidKey)?;
        if raw.len() != 32 {
            return Err(FernetError::InvalidKey);
        }
        let mut signing_key = [0u8; 16];
        let mut encryption_key = [0u8; 16];
        signing_key.copy_from_slice(&raw[..16]);
        encryption_key.copy_from_slice(&raw[16..]);
        Ok(Self {
            signing_key,
            encryption_key,
        })
    }

    pub fn generate_key() -> String {
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        URL_SAFE.encode(key)
    }

    fn mac(&self) -> Hmac<Sha256> {
        <Hmac<Sha256> as Mac>::new_from_slice(&self.signing_key).expect("clé HMAC de 16 octets")
    }

    pub fn encrypt(&self, data: &[u8]) -> Vec<u8> {
        let mut iv = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut iv);
        let timestamp = chrono::Utc::now().timestamp().max(0) as u64;
        self.encrypt_with(data, timestamp, iv)
    }

    fn encrypt_with(&self, data: &[u8], timestamp: u64, iv: [u8; 16]) -> Vec<u8> {
        let ciphertext = Encryptor::new(&self.encryption_key.into(), &iv.into())
            .encrypt_padded_vec_mut::<Pkcs7>(data);
        let mut token = Vec::with_capacity(1 + 8 + 16 + ciphertext.len() + 32);
        token.push(VERSION);
        token.extend_from_slice(&timestamp.to_be_bytes());
        token.extend_from_slice(&iv);
        token.extend_from_slice(&ciphertext);
        let mut mac = self.mac();
        mac.update(&token);
        token.extend_from_slice(&mac.finalize().into_bytes());
        URL_SAFE.encode(token).into_bytes()
    }

    /// Déchiffre un jeton (sans limite d'âge, comme l'ancienne API).
    pub fn decrypt(&self, token: &[u8]) -> Result<Vec<u8>, FernetError> {
        let raw = decode_base64(token).ok_or(FernetError::InvalidToken)?;
        if raw.len() < 1 + 8 + 16 + 16 + 32 || raw[0] != VERSION {
            return Err(FernetError::InvalidToken);
        }
        let (body, signature) = raw.split_at(raw.len() - 32);
        let mut mac = self.mac();
        mac.update(body);
        mac.verify_slice(signature)
            .map_err(|_| FernetError::InvalidToken)?;
        let iv: [u8; 16] = body[9..25]
            .try_into()
            .map_err(|_| FernetError::InvalidToken)?;
        let ciphertext = &body[25..];
        if ciphertext.is_empty() || ciphertext.len() % 16 != 0 {
            return Err(FernetError::InvalidToken);
        }
        Decryptor::new(&self.encryption_key.into(), &iv.into())
            .decrypt_padded_vec_mut::<Pkcs7>(ciphertext)
            .map_err(|_| FernetError::InvalidToken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vecteur de la spécification Fernet (generate.json / verify.json).
    const SPEC_KEY: &str = "cw_0x689RpI-jtRR7oE8h_eQsKImvJapLeSbXpwF4e4=";
    const SPEC_TOKEN: &str = "gAAAAAAdwJ6wAAECAwQFBgcICQoLDA0ODy021cpGVWKZ_eEwCGM4BLLF_5CV9dOPmrhuVUPgJobwOz7JcbmrR64jVmpU4IwqDA==";

    #[test]
    fn decrypts_specification_token() {
        let fernet = Fernet::new(SPEC_KEY).unwrap();
        assert_eq!(fernet.decrypt(SPEC_TOKEN.as_bytes()).unwrap(), b"hello");
    }

    /// Jeton produit par `cryptography.fernet.Fernet` (l'ancienne API) : les
    /// credentials déjà chiffrés sur S3 restent lisibles.
    #[test]
    fn decrypts_a_token_from_python_cryptography() {
        let fernet = Fernet::new("MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=").unwrap();
        let token = "gAAAAABrHAiV24g9PNvCKeQnARMM6-QiobL3g-IFFqXniPSJxpXeix0u7J2WwJiHUWfmuXEZ5a1htnAzM-GCEzmQP7Al8em9bz4bFrRkijJOw3ZydgeYh8-OjLjReQM1Ke_-o3O5M5Fz8JaXfdeOtOUxD-OhRaKkIw==";
        assert_eq!(
            fernet.decrypt(token.as_bytes()).unwrap(),
            br#"{"type": "service_account", "project_id": "bces"}"#
        );
    }

    #[test]
    fn encrypts_like_specification() {
        let fernet = Fernet::new(SPEC_KEY).unwrap();
        let iv: [u8; 16] = core::array::from_fn(|i| i as u8);
        let token = fernet.encrypt_with(b"hello", 499_162_800, iv);
        assert_eq!(String::from_utf8(token).unwrap(), SPEC_TOKEN);
    }

    #[test]
    fn round_trip_and_tamper_detection() {
        let fernet = Fernet::new(&Fernet::generate_key()).unwrap();
        let token = fernet.encrypt(br#"{"type":"service_account"}"#);
        assert_eq!(
            fernet.decrypt(&token).unwrap(),
            br#"{"type":"service_account"}"#
        );
        let mut tampered = token.clone();
        let last = tampered.len() - 5;
        tampered[last] = if tampered[last] == b'A' { b'B' } else { b'A' };
        assert_eq!(fernet.decrypt(&tampered), Err(FernetError::InvalidToken));
        let other = Fernet::new(&Fernet::generate_key()).unwrap();
        assert_eq!(other.decrypt(&token), Err(FernetError::InvalidToken));
    }

    #[test]
    fn rejects_bad_keys() {
        assert!(Fernet::new("short").is_err());
        assert!(Fernet::new("").is_err());
    }
}
