//! The code that links two devices. It is short enough to type, works once and for ten minutes.
//! Both sides make the same key from it, so nobody without the code can find or join them.

use iroh::SecretKey;

/// Without letters that look like others.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// `K7QF-3MXD`: 40 bits by chance.
pub fn new() -> String {
    let b = SecretKey::generate().to_bytes();
    let c: String = b[..8].iter().map(|b| LETTERS[(b & 31) as usize] as char).collect();
    format!("{}-{}", &c[..4], &c[4..])
}

/// What somebody typed, however they typed it.
pub fn read(t: &str) -> Option<String> {
    let t = t.trim();
    let t = t.rsplit(['/', '=']).next().unwrap_or(t);
    let c: String = t.chars().filter(|c| c.is_alphanumeric()).map(|c| match c.to_ascii_uppercase() { 'O' => '0', 'I' | 'L' => '1', 'U' => 'V', c => c }).collect();
    (c.len() == 8 && c.bytes().all(|b| LETTERS.contains(&b))).then(|| format!("{}-{}", &c[..4], &c[4..]))
}

/// The key to meet at, and the secret to prove that one has the code. Slow on purpose: about a tenth of a second.
pub fn keys(code: &str) -> (SecretKey, [u8; 32]) {
    let mut out = [0u8; 64];
    let p = argon2::Params::new(64 * 1024, 2, 1, Some(64)).expect("right numbers");
    argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, p).hash_password_into(code.as_bytes(), b"gyre link 1", &mut out).expect("right numbers");
    let (a, b) = out.split_at(32);
    (SecretKey::from_bytes(a.try_into().expect("32")), b.try_into().expect("32"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_can_be_typed_in_many_ways() {
        let c = new();
        assert_eq!((c.len(), read(&c)), (9, Some(c.clone())));
        assert_eq!(read(&format!(" gyre://link/{} ", c.to_lowercase().replace('-', " "))), Some(c.clone()));
        assert_eq!((read("oil0-1234"), read("K7QF"), read("K7QF-3MX!"), read("")), (Some("0110-1234".into()), None, None, None));
        let t = std::time::Instant::now();
        let (a, b) = (keys(&c), keys(&c));
        assert!(a.0.to_bytes() == b.0.to_bytes() && a.1 == b.1 && a.0.to_bytes() != a.1);
        println!("{:?} for one", t.elapsed() / 2);
        assert_ne!(new(), new());
    }
}
