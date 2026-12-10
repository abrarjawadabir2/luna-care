//! Versioned authenticated encryption for private notes stored in PostgreSQL.
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use rand::{rngs::OsRng, RngCore};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use uuid::Uuid;

const PREFIX: &str = "LC1:";

#[derive(Clone)]
pub struct HealthCipher([u8; 32]);

impl HealthCipher {
    pub fn from_base64(encoded: &str) -> Result<Self, &'static str> {
        let bytes = STANDARD.decode(encoded).map_err(|_| "Invalid health encryption key")?;
        let key: [u8; 32] = bytes.try_into().map_err(|_| "Health encryption key must be 32 bytes")?;
        Ok(Self(key))
    }

    pub fn seal(&self, user: Uuid, record: Uuid, field: &str, value: &str) -> Result<String, &'static str> {
        let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &self.0).map_err(|_| "Invalid encryption key")?);
        let mut nonce = [0u8; 12];
        OsRng.fill_bytes(&mut nonce);
        let aad = format!("lunacare:{user}:{record}:{field}");
        let mut encrypted = value.as_bytes().to_vec();
        key.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(aad.as_bytes()), &mut encrypted)
            .map_err(|_| "Encryption failed")?;
        let mut output = nonce.to_vec();
        output.extend_from_slice(&encrypted);
        Ok(format!("{PREFIX}{}", STANDARD.encode(output)))
    }

    pub fn open(&self, user: Uuid, record: Uuid, field: &str, value: &str) -> Result<String, &'static str> {
        let encoded = value.strip_prefix(PREFIX).ok_or("Unversioned private note; migration required")?;
        let payload = STANDARD.decode(encoded).map_err(|_| "Malformed ciphertext")?;
        if payload.len() < 28 { return Err("Malformed ciphertext"); }
        let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &self.0).map_err(|_| "Invalid encryption key")?);
        let aad = format!("lunacare:{user}:{record}:{field}");
        let nonce: [u8; 12] = payload[..12].try_into().map_err(|_| "Malformed ciphertext")?;
        let mut ciphertext = payload[12..].to_vec();
        let plain = key.open_in_place(Nonce::assume_unique_for_key(nonce), Aad::from(aad.as_bytes()), &mut ciphertext)
            .map_err(|_| "Authentication failed")?;
        String::from_utf8(plain.to_vec()).map_err(|_| "Invalid plaintext")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_reject_swapped_or_modified_records() {
        let cipher = HealthCipher([7; 32]);
        let user = Uuid::new_v4();
        let record = Uuid::new_v4();
        let value = cipher.seal(user, record, "period_notes", "private health note").unwrap();
        assert!(!value.contains("private health note"));
        assert_eq!(cipher.open(user, record, "period_notes", &value).unwrap(), "private health note");
        assert!(cipher.open(user, Uuid::new_v4(), "period_notes", &value).is_err());
        assert!(cipher.open(Uuid::new_v4(), record, "period_notes", &value).is_err());
        assert!(cipher.open(user, record, "journal_notes", &value).is_err());
        assert!(cipher.open(user, record, "period_notes", "plaintext").is_err());
        let mut bytes = STANDARD.decode(value.strip_prefix(PREFIX).unwrap()).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        assert!(cipher.open(user, record, "period_notes", &format!("{PREFIX}{}", STANDARD.encode(bytes))).is_err());
    }
}
