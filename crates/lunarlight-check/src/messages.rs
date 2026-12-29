//! The messages tier: what a project says to people, in every language it
//! is said in, held to its catalogs.

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use lunarlight_catalog::{
    Catalog, Code, Finding as Found, Limits, SETTINGS, SOURCE, agreed, check, dropped,
};
use lunarlight_doctor::{Finding, Report};

use crate::Tools;
use crate::checks::{failed, missing};
use crate::tools::Ran;

/// What the messages tier does with which catalogs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Messages {
    /// Whether the code of the messages is written where it is not what
    /// they are written as, and not only named.
    pub write: bool,
    /// Whether work a translator has yet to do fails the tier, for a
    /// release that is to be whole in every language.
    pub strict: bool,
    /// The commit or the tag each catalog is compared with, such as the
    /// last release: an id said or retired there is a message here, or is
    /// listed as retired.
    pub since: Option<String>,
    /// The directories of the catalogs, relative to the directory checked,
    /// or none for every `messages` directory git knows that has a
    /// `catalog.toml`.
    pub directories: Vec<String>,
}

/// The messages tier over the project `tools` run in: each catalog read
/// and checked by `lunarlight-catalog`, and the code its settings name held
/// to what its messages are written as. Each catalog is a check of its own,
/// and the catalogs together one more: an English text two of them say is
/// put into each language one way, but for a pair one keeps apart.
#[must_use]
pub fn messages(tools: &Tools, messages: &Messages) -> Report {
    let mut report = Report::new("lunarlight-check messages");
    let catalogs = match catalogs(tools, &messages.directories) {
        Ok(catalogs) => catalogs,
        Err(unlisted) => {
            report.push("messages", "The catalogs", *unlisted);
            return report;
        }
    };
    if catalogs.is_empty() {
        let none = "git knows no messages/catalog.toml in the project";
        report.push("messages", "The catalogs", Finding::skip(none));
    }
    let project = project(tools);
    let mut known = Vec::new();
    for (directory, files) in &catalogs {
        let held = read(tools, files, directory).and_then(|catalog| {
            let held = held(tools, &project, directory, &catalog, messages);
            known.push(catalog);
            held
        });
        report.push(
            "messages",
            directory.as_str(),
            held.unwrap_or_else(|broken| *broken),
        );
    }
    if known.len() > 1 {
        let known: Vec<&Catalog> = known.iter().collect();
        report.push("messages", "The catalogs together", together(&known));
    }
    report
}

/// What is said of `catalogs` together: that each English text two of them
/// say is put into a language one way, or where it is not.
fn together(catalogs: &[&Catalog]) -> Finding {
    let found = agreed(catalogs);
    if found.is_empty() {
        return Finding::ok("each English text is said one way in each language");
    }
    let differ = Finding::fail(
        format!("{} of one English said two ways", counted(found.len())),
        "a person reads another sentence for the same thing, by which part of the program said it",
        "translate each as the other catalog does, or keep the pair apart in catalog.toml and say why",
    );
    differ.shown("found", listed(&found))
}

/// The directory of the repository `tools` run in, with every link in its path
/// followed: a catalog may be of one crate of it, and its code in another
/// package.
fn project(tools: &Tools) -> PathBuf {
    let top = tools.run("git", &["rev-parse", "--show-toplevel"]);
    let top = top.as_ref().and_then(Ran::answer).map_or_else(
        || tools.directory().to_path_buf(),
        |answer| PathBuf::from(answer.trim_end_matches(['\r', '\n'])),
    );
    top.canonicalize().unwrap_or(top)
}

/// The files of each catalog, by its directory: of each of `named`, or of
/// every one git knows. A file that is new and not ignored is known too, so
/// a catalog is checked before it is committed.
fn catalogs(
    tools: &Tools,
    named: &[String],
) -> Result<BTreeMap<String, Vec<String>>, Box<Finding>> {
    let mut words = [
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
    ]
    .map(str::to_owned)
    .to_vec();
    let mut catalogs = BTreeMap::new();
    if named.is_empty() {
        words.push(":(glob)**/messages/*.toml".to_owned());
    }
    for directory in named {
        // git names a file without the `./` it was asked for with.
        let directory = directory.trim_start_matches("./").trim_end_matches('/');
        words.push(format!(":(glob){directory}/*.toml"));
        catalogs.insert(directory.to_owned(), Vec::new());
    }
    let Some(ran) = tools.run("git", &words) else {
        return Err(Box::new(missing("git", "The catalogs")));
    };
    let Some(listed) = ran.answer() else {
        let unlisted = Finding::fail(
            "git cannot list the project's catalogs",
            "no message is checked",
            "run the check in a git repository",
        );
        return Err(Box::new(failed(unlisted, &ran)));
    };
    let files = listed.split('\0').filter_map(|file| file.rsplit_once('/'));
    for (directory, name) in files {
        let known: &mut Vec<String> = catalogs.entry(directory.to_owned()).or_default();
        known.push(name.to_owned());
    }
    if named.is_empty() {
        catalogs.retain(|_, files| files.iter().any(|name| name == SETTINGS));
    }
    Ok(catalogs)
}

