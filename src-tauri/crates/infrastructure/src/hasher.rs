//! Adaptador de hashing SHA-256.

use sha2::{Digest, Sha256};
use sqx_application::ports::HasherPort;

pub struct Sha256Hasher;

impl HasherPort for Sha256Hasher {
    fn sha256_hex(&self, bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        let digest = hasher.finalize();
        digest.iter().map(|b| format!("{b:02x}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vector() {
        let h = Sha256Hasher;
        assert_eq!(
            h.sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
