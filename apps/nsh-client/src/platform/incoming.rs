//! Content sent through Android Share and Open with.
//! The Kotlin host copies each item into the app-private
//! `naviwealth-incoming` folder and sends one host event.
//! An explicitly shared structured payment receipt joins the local pending
//! receipt queue. Other text and images start an unsent
//! capture draft: nothing reaches a model until the owner sends it, after the
//! usual consent. A statement file (CSV, XLSX or CMB text) opens the
//! deterministic statement review, never replacing one in progress.
//! Anything else is declined with a notice.
//! Every copy is read at most once and then removed.

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

use nsh_core::prelude::*;
use serde::Deserialize;

use crate::{
    features::{
        capture::{model::MAX_ATTACHMENTS, workflow as capture},
        import::statement_import,
    },
    infrastructure::{diagnostics::Operation, photos, tasks},
};

/// The host's folder for shared copies; nothing outside it is read.
pub const FOLDER: &str = "naviwealth-incoming";
/// The largest copy read.
const MAX_BYTES: u64 = 25 * 1024 * 1024;
/// Shared text beyond this is dropped.
const MAX_TEXT: usize = 4000;
/// Statement file extensions the import reads.
const STATEMENTS: [&str; 3] = ["csv", "xlsx", "txt"];

/// A coarse dispatch hint, never evidence of a payment. The bundled
/// importer validates the entire explicitly shared receipt before review.
fn receipt_text(text: &str) -> bool {
    matches!(
        text.lines().next(),
        Some("微信支付" | "支付宝" | "京东支付" | "银行短信")
    ) && text
        .lines()
        .skip(1)
        .any(|line| line.starts_with("实付金额：") || line.starts_with("实付金额:"))
}

/// What the host copied from one share.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct Shared {
    #[serde(default)]
    opening: bool,
    #[serde(default)]
    text: String,
    #[serde(default)]
    files: Vec<SharedFile>,
}

/// One copied item: its private path and the sender's name and type.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct SharedFile {
    path: PathBuf,
    #[serde(default)]
    name: String,
    #[serde(default)]
    mime: String,
}

/// What the home shows for a share.
#[derive(Clone, PartialEq)]
pub enum Opened {
    Backup(crate::features::backup::workflow::LocalFile),
    Extension(Arc<Vec<u8>>),
    /// The unsent capture draft holding the shared images and text.
    Capture(String),
    /// The statement review, with the shared file open in it.
    Statement,
    /// Validated payment evidence was retained without interrupting a review.
    ReceiptQueued,
    /// The same evidence has already been captured. Nothing was added.
    ReceiptDuplicate,
    /// A review was already in progress; it is kept and the file declined
    /// with a notice.
    StatementBusy,
    /// Nothing usable was shared.
    Unsupported,
}

#[derive(Clone, Default, PartialEq)]
struct Request(Option<Opened>);

/// The newest share waiting for the home (tracked).
pub fn request() -> Option<Opened> {
    global::<Request>().with(|r| r.0.clone())
}

/// The home has shown the request.
pub fn clear() {
    global::<Request>().set(Request(None));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Image,
    Statement,
    Other,
}

fn kind(file: &SharedFile) -> Kind {
    if file.mime.to_ascii_lowercase().starts_with("image/") {
        return Kind::Image;
    }
    let extension = Path::new(&file.name)
        .extension()
        .or_else(|| file.path.extension())
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if STATEMENTS.contains(&extension.as_str()) {
        Kind::Statement
    } else {
        Kind::Other
    }
}

/// Whether `path` names a plain file directly inside the host's folder.
fn inside_folder(path: &Path) -> bool {
    path.is_absolute()
        && path.parent().and_then(Path::file_name) == Some(FOLDER.as_ref())
        && path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            !n.starts_with('.')
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
}

/// Reads one copy and removes it: `None` for a path outside the folder, a
/// link, an unreadable file or one over [`MAX_BYTES`].
fn take(path: &Path) -> Option<Vec<u8>> {
    if !inside_folder(path) {
        log::warn!("incoming: refused a path outside the share folder");
        return None;
    }
    let file = std::fs::symlink_metadata(path)
        .ok()
        .filter(|m| m.is_file() && m.len() <= MAX_BYTES);
    let bytes = file.and_then(|_| std::fs::read(path).ok());
    let _ = std::fs::remove_file(path);
    bytes
}