/// The catalog in `directory` of the project, whose files are `names`, or
/// why it is not read.
fn read(tools: &Tools, names: &[String], directory: &str) -> Result<Catalog, Box<Finding>> {
    let place = tools.directory().join(directory);
    let mut files = Vec::new();
    for name in names {
        let text = text(&place.join(name)).map_err(|why| unread(format!("{name}: {why}")))?;
        files.push((name.as_str(), text));
    }
    let files = files.iter().map(|(name, text)| (*name, text.as_str()));
    Catalog::read(files, Limits::new())
        .map_err(|error| unread(error.with_path().to_string()))
}

/// What is said of `catalog`, in `directory` of the project in the
/// repository in `root`: that it holds, or else why it does not.
fn held(
    tools: &Tools,
    root: &Path,
    directory: &str,
    catalog: &Catalog,
    messages: &Messages,
) -> Result<Finding, Box<Finding>> {
    let place = tools.directory().join(directory);
    if let Some(since) = &messages.since {
        kept(tools, directory, catalog, since)?;
    }
    let codes = catalog.code().map_err(|found| {
        let faulty = Finding::fail(
            format!("{} of what the catalog says is wrong", counted(found.len())),
            "a person would be told something else than was meant, or nothing",
            "correct each place named",
        );
        Box::new(faulty.shown("found", listed(&found)))
    })?;
    code(root, &place, &codes, messages.write)?;
    let left: Vec<Found> = check(catalog);
    if left.is_empty() {
        return Ok(Finding::ok("every message holds in every language"));
    }
    let what = format!("{} left to a translator", counted(left.len()));
    let means = "each is shown in English until it is done";
    let todo = "translate what is missing or stale, and have a reader of the language approve it";
    let said = if messages.strict {
        Finding::fail(what, means, todo)
    } else {
        Finding::warn(what, means, todo)
    };
    Ok(said.shown("found", listed(&left)))
}

