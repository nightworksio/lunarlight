//! What a run leaves behind: a PNG for each page and each element shot,
//! and a manifest that says which file is what.

use std::io;
use std::path::PathBuf;

use lunarlight_browser::{Element, Failed, Page, Protocol, Rect, Text, Unprepared, is_name};
use serde_json::{Map, Value as Json, json};

/// The file the manifest is written as.
pub const MANIFEST: &str = "manifest.json";

/// Where a run's files are written, each by a name of this command's
/// making.
pub trait Files {
    /// Writes `bytes` as the file `name`.
    ///
    /// # Errors
    ///
    /// Where it cannot be written.
    fn write(&mut self, name: &str, bytes: &[u8]) -> io::Result<()>;
}

/// A directory the files are written into, made with those above it where
/// it is not there.
#[derive(Debug)]
pub struct Directory(PathBuf);

impl Directory {
    /// The directory at `path`.
    ///
    /// # Errors
    ///
    /// Where it is not there and cannot be made.
    pub fn at(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Files for Directory {
    fn write(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        std::fs::write(self.0.join(name), bytes)
    }
}

/// The file the page numbered `index` is written as.
#[must_use]
pub fn page_file(index: usize) -> String {
    format!("page-{index}.png")
}

/// The file the element named `name`, the `position`th the page numbered
/// `index` marks, is written as, or nothing where the name is none a file
/// may have.
///
/// A name is letters, digits, `.`, `_` and `-`, so it holds no separator
/// and leads nowhere; the page and the position before it keep it from
/// beginning with a dot, from being a name a system keeps for a device,
/// and from being another element's file where a filesystem reads two
/// names that differ by case as one.
#[must_use]
pub fn element_file(index: usize, position: usize, name: &str) -> Option<String> {
    is_name(name).then(|| format!("page-{index}-{position}-{name}.png"))
}

/// The file the `position`th marked text of the page numbered `index` is
/// written as. A text's name is any text at all, so it is in the manifest
/// alone and no part of a path.
#[must_use]
pub fn text_file(index: usize, position: usize) -> String {
    format!("page-{index}-text-{position}.png")
}

/// What a run came to, as it is written into [`MANIFEST`].
#[derive(Debug)]
pub struct Manifest {
    protocol: Protocol,
    pages: Vec<Json>,
    failed: Vec<Json>,
    unprepared: Option<Json>,
}

impl Manifest {
    /// The manifest of a run over `protocol`, with nothing shot yet.
    #[must_use]
    pub const fn new(protocol: Protocol) -> Self {
        Self {
            protocol,
            pages: Vec::new(),
            failed: Vec::new(),
            unprepared: None,
        }
    }

    /// `page` written into `files`, whole and each element that was shot,
    /// and noted. An address is noted without its query, which may hold a
    /// token.
    ///
    /// # Errors
    ///
    /// Where a file cannot be written: the page is not noted then.
    pub fn page(&mut self, files: &mut impl Files, page: &Page) -> io::Result<()> {
        let whole = page_file(page.index());
        files.write(&whole, page.png())?;
        let mut elements = Vec::new();
        for (position, element) in page.elements().iter().enumerate() {
            elements.push(shot(files, page.index(), position, element)?);
        }
        let mut noted = members([
            ("index", json!(page.index())),
            ("url", json!(page.url().shown())),
            ("width", json!(page.width())),
            ("height", json!(page.height())),
            ("truncated", json!(page.truncated())),
            ("file", json!(whole)),
            ("elements", json!(elements)),
        ]);
        // A page that was looked through says so, though it has no text.
        if let Some(passed) = page.passed_over() {
            let mut texts = Vec::new();
            for (position, text) in page.texts().iter().enumerate() {
                texts.push(shot_text(files, page.index(), position, text)?);
            }
            let passed = json!({
                "frames": passed.frames,
                "closed_roots": passed.closed_roots,
                "unreadable": passed.unreadable,
            });
            noted.extend(members([("texts", json!(texts)), ("passed_over", passed)]));
        }
        self.pages.push(Json::Object(noted));
        Ok(())
    }

    /// `failed` noted: a page that was not shot, and why.
    pub fn failed(&mut self, failed: &Failed) {
        self.failed.push(json!({
            "index": failed.index(),
            "url": failed.url().shown(),
            "reason": failed.reason().name(),
        }));
    }

    /// `unprepared` noted: the step that was not carried out, and why.
    pub fn unprepared(&mut self, unprepared: &Unprepared) {
        self.unprepared = Some(json!({
            "step": unprepared.step(),
            "reason": unprepared.reason().name(),
        }));
    }

    /// How many pages were shot, and how many were not.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        (self.pages.len(), self.failed.len())
    }

    /// The manifest as JSON, a line for each value's member.
    #[must_use]
    pub fn written(&self) -> String {
        let mut manifest = members([
            ("protocol", json!(self.protocol.name())),
            ("pages", json!(self.pages)),
            ("failed", json!(self.failed)),
        ]);
        manifest.extend(
            self.unprepared
                .clone()
                .map(|why| ("unprepared".to_owned(), why)),
        );
        let manifest = Json::Object(manifest);
        format!("{manifest:#}\n")
    }
}

/// An object of `listed`.
fn members<const N: usize>(listed: [(&str, Json); N]) -> Map<String, Json> {
    let owned = listed.map(|(name, value)| (name.to_owned(), value));
    owned.into_iter().collect()
}

/// `element` as the manifest notes it, written into `files` where it was
/// shot.
fn shot(
    files: &mut impl Files,
    index: usize,
    position: usize,
    element: &Element,
) -> io::Result<Json> {
    let (member, noted) = match element.shot() {
        Ok(png) => {
            // The run takes no name a file may not have, and none is
            // written here that it would not take.
            let file =
                element_file(index, position, element.name()).ok_or(io::ErrorKind::InvalidInput)?;
            files.write(&file, png)?;
            ("file", file)
        }
        Err(skipped) => ("skipped", skipped.name().to_owned()),
    };
    Ok(json!({
        "name": element.name(),
        "rect": written(element.rect()),
        (member): noted,
    }))
}

/// `rect` as the manifest notes one.
fn written(rect: Rect) -> Json {
    json!({ "x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height })
}

/// `text` as the manifest notes it, written into `files` where it was shot.
fn shot_text(
    files: &mut impl Files,
    index: usize,
    position: usize,
    text: &Text,
) -> io::Result<Json> {
    let (member, noted) = match text.shot() {
        Ok(png) => {
            let file = text_file(index, position);
            files.write(&file, png)?;
            ("file", file)
        }
        Err(skipped) => ("skipped", skipped.name().to_owned()),
    };
    Ok(json!({
        "name": text.name(),
        "place": text.place().name(),
        "rect": written(text.rect()),
        "around": written(text.around()),
        "whole": text.is_whole(),
        (member): noted,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_named_by_its_page_its_position_and_a_name_a_file_may_have() {
        assert_eq!(page_file(0), "page-0.png");
        assert_eq!(page_file(12), "page-12.png");
        assert_eq!(text_file(3, 14), "page-3-text-14.png");
        assert_eq!(
            element_file(3, 1, "Hero_2.dark-mode").as_deref(),
            Some("page-3-1-Hero_2.dark-mode.png")
        );
        for name in [
            "", ".", "..", ".hidden", "a/b", "a\\b", "../up", "a b", "a\0",
        ] {
            assert_eq!(element_file(0, 0, name), None, "{name:?}");
        }
    }

    #[test]
    fn a_directory_is_made_where_it_is_not_there_and_written_into() {
        let scratch = lunarlight_testkit::Scratch::new("shots-output").unwrap();
        let root = scratch.path().join("out");
        let mut directory = Directory::at(root.join("deep/er")).unwrap();
        directory.write("page-0.png", b"png").unwrap();
        let written = std::fs::read_to_string(root.join("deep/er/page-0.png")).unwrap();
        assert_eq!(written, "png");
        Directory::at(root.join("deep/er")).unwrap();
        assert!(directory.write("missing/page.png", b"png").is_err());
        assert!(Directory::at(root.join("deep/er/page-0.png/under")).is_err());
    }
}
