//! Web Push: the message encryption of RFC 8291 (`aes128gcm`, RFC 8188) and the sender's VAPID
//! signature of RFC 8292. Decryption and the VAPID check are here too, for the fake relay.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::{PublicKey, SecretKey};
use ring::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::digest;
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::json;

/// The one record of a message is at most this long, which a payload of 2800 bytes fits.
const RECORD_SIZE: u32 = 4096;
const PUBLIC_KEY_LEN: usize = 65;
const AUTH_LEN: usize = 16;
const SALT_LEN: usize = 16;
const TAG_LEN: usize = 16;
const HEADER_LEN: usize = SALT_LEN + 4 + 1 + PUBLIC_KEY_LEN;
/// The delimiter after the plaintext of the last record (RFC 8188).
const LAST_RECORD: u8 = 2;
/// How long a VAPID token holds: RFC 8292 allows 24 hours, the relay takes at most 12.
pub const VAPID_HOURS: u64 = 12;
/// The characters of a topic: RFC 8030 allows 32, a session id is longer.
const TOPIC_LEN: usize = 22;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushError {
    /// The phone's public key is no P-256 point, or its auth secret is not 16 bytes.
    BadKeys,
    /// The plaintext does not fit one record.
    TooLong,
    /// A message that does not decrypt with these keys.
    NotForUs,
}

pub fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Base64url, with or without padding.
pub fn unb64(text: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(text.trim_end_matches('=')).ok()
}

/// The keys a phone gives: its P-256 public key, uncompressed, and its 16-byte auth secret.
pub fn check_keys(p256dh: &[u8], auth: &[u8]) -> Result<(), PushError> {
    if p256dh.len() != PUBLIC_KEY_LEN || auth.len() != AUTH_LEN {
        return Err(PushError::BadKeys);
    }
    PublicKey::from_sec1_bytes(p256dh).map_err(|_| PushError::BadKeys)?;
    Ok(())
}

/// A new P-256 private key from the system's random source.
pub fn new_secret() -> SecretKey {
    let random = SystemRandom::new();
    loop {
        let mut bytes = [0u8; 32];
        random.fill(&mut bytes).expect("the system's random source");
        if let Ok(secret) = SecretKey::from_slice(&bytes) {
            return secret;
        }
    }
}

pub fn public_bytes(secret: &SecretKey) -> Vec<u8> {
    secret
        .public_key()
        .to_encoded_point(false)
        .as_bytes()
        .to_vec()
}

fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let key = hmac::Key::new(hmac::HMAC_SHA256, key);
    let mut context = hmac::Context::with_key(&key);
    for part in parts {
        context.update(part);
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(context.sign().as_ref());
    out
}

/// The content key and the nonce of a message (RFC 8291 section 3.4, RFC 8188 section 2.2).
fn derive(
    ecdh_secret: &[u8],
    auth: &[u8],
    ua_public: &[u8],
    as_public: &[u8],
    salt: &[u8],
) -> ([u8; 16], [u8; 12]) {
    let prk_key = hmac_sha256(auth, &[ecdh_secret]);
    let ikm = hmac_sha256(&prk_key, &[b"WebPush: info\0", ua_public, as_public, &[1]]);
    let prk = hmac_sha256(salt, &[&ikm]);
    let cek = hmac_sha256(&prk, &[b"Content-Encoding: aes128gcm\0", &[1]]);
    let nonce = hmac_sha256(&prk, &[b"Content-Encoding: nonce\0", &[1]]);
    let mut key = [0u8; 16];
    key.copy_from_slice(&cek[..16]);
    let mut iv = [0u8; 12];
    iv.copy_from_slice(&nonce[..12]);
    (key, iv)
}

