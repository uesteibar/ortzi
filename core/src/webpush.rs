//! RFC 8291 Web Push (`aes128gcm`, RFC 8188) encryption, decryption, key generation and payload
//! parsing. Shared between `ortzi-daemon` (which encrypts) and the phone shell (which generates
//! keys and decrypts incoming FCM messages).

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::{PublicKey, SecretKey};
use ring::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The one record of a message is at most this long, which a payload of 2800 bytes fits.
const RECORD_SIZE: u32 = 4096;
const PUBLIC_KEY_LEN: usize = 65;
const AUTH_LEN: usize = 16;
const SALT_LEN: usize = 16;
const TAG_LEN: usize = 16;
const HEADER_LEN: usize = SALT_LEN + 4 + 1 + PUBLIC_KEY_LEN;
/// The delimiter after the plaintext of the last record (RFC 8188).
const LAST_RECORD: u8 = 2;
/// The wire payload version (`docs/push.md`, section 4).
const PAYLOAD_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushError {
    /// The phone's public key is no P-256 point, or its auth secret is not 16 bytes.
    BadKeys,
    /// The plaintext does not fit one record.
    TooLong,
    /// A message that does not decrypt with these keys.
    NotForUs,
}

/// Generated Web Push keys for one device, base64url without padding.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct PushKeys {
    /// 32-byte P-256 private scalar, base64url. Kept only in app-private storage.
    pub private_key: String,
    /// 65-byte uncompressed P-256 public key, base64url (`p256dh`).
    pub p256dh: String,
    /// 16-byte random auth secret, base64url (`auth`).
    pub auth: String,
}

/// Never print private key material or auth secret.
impl std::fmt::Debug for PushKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PushKeys")
            .field("p256dh", &self.p256dh)
            .finish_non_exhaustive()
    }
}

/// What a push notification is about (`docs/push.md`, section 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum PushKind {
    Approval,
    Question,
    Sudo,
    Secret,
    Vault,
    Reply,
}

