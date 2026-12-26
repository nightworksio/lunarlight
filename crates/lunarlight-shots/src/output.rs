//! What a run leaves behind: a PNG for each page and each element shot,
//! and a manifest that says which file is what.

use std::io;
use std::path::PathBuf;

use lunarlight_browser::{Element, Failed, Page, Protocol, is_name};
use serde_json::{Value as Json, json};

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

/// What a run came to, as it is written into [`MANIFEST`].
#[derive(Debug)]
pub struct Manifest {
    protocol: Protocol,
    pages: Vec<Json>,
    failed: Vec<Json>,
}

impl Manifest {
    /// The manifest of a run over `protocol`, with nothing shot yet.
    #[must_use]
    pub const fn new(protocol: Protocol) -> Self {
        Self {
            protocol,
            pages: Vec::new(),
            failed: Vec::new(),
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
        self.pages.push(json!({
            "index": page.index(),
            "url": page.url().shown(),
            "width": page.width(),
            "height": page.height(),
            "truncated": page.truncated(),
            "file": whole,
            "elements": elements,
        }));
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

    /// How many pages were shot, and how many were not.
    #[must_use]
    pub fn counts(&self) -> (usize, usize) {
        (self.pages.len(), self.failed.len())
    }

    /// The manifest as JSON, a line for each value's member.
    #[must_use]
    pub fn written(&self) -> String {
        let manifest = json!({
            "protocol": self.protocol.name(),
            "pages": self.pages,
            "failed": self.failed,
        });
        format!("{manifest:#}\n")
    }
}

/// `element` as the manifest notes it, written into `files` where it was
/// shot.
fn shot(
    files: &mut impl Files,
    index: usize,
    position: usize,
    element: &Element,
) -> io::Result<Json> {
    let rect = element.rect();
    let mut noted = json!({
        "name": element.name(),
        "rect": { "x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height },
    });
    match element.shot() {
        Ok(png) => {
            // The run takes no name a file may not have, and none is
            // written here that it would not take.
            let file =
                element_file(index, position, element.name()).ok_or(io::ErrorKind::InvalidInput)?;
            files.write(&file, png)?;
            noted["file"] = Json::String(file);
        }
        Err(skipped) => noted["skipped"] = Json::String(skipped.name().to_owned()),
    }
    Ok(noted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_named_by_its_page_its_position_and_a_name_a_file_may_have() {
        assert_eq!(page_file(0), "page-0.png");
        assert_eq!(page_file(12), "page-12.png");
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
