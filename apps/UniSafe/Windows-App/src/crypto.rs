//! The cryptography, all from the audited RustCrypto crates:
//!
//! - Argon2id turns a password into a 32-byte key (slow and memory-hard on
//!   purpose, so guessing passwords is expensive).
//! - XChaCha20-Poly1305 encrypts and authenticates everything (random 24-byte
//!   nonces, so a fresh nonce for every write is safe).
//! - HKDF-SHA256 derives each safe's data key from its master key and the
//!   safe's own random salt (destroying the salt destroys the data).

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use rand::rngs::OsRng;
use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha20Rng;
use sha2::Sha256;
use zeroize::{Zeroize, ZeroizeOnDrop};

pub const NONCE: usize = 24;
pub const TAG: usize = 16;

/// A 32-byte secret that is wiped from memory when dropped.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Key(pub [u8; 32]);

impl Key {
    pub fn random() -> Self {
        let mut k = [0u8; 32];
        OsRng.fill_bytes(&mut k);
        Key(k)
    }
}

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(…)")
    }
}

/// Argon2id cost. `STRONG` is what real safes use: about 1 GiB of memory and
/// a couple of seconds per password check on a normal PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KdfCost {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

impl KdfCost {
    pub const STRONG: KdfCost = KdfCost { memory_kib: 1024 * 1024, passes: 4, lanes: 4 };
    /// Only for tests: fast, and far too weak for real use.
    #[cfg(test)]
    pub const TEST: KdfCost = KdfCost { memory_kib: 64, passes: 1, lanes: 1 };
}

/// Derives the key that opens a password's key slot.
pub fn password_key(password: &str, salt: &[u8; 32], cost: KdfCost) -> Key {
    let params = Params::new(cost.memory_kib, cost.passes, cost.lanes, Some(32)).expect("valid Argon2 parameters");
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = [0u8; 32];
    argon.hash_password_into(password.as_bytes(), salt, &mut out).expect("Argon2 never fails with valid parameters");
    Key(out)
}

/// The key that encrypts a safe's blocks.
pub fn data_key(master: &Key, area_salt: &[u8; 32]) -> Key {
    let hk = Hkdf::<Sha256>::new(Some(area_salt), &master.0);
    let mut out = [0u8; 32];
    hk.expand(b"UniSafe data key v1", &mut out).expect("32 bytes is a valid HKDF length");
    Key(out)
}

/// Encrypts `plain` into `out` as nonce || ciphertext || tag (`out` must be
/// `plain.len() + NONCE + TAG` long). `aad` is authenticated, not stored.
pub fn seal_into(key: &Key, aad: &[u8], plain: &[u8], out: &mut [u8]) {
    assert_eq!(out.len(), plain.len() + NONCE + TAG);
    let mut nonce = [0u8; NONCE];
    OsRng.fill_bytes(&mut nonce);
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    let ct = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad })
        .expect("encryption never fails for these sizes");
    out[..NONCE].copy_from_slice(&nonce);
    out[NONCE..].copy_from_slice(&ct);
}

/// Decrypts what `seal_into` wrote; `None` if the key is wrong or anything
/// was changed.
pub fn open(key: &Key, aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    if sealed.len() < NONCE + TAG {
        return None;
    }
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    cipher.decrypt(XNonce::from_slice(&sealed[..NONCE]), Payload { msg: &sealed[NONCE..], aad }).ok()
}

/// A fast random stream (ChaCha20, seeded from the OS) for filling space.
pub fn filler() -> ChaCha20Rng {
    ChaCha20Rng::from_rng(OsRng).expect("the OS random source works")
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    OsRng.fill_bytes(&mut b);
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_data_opens_only_with_the_right_key_and_aad() {
        let k = Key::random();
        let mut out = vec![0u8; 5 + NONCE + TAG];
        seal_into(&k, b"aad", b"hello", &mut out);
        assert_eq!(open(&k, b"aad", &out).as_deref(), Some(&b"hello"[..]));
        assert!(open(&k, b"other", &out).is_none());
        assert!(open(&Key::random(), b"aad", &out).is_none());
        out[30] ^= 1;
        assert!(open(&k, b"aad", &out).is_none());
    }

    #[test]
    fn password_keys_depend_on_password_and_salt() {
        let s1 = [1u8; 32];
        let s2 = [2u8; 32];
        let a = password_key("pass", &s1, KdfCost::TEST);
        assert_eq!(a.0, password_key("pass", &s1, KdfCost::TEST).0);
        assert_ne!(a.0, password_key("pass2", &s1, KdfCost::TEST).0);
        assert_ne!(a.0, password_key("pass", &s2, KdfCost::TEST).0);
    }
}

/// How long one real password check takes here. Run with:
/// cargo test --release strong_cost -- --ignored --nocapture
#[cfg(test)]
#[test]
#[ignore]
fn strong_cost_takes_a_couple_of_seconds() {
    let t = std::time::Instant::now();
    let _ = password_key("timing", &[0u8; 32], KdfCost::STRONG);
    println!("one STRONG password check: {:.2} s", t.elapsed().as_secs_f32());
}
