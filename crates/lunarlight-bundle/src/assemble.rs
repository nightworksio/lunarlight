//! The files of an app from what a build made: each named by its hash, the
//! page written with those names, each packed, and the list of them. It
//! reads and writes nothing, so what it answers is told by what it is handed.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use lunarlight_crypto::Digest;
use lunarlight_spa::{Coding, Entry, Keeping, Kind, List, Spa, media_of};

use crate::failed::{Failed, Step};
use crate::pack::packed;
use crate::sheet::{names, restyled, rewritten, texts};

/// The file the list is written as.
pub const LIST: &str = "list.json";

/// The file of Rust that embeds every other.
pub const FILES: &str = "files.rs";

/// The file the page is written as.
const PAGE: &str = "index.html";

/// How many hexadecimal digits of its SHA-256 a file is named by: 64 bits,
/// which two versions of one file do not share by chance.
const DIGITS: usize = 16;

/// What is said of a file whose extension names no type of a built app: its
/// bytes, which a browser runs as nothing.
const BYTES: &str = "application/octet-stream";

/// What a build made and was handed, before any of it is named.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Parts {
    /// What the app is called: its page writes the script that starts it as
    /// `/name.js`.
    pub name: String,
    /// The directory its scripts and its module are served from, `assets` for
    /// `/assets/name.js`: beside the page where it is empty.
    pub under: String,
    /// The module, bound and shrunk.
    pub module: Vec<u8>,
    /// The JavaScript that loads it, as `wasm-bindgen --target web` writes
    /// it.
    pub glue: String,
    /// Each snippet the glue imports, by the path it imports it by from
    /// beside itself, `snippets/<crate>/inline0.js`.
    pub snippets: BTreeMap<String, Vec<u8>>,
    /// The page, which names each file by the path it had before its hash,
    /// and each script by the `src` of an element.
    pub page: String,
    /// Each other file that is named by its hash, by the path the page, a
    /// stylesheet or a script writes, such as `/style.css`.
    pub hashed: BTreeMap<String, Vec<u8>>,
    /// Each file that keeps its name, by its path, such as `/robots.txt`.
    pub named: BTreeMap<String, Vec<u8>>,
}

/// An app's files, each by its name on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assembled {
    files: BTreeMap<String, Vec<u8>>,
    list: List,
    module: String,
}

impl Assembled {
    /// Each file by its name, the list and the file that embeds them among
    /// them.
    #[must_use]
    pub const fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    /// The list of them, as [`Spa::of`] reads one.
    #[must_use]
    pub const fn list(&self) -> &List {
        &self.list
    }

    /// The name of the module's file.
    #[must_use]
    pub fn module(&self) -> &str {
        &self.module
    }

    /// How many bytes a visitor downloads of the module: the smallest form
    /// of it.
    #[must_use]
    pub fn downloaded(&self) -> usize {
        let forms = ["", ".br", ".gz"];
        let sizes = forms.iter().filter_map(|form| {
            let file = self.files.get(&format!("{}{form}", self.module));
            file.map(Vec::len)
        });
        sizes.min().unwrap_or_default()
    }
}

/// The files of the app `parts` are, and their list.
///
/// The same parts make the same files, byte for byte.
///
/// # Errors
///
/// [`Step::Name`] where nothing names the script that starts the app or an
/// inline script does, the glue does not name its module, a file named by its
/// hash is named by nothing, or two files have one name; and [`Step::Check`]
/// where a server would not serve the app.
pub fn assemble(parts: &Parts) -> Result<Assembled, Failed> {
    let mut made = Made::default();
    let app = made.app(parts)?;
    let start = app.start.from.clone();
    // The start imports the glue, and that loads the module.
    let loaded = [app.glue.from.clone(), app.module.from.clone()];
    let file = app.module.to.trim_start_matches('/').to_owned();
    let mut known = vec![app.start, app.glue, app.module];

    let mut named = made.others(&parts.hashed, &mut known)?;
    from_files(&parts.page, &known)?;
    if !named.contains(&start) && !stands(&parts.page, &start) {
        let why = format!("the page names no `{start}`, so nothing starts the app");
        return Err(Failed::at(Step::Name, why));
    }
    let mut page = restyled(&parts.page, |address| found(&known, &mut named, address));
    for other in &known {
        match renamed(&page, &other.from, &other.to) {
            Some(with) => page = with,
            None if named.contains(&other.from) || loaded.contains(&other.from) => {}
            None => {
                let why = format!(
                    "neither the page nor a stylesheet or a script names `{}`, and nothing else finds a file named by its hash",
                    other.from
                );
                return Err(Failed::at(Step::Name, why));
            }
        }
    }
    for (path, bytes) in &parts.named {
        made.add(path, Keeping::Asked, bytes)?;
    }
    made.whole(&page, file)
}

