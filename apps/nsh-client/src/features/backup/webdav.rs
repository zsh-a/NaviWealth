//! Depth-one WebDAV listings. Never use a server-provided URL as a request
//! target. Snapshots keep their relative path; image references are path-free.
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use std::collections::{BTreeSet, HashSet};
use std::{io::Read, time::Duration};

use nsh_core::prelude::blocking;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::infrastructure::backup::format::{EXTENSION, created_ms};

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
            directories: BTreeSet::new(),
        })
    }

    pub async fn list(self) -> Result<Vec<RemoteFile>, DavError> {
        blocking(move || self.connect()?.snapshots())
            .await
            .map_err(|_| DavError::Network)?
    }
}

/// One blocking worker owns a connection pool for the whole operation.
/// Only listings and individual media objects need bounded Vec buffers;
/// snapshots travel directly between the socket and the stream codec.
#[derive(Clone)]
pub struct Client {
    agent: ureq::Agent,
    base: String,
    auth: String,
    directories: BTreeSet<String>,
}

impl Client {
    fn send(
        &self,
        method: &str,
        name: &str,
        body: impl ureq::AsSendBody,
    ) -> Result<ureq::http::Response<ureq::Body>, DavError> {
        self.request(method, name, body, None, None)
    }

    fn request(
        &self,
        method: &str,
        name: &str,
        body: impl ureq::AsSendBody,
        tag: Option<&str>,
        destination: Option<&str>,
    ) -> Result<ureq::http::Response<ureq::Body>, DavError> {
        let mut request = ureq::http::Request::builder()
            .method(method)
            .uri(format!("{}{name}", self.base))
            .header("Authorization", &self.auth);
        if let Some(tag) = tag {
            request = request.header("If-Match", tag);
        }
        if let Some(path) = destination {
            request = request
                .header("Destination", format!("{}{path}", self.base))
                .header("Overwrite", "F");
        }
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

    fn listing(&self, dir: &str) -> Result<Listing, DavError> {
        let request = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getcontentlength/><d:getetag/></d:prop></d:propfind>"#;
        let response = self.send("PROPFIND", dir, request)?;
        match response.status().as_u16() {
            207 | 200 => {
                let xml = String::from_utf8(bounded(response.into_body(), 32 * 1024 * 1024)?)
                    .map_err(|_| DavError::Status(0))?;
                let url =
                    Url::parse(&format!("{}{dir}", self.base)).map_err(|_| DavError::Status(0))?;
                parse(&xml, url.path(), dir)
            }
            404 => Ok(Listing {
                complete: true,
                ..Listing::default()
            }),
            status => Err(DavError::Status(status)),
        }
    }

    fn snapshots(&self) -> Result<Vec<RemoteFile>, DavError> {
        let root = self.listing("")?;
        let backups = self.listing("backups/")?;
        Ok(snapshots(root.files.into_iter().chain(backups.files)))
    }

    fn images(&mut self, root: &Listing) -> Result<(Vec<RemoteFile>, bool), DavError> {
        let mut files: Vec<_> = root
            .files
            .iter()
            .filter(|f| f.image_id().is_some())
            .cloned()
            .collect();
        let folders = self.listing("images/")?;
        if folders.exists {
            self.directories.insert("images/".into());
        }
        let mut complete = folders.complete && (!root.dirs.contains("images") || folders.exists);
        for shard in folders.dirs {
            if shard.len() == 1 && "0123456789abcdef".contains(&shard) {
                let folder = self.listing(&format!("images/{shard}/"))?;
                complete &= folder.complete && folder.exists;
                if folder.exists {
                    self.directories.insert(format!("images/{shard}/"));
                }
                files.extend(folder.files.into_iter().filter(|f| f.image_id().is_some()));
            }
        }
        files.sort_by(|a, b| a.name.cmp(&b.name));
        Ok((files, complete))
    }

    /// Create parents before streaming a large body. A server can reject
    /// a missing collection and close the socket before PUT finishes.
    pub fn prepare(&mut self, photos: bool) -> Result<HashSet<String>, DavError> {
        let root = self.listing("")?;
        if root.exists {
            self.directories.insert(String::new());
        }
        if root.dirs.contains("backups") {
            self.directories.insert("backups/".into());
        }
        self.create("backups/")?;
        if !photos {
            return Ok(HashSet::new());
        }
        let (files, _) = self.images(&root)?;
        Ok(files
            .iter()
            .filter_map(|f| f.image_id().map(str::to_owned))
            .collect())
    }

    pub(super) fn inventory(&mut self) -> Result<Inventory, DavError> {
        let root = self.listing("")?;
        let backups = self.listing("backups/")?;
        if root.exists {
            self.directories.insert(String::new());
        }
        let (images, images_complete) = self.images(&root)?;
        let complete = root.exists
            && root.complete
            && images_complete
            && backups.complete
            && (!root.dirs.contains("backups") || backups.exists);
        Ok(Inventory {
            snapshots: snapshots(root.files.into_iter().chain(backups.files)),
            images,
            complete,
        })
    }

    fn create(&mut self, dir: &str) -> Result<(), DavError> {
        if self.directories.contains(dir) {
            return Ok(());
        }
        if !dir.is_empty() {
            self.create(parent(dir.trim_end_matches('/')))?;
        }
        match self.send("MKCOL", dir, ())?.status().as_u16() {
            200..=299 | 405 => {
                self.directories.insert(dir.to_owned());
                Ok(())
            }
            status => Err(DavError::Status(status)),
        }
    }

    pub(super) fn relocate(&mut self, file: &RemoteFile) -> Result<(), DavError> {
        let id = file.image_id().ok_or(DavError::Status(0))?;
        let dest = image_path(id).ok_or(DavError::Status(0))?;
        self.create(parent(&dest))?;
        match self
            .request("MOVE", &file.name, (), Some(file.tag()?), Some(&dest))?
            .status()
            .as_u16()
        {
            201 | 204 => Ok(()),
            status => Err(DavError::Status(status)),
        }
    }

    pub(super) fn delete(&self, file: &RemoteFile) -> Result<(), DavError> {
        if !is_snapshot(&file.name) && file.image_id().is_none() {
            return Err(DavError::Status(0));
        }
        let status = self
            .request("DELETE", &file.name, (), Some(file.tag()?), None)?
            .status()
            .as_u16();
        match status {
            200 | 204 => Ok(()),
            _ => Err(DavError::Status(status)),
        }
    }

    pub fn publish(&self, name: &str, path: &std::path::Path) -> Result<(), DavError> {
        if !safe_name(name) {
            return Err(DavError::Status(0));
        }
        let file = std::fs::File::open(path).map_err(|_| DavError::Storage)?;
        match self
            .send("PUT", &format!("backups/{name}"), file)?
            .status()
            .as_u16()
        {
            200 | 201 | 204 => Ok(()),
            status => Err(DavError::Status(status)),
        }
    }

    pub fn upload(&mut self, id: &str, bytes: &[u8]) -> Result<(), DavError> {
        let path = image_path(id).ok_or(DavError::Status(0))?;
        self.create(parent(&path))?;
        match self.send("PUT", &path, bytes)?.status().as_u16() {
            // Concurrent upload: the caller authenticates the object either way.
            200 | 201 | 204 | 412 => Ok(()),
            status => Err(DavError::Status(status)),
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
        if !is_snapshot(name) {
            return Err(DavError::Status(0));
        }
        Ok(self.get(name)?.into_reader())
    }

    pub fn image(&self, id: &str) -> Result<Vec<u8>, DavError> {
        let path = image_path(id).ok_or(DavError::Status(0))?;
        let body = match self.get(&path) {
            Err(DavError::Status(404)) => self.get(&format!("{id}.nwimg"))?,
            other => other?,
        };
        bounded(
            body,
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

fn parent(name: &str) -> &str {
    name.rfind('/').map_or("", |i| &name[..=i])
}

fn is_snapshot(name: &str) -> bool {
    safe_name(name.strip_prefix("backups/").unwrap_or(name))
}

// Sixteen buckets cap the number of Depth:1 requests per incremental backup.
fn image_path(id: &str) -> Option<String> {
    if id.len() != 43 {
        return None;
    }
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(id)
        .ok()?;
    (bytes.len() == 32).then(|| format!("images/{:x}/{id}.nwimg", bytes[0] >> 4))
}

#[derive(Clone, Debug, PartialEq)]
pub struct RemoteFile {
    pub name: String,
    pub bytes: Option<u64>,
    etag: Option<String>,
}

impl RemoteFile {
    pub(super) fn image_id(&self) -> Option<&str> {
        let id = self.name.rsplit('/').next()?.strip_suffix(".nwimg")?;
        let path = image_path(id)?;
        (!self.name.contains('/') || self.name == path).then_some(id)
    }

    pub(super) fn tag(&self) -> Result<&str, DavError> {
        self.etag
            .as_deref()
            .filter(|v| {
                v.len() >= 2
                    && v.starts_with('"')
                    && v.ends_with('"')
                    && !v[1..v.len() - 1].contains('"')
            })
            .ok_or(DavError::Status(412))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Inventory {
    pub snapshots: Vec<RemoteFile>,
    pub images: Vec<RemoteFile>,
    pub complete: bool,
}

#[derive(Default)]
struct Listing {
    exists: bool,
    complete: bool,
    files: Vec<RemoteFile>,
    dirs: BTreeSet<String>,
}

fn parse(xml: &str, path: &str, dir: &str) -> Result<Listing, DavError> {
    let doc = roxmltree::Document::parse(xml).map_err(|_| DavError::Status(0))?;
    let root = doc.root_element();
    if !root.has_tag_name("multistatus") {
        return Err(DavError::Status(0));
    }
    let mut out = Listing {
        exists: true,
        complete: true,
        ..Listing::default()
    };
    if root.descendants().any(|n| n.has_tag_name("error")) {
        out.complete = false;
    }
    let mut seen = BTreeSet::new();
    for response in root.children().filter(|n| n.has_tag_name("response")) {
        let href = response
            .children()
            .find(|n| n.has_tag_name("href"))
            .and_then(|n| n.text())
            .ok_or(DavError::Status(0))?
            .trim();
        if response
            .children()
            .filter(|n| n.has_tag_name("status"))
            .any(|n| !success(n))
        {
            out.complete = false;
            continue;
        }
        let absolute = Url::parse(href).ok();
        let raw = absolute.as_ref().map_or(href, Url::path);
        if raw.trim_end_matches('/') == path.trim_end_matches('/') {
            continue;
        }
        let name = raw.strip_prefix(path).unwrap_or(raw).trim_end_matches('/');
        if name.is_empty() || name.contains('/') || !seen.insert(name.to_owned()) {
            out.complete = false;
            continue;
        }
        let property = |key: &str| {
            response.descendants().find(|n| {
                n.has_tag_name(key)
                    && n.ancestors()
                        .find(|a| a.has_tag_name("propstat"))
                        .is_none_or(|p| {
                            p.children()
                                .filter(|c| c.has_tag_name("status"))
                                .all(success)
                        })
            })
        };
        if raw.ends_with('/') || property("collection").is_some() {
            out.dirs.insert(name.to_owned());
            continue;
        }
        if name.to_ascii_lowercase().ends_with(".nwbk") && !safe_name(name) {
            out.complete = false;
        }
        let bytes = property("getcontentlength").and_then(|n| n.text()?.trim().parse().ok());
        let etag = property("getetag")
            .and_then(|n| n.text())
            .map(|s| s.trim().to_owned());
        out.files.push(RemoteFile {
            name: format!("{dir}{name}"),
            bytes,
            etag,
        });
    }
    Ok(out)
}

fn success(n: roxmltree::Node<'_, '_>) -> bool {
    n.text().and_then(|s| s.split_whitespace().nth(1)) == Some("200")
}

fn snapshots(files: impl Iterator<Item = RemoteFile>) -> Vec<RemoteFile> {
    let mut files: Vec<_> = files.filter(|f| is_snapshot(&f.name)).collect();
    files.sort_by_cached_key(|f| {
        std::cmp::Reverse((
            created_ms(&f.name),
            f.name.rsplit('/').next().unwrap().to_owned(),
        ))
    });
    files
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
        let files = snapshots(
            parse(xml, "/dav/NaviWealth/", "")
                .unwrap()
                .files
                .into_iter(),
        );
        assert_eq!(files[0].bytes, Some(123));
        assert_eq!(
            files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
            ["naviwealth-2026-11-13.nwbk", "naviwealth-2026-11-12.nwbk"]
        );
    }

    #[test]
    fn maintenance_rejects_partial_listings_and_weak_versions() {
        let xml = r#"<multistatus xmlns="DAV:">
          <response><href>/dav/naviwealth-x.nwbk</href><propstat><prop><getetag>W/"v1"</getetag></prop></propstat></response>
          <response><href>/dav/naviwealth-y.nwbk</href><status>HTTP/1.1 403 Forbidden</status></response>
          <response><href>/other/naviwealth-z.nwbk</href></response>
        </multistatus>"#;
        let listing = parse(xml, "/dav/", "").unwrap();
        assert!(!listing.complete);
        assert_eq!(listing.files.len(), 1);
        assert!(listing.files[0].tag().is_err());
        assert!(!is_snapshot("backups/../naviwealth-x.nwbk"));
        assert!(image_path("../other").is_none());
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