fn agree(secret: &SecretKey, public: &[u8]) -> Result<[u8; 32], PushError> {
    let public = PublicKey::from_sec1_bytes(public).map_err(|_| PushError::BadKeys)?;
    let shared = p256::ecdh::diffie_hellman(secret.to_nonzero_scalar(), public.as_affine());
    let mut out = [0u8; 32];
    out.copy_from_slice(shared.raw_secret_bytes());
    Ok(out)
}

/// Encrypts a message to a phone's keys with a new key pair and salt of its own.
pub fn encrypt(plaintext: &[u8], ua_public: &[u8], auth: &[u8]) -> Result<Vec<u8>, PushError> {
    let mut salt = [0u8; SALT_LEN];
    SystemRandom::new()
        .fill(&mut salt)
        .expect("the system's random source");
    encrypt_with(plaintext, ua_public, auth, &new_secret(), &salt)
}

fn encrypt_with(
    plaintext: &[u8],
    ua_public: &[u8],
    auth: &[u8],
    as_secret: &SecretKey,
    salt: &[u8; SALT_LEN],
) -> Result<Vec<u8>, PushError> {
    check_keys(ua_public, auth)?;
    if HEADER_LEN + plaintext.len() + 1 + TAG_LEN > RECORD_SIZE as usize {
        return Err(PushError::TooLong);
    }
    let as_public = public_bytes(as_secret);
    let ecdh = agree(as_secret, ua_public)?;
    let (key, iv) = derive(&ecdh, auth, ua_public, &as_public, salt);
    let mut record = plaintext.to_vec();
    record.push(LAST_RECORD);
    let key = LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &key).expect("a 16-byte key"));
    // Each message has a salt of its own, so a nonce is never used twice with one key.
    let nonce = Nonce::assume_unique_for_key(iv);
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut record)
        .map_err(|_| PushError::TooLong)?;
    let mut body = Vec::with_capacity(HEADER_LEN + record.len());
    body.extend_from_slice(salt);
    body.extend_from_slice(&RECORD_SIZE.to_be_bytes());
    body.push(PUBLIC_KEY_LEN as u8);
    body.extend_from_slice(&as_public);
    body.extend_from_slice(&record);
    Ok(body)
}

/// Decrypts a message of one record with the receiver's keys.
pub fn decrypt(body: &[u8], ua_secret: &SecretKey, auth: &[u8]) -> Result<Vec<u8>, PushError> {
    let not_ours = |_| PushError::NotForUs;
    if body.len() < SALT_LEN + 5 {
        return Err(PushError::NotForUs);
    }
    let (salt, rest) = body.split_at(SALT_LEN);
    let id_len = rest[4] as usize;
    let rest = &rest[5..];
    if rest.len() < id_len + TAG_LEN {
        return Err(PushError::NotForUs);
    }
    let (as_public, sealed) = rest.split_at(id_len);
    let ua_public = public_bytes(ua_secret);
    let ecdh = agree(ua_secret, as_public).map_err(not_ours)?;
    let (key, iv) = derive(&ecdh, auth, &ua_public, as_public, salt);
    let key = LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &key).expect("a 16-byte key"));
    let mut record = sealed.to_vec();
    let opened = key
        .open_in_place(Nonce::assume_unique_for_key(iv), Aad::empty(), &mut record)
        .map_err(|_| PushError::NotForUs)?;
    let end = opened.iter().rposition(|byte| *byte != 0);
    match end {
        Some(at) if opened[at] == LAST_RECORD => Ok(opened[..at].to_vec()),
        _ => Err(PushError::NotForUs),
    }
}

/// The topic of a conversation's messages: a relay makes it the collapse key.
pub fn topic(conversation: &str) -> String {
    let hash = digest::digest(&digest::SHA256, conversation.as_bytes());
    b64(hash.as_ref())[..TOPIC_LEN].to_string()
}

/// The daemon's VAPID key pair.
pub struct Vapid {
    key: SigningKey,
}

impl Vapid {
    pub fn new() -> Self {
        Self::from_secret(&new_secret())
    }