/// Refuses a `page` that names a script of `known` in an inline one: the
/// app is started by files alone, so that it runs under a policy that lets
/// in the files of its origin and no script of the page's own text.
fn from_files(page: &str, known: &[Renamed]) -> Result<(), Failed> {
    let inline = texts(page, "script");
    let inline: Vec<&str> = inline.into_iter().filter_map(|at| page.get(at)).collect();
    let mut scripts = known.iter().filter(|it| is_script(&it.from));
    match scripts.find(|it| inline.iter().any(|text| stands(text, &it.from))) {
        Some(script) => {
            let path = &script.from;
            let why = format!(
                "an inline script of the page names `{path}`, and a policy of the origin's files alone stops it: write `<script type=\"module\" src=\"{path}\"></script>`, and give what more the page does as a script of its own with --asset"
            );
            Err(Failed::at(Step::Name, why))
        }
        None => Ok(()),
    }
}

/// The script that starts the app whose glue is the file `glue` beside it.
///
/// It hands on what the glue does, so that a script of the page's own that
/// imports from it finds the app started.
fn starting(glue: &str) -> String {
    format!("import start from './{glue}';\nexport * from './{glue}';\n\nawait start();\n")
}

/// A file's path before its hash and with it.
struct Renamed {
    from: String,
    to: String,
}

/// The files that are the app itself.
struct App {
    start: Renamed,
    glue: Renamed,
    module: Renamed,
}

/// The files as they are made.
#[derive(Default)]
struct Made {
    files: BTreeMap<String, Vec<u8>>,
    /// What the list says of each but the page, by its path.
    listed: BTreeMap<String, (Keeping, Entry)>,
}

impl Made {
    /// Adds the module, the snippets, the glue that loads both and the script
    /// that starts them, each with the name of the one before it written in.
    fn app(&mut self, parts: &Parts) -> Result<App, Failed> {
        let name = &parts.name;
        let at = |file: &str| match parts.under.as_str() {
            "" => format!("/{file}"),
            under => format!("/{under}/{file}"),
        };
        let module = format!("{name}_bg.wasm");
        let hashed = hashed_name(&module, &parts.module);
        let mut glue = renamed(&parts.glue, &module, &hashed).ok_or_else(|| {
            let why = format!("the glue names no `{module}`, which it loads");
            Failed::at(Step::Name, why)
        })?;
        let module = self.hashed(&at(&module), &parts.module)?;
        for (path, bytes) in &parts.snippets {
            let file = path.rsplit_once('/').map_or(path.as_str(), |(_, it)| it);
            let hashed = hashed_name(file, bytes);
            glue = imported(&glue, path, &hashed);
            self.once(&at(&hashed), Keeping::Year, bytes)?;
        }
        let file = format!("{name}_glue.js");
        let beside = hashed_name(&file, glue.as_bytes());
        let glue = self.hashed(&at(&file), glue.as_bytes())?;
        let start = starting(&beside);
        let start = self.hashed(&at(&format!("{name}.js")), start.as_bytes())?;
        Ok(App {
            start,
            glue,
            module,
        })
    }

    /// Adds each file of `hashed` named by its hash, each one's name before
    /// and after to `known`, and answers the names a stylesheet or a script
    /// wrote.
    ///
    /// A stylesheet names pictures, fonts and the stylesheets it imports, and
    /// a script any file, so each has its name before one that names it.
    fn others(
        &mut self,
        hashed: &BTreeMap<String, Vec<u8>>,
        known: &mut Vec<Renamed>,
    ) -> Result<Vec<String>, Failed> {
        let mut named = Vec::new();
        let (styles, rest): (Vec<_>, Vec<_>) = hashed
            .iter()
            .partition(|(path, _)| path.rsplit_once('.').is_some_and(|(_, it)| it == "css"));
        let (scripts, rest): (Vec<_>, Vec<_>) =
            rest.into_iter().partition(|(path, _)| is_script(path));
        for (path, bytes) in rest {
            known.push(self.hashed(path, bytes)?);
        }
        self.in_turn("stylesheets", styles, known, names, |sheet, at, known| {
            rewritten(sheet, at, |address| found(known, &mut named, address))
        })?;
        let held = |script: &str, _: &str, path: &str| stands(script, path);
        self.in_turn("scripts", scripts, known, held, |script, _, known| {
            let mut script = script.to_owned();
            for other in known {
                if let Some(with) = renamed(&script, &other.from, &other.to) {
                    named.push(other.from.clone());
                    script = with;
                }
            }
            script
        })?;
        Ok(named)
    }

