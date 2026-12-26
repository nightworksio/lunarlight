//! `PyPI`, and any Python index serving the Simple API: a project's page,
//! as JSON (PEP 691) or as HTML (PEP 503), its files read into the
//! versions they are of.

use std::collections::BTreeMap;

use jiff::Timestamp;
use lunarlight_http::{MediaReading, Response, encode_segment, media};
use lunarlight_version::Scheme;
use lunarlight_xml::{Event, Options, Reader};
use serde::Deserialize;
use serde_json::Value;

use crate::answer::{json, moment_if_any};
use crate::error::{Error, Kind};
use crate::name::normalized_project;
use crate::release::Release;

/// The media type of the Simple API's JSON, at its first version.
pub(crate) const SIMPLE_JSON: &str = "application/vnd.pypi.simple.v1+json";

/// What a project's page is asked for as: the JSON of the Simple API's
/// first version, else its HTML, else the HTML of PEP 503, as PEP 691
/// asks a client to ask.
pub(crate) const ACCEPTED: &str = "application/vnd.pypi.simple.v1+json, application/vnd.pypi.simple.v1+html;q=0.2, text/html;q=0.01";

/// The major version of the Simple API that is read. An index answering
/// in another has changed what it means, and is not read (PEP 629).
const MAJOR: &str = "1";

/// How deep an index's HTML nests, which a project's page does no more
/// than a few levels.
const MOST_DEPTH: usize = 64;

/// What a distribution's file name ends in, the longest of a kind first.
const EXTENSIONS: [&str; 12] = [
    ".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".tar", ".tgz", ".tbz", ".zip", ".whl", ".egg",
    ".exe", ".msi",
];

/// The extensions whose files write more after the version, each part
/// after a `-`: a wheel's build, its Python, its ABI and its platform, and
/// an egg's Python and its platform.
const FIELDED: [&str; 2] = [".whl", ".egg"];

/// The path of `name`'s page: its name as PEP 503 normalizes it, between
/// slashes.
pub(crate) fn path(name: &str) -> String {
    format!("/{}/", encode_segment(&normalized_project(name)))
}

/// The page pypi.org shows `version` of `name` on.
pub(crate) fn page(name: &str, version: &str) -> String {
    format!(
        "https://pypi.org/project/{}/{}/",
        normalized_project(name),
        encode_segment(version)
    )
}

/// One file of a project's page, as either form writes it.
struct File {
    name: String,
    uploaded: Option<Timestamp>,
    yanked: bool,
}

/// What a page says: the versions it names, where it names them, and its
/// files.
struct Project {
    versions: Option<Vec<String>>,
    files: Vec<File>,
}

/// Each version of `name` with a file that is not yanked, published when
/// its first such file was uploaded where the page says; a version every
/// file of which is yanked, or that has none, is not found. The page is
/// read as the media type `response` says it is.
///
/// PEP 691 has an index name its page's version in its media type, and
/// refuses `application/json` as an alias because that names none. A host
/// of static files that sets no media type of an index's choosing answers
/// it all the same, so a page answered as it is read where the page itself
/// says what the media type does not, as [`from_plain_json`] tells.
///
/// # Errors
///
/// [`Kind::UnknownFormat`] where the page is of a media type, or of a
/// major version of the Simple API, that is not read, or is
/// `application/json` and is not the project's page, and
/// [`Kind::Malformed`] where it is not the page it says it is.
pub(crate) fn found(name: &str, response: &Response, body: &[u8]) -> Result<Vec<Release>, Error> {
    let media = response
        .media_type(MediaReading::Lenient)
        .ok_or_else(|| Error::new(Kind::UnknownFormat))?;
    let project = match media.essence() {
        SIMPLE_JSON | "application/vnd.pypi.simple.latest+json" => from_json(body)?,
        media::JSON => from_plain_json(name, body)?,
        "application/vnd.pypi.simple.v1+html"
        | "application/vnd.pypi.simple.latest+html"
        | "text/html" => from_html(body)?,
        _ => return Err(Error::new(Kind::UnknownFormat)),
    };
    let mut first: BTreeMap<String, (String, Option<Timestamp>)> = BTreeMap::new();
    let listed: Option<BTreeMap<String, &str>> = project.versions.as_ref().map(|versions| {
        versions
            .iter()
            .map(|version| (version.to_ascii_lowercase(), version.as_str()))
            .collect()
    });
    for file in project.files.iter().filter(|file| !file.yanked) {
        let version = match &listed {
            Some(listed) => listed_in(&file.name, listed).map(ToOwned::to_owned),
            None => written_in(&file.name, name),
        };
        let Some(version) = version else {
            continue;
        };
        let entry = first
            .entry(version.to_ascii_lowercase())
            .or_insert_with(|| (version, file.uploaded));
        entry.1 = match (entry.1, file.uploaded) {
            (Some(one), Some(two)) => Some(one.min(two)),
            (one, two) => one.or(two),
        };
    }
    Ok(first
        .into_values()
        .map(|(version, published)| Release::new(version, Scheme::Pep440, published))
        .collect())
}

/// Whether `api_version`, as a page writes the Simple API's version, is one
/// of [`MAJOR`].
///
/// # Errors
///
/// [`Kind::UnknownFormat`] where it is of another, or is no version.
fn read_version(api_version: &str) -> Result<(), Error> {
    let (major, minor) = api_version
        .split_once('.')
        .ok_or_else(|| Error::new(Kind::UnknownFormat))?;
    let numbered = minor.parse::<u32>().is_ok();
    if major != MAJOR || !numbered {
        return Err(Error::new(Kind::UnknownFormat));
    }
    Ok(())
}