    fn from_secret(secret: &SecretKey) -> Self {
        Self {
            key: SigningKey::from(secret),
        }
    }

    /// The private key as it is kept, or `None` when the bytes are no key.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        SecretKey::from_slice(bytes)
            .ok()
            .map(|s| Self::from_secret(&s))
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        self.key.to_bytes().to_vec()
    }

    /// The public key, uncompressed and in base64url: the `k` of the header.
    pub fn public_key(&self) -> String {
        b64(self.key.verifying_key().to_encoded_point(false).as_bytes())
    }

    /// The `Authorization` header for an endpoint at `audience` (its origin). `now_s`: epoch
    /// seconds.
    pub fn header(&self, audience: &str, now_s: u64, subject: Option<&str>) -> String {
        let head = b64(json!({"typ": "JWT", "alg": "ES256"}).to_string().as_bytes());
        let mut claims = json!({"aud": audience, "exp": now_s + VAPID_HOURS * 3600});
        if let Some(subject) = subject {
            claims["sub"] = subject.into();
        }
        let signed = format!("{head}.{}", b64(claims.to_string().as_bytes()));
        let signature: Signature = self.key.sign(signed.as_bytes());
        let token = format!("{signed}.{}", b64(&signature.to_bytes()));
        format!("vapid t={token}, k={}", self.public_key())
    }
}

impl Default for Vapid {
    fn default() -> Self {
        Self::new()
    }
}

