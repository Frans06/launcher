//! Session tokens: `base64url(claims JSON).base64url(HMAC-SHA256 of the first part)`.
//! A token is valid until it expires; the caller also refuses it once the account is gone
//! or its password changed after `issued_at_ms`.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

/// How long a session lasts.
pub const SESSION_LIFETIME_MS: i64 = 90 * 24 * 60 * 60 * 1000;

/// What a valid token says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    /// Account id.
    #[serde(rename = "sub")]
    pub account_id: String,
    #[serde(rename = "iat")]
    pub issued_at_ms: i64,
    #[serde(rename = "exp")]
    pub expires_at_ms: i64,
}

/// A token for `account_id`, issued at `now_ms` and expiring [`SESSION_LIFETIME_MS`] later.
pub fn issue(key: &[u8], account_id: &str, now_ms: i64) -> (String, Claims) {
    let claims = Claims {
        account_id: account_id.to_owned(),
        issued_at_ms: now_ms,
        expires_at_ms: now_ms + SESSION_LIFETIME_MS,
    };
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).expect("claims serialize"));
    let signature = URL_SAFE_NO_PAD.encode(mac(key, &payload).finalize().into_bytes());
    (format!("{payload}.{signature}"), claims)
}

/// The claims of `token` if `key` signed it and it has not expired at `now_ms`.
pub fn verify(key: &[u8], token: &str, now_ms: i64) -> Option<Claims> {
    let (payload, signature) = token.split_once('.')?;
    let signature = URL_SAFE_NO_PAD.decode(signature).ok()?;
    mac(key, payload).verify_slice(&signature).ok()?;
    let claims: Claims = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
    (now_ms < claims.expires_at_ms).then_some(claims)
}

fn mac(key: &[u8], payload: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(payload.as_bytes());
    mac
}
