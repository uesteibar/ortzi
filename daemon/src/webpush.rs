//! Web Push: the message encryption of RFC 8291 (`aes128gcm`, RFC 8188) lives in `ortzi-core` so
//! the daemon and the phone share one implementation; this module adds the daemon's RFC 8292 VAPID
//! signature and topic hash.

use p256::SecretKey;
use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use ring::digest;
use serde_json::json;

pub use ortzi_core::webpush::{
    PushError, b64, check_keys, decrypt, encrypt, new_secret, public_bytes, unb64,
};

/// How long a VAPID token holds: RFC 8292 allows 24 hours, the relay takes at most 12.
pub const VAPID_HOURS: u64 = 12;
/// The characters of a topic: RFC 8030 allows 32, a session id is longer.
const TOPIC_LEN: usize = 22;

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

    fn bytes(text: &str) -> Vec<u8> {
        unb64(text).expect("base64url")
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
