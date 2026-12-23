//! The app's one icon family: 24 × 24 line glyphs, 1.8 pt round strokes in
//! the element's text color (`currentColor`), so tokens tint them.

use nsh_core::{element::ImageSrc, prelude::*};

/// A glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Target,
    Bell,
    Watch,
    CloudLock,
    CreditCard,
    Bank,
    Receipt,
    Archive,
    Profile,
    Link,
    Photo,
    Camera,
    Copy,
    Wallet,
    Pencil,
    Sliders,
    /// Settings: the conventional gear, distinct from filtering's sliders.
    Gear,
    ChevronLeft,
    ChevronRight,
    Plus,
    Minus,
    Trash,
    Check,
    Alert,
    Info,
    Server,
    Chip,
    Eye,
    EyeOff,
    Lock,
    Refresh,
    Swap,
    Utensils,
    Chart,
    Bookmark,
    BookmarkFilled,
    /// Following a listing: hollow until it is on the watchlist.
    Star,
    StarFilled,
    List,
    /// Overflow menu: three horizontal dots, never a list glyph.
    More,
    Scale,
    Moon,
    Bolt,
    /// Compact outline for inline Personal Agent actions.
    Assistant,
    /// One solid ray cluster; the dock layers two at different scales.
    AssistantStar,
    Heart,
    Pulse,
    Steps,
    Calendar,
    ChevronDown,
    Close,
    Send,
    Conversation,
    Search,
    Flame,
    /// The dock uses the same lightweight stroke family as the controls.
    TabToday,
    TabRecords,
    TabAssets,
    TabReview,
    /// The chosen tab: the same outlines, filled.
    TabTodayFilled,
    TabRecordsFilled,
    TabAssetsFilled,
    TabReviewFilled,
}

