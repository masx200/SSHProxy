use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult};

/// HKDF info string for key derivation.
const HKDF_INFO: &[u8] = b"sshproxy-v3-key";

/// AES-GCM nonce size in bytes.
const NONCE_SIZE: usize = 12;

/// Encrypted data structure containing nonce and ciphertext (with auth tag).
#[derive(Debug, Clone)]
pub struct EncryptedData {
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

impl EncryptedData {
    /// Serialize to Base64 string: Base64(nonce || ciphertext || tag).
    pub fn to_base64(&self) -> String {
        let mut combined = Vec::with_capacity(self.nonce.len() + self.ciphertext.len());
        combined.extend_from_slice(&self.nonce);
        combined.extend_from_slice(&self.ciphertext);
        BASE64.encode(&combined)
    }

    /// Deserialize from Base64 string.
    pub fn from_base64(s: &str) -> AppResult<Self> {
        let combined = BASE64
            .decode(s)
            .map_err(|e| AppError::Crypto(format!("Base64 decode failed: {}", e)))?;
        if combined.len() < NONCE_SIZE + 16 {
            return Err(AppError::Crypto(
                "Encrypted data too short".to_string(),
            ));
        }
        let nonce = combined[..NONCE_SIZE].to_vec();
        let ciphertext = combined[NONCE_SIZE..].to_vec();
        Ok(Self { nonce, ciphertext })
    }
}

/// Cryptographic service for encrypting/decrypting sensitive data.
/// Uses AES-256-GCM with a key derived from the machine's unique ID.
pub struct CryptoService {
    derived_key: Vec<u8>,
}

impl CryptoService {
    /// Create a new CryptoService, deriving the encryption key from the machine UID.
    pub fn new() -> AppResult<Self> {
        let key = Self::derive_key()?;
        Ok(Self { derived_key: key })
    }

    /// Derive a 256-bit encryption key using HKDF-SHA256.
    /// Key derivation path: machine_uid → SHA-256 → HKDF-SHA256(info="sshproxy-v3-key") → 256-bit key
    fn derive_key() -> AppResult<Vec<u8>> {
        // Step 1: Get machine UID
        let machine_id = machine_uid::get()
            .map_err(|e| AppError::Crypto(format!("Failed to get machine UID: {}", e)))?;

        // Step 2: SHA-256 hash of machine UID as initial keying material
        let mut hasher = Sha256::new();
        hasher.update(machine_id.as_bytes());
        let ikm = hasher.finalize();

        // Step 3: HKDF-SHA256 extract and expand
        let salt = b"sshproxy-v3-salt";
        let prk = hkdf::Hkdf::<Sha256>::new(Some(salt), &ikm);
        let mut okm = [0u8; 32];
        prk.expand(HKDF_INFO, &mut okm)
            .map_err(|e| AppError::Crypto(format!("HKDF expand failed: {}", e)))?;

        Ok(okm.to_vec())
    }

    /// Encrypt a plaintext string using AES-256-GCM.
    pub fn encrypt(&self, plaintext: &str) -> AppResult<String> {
        let cipher = Aes256Gcm::new_from_slice(&self.derived_key)
            .map_err(|e| AppError::Crypto(format!("Cipher init failed: {}", e)))?;

        let nonce_bytes: [u8; 12] = rand::random();
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_bytes())
            .map_err(|_| AppError::Crypto("Encryption failed".to_string()))?;

        let encrypted = EncryptedData {
            nonce: nonce_bytes.to_vec(),
            ciphertext,
        };

        Ok(encrypted.to_base64())
    }

    /// Decrypt a Base64-encoded ciphertext string using AES-256-GCM.
    pub fn decrypt(&self, encrypted_base64: &str) -> AppResult<String> {
        let encrypted = EncryptedData::from_base64(encrypted_base64)?;

        let cipher = Aes256Gcm::new_from_slice(&self.derived_key)
            .map_err(|e| AppError::Crypto(format!("Cipher init failed: {}", e)))?;

        let nonce = Nonce::from_slice(&encrypted.nonce);
        let plaintext_bytes = cipher
            .decrypt(nonce, encrypted.ciphertext.as_ref())
            .map_err(|_| AppError::Crypto("Decryption failed".to_string()))?;

        String::from_utf8(plaintext_bytes)
            .map_err(|e| AppError::Crypto(format!("UTF-8 decode failed: {}", e)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let service = CryptoService::new().expect("Failed to create CryptoService");
        let plaintext = "my_secret_password_123!";
        let encrypted = service.encrypt(plaintext).expect("Encryption failed");
        let decrypted = service.decrypt(&encrypted).expect("Decryption failed");
        assert_eq!(plaintext, decrypted);
    }

    #[test]
    fn test_different_nonces_per_encryption() {
        let service = CryptoService::new().expect("Failed to create CryptoService");
        let plaintext = "same_data";
        let enc1 = service.encrypt(plaintext).expect("Encryption 1 failed");
        let enc2 = service.encrypt(plaintext).expect("Encryption 2 failed");
        assert_ne!(enc1, enc2);
    }

    #[test]
    fn test_invalid_base64_fails() {
        let service = CryptoService::new().expect("Failed to create CryptoService");
        let result = service.decrypt("not_valid_base64!!!");
        assert!(result.is_err());
    }
}
