//! Encryption for HOSxP connection settings stored in SQLite.
//!
//! The master key lives in the OS keychain (Windows Credential Manager,
//! macOS Keychain, Secret Service on Linux). Values written by this module
//! use the same `enc:v2:` envelope as the PayPerCase application, but with a
//! ClaimTrack-specific keychain service, target, and encryption context so the
//! two apps never share or overwrite each other's keys.
//!
//! Plain values are still accepted on read so existing installations migrate
//! transparently on first use.

#[cfg(not(test))]
use encryptman_keyring::Vault;

const V2_PREFIX: &str = "enc:v2:";

const KEYCHAIN_SERVICE: &str = "com.achiraya.claimtrack";
#[cfg_attr(test, allow(dead_code))]
const KEYCHAIN_TARGET: &str = "hosxp-settings-master-key";

/// Older ClaimTrack builds used this service before the app identifier was
/// finalized. Trying it lets existing installations recover their password.
const LEGACY_KEYCHAIN_SERVICES: &[&str] = &["com.claimtrack.app"];

const ENCRYPTION_CONTEXT: &str = "hosxp-settings";

/// Plaintext plus a flag indicating that a legacy keychain key was used.
pub struct DecryptedSecret {
    pub value: String,
    pub legacy: bool,
}

/// Encrypts/decrypts connection settings with a keychain-backed master key.
pub struct SettingCipher {
    backend: Backend,
}

enum Backend {
    #[cfg(not(test))]
    Keychain(Vault),
    #[cfg(test)]
    Test(encryptman::MasterKey),
}

impl SettingCipher {
    pub fn new() -> Result<Self, String> {
        Self::with_service(KEYCHAIN_SERVICE)
    }

    fn with_service(service: &str) -> Result<Self, String> {
        #[cfg(test)]
        {
            // Deterministic per-service key for unit tests.
            let mut key = [0u8; 32];
            for (i, byte) in service.as_bytes().iter().enumerate() {
                key[i % 32] ^= *byte;
            }
            return Ok(Self {
                backend: Backend::Test(encryptman::MasterKey::from_bytes(key)),
            });
        }

        #[cfg(not(test))]
        {
            let vault = Vault::new_with_target(service, KEYCHAIN_TARGET)
                .map_err(|e| format!("ไม่สามารถเข้าถึง OS keychain ได้: {e}"))?;
            Ok(Self {
                backend: Backend::Keychain(vault),
            })
        }
    }

    pub fn encrypt(&self, value: &str) -> Result<String, String> {
        let payload = match &self.backend {
            #[cfg(not(test))]
            Backend::Keychain(vault) => vault
                .encrypt_with_context(ENCRYPTION_CONTEXT, value)
                .map_err(|e| format!("เข้ารหัสข้อมูลไม่สำเร็จ: {e}"))?,
            #[cfg(test)]
            Backend::Test(key) => encryptman::encrypt_with_context(key, ENCRYPTION_CONTEXT, value)
                .map_err(|e| format!("เข้ารหัสข้อมูลไม่สำเร็จ: {e}"))?,
        };
        Ok(format!("{V2_PREFIX}{payload}"))
    }

    pub fn decrypt(&self, value: &str) -> Result<String, String> {
        if let Some(payload) = value.strip_prefix(V2_PREFIX) {
            return match &self.backend {
                #[cfg(not(test))]
                Backend::Keychain(vault) => vault
                    .decrypt_with_context(ENCRYPTION_CONTEXT, payload)
                    .map_err(|e| format!("ถอดรหัสข้อมูลไม่สำเร็จ: {e}")),
                #[cfg(test)]
                Backend::Test(key) => {
                    encryptman::decrypt_with_context(key, ENCRYPTION_CONTEXT, payload)
                        .map_err(|e| format!("ถอดรหัสข้อมูลไม่สำเร็จ: {e}"))
                }
            };
        }

        // Plaintext from older ClaimTrack versions.
        Ok(value.to_string())
    }

    /// Decrypt with the current key, then fall back to older keychain services.
    /// When a legacy key succeeds, the caller should re-encrypt with the
    /// current key and update SQLite.
    pub fn decrypt_with_legacy(&self, value: &str) -> Result<DecryptedSecret, String> {
        match self.decrypt(value) {
            Ok(plain) => Ok(DecryptedSecret {
                value: plain,
                legacy: false,
            }),
            Err(primary_error) => {
                for service in LEGACY_KEYCHAIN_SERVICES {
                    #[cfg(not(test))]
                    if !keychain_entry_exists(service, KEYCHAIN_TARGET) {
                        continue;
                    }

                    let Ok(legacy_cipher) = Self::with_service(service) else {
                        continue;
                    };
                    if let Ok(plain) = legacy_cipher.decrypt(value) {
                        return Ok(DecryptedSecret {
                            value: plain,
                            legacy: true,
                        });
                    }
                }

                Err(format!(
                    "{primary_error} — กรุณากรอกรหัสผ่านใหม่ในหน้าตั้งค่าการเชื่อมต่อ"
                ))
            }
        }
    }

    pub fn is_encrypted(value: &str) -> bool {
        value.starts_with(V2_PREFIX)
    }
}

#[cfg(not(test))]
fn keychain_entry_exists(service: &str, target: &str) -> bool {
    keyring::Entry::new(service, target)
        .ok()
        .and_then(|entry| entry.get_secret().ok())
        .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cipher() -> SettingCipher {
        SettingCipher::new().unwrap()
    }

    #[test]
    fn v2_roundtrip() {
        let cipher = cipher();
        let encrypted = cipher.encrypt("server-01").unwrap();
        assert!(encrypted.starts_with(V2_PREFIX));
        assert_eq!(cipher.decrypt(&encrypted).unwrap(), "server-01");
    }

    #[test]
    fn v2_uses_a_fresh_nonce() {
        let cipher = cipher();
        let first = cipher.encrypt("same-password").unwrap();
        let second = cipher.encrypt("same-password").unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn plaintext_passthrough_for_backward_compatibility() {
        let cipher = cipher();
        assert_eq!(cipher.decrypt("plain-value").unwrap(), "plain-value");
        assert!(!SettingCipher::is_encrypted("plain-value"));
    }

    #[test]
    fn malformed_v2_fails() {
        let cipher = cipher();
        assert!(cipher.decrypt("enc:v2:not-valid-base64").is_err());
    }

    #[test]
    fn decrypts_with_legacy_service_and_reports_it() {
        let legacy = SettingCipher::with_service("com.claimtrack.app").unwrap();
        let encrypted = legacy.encrypt("legacy-secret").unwrap();

        let current = cipher();
        let decoded = current.decrypt_with_legacy(&encrypted).unwrap();
        assert_eq!(decoded.value, "legacy-secret");
        assert!(decoded.legacy);
    }
}