/// What the relay checks of a VAPID header: well formed, signed by `k`, `aud` = `origin` and
/// `exp` in the future, at most 24 hours ahead.
pub fn check_vapid(header: &str, origin: &str, now_s: u64) -> bool {
    let Some(rest) = header.strip_prefix("vapid ") else {
        return false;
    };
    let mut token = None;
    let mut key = None;
    for part in rest.split(',').map(str::trim) {
        if let Some(value) = part.strip_prefix("t=") {
            token = Some(value);
        } else if let Some(value) = part.strip_prefix("k=") {
            key = Some(value);
        }
    }
    let (Some(token), Some(key)) = (token, key) else {
        return false;
    };
    let Some(key) = unb64(key).and_then(|k| VerifyingKey::from_sec1_bytes(&k).ok()) else {
        return false;
    };
    let Some((signed, signature)) = token.rsplit_once('.') else {
        return false;
    };
    let signature = unb64(signature).and_then(|s| Signature::from_slice(&s).ok());
    let Some(signature) = signature else {
        return false;
    };
    if key.verify(signed.as_bytes(), &signature).is_err() {
        return false;
    }
    let claims = signed.split_once('.').and_then(|(_, c)| unb64(c));
    let claims: Option<serde_json::Value> = claims.and_then(|c| serde_json::from_slice(&c).ok());
    let Some(claims) = claims else {
        return false;
    };
    let exp = claims["exp"].as_u64().unwrap_or_default();
    claims["aud"] == origin && exp > now_s && exp <= now_s + 24 * 3600
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 8291, Appendix A: inputs, and the header and ciphertext they give.
    const PLAINTEXT: &str = "V2hlbiBJIGdyb3cgdXAsIEkgd2FudCB0byBiZSBhIHdhdGVybWVsb24";
    const AS_PUBLIC: &str =
        "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8";
    const AS_PRIVATE: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw";
    const UA_PUBLIC: &str =
        "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
    const UA_PRIVATE: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
    const SALT: &str = "DGv6ra1nlYgDCS1FRnbzlw";
    const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
    const HEADER: &str = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8";
    const CIPHERTEXT: &str =
        "8pfeW0KbunFT06SuDKoJH9Ql87S1QUrdirN6GcG7sFz1y1sqLgVi1VhjVkHsUoEsbI_0LpXMuGvnzQ";

    fn bytes(text: &str) -> Vec<u8> {
        unb64(text).expect("base64url")
    }

    #[test]
    fn it_encrypts_the_example_of_rfc_8291_to_the_same_bytes() {
        let as_secret = SecretKey::from_slice(&bytes(AS_PRIVATE)).expect("a key");
        assert_eq!(public_bytes(&as_secret), bytes(AS_PUBLIC));
        let salt: [u8; 16] = bytes(SALT).try_into().expect("16 bytes");
        let body = encrypt_with(
            &bytes(PLAINTEXT),
            &bytes(UA_PUBLIC),
            &bytes(AUTH),
            &as_secret,
            &salt,
        )
        .expect("encrypted");
        assert_eq!(b64(&body[..HEADER_LEN]), HEADER);
        assert_eq!(b64(&body[HEADER_LEN..]), CIPHERTEXT);
    }

    #[test]
    fn the_receiver_of_the_example_reads_it_and_a_new_message_alike() {
        let ua_secret = SecretKey::from_slice(&bytes(UA_PRIVATE)).expect("a key");
        let body = [bytes(HEADER), bytes(CIPHERTEXT)].concat();
        let read = decrypt(&body, &ua_secret, &bytes(AUTH)).expect("decrypted");
        assert_eq!(read, b"When I grow up, I want to be a watermelon");

        let sent = encrypt(b"{\"v\":1}", &bytes(UA_PUBLIC), &bytes(AUTH)).expect("encrypted");
        assert_eq!(
            decrypt(&sent, &ua_secret, &bytes(AUTH)),
            Ok(b"{\"v\":1}".to_vec())
        );
        let other = [0x11; 16];
        assert_eq!(decrypt(&sent, &ua_secret, &other), Err(PushError::NotForUs));
    }

    #[test]
    fn keys_that_are_no_point_or_no_16_bytes_are_refused() {
        assert_eq!(check_keys(&bytes(UA_PUBLIC), &bytes(AUTH)), Ok(()));
        assert_eq!(
            check_keys(&bytes(UA_PUBLIC), &[1; 8]),
            Err(PushError::BadKeys)
        );
        let mut off_curve = bytes(UA_PUBLIC);
        off_curve[40] ^= 1;
        assert_eq!(
            check_keys(&off_curve, &bytes(AUTH)),
            Err(PushError::BadKeys)
        );
        let too_long = vec![b'a'; 4096];
        let refused = encrypt(&too_long, &bytes(UA_PUBLIC), &bytes(AUTH));
        assert_eq!(refused, Err(PushError::TooLong));
    }

    #[test]
    fn a_vapid_header_is_signed_for_its_origin_and_expires_within_12_hours() {
        let vapid = Vapid::new();
        let again = Vapid::from_bytes(&vapid.to_bytes()).expect("a kept key");
        assert_eq!(again.public_key(), vapid.public_key());
        let origin = "https://relay.example";
        let now = 1_800_000_000;
        let header = vapid.header(origin, now, None);
        assert!(check_vapid(&header, origin, now));
        assert!(!check_vapid(&header, "https://other.example", now));
        assert!(!check_vapid(&header, origin, now + VAPID_HOURS * 3600));
        let token = header.split("t=").nth(1).and_then(|t| t.split(',').next());
        let claims = token.and_then(|t| t.split('.').nth(1)).map(bytes);
        let claims: serde_json::Value = serde_json::from_slice(&claims.expect("claims")).unwrap();
        assert_eq!(claims, json!({"aud": origin, "exp": now + 12 * 3600}));
        let forged = header.replace(&vapid.public_key(), &Vapid::new().public_key());
        assert!(!check_vapid(&forged, origin, now));
    }

    #[test]
    fn a_topic_is_22_characters_of_the_hash_of_the_conversation() {
        let id = format!("local-{}", "a".repeat(64));
        let topic = topic(&id);
        assert_eq!(topic.len(), 22);
        assert_eq!(topic, super::topic(&id));
        assert_ne!(topic, super::topic("local-b"));
        assert!(
            topic
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
    }
}
