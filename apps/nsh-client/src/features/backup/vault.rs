//! WebDAV stores immutable encrypted images. Only the authenticated snapshot
//! maps record names to opaque object IDs. No password or plaintext digest
//! leaves the device. A fresh scope separates destinations and key changes.
use super::{webdav::Client, workflow::Failure};
use crate::infrastructure::backup::format;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use chacha20poly1305::{
    XChaCha20Poly1305, XNonce,
    aead::{Aead, KeyInit, Payload},
};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

pub(crate) struct Vault {
    pub client: Client,
    ids: Hmac<Sha256>,
    cipher: XChaCha20Poly1305,
}

impl Vault {
    pub fn new(client: Client, passphrase: &str, salt: [u8; 16]) -> Result<Self, Failure> {
        let master = format::derive(passphrase, &salt)?;
        let expand = |purpose: &[u8]| {
            let mut h = Hmac::<Sha256>::new_from_slice(&master).expect("32 byte key");
            h.update(purpose);
            h.finalize().into_bytes()
        };
        Ok(Self {
            client,
            ids: Hmac::new_from_slice(&expand(b"NaviWealth media identifiers"))
                .expect("32 byte key"),
            cipher: XChaCha20Poly1305::new(&expand(b"NaviWealth media encryption")),
        })
    }

    pub fn id(&self, data: &[u8]) -> String {
        self.object_id(&Sha256::digest(data))
    }

    pub fn object_id(&self, digest: &[u8]) -> String {
        let mut h = self.ids.clone();
        h.update(digest);
        B64.encode(h.finalize().into_bytes())
    }

    pub fn fetch(&self, id: &str) -> Result<Vec<u8>, Failure> {
        if !valid_id(id) {
            return Err(Failure::NotABackup);
        }
        let bytes = self.client.image(id)?;
        let (nonce, body) = bytes.split_at_checked(24).ok_or(Failure::NotABackup)?;
        let data = self
            .cipher
            .decrypt(
                &XNonce::try_from(nonce).map_err(|_| Failure::NotABackup)?,
                Payload {
                    msg: body,
                    aad: id.as_bytes(),
                },
            )
            .map_err(|_| Failure::NotABackup)?;
        if data.is_empty() || self.id(&data) != id {
            return Err(Failure::NotABackup);
        }
        Ok(data)
    }

    pub fn store(&mut self, id: &str, data: &[u8]) -> Result<(), Failure> {
        let mut nonce = [0; 24];
        getrandom::fill(&mut nonce).map_err(|_| Failure::Storage)?;
        let encrypted = self
            .cipher
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: data,
                    aad: id.as_bytes(),
                },
            )
            .map_err(|_| Failure::Storage)?;
        let mut body = nonce.to_vec();
        body.extend(encrypted);
        self.client.upload(id, &body)?;
        if self.fetch(id)? != data {
            return Err(Failure::NotABackup);
        }
        Ok(())
    }
}

fn valid_id(id: &str) -> bool {
    id.len() == 43
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
