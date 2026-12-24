//! Ed25519 public key trusted by the update verifier.
//!
//! Replace this value with your own key pair from `cargo run -- update-tool keygen`.
//! It can also be overridden at build time with the `TM_UPDATE_PUBLIC_KEY`
//! environment variable. The private key must never be committed or embedded.
pub const DEFAULT_TRUSTED_PUBLIC_KEY: &str =
    "24103f0dee16bc4aa03bd629f69e9ba4254015f143dcefd4d96d8b4b363aeb2a";

pub fn trusted_public_key() -> &'static str {
    match option_env!("TM_UPDATE_PUBLIC_KEY") {
        Some(value) if !value.trim().is_empty() => value,
        _ => DEFAULT_TRUSTED_PUBLIC_KEY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trusted_key_is_hex_encoded_ed25519_public_key() {
        let key = trusted_public_key();
        assert_eq!(key.trim().len(), 64, "expected 32 raw bytes as hex");
        assert!(hex::decode(key.trim()).is_ok());
    }
}