    /// Adds each of `texts`, which are of one `kind`, once those it `names`
    /// have their hashes, as `write` writes it with the names that are
    /// `known` by then.
    fn in_turn(
        &mut self,
        kind: &str,
        texts: Vec<(&String, &Vec<u8>)>,
        known: &mut Vec<Renamed>,
        names: impl Fn(&str, &str, &str) -> bool,
        mut write: impl FnMut(&str, &str, &[Renamed]) -> String,
    ) -> Result<(), Failed> {
        let mut left: Vec<(&String, String)> = Vec::new();
        for (path, bytes) in texts {
            let text = String::from_utf8(bytes.clone())
                .map_err(|_| Failed::at(Step::Name, format!("`{path}` is no text in UTF-8")))?;
            left.push((path, text));
        }
        // Each turn takes one out, so there are as many as there are texts.
        for _ in 0..left.len() {
            let waits = |at: &str, text: &str| {
                let mut paths = left.iter().map(|(path, _)| path);
                paths.any(|path| names(text, at, path))
            };
            let next = left.iter().position(|(at, text)| !waits(at, text));
            let Some(next) = next else {
                let paths: Vec<String> = left.iter().map(|(at, _)| format!("`{at}`")).collect();
                let why = format!(
                    "{kind} name each other, so none has its hash first: {}",
                    paths.join(", ")
                );
                return Err(Failed::at(Step::Name, why));
            };
            let (path, text) = left.remove(next);
            let text = write(&text, path, known);
            known.push(self.hashed(path, text.as_bytes())?);
        }
        Ok(())
    }

    /// Adds `bytes` as the file at `path`, named by its hash.
    fn hashed(&mut self, path: &str, bytes: &[u8]) -> Result<Renamed, Failed> {
        let to = hashed_name(path, bytes);
        self.add(&to, Keeping::Year, bytes)?;
        Ok(Renamed {
            from: path.to_owned(),
            to,
        })
    }

    /// Adds `bytes` as the file at `path`, but where the same file is there:
    /// two crates may bring one snippet.
    fn once(&mut self, path: &str, kept: Keeping, bytes: &[u8]) -> Result<(), Failed> {
        let there = self.files.get(path.trim_start_matches('/'));
        if there.is_some_and(|there| there == bytes) {
            return Ok(());
        }
        self.add(path, kept, bytes)
    }

    /// Adds `bytes` as the file at `path`, kept as `kept` says, with each
    /// form it is packed in.
    fn add(&mut self, path: &str, kept: Keeping, bytes: &[u8]) -> Result<(), Failed> {
        let entry = self.entry(path.trim_start_matches('/'), bytes)?;
        self.listed.insert(path.to_owned(), (kept, entry));
        Ok(())
    }

    /// What the list says of the file `name` of `bytes`, which is written
    /// with each form it is packed in.
    fn entry(&mut self, name: &str, bytes: &[u8]) -> Result<Entry, Failed> {
        let mut entry = Entry::of(name, bytes);
        self.write(name.to_owned(), bytes.to_vec())?;
        for (coding, ending) in [(Coding::Brotli, "br"), (Coding::Gzip, "gz")] {
            if let Some(packed) = packed(coding, bytes) {
                let name = format!("{name}.{ending}");
                entry = entry.packed(coding, &name, &packed);
                self.write(name, packed)?;
            }
        }
        Ok(entry)
    }

    /// Keeps `bytes` as the file `name`.
    fn write(&mut self, name: String, bytes: Vec<u8>) -> Result<(), Failed> {
        if !is_below(&name) {
            let why = if is_hidden(&name) {
                format!(
                    "`{name}` has a part that begins with a dot, as a file of settings or of secrets does, and only what is below `/{WELL_KNOWN}` is served so"
                )
            } else {
                format!("`{name}` is no path of a file below the app's directory")
            };
            return Err(Failed::at(Step::Name, why));
        }
        if self.files.contains_key(&name) || [LIST, FILES].contains(&name.as_str()) {
            let why = format!("two files are named `{name}`");
            return Err(Failed::at(Step::Name, why));
        }
        self.files.insert(name, bytes);
        Ok(())
    }

    /// The whole of the app, whose page is `page` and whose module is the
    /// file `module`.
    fn whole(mut self, page: &str, module: String) -> Result<Assembled, Failed> {
        let entry = self.entry(PAGE, page.as_bytes())?;
        let mut list = List::new(entry);
        for (path, (kept, entry)) in self.listed {
            let media = media_of(&path).unwrap_or(BYTES);
            list = list.with(&path, media, kept, entry);
        }
        let mut files = self.files;
        // The server's own reading of it: what it refuses is found here, and
        // not as an application starts. What the page loads from another
        // origin is the application's to name, and is looked for last.
        let checked =
            Spa::of(&list, |name| files.get(name).cloned()).and_then(|spa| spa.path("/").site());
        if let Err(error) = checked
            && error.reason() != Kind::Outside
        {
            return Err(Failed::at(Step::Check, error.to_string()));
        }
        files.insert(FILES.to_owned(), embedding(&list).into_bytes());
        files.insert(LIST.to_owned(), list.write().into_bytes());
        Ok(Assembled {
            files,
            list,
            module,
        })
    }
}

