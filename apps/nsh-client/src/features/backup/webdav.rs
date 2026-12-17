//! The little of WebDAV backups need: put a file in the
//! user's folder (creating the folder once), list the backups there, get
//! one. Basic authentication; redirects are not followed with credentials.

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use std::{io::Read, time::Duration};

use nsh_core::prelude::blocking;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::infrastructure::backup::format::EXTENSION;

/// Where backups go: a folder URL and the account. The password is kept
/// apart, under its own storage entry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub url: String,
    pub username: String,
    #[serde(skip)]
    pub password: String,
}

/// Why the server gave nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DavError {
    /// The request did not complete.
    Network,
    Storage,
    /// 401 / 403: the account or password is wrong.
    Unauthorized,
    /// Any other unexpected status.
    Status(u16),
}

impl Folder {
    /// The folder's URL with one trailing slash; `None` unless https (or
    /// http to this machine, for testing).
    pub fn base(&self) -> Option<String> {
        let mut url = Url::parse(self.url.trim()).ok()?;
        let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
        if !(url.scheme() == "https" || (url.scheme() == "http" && local))
            || url.host_str().is_none()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return None;
        }
        url.set_path(&format!("{}/", url.path().trim_end_matches('/')));
        Some(url.to_string())
    }

    /// Whether it can be used.
    pub fn is_complete(&self) -> bool {
        self.base().is_some() && !self.username.trim().is_empty() && !self.password.is_empty()
    }

    fn auth(&self) -> String {
        let pair = format!("{}:{}", self.username.trim(), self.password);
        format!("Basic {}", B64.encode(pair))
    }

    pub fn connect(self) -> Result<Client, DavError> {
        let base = self.base().ok_or(DavError::Status(0))?;
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .allow_non_standard_methods(true)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(300)))
            .build()
            .into();
        Ok(Client {
            agent,
            base,
            auth: self.auth(),
        })
    }

    pub async fn list(self) -> Result<Vec<SnapshotFile>, DavError> {
        blocking(move || self.connect()?.listing().and_then(|xml| snapshots(&xml)))
            .await
            .map_err(|_| DavError::Network)?
    }
}

/// One blocking worker owns a connection pool for the whole operation.
/// Only listings and individual media objects need bounded Vec buffers;
/// snapshots travel directly between the socket and the stream codec.
pub struct Client {
    agent: ureq::Agent,
    base: String,
    auth: String,
}

impl Client {
    fn send(
        &self,
        method: &str,
        name: &str,
        body: impl ureq::AsSendBody,
    ) -> Result<ureq::http::Response<ureq::Body>, DavError> {
        let mut request = ureq::http::Request::builder()
            .method(method)
            .uri(format!("{}{name}", self.base))
            .header("Authorization", &self.auth);
        request = match method {
            "PUT" => request
                .header("Content-Type", "application/octet-stream")
                .header("If-None-Match", "*"),
            "PROPFIND" => request
                .header("Depth", "1")
                .header("Content-Type", "application/xml"),
            _ => request,
        };
        let request = request.body(body).map_err(|_| DavError::Status(0))?;
        let response = self.agent.run(request).map_err(|_| DavError::Network)?;
        match response.status().as_u16() {
            401 | 403 => Err(DavError::Unauthorized),
            _ => Ok(response),
        }
    }

    fn listing(&self) -> Result<String, DavError> {
        let request = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:"><d:prop><d:getcontentlength/></d:prop></d:propfind>"#;
        let response = self.send("PROPFIND", "", request)?;
        match response.status().as_u16() {
            207 | 200 => String::from_utf8(bounded(response.into_body(), 32 * 1024 * 1024)?)
                .map_err(|_| DavError::Status(0)),
            404 => Ok(String::new()),
            status => Err(DavError::Status(status)),
        }
    }

    pub fn objects(&self) -> Result<std::collections::HashSet<String>, DavError> {
        let mut ids = std::collections::HashSet::new();
        visit_files(&self.listing()?, |name, _| {
            if let Some(id) = name.strip_suffix(".nwimg") {
                ids.insert(id.to_owned());
            }
        })?;
        Ok(ids)
    }

    fn put<B: ureq::AsSendBody>(
        &self,
        name: &str,
        body: impl Fn() -> Result<B, DavError>,
    ) -> Result<(), DavError> {
        let send = || self.send("PUT", name, body()?).map(|r| r.status().as_u16());
        let mut status = send()?;
        if matches!(status, 404 | 409) {
            let made = self.send("MKCOL", "", ())?.status().as_u16();
            if !matches!(made, 200..=299 | 405) {
                return Err(DavError::Status(made));
            }
            status = send()?;
        }
        if !(200..300).contains(&status) {
            return Err(DavError::Status(status));
        }
        Ok(())
    }

    pub fn publish(&self, name: &str, path: &std::path::Path) -> Result<(), DavError> {
        if !safe_name(name) {
            return Err(DavError::Status(0));
        }
        self.put(name, || {
            std::fs::File::open(path).map_err(|_| DavError::Storage)
        })
    }