/// A project's page as PEP 691 writes it in JSON; everything else in it is
/// passed over as it is read.
#[derive(Deserialize)]
struct Page {
    meta: Meta,
    name: Option<Value>,
    versions: Option<Vec<String>>,
    files: Vec<Listed>,
}

#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "api-version")]
    api_version: String,
}

#[derive(Deserialize)]
struct Listed {
    filename: String,
    #[serde(default, rename = "upload-time", deserialize_with = "moment_if_any")]
    upload_time: Option<Timestamp>,
    yanked: Option<Value>,
}

/// A JSON page's versions, where it names them (from the Simple API's
/// 1.1, PEP 700), and its files: each yanked where it says `true` or gives
/// a reason (PEP 592), and with its upload time where it gives one.
fn from_json(body: &[u8]) -> Result<Project, Error> {
    project_of(json(body)?)
}

/// A page answered as `application/json`, which says nothing of what it
/// holds: read as [`from_json`] reads one, where it is written as PEP 691
/// writes a project's page, with the version of the API it is of, its files,
/// and the name of the project asked for, `asked`, its spelling aside.
///
/// # Errors
///
/// [`Kind::UnknownFormat`] where it is not: it is some other JSON, or an
/// error of the host's.
fn from_plain_json(asked: &str, body: &[u8]) -> Result<Project, Error> {
    let unknown = || Error::new(Kind::UnknownFormat);
    let page: Page = json(body).map_err(|_| unknown())?;
    let named = page.name.as_ref().and_then(Value::as_str);
    if named.map(normalized_project) != Some(normalized_project(asked)) {
        return Err(unknown());
    }
    project_of(page)
}

/// What `page` says, where it is of a version of the API that is read.
fn project_of(page: Page) -> Result<Project, Error> {
    read_version(&page.meta.api_version)?;
    let files = page
        .files
        .into_iter()
        .map(|file| File {
            name: file.filename,
            uploaded: file.upload_time,
            yanked: !matches!(file.yanked, None | Some(Value::Null | Value::Bool(false))),
        })
        .collect();
    Ok(Project {
        versions: page.versions,
        files,
    })
}

/// An HTML page's files, as PEP 503 writes them: each anchor names a file
/// by its text, and is yanked where it carries `data-yanked` (PEP 592).
/// Its `pypi:repository-version` says which version of the API it is, and
/// is 1.0 where it says none (PEP 629). HTML names neither the versions
/// nor when a file was uploaded.
fn from_html(body: &[u8]) -> Result<Project, Error> {
    let text = std::str::from_utf8(body).map_err(|_| Error::new(Kind::Malformed))?;
    let mut reader = Reader::new(text, Options::new(MOST_DEPTH).html());
    let mut files = Vec::new();
    loop {
        let element = match reader.read().map_err(|_| Error::new(Kind::Malformed))? {
            Event::Start(element) => element,
            Event::Eof => break,
            _ => continue,
        };
        if element.local().eq_ignore_ascii_case("meta")
            && element.value("name") == Some("pypi:repository-version")
        {
            read_version(element.value("content").unwrap_or_default())?;
        }
        if !element.local().eq_ignore_ascii_case("a") {
            continue;
        }
        let yanked = element.attribute("data-yanked").is_some();
        let anchor = reader
            .complete(element)
            .map_err(|_| Error::new(Kind::Malformed))?;
        files.push(File {
            name: anchor.text().trim().to_owned(),
            uploaded: None,
            yanked,
        });
    }
    Ok(Project {
        versions: None,
        files,
    })
}

/// `filename` without the extension of a distribution it ends in, any
/// case, and the extension, where it ends in one.
fn stem(filename: &str) -> Option<(&str, &str)> {
    EXTENSIONS.iter().find_map(|extension| {
        let at = filename.len().checked_sub(extension.len())?;
        let ending = filename.get(at..)?;
        ending
            .eq_ignore_ascii_case(extension)
            .then(|| (filename.get(..at).unwrap_or_default(), *extension))
    })
}

/// The version of `listed`, each keyed in lower case, that the file
/// `filename` is of: the first after a `-` of its name, as long as it runs
/// to the next `-` or to the extension, so that a project's name with a
/// `-` in it reads as no version of it.
fn listed_in<'a>(filename: &str, listed: &BTreeMap<String, &'a str>) -> Option<&'a str> {
    let (stem, _) = stem(filename)?;
    let lower = stem.to_ascii_lowercase();
    lower.match_indices('-').find_map(|(start, _)| {
        let rest = lower.get(start.checked_add(1)?..)?;
        rest.match_indices('-')
            .map(|(end, _)| end)
            .chain([rest.len()])
            .find_map(|end| listed.get(rest.get(..end)?).copied())
    })
}

/// The version the file `filename` of the project `project` writes, where
/// a page names no versions: what follows the project's name, as PEP 503
/// normalizes both, and a `-`; up to the next `-` for a wheel or an egg,
/// which write more after it, and to the extension otherwise.
fn written_in(filename: &str, project: &str) -> Option<String> {
    let (stem, extension) = stem(filename)?;
    let project = normalized_project(project);
    let rest = stem.match_indices('-').find_map(|(at, _)| {
        if normalized_project(stem.get(..at)?) != project {
            return None;
        }
        stem.get(at.checked_add(1)?..)
    })?;
    let version = if FIELDED.contains(&extension) {
        rest.split('-').next().unwrap_or_default()
    } else {
        rest
    };
    (!version.is_empty()).then(|| version.to_owned())
}

#[cfg(test)]
mod tests;
