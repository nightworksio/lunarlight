//! A text of metrics read, in the grammar of Prometheus' own readers.
//!
//! The two formats differ in what may stand between two tokens. The text
//! format takes blanks and tabs anywhere, skips blank lines and any comment
//! that is not `HELP` or `TYPE`, and needs no comma between labels.
//! `OpenMetrics` takes one space where the format writes one and none
//! elsewhere, and ends with `# EOF`.

use std::collections::BTreeMap;

use crate::error::{Error, Kind};
use crate::family::{Exemplar, Family, MetricType, Part, Sample, Value};
use crate::{Format, Limits, number};

/// The label Prometheus holds a metric's name in, which no text may give
/// beside it.
pub(crate) const NAME: &str = "__name__";

/// What ends a text of `OpenMetrics`.
const END: &str = "# EOF";

/// How a text is read: in which format, within which limits, and how a
/// bucket's bound and a quantile are spelled.
///
/// [`read`] is the same with the spelling Prometheus stores.
///
/// ```
/// use lunarlight_exposition::{Format, Reading};
///
/// let text = b"# TYPE wait histogram\nwait_bucket{le=\"10\"} 3\n";
/// let reading = Reading::new(Format::Text);
/// let stored = reading.read(text)?;
/// assert_eq!(stored[0].samples()[0].labels()[0].1, "10.0");
///
/// let written = reading.as_written().read(text)?;
/// assert_eq!(written[0].samples()[0].labels()[0].1, "10");
/// # Ok::<(), lunarlight_exposition::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Reading {
    format: Format,
    limits: Limits,
    as_written: bool,
}

impl Reading {
    /// A text in `format`, within the reader's own limits, with the bound of
    /// a bucket and a quantile spelled as Prometheus stores them.
    #[must_use]
    pub const fn new(format: Format) -> Self {
        Self {
            format,
            limits: Limits::new(),
            as_written: false,
        }
    }

    /// The same, within `limits`.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The same, with every label as the exporter wrote it, a bucket's `le`
    /// and a summary's `quantile` too: `10` stays `10`.
    ///
    /// Prometheus respells the two since its version 3, as it stored `10` of
    /// a scrape in text and `10.0` of the same one in protocol buffers, and
    /// one series had two names. What keeps series under the names a scrape
    /// gave them, as Prometheus 2 did of a text, asks for this.
    #[must_use]
    pub const fn as_written(mut self) -> Self {
        self.as_written = true;
        self
    }

    /// `text` as the families it holds, as [`read`] answers them.
    ///
    /// # Errors
    ///
    /// [`Error`], as [`read`] answers it.
    pub fn read(self, text: &[u8]) -> Result<Vec<Family>, Error> {
        families(text, self)
    }
}

/// `text`, in `format`, as the families it holds, in the order each is
/// first named, read within `limits`.
///
/// The bound of a bucket and the quantile of a summary are spelled as
/// Prometheus stores them; [`Reading::as_written`] leaves them.
///
/// A family named again later in the text is the same family. A blank or a
/// line end that `format` takes is as Prometheus' readers take it, and so
/// are a last line with no line end in the text format and none in
/// `OpenMetrics` after its `# EOF`.
///
/// # Errors
///
/// [`Error`], which names the byte and its line, at the first fault.
/// Prometheus takes nothing from a text with one, so nothing is answered.
pub fn read(text: &[u8], format: Format, limits: Limits) -> Result<Vec<Family>, Error> {
    Reading::new(format).limits(limits).read(text)
}

/// `text` as `reading` reads it.
fn families(text: &[u8], reading: Reading) -> Result<Vec<Family>, Error> {
    let limits = reading.limits;
    if text.len() > limits.most_bytes() {
        let kind = Kind::TooLarge {
            most: limits.most_bytes(),
        };
        return Err(Error::in_bytes(kind, text, limits.most_bytes()));
    }
    let text = std::str::from_utf8(text)
        .map_err(|error| Error::in_bytes(Kind::NotText, text, error.valid_up_to()))?;
    let mut reader = Reader {
        text,
        at: 0,
        format: reading.format,
        limits,
        as_written: reading.as_written,
        families: Vec::new(),
        named: BTreeMap::new(),
        current: None,
        samples: 0,
    };
    match reader.run() {
        Ok(()) => Ok(reader.families),
        Err((kind, at)) => Err(Error::new(kind, text, at)),
    }
}

