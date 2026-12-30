//! The pictures the window draws: the library's icons, and the marks of the margin, which the library does not have.

use std::borrow::Cow;

use gpui_kit::assets::icon_assets;
use gpui_kit::{AssetSource, SharedString};

// Those of the library's pictures that its own controls do not use. The library puts only the others into a program.
icon_assets!(
    Extra,
    [
        BugPlay,
        CircleQuestionMark,
        CopyMinus,
        FilePlus,
        Files,
        FolderPlus,
        GitBranch
    ]
);

/// A breakpoint.
pub const BREAKPOINT: &str = "ide/breakpoint.svg";
/// A breakpoint that the program does not have.
pub const HOLLOW_BREAKPOINT: &str = "ide/hollow-breakpoint.svg";
/// The line that runs next.
pub const NEXT_LINE: &str = "ide/next-line.svg";
/// A line that waits for a call to return.
pub const CALL_LINE: &str = "ide/call-line.svg";

/// The IDE's own pictures. Only their shape counts: they are drawn in one color.
const OWN: [(&str, &str); 4] = [
    (
        BREAKPOINT,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/></svg>"#,
    ),
    (
        HOLLOW_BREAKPOINT,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2.5"><circle cx="12" cy="12" r="7.75"/></svg>"#,
    ),
    (
        NEXT_LINE,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M3 9h9V4l9 8-9 8v-5H3z"/></svg>"#,
    ),
    (
        CALL_LINE,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M21 4v11h-9v5l-9-6.5L12 7v5h6V4z"/></svg>"#,
    ),
];

/// The library's assets and the IDE's own.
pub struct Assets;

impl AssetSource for Assets {
    /// The bytes of the asset `path`.
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, picture)) = OWN.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(picture.as_bytes())));
        }
        match Extra.load(path)? {
            Some(picture) => Ok(Some(picture)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    /// The assets whose names start with `path`.
    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut names = gpui_kit::assets::Assets.list(path)?;
        names.extend(Extra.list(path)?);
        let own = OWN.iter().filter(|(name, _)| name.starts_with(path));
        names.extend(own.map(|(name, _)| SharedString::from(*name)));
        Ok(names)
    }
}