/// Where a site keeps what a program looks for at one address on every site
/// (RFC 8615): whom to tell of a fault, or which app of a phone is its own.
const WELL_KNOWN: &str = ".well-known/";

/// Whether `name` is a path of a file below a directory on any system: each
/// segment of letters, digits, `.`, `_`, `-` and `~`, and none that is
/// nothing or begins with a dot.
///
/// A name with a dot first is one a system hides: `.env`, `.git/config` and
/// `.htpasswd` hold settings and secrets, and one that is handed over is
/// there by mistake. [`WELL_KNOWN`] is the one directory a site has of that
/// name to be read by all, at its root alone.
pub(crate) fn is_below(name: &str) -> bool {
    let below = name.strip_prefix(WELL_KNOWN).unwrap_or(name);
    below.split('/').all(|segment| {
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"._-~".contains(&byte);
        !segment.is_empty() && !segment.starts_with('.') && segment.bytes().all(plain)
    })
}

/// Whether a segment of `name` begins with a dot, and is not one that leads
/// to a directory.
fn is_hidden(name: &str) -> bool {
    let mut segments = name.split('/');
    segments.any(|segment| segment.starts_with('.') && !matches!(segment, "." | ".."))
}

/// `path` with the hash of `bytes` in its file's name, before its extension.
fn hashed_name(path: &str, bytes: &[u8]) -> String {
    let hash: String = Digest::of(bytes).hex().chars().take(DIGITS).collect();
    let directory = path.rfind('/').map_or(0, |at| at.saturating_add(1));
    let (before, file) = path.split_at(directory);
    match file.rsplit_once('.') {
        Some((stem, extension)) => format!("{before}{stem}-{hash}.{extension}"),
        None => format!("{before}{file}-{hash}"),
    }
}

/// The name with its hash of the file at `path`, where it is one of `others`,
/// which is then `named`.
fn found(others: &[Renamed], named: &mut Vec<String>, path: &str) -> Option<String> {
    let other = others.iter().find(|other| other.from == path)?;
    named.push(other.from.clone());
    Some(other.to.clone())
}

/// Whether the file at `path` is a script.
fn is_script(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, it)| matches!(it, "js" | "mjs"))
}

/// What an address stands between, in a page or in a script.
const QUOTES: [char; 3] = ['"', '\'', '`'];

/// Whether `path` stands whole in `text` between two quotes of one kind.
fn stands(text: &str, path: &str) -> bool {
    let mut quotes = QUOTES.iter();
    quotes.any(|quote| text.contains(&format!("{quote}{path}{quote}")))
}

/// `text` with `from` written as `to` wherever it stands whole between two
/// quotes of one kind, or nothing where it stands nowhere so.
fn renamed(text: &str, from: &str, to: &str) -> Option<String> {
    let mut found = text.to_owned();
    for quote in QUOTES {
        found = found.replace(
            &format!("{quote}{from}{quote}"),
            &format!("{quote}{to}{quote}"),
        );
    }
    (found != text).then_some(found)
}

/// `glue` importing the snippet at `path` as the file `to` beside it.
///
/// The path stands in the glue twice: after `from`, where a browser loads it,
/// and as the name the module knows its import by, which stays.
fn imported(glue: &str, path: &str, to: &str) -> String {
    let mut glue = glue.to_owned();
    for quote in ['"', '\''] {
        let from = format!("from {quote}./{path}{quote}");
        glue = glue.replace(&from, &format!("from {quote}./{to}{quote}"));
    }
    glue
}

/// The Rust that embeds the files of `list`: the list, and each file by its
/// name.
fn embedding(list: &List) -> String {
    let mut text = String::from(
        "// Written by lunarlight-bundle. Build the app again, and do not edit this file.\n\n\
         /// The list of the app's files, as `lunarlight_spa::List` reads it.\n\
         pub const LIST: &str = include_str!(\"list.json\");\n\n\
         /// The bytes of the file `name`, where the list names it.\n\
         pub fn read(name: &str) -> Option<&'static [u8]> {\n    Some(match name {\n",
    );
    for name in list.names() {
        // A text is written to without fail.
        let _ = writeln!(text, "        {name:?} => include_bytes!({name:?}),");
    }
    text.push_str("        _ => return None,\n    })\n}\n");
    text
}

#[cfg(test)]
mod tests;