/// What is wrong and the byte it is at, before the line is counted.
type Fault = (Kind, usize);

/// A text being read.
struct Reader<'t> {
    text: &'t str,
    /// The byte that is read next.
    at: usize,
    format: Format,
    limits: Limits,
    /// Whether a bound and a quantile stay as they are spelled.
    as_written: bool,
    families: Vec<Family>,
    /// Where in `families` each name is.
    named: BTreeMap<String, usize>,
    /// The family the last line was of.
    current: Option<usize>,
    /// How many samples every family has together.
    samples: usize,
}

impl<'t> Reader<'t> {
    /// Reads every line.
    fn run(&mut self) -> Result<(), Fault> {
        match self.format {
            Format::Text => {
                self.blanks();
                // Each line is a byte long at least.
                for _ in 0..self.rest().len() {
                    if self.rest().is_empty() {
                        break;
                    }
                    self.text_line()?;
                    self.blanks();
                }
                Ok(())
            }
            Format::OpenMetrics => {
                for _ in 0..self.rest().len() {
                    if self.rest().is_empty() || self.rest().starts_with(END) {
                        break;
                    }
                    self.open_line()?;
                }
                if !self.eat(END) {
                    return Err((Kind::NoEnd, self.at));
                }
                self.eat("\n");
                if self.rest().is_empty() {
                    Ok(())
                } else {
                    Err((Kind::AfterEnd, self.at))
                }
            }
        }
    }

    /// What is not read yet.
    fn rest(&self) -> &'t str {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// Goes past `bytes` bytes.
    const fn skip(&mut self, bytes: usize) {
        self.at = self.at.saturating_add(bytes);
    }

    /// Goes past `token` where the text goes on with it.
    fn eat(&mut self, token: &str) -> bool {
        let there = self.rest().starts_with(token);
        if there {
            self.skip(token.len());
        }
        there
    }

    /// Goes past blanks and tabs in the text format, and nothing in
    /// `OpenMetrics`.
    fn blanks(&mut self) {
        if self.format == Format::Text {
            let rest = self.rest();
            self.skip(
                rest.len()
                    .saturating_sub(rest.trim_start_matches([' ', '\t']).len()),
            );
        }
    }