    pub fn upload(&self, id: &str, bytes: &[u8]) -> Result<(), DavError> {
        match self.put(&format!("{id}.nwimg"), || Ok(bytes)) {
            // Concurrent upload: the caller authenticates the object either way.
            Err(DavError::Status(412)) => Ok(()),
            result => result,
        }
    }

    fn get(&self, name: &str) -> Result<ureq::Body, DavError> {
        let response = self.send("GET", name, ())?;
        match response.status().as_u16() {
            200 => Ok(response.into_body()),
            status => Err(DavError::Status(status)),
        }
    }

    pub fn snapshot(&self, name: &str) -> Result<impl Read + use<>, DavError> {
        if !safe_name(name) {
            return Err(DavError::Status(0));
        }
        Ok(self.get(name)?.into_reader())
    }

    pub fn image(&self, id: &str) -> Result<Vec<u8>, DavError> {
        bounded(
            self.get(&format!("{id}.nwimg"))?,
            crate::infrastructure::photos::MAX_PHOTO_BYTES as u64 + 40,
        )
    }
}

fn bounded(body: ureq::Body, limit: u64) -> Result<Vec<u8>, DavError> {
    let mut bytes = Vec::new();
    body.into_reader()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| DavError::Network)?;
    if bytes.len() as u64 > limit {
        return Err(DavError::Status(413));
    }
    Ok(bytes)
}
fn safe_name(name: &str) -> bool {
    name.starts_with("naviwealth-")
        && name.ends_with(&format!(".{EXTENSION}"))
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-.".contains(c))
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotFile {
    pub name: String,
    pub bytes: Option<u64>,
}

// Each WebDAV response owns its own length. A server can omit that property.
fn visit_files(xml: &str, mut visit: impl FnMut(&str, Option<u64>)) -> Result<(), DavError> {
    if xml.is_empty() {
        return Ok(());
    }
    let doc = roxmltree::Document::parse(xml).map_err(|_| DavError::Status(0))?;
    for response in doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("response"))
    {
        let Some(href) = response
            .children()
            .find(|n| n.has_tag_name("href"))
            .and_then(|n| n.text())
        else {
            continue;
        };
        let name = href.trim().rsplit('/').next().unwrap_or_default();

        let bytes = response
            .descendants()
            .filter(|n| n.has_tag_name("getcontentlength"))
            .find_map(|n| n.text()?.trim().parse().ok());
        visit(name, bytes);
    }
    Ok(())
}

fn snapshots(xml: &str) -> Result<Vec<SnapshotFile>, DavError> {
    let mut files = std::collections::BTreeMap::new();
    visit_files(xml, |name, bytes| {
        if safe_name(name) {
            files.insert(name.to_owned(), bytes);
        }
    })?;
    Ok(files
        .into_iter()
        .rev()
        .map(|(name, bytes)| SnapshotFile { name, bytes })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listings_give_only_backup_names_newest_first() {
        let xml = r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:">
            <d:response><d:href>/dav/NaviWealth/</d:href></d:response>
            <d:response><d:href>/dav/NaviWealth/naviwealth-2026-11-12.nwbk</d:href></d:response>
            <D:response xmlns:D="DAV:"><D:href>https://dav.example.com/dav/NaviWealth/naviwealth-2026-11-13.nwbk</D:href><D:propstat><D:prop><D:getcontentlength>123</D:getcontentlength></D:prop></D:propstat></D:response>
            <d:response><d:href>/dav/NaviWealth/notes.txt</d:href></d:response>
            <d:response><d:href>/dav/NaviWealth/naviwealth-..%2Fx.nwbk</d:href></d:response>
        </d:multistatus>"#;
        assert_eq!(snapshots(xml).unwrap()[0].bytes, Some(123));
        assert_eq!(
            snapshots(xml)
                .unwrap()
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            ["naviwealth-2026-11-13.nwbk", "naviwealth-2026-11-12.nwbk"]
        );
    }

    #[test]
    fn a_folder_needs_https_an_account_and_a_password() {
        let mut folder = Folder {
            url: "https://dav.jianguoyun.com/dav/NaviWealth//".into(),
            username: "me@example.com".into(),
            password: "app-password".into(),
        };
        assert_eq!(
            folder.base().as_deref(),
            Some("https://dav.jianguoyun.com/dav/NaviWealth/")
        );
        assert!(folder.is_complete());
        assert_eq!(
            folder.auth(),
            format!("Basic {}", B64.encode("me@example.com:app-password"))
        );
        folder.url = "http://dav.example.com/x".into();
        assert_eq!(folder.base(), None);
        folder.url = "http://127.0.0.1:8080/dav".into();
        assert!(folder.base().is_some());
        for invalid in [
            "http://127.0.0.1.evil.test/dav",
            "http://localhost.evil.test/dav",
            "https://user:password@example.com/dav",
            "https://example.com/dav?token=secret",
            "https://example.com/dav#part",
        ] {
            folder.url = invalid.into();
            assert!(folder.base().is_none(), "{invalid}");
        }
        folder.url = "https://example.com/dav".into();
        folder.password.clear();
        assert!(!folder.is_complete());
    }
}
