//! Encryption at rest (directive §2): what a record says (the original, the locator, a refusal's reason) and the
//! artifacts are sealed with XChaCha20-Poly1305 under a 32-byte key; the locator is also kept as an HMAC-SHA256 under
//! the same key, so the same item is found again without its text being readable in the file.
//!
//! The key of a store lives in the Windows Credential Manager (service [`KEY_SERVICE`], account the store's random
//! id), never in the store's folder. A store whose key is missing is refused, never re-keyed: a new key would make
//! everything sealed under the old one unreadable.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::EvidenceError;

/// The Credential Manager service that holds evidence store keys.
pub const KEY_SERVICE: &str = "sounding.evidence";

/// What a sealed text starts with: `enc1:` and the hex of the nonce and the ciphertext.
const TEXT_PREFIX: &str = "enc1:";
/// What a sealed object file starts with.
pub(crate) const OBJECT_MAGIC: &[u8; 8] = b"SNDENC1\0";
const NONCE: usize = 24;

pub(crate) struct Seal {
    cipher: XChaCha20Poly1305,
    key: [u8; 32],
}

impl Seal {
    pub(crate) fn new(key: [u8; 32]) -> Seal {
        Seal {
            cipher: XChaCha20Poly1305::new(&key.into()),
            key,
        }
    }

    pub(crate) fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, EvidenceError> {
        let mut nonce = [0u8; NONCE];
        getrandom::fill(&mut nonce).map_err(|e| EvidenceError::Seal(format!("sin azar: {e}")))?;
        let ct = self
            .cipher
            .encrypt(XNonce::from_slice(&nonce), plain)
            .map_err(|_| EvidenceError::Seal("no se pudo cifrar".into()))?;
        let mut out = Vec::with_capacity(NONCE + ct.len());
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    pub(crate) fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, EvidenceError> {
        if sealed.len() < NONCE {
            return Err(EvidenceError::Seal("dato cifrado demasiado corto".into()));
        }
        let (nonce, ct) = sealed.split_at(NONCE);
        self.cipher
            .decrypt(XNonce::from_slice(nonce), ct)
            .map_err(|_| {
                EvidenceError::Seal("no se pudo descifrar: otra clave o el dato cambió".into())
            })
    }

    pub(crate) fn seal_text(&self, plain: &str) -> Result<String, EvidenceError> {
        Ok(format!(
            "{TEXT_PREFIX}{}",
            hex(&self.seal(plain.as_bytes())?)
        ))
    }

    /// A sealed text opened; a text from before the store was sealed is returned as it is.
    pub(crate) fn open_text(&self, stored: &str) -> Result<String, EvidenceError> {
        let Some(h) = stored.strip_prefix(TEXT_PREFIX) else {
            return Ok(stored.to_owned());
        };
        let bytes =
            unhex(h).ok_or_else(|| EvidenceError::Seal("texto cifrado mal formado".into()))?;
        String::from_utf8(self.open(&bytes)?)
            .map_err(|_| EvidenceError::Seal("texto descifrado no es UTF-8".into()))
    }

    /// The keyed fingerprint of `source` and `locator`, the store's way to find the same item again.
    pub(crate) fn locator_mac(&self, source: &str, locator: &str) -> String {
        let mut m =
            <Hmac<Sha256> as Mac>::new_from_slice(&self.key).expect("HMAC takes a 32-byte key");
        m.update(source.as_bytes());
        m.update(&[0]);
        m.update(locator.as_bytes());
        hex(&m.finalize().into_bytes())
    }

    pub(crate) fn seal_object(&self, bytes: &[u8]) -> Result<Vec<u8>, EvidenceError> {
        let mut out = OBJECT_MAGIC.to_vec();
        out.extend(self.seal(bytes)?);
        Ok(out)
    }

    /// An object file's bytes opened; one written before sealing is returned as it is.
    pub(crate) fn open_object(&self, stored: &[u8]) -> Result<Vec<u8>, EvidenceError> {
        match stored.strip_prefix(OBJECT_MAGIC.as_slice()) {
            Some(sealed) => self.open(sealed),
            None => Ok(stored.to_vec()),
        }
    }
}

/// A new random key.
pub(crate) fn new_key() -> Result<[u8; 32], EvidenceError> {
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).map_err(|e| EvidenceError::Seal(format!("sin azar: {e}")))?;
    Ok(k)
}

/// The key of the store `store_id` in the Credential Manager: `Ok(None)` when there is none.
pub(crate) fn os_key(store_id: &str) -> Result<Option<[u8; 32]>, EvidenceError> {
    let entry = keyring::Entry::new(KEY_SERVICE, store_id)
        .map_err(|e| EvidenceError::Seal(e.to_string()))?;
    match entry.get_password() {
        Ok(h) => {
            let bytes = unhex(&h)
                .ok_or_else(|| EvidenceError::Seal("la clave guardada está mal formada".into()))?;
            let key: [u8; 32] = bytes
                .try_into()
                .map_err(|_| EvidenceError::Seal("la clave guardada no mide 32 bytes".into()))?;
            Ok(Some(key))
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(EvidenceError::Seal(format!("Credential Manager: {e}"))),
    }
}

pub(crate) fn keep_os_key(store_id: &str, key: &[u8; 32]) -> Result<(), EvidenceError> {
    keyring::Entry::new(KEY_SERVICE, store_id)
        .and_then(|e| e.set_password(&hex(key)))
        .map_err(|e| EvidenceError::Seal(format!("Credential Manager: {e}")))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(h: &str) -> Option<Vec<u8>> {
    if !h.len().is_multiple_of(2) {
        return None;
    }
    (0..h.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(h.get(i..i + 2)?, 16).ok())
        .collect()
}