    /// The characters `taken` takes, gone past.
    fn run_of(&mut self, taken: impl Fn(char) -> bool) -> &'t str {
        let rest = self.rest();
        let end = rest
            .find(|character| !taken(character))
            .unwrap_or(rest.len());
        self.skip(end);
        rest.get(..end).unwrap_or_default()
    }

    /// A line of the text format, blanks before it gone past.
    fn text_line(&mut self) -> Result<(), Fault> {
        if self.eat("\n") {
            return Ok(());
        }
        if !self.eat("#") {
            return self.sample();
        }
        let blank = self.at;
        self.blanks();
        if self.at > blank {
            for (word, line) in [("HELP", Meta::Help), ("TYPE", Meta::Type)] {
                let after = self.rest().strip_prefix(word);
                if after.is_some_and(|after| after.starts_with([' ', '\t'])) {
                    self.skip(word.len());
                    self.blanks();
                    return self.meta(line);
                }
            }
        }
        self.run_of(|character| character != '\n');
        self.eat("\n");
        Ok(())
    }

    /// A line of `OpenMetrics`.
    fn open_line(&mut self) -> Result<(), Fault> {
        for (word, line) in [
            ("# HELP ", Meta::Help),
            ("# TYPE ", Meta::Type),
            ("# UNIT ", Meta::Unit),
        ] {
            if self.eat(word) {
                return self.meta(line);
            }
        }
        self.sample()
    }

    /// The rest of a line that says something of a family, from its name.
    fn meta(&mut self, line: Meta) -> Result<(), Fault> {
        let start = self.at;
        let name = if self.rest().starts_with('"') {
            self.quoted(true)?
        } else {
            let name = self.metric_name().ok_or((Kind::Syntax, start))?;
            self.held_to_length(start, name.len())?;
            name.to_owned()
        };
        let named = self.at;
        let blank = match self.format {
            Format::Text => self.eat(" ") || self.eat("\t"),
            Format::OpenMetrics => self.eat(" "),
        };
        let from = self.at;
        let said = self.run_of(|character| character != '\n');
        let ended = self.eat("\n");
        if !blank && !said.is_empty() {
            return Err((Kind::Syntax, named));
        }
        if self.format == Format::OpenMetrics && !(blank && ended) {
            return Err((Kind::Syntax, named));
        }
        self.held_to_length(from, said.len())?;
        match line {
            Meta::Help => {
                let help = unescaped(said, self.format == Format::OpenMetrics);
                self.family(name, start)?.help = Some(help);
            }
            Meta::Type => {
                let kind =
                    MetricType::written(said, self.format).ok_or((Kind::UnknownType, from))?;
                self.family(name, start)?.kind = kind;
            }
            Meta::Unit => {
                if !said.is_empty() {
                    let before = name.strip_suffix(said);
                    if !before.is_some_and(|before| before.ends_with('_')) {
                        return Err((Kind::Unit, from));
                    }
                    self.family(name, start)?.unit = Some(said.to_owned());
                }
            }
        }
        Ok(())
    }

    /// A metric's name with no quotes, gone past; none where none starts
    /// here.
    fn metric_name(&mut self) -> Option<&'t str> {
        if self
            .rest()
            .starts_with(|first: char| first.is_ascii_digit())
        {
            return None;
        }
        let name = self.run_of(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | ':')
        });
        (!name.is_empty()).then_some(name)
    }

    /// Refuses a text of `bytes` bytes from `start` where it is longer than
    /// is read.
    const fn held_to_length(&self, start: usize, bytes: usize) -> Result<(), Fault> {
        let most = self.limits.most_text_bytes();
        if bytes > most {
            return Err((Kind::TextTooLong { most }, start.saturating_add(most)));
        }
        Ok(())
    }

    /// A text between quotes from here, gone past, with its escapes read.
    /// A line end within it is itself where `lines` says so.
    fn quoted(&mut self, lines: bool) -> Result<String, Fault> {
        let start = self.at;
        if !self.eat("\"") {
            return Err((Kind::Syntax, start));
        }
        let from = self.at;
        let mut escaped = false;
        let mut length = None;
        for (at, character) in self.rest().char_indices() {
            match character {
                '"' if !escaped => {
                    length = Some(at);
                    break;
                }
                '\n' if !lines || escaped => break,
                _ => {}
            }
            escaped = character == '\\' && !escaped;
        }
        let length = length.ok_or((Kind::Syntax, start))?;
        self.held_to_length(from, length)?;
        let written = self.rest().get(..length).unwrap_or_default();
        self.skip(length.saturating_add(1));
        Ok(unescaped(written, true))
    }

    /// The place of the family `name`, made where the text has not named it
    /// yet; `start` is where the name is written.
    fn placed(&mut self, name: String, start: usize) -> Result<usize, Fault> {
        let place = if let Some(place) = self.named.get(&name) {
            *place
        } else {
            let most = self.limits.most_families();
            let place = self.families.len();
            if place >= most {
                return Err((Kind::TooManyFamilies { most }, start));
            }
            self.families
                .push(Family::new(name.clone(), MetricType::Unknown));
            self.named.insert(name, place);
            place
        };
        self.current = Some(place);
        Ok(place)
    }

    /// The family `name`, as [`placed`](Self::placed) finds or makes it.
    fn family(&mut self, name: String, start: usize) -> Result<&mut Family, Fault> {
        let place = self.placed(name, start)?;
        // The place is one `placed` has just answered.
        self.families.get_mut(place).ok_or((Kind::Syntax, start))
    }

    /// The family a sample named `name` is of, and which part of it the
    /// sample is: the family of the line before it, then the family of that
    /// very name, then one whose type has such a suffix, and else a new
    /// family.
    fn owner(&mut self, name: String, start: usize) -> Result<(usize, Part), Fault> {
        let of = |place: usize| -> Option<Part> {
            let family = self.families.get(place)?;
            let suffix = name.strip_prefix(family.name.as_str())?;
            if suffix.is_empty() {
                return Some(Part::Value);
            }
            Part::SUFFIXED
                .into_iter()
                .find(|part| part.suffix() == suffix && part.is_of(family.kind, self.format))
        };
        if let Some(place) = self.current
            && let Some(part) = of(place)
        {
            return Ok((place, part));
        }
        if !self.named.contains_key(&name) {
            for part in Part::SUFFIXED {
                let place = name
                    .strip_suffix(part.suffix())
                    .and_then(|base| self.named.get(base));
                if let Some(place) = place
                    && of(*place) == Some(part)
                {
                    self.current = Some(*place);
                    return Ok((*place, part));
                }
            }
        }
        Ok((self.placed(name, start)?, Part::Value))
    }

    /// A line that is a sample.
    fn sample(&mut self) -> Result<(), Fault> {
        let start = self.at;
        let mut name = None;
        if let Some(written) = self.metric_name() {
            self.held_to_length(start, written.len())?;
            name = Some(written.to_owned());
        } else if !self.rest().starts_with('{') {
            return Err((Kind::Syntax, start));
        }
        self.blanks();
        let mut labels = Vec::new();
        if self.eat("{") {
            self.labels(&mut labels, Some(&mut name))?;
        }
        let name = name.ok_or((Kind::NoName, start))?;
        let value = self.value()?;
        let at = self.moment()?;
        let mut exemplar = None;
        if self.format == Format::OpenMetrics && self.eat(" # {") {
            exemplar = Some(self.exemplar()?);
        }
        self.line_end()?;
        let most = self.limits.most_samples();
        if self.samples >= most {
            return Err((Kind::TooManySamples { most }, start));
        }
        self.samples = self.samples.saturating_add(1);
        let (place, part) = self.owner(name, start)?;
        // The place is one `owner` has just answered.
        let family = self.families.get_mut(place).ok_or((Kind::Syntax, start))?;
        for (name, value) in &mut labels {
            let bound = matches!(
                (family.kind, name.as_str()),
                (MetricType::Histogram, "le") | (MetricType::Summary, "quantile")
            );
            if bound
                && !self.as_written
                && let Some(read) = number::read(value)
            {
                *value = number::bound(read);
            }
        }
        family.samples.push(Sample {
            part,
            labels,
            value,
            at,
            exemplar,
        });
        Ok(())
    }

    /// The end of a sample's line: a line end, or in the text format the
    /// end of the text.
    fn line_end(&mut self) -> Result<(), Fault> {
        self.blanks();
        let last = self.format == Format::Text && self.rest().is_empty();
        if last || self.eat("\n") {
            Ok(())
        } else {
            Err((Kind::Syntax, self.at))
        }
    }

    /// The labels after a `{`, up to and past its `}`, onto the end of
    /// `labels`. `name` is where a quoted name of the metric goes, and is
    /// none for an exemplar, which names no metric.
    fn labels(
        &mut self,
        labels: &mut Vec<(String, String)>,
        mut name: Option<&mut Option<String>>,
    ) -> Result<(), Fault> {
        loop {
            self.blanks();
            if self.eat("}") {
                return Ok(());
            }
            let start = self.at;
            let quotes = self.rest().starts_with('"');
            let key = if quotes {
                self.quoted(name.is_some())?
            } else {
                let starts = |first: char| first.is_ascii_alphabetic() || first == '_';
                if !self.rest().starts_with(starts) {
                    return Err((Kind::Syntax, start));
                }
                let key =
                    self.run_of(|character| character.is_ascii_alphanumeric() || character == '_');
                self.held_to_length(start, key.len())?;
                key.to_owned()
            };
            self.blanks();
            if quotes && self.rest().starts_with([',', '}']) {
                let Some(name) = name.as_deref_mut() else {
                    return Err((Kind::Syntax, start));
                };
                if name.is_some() {
                    return Err((Kind::NameTwice, start));
                }
                *name = Some(key);
                self.eat(",");
                continue;
            }
            if !self.eat("=") {
                return Err((Kind::Syntax, self.at));
            }
            self.blanks();
            let value = self.quoted(self.format == Format::Text)?;
            let most = self.limits.most_labels();
            if labels.len() >= most {
                return Err((Kind::TooManyLabels { most }, start));
            }
            if key == NAME || labels.iter().any(|(held, _)| *held == key) {
                return Err((Kind::RepeatedLabel, start));
            }
            labels.push((key, value));
            self.blanks();
            let comma = self.eat(",");
            if !comma && self.format == Format::OpenMetrics && !self.rest().starts_with('}') {
                return Err((Kind::Syntax, self.at));
            }
        }
    }

    /// The value of a sample or an exemplar.
    fn value(&mut self) -> Result<Value, Fault> {
        self.gap()?;
        let start = self.at;
        let written = self.token();
        if written.is_empty() {
            return Err((Kind::Syntax, start));
        }
        number::read(written)
            .map(Value::Double)
            .ok_or((Kind::Number, start))
    }

    /// The one space `OpenMetrics` writes before a number, or any blanks the
    /// text format has there.
    fn gap(&mut self) -> Result<(), Fault> {
        if self.format == Format::OpenMetrics && !self.eat(" ") {
            return Err((Kind::Syntax, self.at));
        }
        self.blanks();
        Ok(())
    }

    /// What stands up to the next blank or line end, gone past. A `{` ends
    /// it in the text format, which has none after a value.
    fn token(&mut self) -> &'t str {
        let text = self.format == Format::Text;
        self.run_of(|character| match character {
            ' ' | '\n' => false,
            '\t' | '{' => !text,
            _ => true,
        })
    }

    /// The moment after a value, in milliseconds since 1970, where there is
    /// one. `OpenMetrics` writes seconds, which are read from their digits
    /// and not as a double, so that a moment written is read back as itself.
    fn moment(&mut self) -> Result<Option<i64>, Fault> {
        match self.format {
            Format::Text => {
                self.blanks();
                let start = self.at;
                let written = self.token();
                if written.is_empty() {
                    return Ok(None);
                }
                let digits = written.bytes().all(|byte| byte.is_ascii_digit());
                let moment = written.parse().ok().filter(|_| digits);
                moment.map(Some).ok_or((Kind::Timestamp, start))
            }
            Format::OpenMetrics => {
                if self.rest().starts_with(" # {") || !self.eat(" ") {
                    return Ok(None);
                }
                let start = self.at;
                number::moment(self.token())
                    .map(Some)
                    .ok_or((Kind::Timestamp, start))
            }
        }
    }

    /// An exemplar, from after its `{`.
    fn exemplar(&mut self) -> Result<Exemplar, Fault> {
        let mut labels = Vec::new();
        self.labels(&mut labels, None)?;
        let value = self.value()?;
        let at = self.moment()?;
        Ok(Exemplar { labels, value, at })
    }
}

/// What a line that is no sample says of its family.
#[derive(Debug, Clone, Copy)]
enum Meta {
    /// What it is for.
    Help,
    /// What it counts.
    Type,
    /// What it is counted in.
    Unit,
}

/// `written` with its escapes read: `\\`, `\n` and, where `quotes` says so,
/// `\"`. A `\` before anything else stands for itself, as Prometheus reads
/// it.
fn unescaped(written: &str, quotes: bool) -> String {
    let mut out = String::with_capacity(written.len());
    let mut rest = written;
    while let Some((before, after)) = rest.split_once('\\') {
        out.push_str(before);
        let mut next = after.chars();
        rest = match next.next() {
            Some('\\') => {
                out.push('\\');
                next.as_str()
            }
            Some('n') => {
                out.push('\n');
                next.as_str()
            }
            Some('"') if quotes => {
                out.push('"');
                next.as_str()
            }
            _ => {
                out.push('\\');
                after
            }
        };
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests;