/// The text of `file`, of which no more is read than a catalog's file holds,
/// however long it is, or why it is not read.
fn text(file: &Path) -> Result<String, String> {
    let most = Limits::new().most_bytes();
    let more = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
    let bytes = bytes(file, more).map_err(|error| error.to_string())?;
    if bytes.len() > most {
        return Err(format!("the file is longer than {most} bytes"));
    }
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

/// What `file` holds, `most` bytes of it at most.
fn bytes(file: &Path, most: u64) -> std::io::Result<Vec<u8>> {
    let mut held = Vec::new();
    let file = OpenOptions::new().read(true).open(file)?;
    file.take(most).read_to_end(&mut held)?;
    Ok(held)
}

/// Holds `now`, the catalog in `directory`, to the ids it had at `since`:
/// each is a message still, or is listed as retired. A catalog that was not
/// there then had none.
fn kept(tools: &Tools, directory: &str, now: &Catalog, since: &str) -> Result<(), Box<Finding>> {
    let files = [SETTINGS, SOURCE].map(|name| format!("{directory}/{name}"));
    let [settings, source] = &files;
    // A line for each file: its mode, its type, its object and its size, and
    // after a tab its name.
    let there = asked(tools, &["ls-tree", "-z", "--long", since, settings, source])?;
    if there.is_empty() {
        return Ok(());
    }
    let most = Limits::new().most_bytes();
    let mut sizes = there.split_terminator('\0').map(|line| {
        let (about, _) = line.split_once('\t').unwrap_or((line, ""));
        about
            .split_whitespace()
            .next_back()
            .map(str::parse::<usize>)
    });
    // Its size is asked first, as a file is handed over whole.
    if !sizes.all(|size| matches!(size, Some(Ok(size)) if size <= most)) {
        let error = format!("a file of the catalog is longer than {most} bytes, or is no file");
        return Err(as_it_was(since, error));
    }
    let [settings, source] = files.map(|file| format!("{since}:./{file}"));
    let settings = asked(tools, &["show", &settings])?;
    let source = asked(tools, &["show", &source])?;
    let files = [(SETTINGS, settings.as_str()), (SOURCE, source.as_str())];
    let before = Catalog::read(files, Limits::new())
        .map_err(|error| as_it_was(since, error.with_path().to_string()))?;
    let found = dropped(&before, now);
    if found.is_empty() {
        return Ok(());
    }
    let gone = Finding::fail(
        format!("an id the catalog had at {since} is listed nowhere"),
        "a log or an older client may hold an id nothing explains",
        "list each under [retired] in catalog.toml, with its successor",
    );
    Err(Box::new(gone.shown("found", listed(&found))))
}

/// Why the catalog cannot be read as it was at `since`, which `error` says.
fn as_it_was(since: &str, error: String) -> Box<Finding> {
    let unread = Finding::fail(
        format!("the catalog cannot be read as it was at {since}"),
        "whether an id was dropped since is not known",
        "name a later commit after --since",
    );
    Box::new(unread.shown("error", error))
}

/// What git answers `words` with.
fn asked(tools: &Tools, words: &[&str]) -> Result<String, Box<Finding>> {
    let ran = tools.run("git", words);
    let ran = ran.ok_or_else(|| Box::new(missing("git", "The catalogs")))?;
    if let Some(answer) = ran.answer() {
        return Ok(answer.to_owned());
    }
    let unanswered = Finding::fail(
        "git cannot read the catalog as it was",
        "whether an id was dropped since is not known",
        "fetch the commit named after --since, with its tag",
    );
    Err(Box::new(failed(unanswered, &ran)))
}

/// The files beside the catalog in `place` held to `codes`, or written as
/// them where `write` says so.
///
/// A catalog names the files it is written to, and one may come from a
/// stranger's branch. So nothing outside `project` is read or written, and
/// nothing is written over but what was written from a catalog, or is empty.
fn code(project: &Path, place: &Path, codes: &[Code], write: bool) -> Result<(), Box<Finding>> {
    // A catalog's settings name a file from the directory above it.
    let home = place.parent().unwrap_or(place);
    let mut other = Vec::new();
    for code in codes {
        let file = home.join(code.file());
        if !is_within(project, &file) {
            let outside = Finding::fail(
                "the catalog names a file of code that is not the project's",
                "the file is neither read nor written",
                "name a file of the repository that is no link, from the directory above the catalog",
            );
            return Err(Box::new(outside.shown("file", code.file())));
        }
        let held = bytes(&file, u64::MAX).ok();
        if held.as_deref() == Some(code.text().as_bytes()) {
            continue;
        }
        if write {
            let held = held.unwrap_or_default();
            if !held.is_empty() && !Code::is_written(&String::from_utf8_lossy(&held)) {
                let theirs = Finding::fail(
                    "a file the code of the messages goes to was not written from a catalog",
                    "it is left as it is, and the code is not written",
                    "name another file in catalog.toml, or empty this one if nobody needs it",
                );
                return Err(Box::new(theirs.shown("file", code.file())));
            }
            std::fs::write(&file, code.text()).map_err(|error| {
                let unwritten = Finding::fail(
                    "the code of the messages cannot be written",
                    "the code says something else than the catalog",
                    "make the file one the command may write",
                );
                Box::new(unwritten.shown("error", format!("{}: {error}", code.file())))
            })?;
        } else {
            other.push(code.file());
        }
    }
    if other.is_empty() {
        return Ok(());
    }
    let edited = Finding::fail(
        "the code beside the catalog is not what its messages are written as",
        "the program says something else than the catalog",
        "run `lunarlight-check messages --write`, and commit what it writes",
    );
    Err(Box::new(edited.shown("files", other.join("\n"))))
}

/// Whether `file` is one below `project`, a directory with no link in its path:
/// it is no link itself, and its directory leads there with every link in it
/// followed.
fn is_within(project: &Path, file: &Path) -> bool {
    // Nothing can be written where there is no directory.
    let leads = |directory: &Path| {
        let real = directory.canonicalize().ok();
        real.is_none_or(|real| real.starts_with(project))
    };
    !file.is_symlink() && file.parent().is_some_and(leads)
}

/// Why a catalog is not read, which `error` says.
fn unread(error: String) -> Box<Finding> {
    let unread = Finding::fail(
        "the catalog cannot be read",
        "none of its messages is checked",
        "correct the file where it says",
    );
    Box::new(unread.shown("error", error))
}

/// Each of `found` on a line of its own.
fn listed(found: &[Found]) -> String {
    let lines: Vec<String> = found.iter().map(ToString::to_string).collect();
    lines.join("\n")
}

/// `count` places, as a sentence begins with them.
fn counted(count: usize) -> String {
    match count {
        1 => "1 place".to_owned(),
        _ => format!("{count} places"),
    }
}