/// NSH queues shares arriving before the app is ready to receive them.
pub fn listen() {
    // The old Android worker completed OCR before sending the next event.
    // Keep this ordering in Rust: queue file paths, not decoded images or
    // concurrent blocking jobs waiting for the inference lock.
    let pending = Rc::new(RefCell::new(VecDeque::new()));
    let running = Rc::new(Cell::new(false));
    on_host_event("share.received", move |data| {
        if let Ok(shared) = Shared::deserialize(data) {
            pending.borrow_mut().push_back(shared);
            if running.replace(true) {
                return;
            }
            let pending = pending.clone();
            let running = running.clone();
            tasks::spawn_app(async move {
                loop {
                    let next = pending.borrow_mut().pop_front();
                    let Some(shared) = next else {
                        running.set(false);
                        break;
                    };
                    let opened = open(shared).await;
                    global::<Request>().set(Request(Some(opened)));
                }
            });
        }
    });
}

// Only an explicit Open with request can initiate restore or installation
// review. Ordinary shares remain receipt/statement inputs.
fn open_document(file: SharedFile) -> Opened {
    if !inside_folder(&file.path) {
        return Opened::Unsupported;
    }
    let suffix = Path::new(&file.name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if suffix.eq_ignore_ascii_case("nshpkg") {
        return take(&file.path)
            .filter(|bytes| bytes.len() <= navi_extensions::MAX_PACKAGE_BYTES)
            .map_or(Opened::Unsupported, |bytes| {
                Opened::Extension(Arc::new(bytes))
            });
    }
    if suffix.eq_ignore_ascii_case("nwbk") {
        use crate::features::backup::workflow::LocalFile;
        #[cfg(target_os = "android")]
        if std::fs::symlink_metadata(&file.path).is_ok_and(|m| m.is_file())
            && let Ok(path) = tempfile::TempPath::try_from_path(&file.path)
        {
            return Opened::Backup(LocalFile {
                name: file.name,
                path: path.into(),
            });
        }
        #[cfg(not(target_os = "android"))]
        if let Some(bytes) = take(&file.path) {
            return Opened::Backup(LocalFile::new(
                file.name,
                file.mime,
                nsh_core::ImageData::new(bytes),
            ));
        }
    }
    drop(take(&file.path));
    Opened::Unsupported
}

async fn open(mut shared: Shared) -> Opened {
    if shared.opening && shared.files.len() == 1 {
        let file = shared.files.pop().unwrap();
        return if kind(&file) == Kind::Statement {
            open_statement(vec![file]).await
        } else {
            open_document(file)
        };
    }
    let receipt_untruncated = shared.text.chars().count() < MAX_TEXT;
    let text: String = shared.text.trim().chars().take(MAX_TEXT).collect();
    let one_shared_file = shared.files.len() == 1;
    let (mut images, mut statements) = (Vec::new(), Vec::new());
    for file in shared.files {
        match kind(&file) {
            Kind::Image if images.len() < MAX_ATTACHMENTS => images.push(file),
            Kind::Statement => statements.push(file),
            // Declined copies are removed too.
            _ => drop(take(&file.path)),
        }
    }
    if images.is_empty() && text.is_empty() {
        return open_statement(statements).await;
    }
    if images.is_empty()
        && statements.is_empty()
        && receipt_untruncated
        && receipt_text(&text)
        && let Ok(added) = statement_import::enqueue_receipt(&text).await
    {
        return if added {
            Opened::ReceiptQueued
        } else {
            Opened::ReceiptDuplicate
        };
    }
    if text.is_empty() && statements.is_empty() && one_shared_file && images.len() == 1 {
        let path = &images[0].path;
        let Some(bytes) = take(path) else {
            return Opened::Unsupported;
        };
        let bytes = Arc::new(bytes);
        // The verified share folder is private and already exists. Keep the
        // original bytes with the owner while inference runs off the UI thread,
        // so even a failed worker can return the image to the usual composer.
        let scratch = path.parent().expect("verified share folder").to_owned();
        let input = bytes.clone();
        let operation = Operation::start("ocr", "ocr.recognize");
        match blocking(move || {
            let ocr = navi_ocr::recognize(&input, &scratch)?;
            // Keep the same bounded, metadata-free image as a detailed
            // capture. A receipt without reviewable pixels stays unsent.
            let image = photos::prepare_capture(&input, true)?;
            Some((ocr, image))
        })
        .await
        {
            Ok(Some((ocr, image))) if receipt_text(&ocr.text) => {
                match statement_import::enqueue_ocr(ocr, image, operation.trace_id()).await {
                    Ok(added) => {
                        if added {
                            operation.finish_as("success", "ocr.receipt_queued");
                            return Opened::ReceiptQueued;
                        }
                        operation.finish_as("skipped", "ocr.receipt_duplicate");
                        return Opened::ReceiptDuplicate;
                    }
                    Err(_) => operation.finish_as("failed", "ocr.receipt_rejected"),
                }
            }
            Ok(Some(_)) => operation.finish_as("skipped", "ocr.non_receipt"),
            Ok(None) => operation.finish_as("skipped", "ocr.no_text"),
            Err(_) => operation.finish_as("failed", "ocr.worker_failed"),
        }
        return open_capture(text, [bytes]).await;
    }
    for file in &statements {
        drop(take(&file.path));
    }
    open_capture(
        text,
        images
            .into_iter()
            .filter_map(|file| take(&file.path).map(Arc::new)),
    )
    .await
}

/// The first statement file opens the review; any others are removed. A
/// review in progress is never replaced.
async fn open_statement(files: Vec<SharedFile>) -> Opened {
    if !files.is_empty() && untracked(statement_import::current).is_some() {
        for file in &files {
            drop(take(&file.path));
        }
        return Opened::StatementBusy;
    }
    let mut opened = Opened::Unsupported;
    for (index, file) in files.into_iter().enumerate() {
        let Some(bytes) = take(&file.path) else {
            continue;
        };
        if index == 0 {
            let name = if file.name.trim().is_empty() {
                file.path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            } else {
                file.name
            };
            match statement_import::open_file(name, bytes).await {
                Ok(()) | Err(statement_import::OpenFailure::ImporterUnavailable) => {
                    opened = Opened::Statement
                }
                Err(error) => log::warn!("incoming: statement not read: {error}"),
            }
        }
    }
    opened
}

/// Stages the images as a draft's unsent evidence, prepared exactly like
/// picked ones, with the text as its unsent first message.
async fn open_capture(text: String, images: impl IntoIterator<Item = Arc<Vec<u8>>>) -> Opened {
    let mut draft = capture::new();
    draft.input = text;
    for (serial, bytes) in images.into_iter().enumerate() {
        let Some(image) = photos::capture(
            Arc::unwrap_or_clone(bytes),
            crate::features::settings::preferences::photo_detail(),
        )
        .await
        else {
            log::warn!("incoming: a shared image could not be prepared");
            continue;
        };
        match image.save(&format!("{}-shared-{serial}", draft.id)) {
            Ok(name) => draft.attachments.push(name),
            Err(failure) => log::error!("incoming: image could not be kept: {failure}"),
        }
    }
    if draft.input.is_empty() && draft.attachments.is_empty() {
        return Opened::Unsupported;
    }
    let id = draft.id.clone();
    match capture::put(draft) {
        Ok(()) => Opened::Capture(id),
        Err(error) => {
            log::error!("incoming: draft not kept: {error}");
            Opened::Unsupported
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_directly_inside_the_folder_are_read() {
        let ok = Path::new("/data/user/0/app/files/naviwealth-incoming/3f2a-1.png");
        assert!(inside_folder(ok));
        for refused in [
            "naviwealth-incoming/a.png",
            "/data/files/naviwealth-incoming/../secret.db",
            "/data/files/other/a.png",
            "/data/files/naviwealth-incoming/sub/a.png",
            "/data/files/naviwealth-incoming/.hidden",
            "/data/files/naviwealth-incoming/a b.png",
        ] {
            assert!(!inside_folder(Path::new(refused)), "{refused}");
        }
    }

    #[test]
    fn images_go_by_type_and_statements_by_extension() {
        let file = |name: &str, mime: &str| SharedFile {
            path: PathBuf::from(format!("/x/{FOLDER}/copy")),
            name: name.into(),
            mime: mime.into(),
        };
        assert_eq!(kind(&file("receipt", "image/jpeg")), Kind::Image);
        assert_eq!(kind(&file("alipay.CSV", "text/plain")), Kind::Statement);
        assert_eq!(
            kind(&file("wechat.xlsx", "application/octet-stream")),
            Kind::Statement
        );
        assert_eq!(kind(&file("cmb.txt", "text/plain")), Kind::Statement);
        assert_eq!(kind(&file("bill.pdf", "application/pdf")), Kind::Other);
    }

    #[test]
    fn receipt_dispatch_requires_an_explicit_payment_heading_and_amount_field() {
        assert!(receipt_text("微信支付\n实付金额：¥38.50"));
        assert!(receipt_text("支付宝\n实付金额:￥12.00"));
        assert!(!receipt_text("微信支付 38.50 元"));
        assert!(!receipt_text("我用支付宝付款\n实付金额：¥38.50"));
        assert!(!receipt_text("微信支付\n聊天消息：你好"));
    }
}