impl Icon {
    fn body(self) -> &'static str {
        match self {
            Icon::Info => r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8v.1"/>"#,
            Icon::Target => {
                r#"<circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="4.5"/><circle cx="12" cy="12" r=".8"/>"#
            }
            Icon::Bell => {
                r#"<path d="M18 10a6 6 0 0 0-12 0c0 4-2 5-2 7h16c0-2-2-3-2-7M10 20a2.4 2.4 0 0 0 4 0M12 2v2"/>"#
            }
            Icon::Watch => {
                r#"<rect x="6" y="6" width="12" height="12" rx="4"/><path d="M9 6l1-4h4l1 4M9 18l1 4h4l1-4M12 9v3l2 1M18 10h2"/>"#
            }
            Icon::CloudLock => {
                r#"<path d="M7 17H6a4 4 0 0 1-.5-8A6 6 0 0 1 17 7.5a4.5 4.5 0 0 1 3 7.5"/><rect x="9" y="14" width="8" height="7" rx="1.5"/><path d="M11 14v-2a2 2 0 0 1 4 0v2"/>"#
            }
            Icon::CreditCard => {
                r#"<rect x="3" y="5" width="18" height="14" rx="3"/><path d="M3 10h18M7 15h4"/>"#
            }
            Icon::Bank => {
                r#"<path d="M3.5 9.5L12 4.5l8.5 5"/><path d="M5 10v8M9.5 10v8M14.5 10v8M19 10v8"/><path d="M3.5 19.5h17"/>"#
            }
            Icon::Receipt => {
                r#"<path d="M6 3.5h12a1.5 1.5 0 0 1 1.5 1.5v15.5l-2.5-1.5-2.5 1.5L12 19l-2.5 1.5L7 19l-2.5 1.5V5A1.5 1.5 0 0 1 6 3.5z"/><path d="M8.5 8.5h7M8.5 12.5h5"/>"#
            }
            Icon::Archive => {
                r#"<rect x="3" y="4.5" width="18" height="4.5" rx="1.5"/><path d="M4.5 9v9a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2V9M9.5 13h5"/>"#
            }
            Icon::Profile => {
                r#"<circle cx="12" cy="7" r="3.5"/><path d="M5 21v-2a7 7 0 0 1 14 0v2"/>"#
            }
            Icon::Link => {
                r#"<path d="M10 7l2-2a5 5 0 0 1 7 7l-2 2M14 17l-2 2a5 5 0 0 1-7-7l2-2M8 16l8-8"/>"#
            }
            Icon::Close => r#"<path d="M6 6l12 12M18 6L6 18"/>"#,
            Icon::Wallet => {
                r#"<rect x="3" y="5" width="18" height="15" rx="3"/><path d="M4 5l13-2v2M21 10h-6v5h6M17 12.5h.01"/>"#
            }
            Icon::Copy => {
                r#"<rect x="8" y="8" width="12" height="13" rx="3"/><path d="M4 16V6a3 3 0 0 1 3-3h9"/>"#
            }
            Icon::Camera => {
                r#"<path d="M3 8a2 2 0 012-2h3l1.5-2h5L16 6h3a2 2 0 012 2v10a2 2 0 01-2 2H5a2 2 0 01-2-2Z"/><circle cx="12" cy="12.7" r="3.8"/>"#
            }
            Icon::Photo => {
                r#"<rect x="3" y="4.5" width="18" height="15" rx="3.5"/><circle cx="9" cy="10" r="1.6"/><path d="M3.6 17.2l4.9-4.4 3.6 3.1 2.9-2.4 5.4 4.4"/>"#
            }
            Icon::Pencil => {
                r#"<path d="M4.5 19.5h3.8L18.6 9.2a2.1 2.1 0 0 0 0-3L17.8 5.4a2.1 2.1 0 0 0-3 0L4.5 15.7z"/><path d="M13.5 6.7l3.8 3.8"/>"#
            }
            Icon::Sliders => {
                r#"<path d="M4 7.5h9M17.5 7.5H20M4 16.5h3M11.5 16.5H20"/><circle cx="15.2" cy="7.5" r="2.2"/><circle cx="9.2" cy="16.5" r="2.2"/>"#
            }
            Icon::Gear => {
                r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 0 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 0 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 0 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 0 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>"#
            }
            Icon::ChevronLeft => r#"<path d="M14.5 5.5L8 12l6.5 6.5"/>"#,
            Icon::ChevronRight => r#"<path d="M9.5 5.5L16 12l-6.5 6.5"/>"#,
            Icon::Plus => r#"<path d="M12 5v14M5 12h14"/>"#,
            Icon::Minus => r#"<path d="M5 12h14"/>"#,
            Icon::Trash => {
                r#"<path d="M4.5 7h15M10 11v6M14 11v6M6.5 7l.8 11.6A2 2 0 0 0 9.3 20.5h5.4a2 2 0 0 0 2-1.9L17.5 7M9.2 7V5a1.5 1.5 0 0 1 1.5-1.5h2.6A1.5 1.5 0 0 1 14.8 5v2"/>"#
            }
            Icon::Check => r#"<path d="M5 12.5l4.4 4.4L19 7.4"/>"#,
            Icon::Alert => {
                r#"<circle cx="12" cy="12" r="8.8"/><path d="M12 7.6v5.2"/><path d="M12 16.4h.01"/>"#
            }
            Icon::Server => {
                r#"<rect x="4" y="4" width="16" height="7" rx="2"/><rect x="4" y="13" width="16" height="7" rx="2"/><path d="M8 7.5h.01M8 16.5h.01"/>"#
            }
            Icon::Chip => {
                r#"<rect x="6" y="6" width="12" height="12" rx="2.6"/><rect x="9.5" y="9.5" width="5" height="5" rx="1"/><path d="M9.5 3v3M14.5 3v3M9.5 18v3M14.5 18v3M3 9.5h3M3 14.5h3M18 9.5h3M18 14.5h3"/>"#
            }
            Icon::Eye => {
                r#"<path d="M2.8 12s3.4-6.3 9.2-6.3 9.2 6.3 9.2 6.3-3.4 6.3-9.2 6.3S2.8 12 2.8 12z"/><circle cx="12" cy="12" r="2.8"/>"#
            }
            Icon::EyeOff => {
                r#"<path d="M9.9 5.9A9 9 0 0 1 12 5.7c5.8 0 9.2 6.3 9.2 6.3a16.6 16.6 0 0 1-2.4 3.2M6.6 7.3A16 16 0 0 0 2.8 12s3.4 6.3 9.2 6.3a8.9 8.9 0 0 0 4.3-1.1"/><path d="M10 10a2.8 2.8 0 0 0 4 4"/><path d="M4 4l16 16"/>"#
            }
            Icon::Lock => {
                r#"<rect x="5" y="10.5" width="14" height="10" rx="2.6"/><path d="M8.2 10.5V8a3.8 3.8 0 0 1 7.6 0v2.5"/>"#
            }
            Icon::Swap => r#"<path d="M7 20V4L3 8M17 4v16l4-4"/>"#,
            Icon::Refresh => {
                r#"<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3"/><path d="M19.8 4.5v4.3h-4.3"/>"#
            }
            Icon::Utensils => {
                r#"<path d="M7 3.5v17M4.4 3.5v4.8a2.6 2.6 0 0 0 5.2 0V3.5"/><path d="M17.2 20.5V3.5c-2.3 1.3-3.7 3.9-3.7 7.1V14h3.7"/>"#
            }
            Icon::Chart => r#"<path d="M4 20h16"/><path d="M7 16.5v-5M12 16.5V7M17 16.5v-3.5"/>"#,
            Icon::Bookmark => {
                r#"<path d="M7 3.5h10a1.5 1.5 0 0 1 1.5 1.5v15.5L12 16.5l-6.5 4V5A1.5 1.5 0 0 1 7 3.5z"/>"#
            }
            Icon::List => {
                r#"<path d="M9 6.5h11M9 12h11M9 17.5h11"/><path d="M4.5 6.5h.01M4.5 12h.01M4.5 17.5h.01" stroke-width="2.6"/>"#
            }
            Icon::More => r#"<path d="M5.5 12h.01M12 12h.01M18.5 12h.01" stroke-width="2.8"/>"#,
            Icon::Scale => {
                r#"<rect x="3.5" y="3.5" width="17" height="17" rx="5"/><path d="M8.3 10a5.2 5.2 0 0 1 7.4 0"/><path d="M12 10.2l1.6-2"/>"#
            }
            Icon::Moon => {
                r#"<path d="M19.5 14.6A7.6 7.6 0 0 1 9.4 4.5a7.6 7.6 0 1 0 10.1 10.1z"/>"#
            }
            Icon::Assistant => {
                r#"<path d="M10.5 4.5C11.8 10.4 12.9 11.7 18.5 13.1C12.9 14.5 11.8 15.8 10.5 21.7C9.2 15.8 8.1 14.5 2.5 13.1C8.1 11.7 9.2 10.4 10.5 4.5Z"/><path fill="currentColor" stroke-width="1.2" d="M18.8 2C19.3 4.1 19.8 4.7 21.8 5.2C19.8 5.7 19.3 6.3 18.8 8.4C18.3 6.3 17.8 5.7 15.8 5.2C17.8 4.7 18.3 4.1 18.8 2Z"/>"#
            }
            Icon::AssistantStar => {
                r#"<path fill="currentColor" stroke="none" d="M11.2 1.3Q12 -0.2 12.8 1.3C14.4 8.3 15.6 9.5 22 11.2Q23.6 12 22 12.8C15.6 14.5 14.4 15.7 12.8 22.7Q12 24.2 11.2 22.7C9.6 15.7 8.4 14.5 2 12.8Q0.4 12 2 11.2C8.4 9.5 9.6 8.3 11.2 1.3Z"/>"#
            }
            Icon::Bolt => r#"<path d="M13 3.5L6 13.5h5l-1 7 7-10h-5z"/>"#,
            Icon::Heart => {
                r#"<path d="M12 20.2s-7.5-4.7-7.5-10.2A4.4 4.4 0 0 1 12 6.8a4.4 4.4 0 0 1 7.5 3.2c0 5.5-7.5 10.2-7.5 10.2z"/>"#
            }
            Icon::Pulse => r#"<path d="M3 12h4l2.2-6 4.1 12 2.5-6H21"/>"#,
            Icon::Steps => {
                r#"<path d="M6.5 15.5c0-2.5 1.3-5.5 2.8-5.5s2.2 1.8 2.2 4c0 1.8-.9 3.5-2.5 3.5-1.5 0-2.5-.8-2.5-2zM13.5 11.5c0-2.5 1.3-5.5 2.8-5.5s2.2 1.8 2.2 4c0 1.8-.9 3.5-2.5 3.5-1.5 0-2.5-.8-2.5-2zM8 20h2M15 16h2"/>"#
            }
            Icon::Search => r#"<circle cx="11" cy="11" r="6.8"/><path d="M20 20l-4.2-4.2"/>"#,
            Icon::Flame => {
                r#"<path d="M12.2 3.2c.6 2.8-1.4 4.5-2.5 5.8-1.6 1.9-2.7 3.3-2.7 5.3a5 5 0 0 0 10 0c0-2.5-1.5-4.3-2.5-5.6-.3 1.3-1 2.2-2 2.6.5-2.2 1-4.8-.3-8.1z"/>"#
            }
            Icon::Calendar => {
                r#"<rect x="4" y="5" width="16" height="15" rx="3.5"/><path d="M4 10h16M8.5 3.5v3M15.5 3.5v3"/>"#
            }
            Icon::ChevronDown => r#"<path d="M6.5 9.5L12 15l5.5-5.5"/>"#,
            Icon::Conversation => {
                r#"<path d="M6 4h12a3 3 0 0 1 3 3v8a3 3 0 0 1-3 3h-7l-6 3v-3a3 3 0 0 1-2-3V7a3 3 0 0 1 3-3Z"/><path d="M7 9h10M7 13h6"/>"#
            }
            Icon::Send => r#"<path d="M12 19V5M5.5 11.5L12 5l6.5 6.5"/>"#,
            Icon::TabToday => {
                r#"<rect x="4" y="5" width="16" height="15" rx="2"/><path d="M4 10h16M8 3v4M16 3v4"/>"#
            }
            Icon::TabRecords => {
                r#"<path d="M7 3.5h10a1.5 1.5 0 0 1 1.5 1.5v15.5L12 17l-6.5 3.5V5A1.5 1.5 0 0 1 7 3.5Z"/><path d="M9 8h6M9 12h6"/>"#
            }
            Icon::TabAssets => {
                r#"<path d="M12 3 21 8 12 13 3 8 12 3ZM3 12l9 5 9-5M3 16l9 5 9-5"/>"#
            }
            Icon::TabReview => r#"<path d="M5 20v-7M12 20V4M19 20V9"/>"#,
            Icon::TabTodayFilled => {
                r#"<path fill="currentColor" d="M4 8.4V7a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v1.4ZM4 11.6h16V18a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2Z"/><path d="M8 3v4M16 3v4"/>"#
            }
            // The holes are drawn oversize: the stroke closes in on them.
            Icon::TabRecordsFilled => {
                r#"<path fill="currentColor" fill-rule="evenodd" d="M7 3.5h10a1.5 1.5 0 0 1 1.5 1.5v15.5L12 17l-6.5 3.5V5A1.5 1.5 0 0 1 7 3.5ZM8.2 6.4h7.6v3.2H8.2ZM8.2 11h7.6v3.2H8.2Z"/>"#
            }
            Icon::TabAssetsFilled => {
                r#"<path fill="currentColor" d="M12 3 21 8 12 13 3 8Z"/><path d="M3 12l9 5 9-5M3 16l9 5 9-5"/>"#
            }
            Icon::TabReviewFilled => {
                r#"<path stroke-width="3.4" d="M5 19.2v-5.4M12 19.2V4.8M19 19.2V9.8"/>"#
            }
            Icon::Star => {
                r#"<path d="M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8-5.2-2.7-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z"/>"#
            }
            Icon::StarFilled => {
                r#"<path fill="currentColor" d="M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8-5.2-2.7-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z"/>"#
            }
            Icon::BookmarkFilled => {
                r#"<path fill="currentColor" d="M7 3.5h10a1.5 1.5 0 0 1 1.5 1.5v15.5L12 16.5l-6.5 4V5A1.5 1.5 0 0 1 7 3.5z"/>"#
            }
        }
    }

    /// The glyph as an SVG document.
    pub fn markup(self) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
            self.body()
        )
    }
}

/// `icon` at `size` points, tinted by `tint` (a token, or a closure picking
/// one). Hidden from screen readers: the control it sits in is named.
pub fn icon(icon: Icon, size: f32, tint: impl IntoReactive<AdaptiveColor>) -> impl IntoElement {
    svg(ImageSrc::svg_markup(&icon.markup()))
        .size(px(size))
        .flex_shrink_0()
        .text_color(tint)
        .accessibility_elements_hidden(true)
}