/// A decrypted and validated push payload (`docs/push.md`, section 4).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum PushPayload {
    Show {
        conversation: String,
        profile: String,
        bot: String,
        title: String,
        bot_chat: bool,
        kind: PushKind,
        text: String,
        count: u32,
        alert: bool,
        at: i64,
    },
    Clear {
        conversation: String,
    },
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
    if auth.len() != AUTH_LEN || body.len() < SALT_LEN + 5 {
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

/// Generates a new P-256 key pair and 16-byte auth secret for a phone installation.
#[uniffi::export]
pub fn generate_push_keys() -> PushKeys {
    let secret = new_secret();
    let mut auth = [0u8; AUTH_LEN];
    SystemRandom::new()
        .fill(&mut auth)
        .expect("the system's random source");
    PushKeys {
        private_key: b64(&secret.to_bytes()),
        p256dh: b64(&public_bytes(&secret)),
        auth: b64(&auth),
    }
}

/// Encrypts `plaintext` with RFC 8291 (`aes128gcm`) to the base64url `p256dh` and `auth`,
/// returning base64url ciphertext (the `data.p` format).
#[uniffi::export]
pub fn encrypt_push_bytes(
    plaintext: Vec<u8>,
    p256dh_b64: String,
    auth_b64: String,
) -> Option<String> {
    let p256dh = unb64(&p256dh_b64)?;
    let auth = unb64(&auth_b64)?;
    let body = encrypt(&plaintext, &p256dh, &auth).ok()?;
    Some(b64(&body))
}

/// Decrypts a base64url `data.p` Web Push body with base64url `private_key` and `auth`.
#[uniffi::export]
pub fn decrypt_push_bytes(
    ciphertext_b64: String,
    private_key_b64: String,
    auth_b64: String,
) -> Option<Vec<u8>> {
    let body = unb64(&ciphertext_b64)?;
    let secret_bytes = unb64(&private_key_b64)?;
    let auth = unb64(&auth_b64)?;
    let secret = SecretKey::from_slice(&secret_bytes).ok()?;
    decrypt(&body, &secret, &auth).ok()
}

/// Parses a decrypted JSON push payload (`docs/push.md`, section 4).
/// Returns `None` for any unknown `v`, `type`, or `kind`, or malformed JSON.
pub fn parse_push_payload(bytes: &[u8]) -> Option<PushPayload> {
    #[derive(Deserialize)]
    struct WirePayload {
        v: u32,
        #[serde(rename = "type")]
        kind_type: String,
        conversation: String,
        profile: Option<String>,
        bot: Option<String>,
        title: Option<String>,
        bot_chat: Option<bool>,
        kind: Option<String>,
        text: Option<String>,
        count: Option<u32>,
        alert: Option<bool>,
        at: Option<i64>,
    }

    let wire: WirePayload = serde_json::from_slice(bytes).ok()?;
    if wire.v != PAYLOAD_VERSION || wire.conversation.is_empty() {
        return None;
    }
    match wire.kind_type.as_str() {
        "clear" => Some(PushPayload::Clear {
            conversation: wire.conversation,
        }),
        "show" => {
            let kind = match wire.kind.as_deref()? {
                "approval" => PushKind::Approval,
                "question" => PushKind::Question,
                "sudo" => PushKind::Sudo,
                "secret" => PushKind::Secret,
                "vault" => PushKind::Vault,
                "reply" => PushKind::Reply,
                _ => return None,
            };
            Some(PushPayload::Show {
                conversation: wire.conversation,
                profile: wire.profile?,
                bot: wire.bot?,
                title: wire.title?,
                bot_chat: wire.bot_chat?,
                kind,
                text: wire.text?,
                count: wire.count?,
                alert: wire.alert?,
                at: wire.at?,
            })
        }
        _ => None,
    }
}

/// Decrypts and parses `data.p` from an incoming FCM message.
/// Returns `None` on bad ciphertext/keys or an unknown `v`, `type`, or `kind`.
#[uniffi::export]
pub fn decode_push_payload(
    ciphertext_b64: String,
    private_key_b64: String,
    auth_b64: String,
) -> Option<PushPayload> {
    let plaintext = decrypt_push_bytes(ciphertext_b64, private_key_b64, auth_b64)?;
    parse_push_payload(&plaintext)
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

        // Also through the base64url UniFFI helper.
        let read_b64 = decrypt_push_bytes(b64(&body), UA_PRIVATE.into(), AUTH.into());
        assert_eq!(
            read_b64.as_deref(),
            Some(b"When I grow up, I want to be a watermelon".as_slice())
        );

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
    fn generated_keys_round_trip_and_decode_push_payload() {
        let keys = generate_push_keys();
        assert_eq!(unb64(&keys.private_key).unwrap().len(), 32);
        assert_eq!(unb64(&keys.p256dh).unwrap().len(), 65);
        assert_eq!(unb64(&keys.auth).unwrap().len(), 16);
        assert!(check_keys(&unb64(&keys.p256dh).unwrap(), &unb64(&keys.auth).unwrap()).is_ok());

        let show_json = serde_json::json!({
            "v": 1,
            "type": "show",
            "conversation": "s_123",
            "profile": "alpha",
            "bot": "Alpha",
            "title": "Clean up",
            "bot_chat": false,
            "kind": "approval",
            "text": "rm -rf ./tmp",
            "count": 2,
            "alert": true,
            "at": 1_700_000_000_000_i64,
        })
        .to_string();
        let data_p = encrypt_push_bytes(
            show_json.into_bytes(),
            keys.p256dh.clone(),
            keys.auth.clone(),
        )
        .expect("encrypted");
        assert_eq!(
            decode_push_payload(data_p, keys.private_key.clone(), keys.auth.clone()),
            Some(PushPayload::Show {
                conversation: "s_123".into(),
                profile: "alpha".into(),
                bot: "Alpha".into(),
                title: "Clean up".into(),
                bot_chat: false,
                kind: PushKind::Approval,
                text: "rm -rf ./tmp".into(),
                count: 2,
                alert: true,
                at: 1_700_000_000_000,
            })
        );

        let clear_json = r#"{"v":1,"type":"clear","conversation":"s_123"}"#;
        let data_p = encrypt_push_bytes(
            clear_json.as_bytes().to_vec(),
            keys.p256dh.clone(),
            keys.auth.clone(),
        )
        .expect("encrypted");
        assert_eq!(
            decode_push_payload(data_p, keys.private_key.clone(), keys.auth.clone()),
            Some(PushPayload::Clear {
                conversation: "s_123".into(),
            })
        );

        // Unknown v, type, or kind -> None.
        for bad in [
            r#"{"v":2,"type":"clear","conversation":"s_123"}"#,
            r#"{"v":1,"type":"ping","conversation":"s_123"}"#,
            r#"{"v":1,"type":"show","conversation":"s_123","profile":"a","bot":"A","title":"T","bot_chat":false,"kind":"unknown","text":"x","count":1,"alert":true,"at":1}"#,
        ] {
            let data_p = encrypt_push_bytes(
                bad.as_bytes().to_vec(),
                keys.p256dh.clone(),
                keys.auth.clone(),
            )
            .expect("encrypted");
            assert_eq!(
                decode_push_payload(data_p, keys.private_key.clone(), keys.auth.clone()),
                None
            );
        }
    }
}
