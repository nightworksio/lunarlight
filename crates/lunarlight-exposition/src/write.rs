//! Families written as text.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::family::{Exemplar, Family, MetricType, Part, Sample, Value};
use crate::read::NAME;
use crate::{Format, WriteError, WriteKind, name, number};

/// The most characters the names and values of one exemplar's labels have
/// together, which `OpenMetrics` sets: an exemplar with more is left out.
const MOST_EXEMPLAR_CHARS: usize = 128;

/// How families are written: in which format, and how a name is written
/// that holds more than ASCII letters, digits, `_` and `:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Writing {
    format: Format,
    utf8: bool,
}

impl Writing {
    /// Prometheus' text format, version 0.0.4.
    #[must_use]
    pub const fn text() -> Self {
        Self {
            format: Format::Text,
            utf8: false,
        }
    }

    /// `OpenMetrics` 1.0.
    #[must_use]
    pub const fn open_metrics() -> Self {
        Self {
            format: Format::OpenMetrics,
            utf8: false,
        }
    }

    /// The same, with every name as it is and one that needs them between
    /// quotes, for a reader that asked for `escaping=allow-utf-8`. Any other
    /// is written the names [`name::metric`] and [`name::label`] make.
    #[must_use]
    pub const fn utf8(mut self) -> Self {
        self.utf8 = true;
        self
    }

    /// The `Content-Type` of what is written.
    #[must_use]
    pub const fn content_type(self) -> &'static str {
        match (self.format, self.utf8) {
            (Format::Text, false) => "text/plain; version=0.0.4; charset=utf-8",
            (Format::Text, true) => {
                "text/plain; version=1.0.0; charset=utf-8; escaping=allow-utf-8"
            }
            (Format::OpenMetrics, false) => {
                "application/openmetrics-text; version=1.0.0; charset=utf-8"
            }
            (Format::OpenMetrics, true) => {
                "application/openmetrics-text; version=1.0.0; charset=utf-8; escaping=allow-utf-8"
            }
        }
    }

    /// `families` as text, each family's lines together and in their order.
    ///
    /// Labels whose names are written alike are one label, their values
    /// joined by `;`. A number is written as ECMAScript writes it, and one
    /// that is no number or is infinite as Prometheus spells it.
    ///
    /// In `OpenMetrics` a counter's samples end with `_total` and its name
    /// does not, an info metric's with `_info`, a bound and a quantile are
    /// spelled as [`number::bound`] spells them, a unit is written where the
    /// family's name ends with it, and an exemplar beside a counter or a
    /// bucket, unless its labels are longer than the 128 characters the
    /// format allows. In the text format each part a type of `OpenMetrics`
    /// adds is a gauge of its own, and units and exemplars are left out, as
    /// is a moment before 1970, for which its readers refuse the whole text.
    ///
    /// # Errors
    ///
    /// [`WriteError`], with the place of the first family that Prometheus'
    /// readers would refuse as it is written: one with no name, one written
    /// as an earlier one is, one with a label written `__name__` or with no
    /// name, or one with a sample of a part its type has not. A reader takes
    /// nothing of a text with one such family, so nothing is answered, and
    /// the program that serves it learns of it at its first scrape.
    pub fn write(self, families: &[Family]) -> Result<String, WriteError> {
        let mut out = String::new();
        let mut heads = BTreeSet::new();
        for (place, family) in families.iter().enumerate() {
            let written = match self.format {
                Format::Text => self.text_family(&mut out, &mut heads, family),
                Format::OpenMetrics => self.open_family(&mut out, &mut heads, family),
            };
            written.map_err(|kind| WriteError::new(kind, place))?;
        }
        if self.format == Format::OpenMetrics {
            out.push_str("# EOF\n");
        }
        Ok(out)
    }

    /// `family` in the text format: the samples of the type the format has,
    /// and then those of each part it has no type for, as gauges. `heads`
    /// are the names every family before it is written under.
    fn text_family(
        self,
        out: &mut String,
        heads: &mut BTreeSet<String>,
        family: &Family,
    ) -> Result<(), WriteKind> {
        let name = self.metric(&family.name);
        fits(&name, family)?;
        let word = match family.kind {
            MetricType::Counter => "counter",
            MetricType::Histogram | MetricType::GaugeHistogram => "histogram",
            MetricType::Summary => "summary",
            MetricType::Gauge | MetricType::Info | MetricType::StateSet => "gauge",
            MetricType::Unknown => "untyped",
        };
        let total = family
            .samples
            .iter()
            .any(|sample| sample.part == Part::Total);
        let own = if total { Part::Total } else { Part::Value };
        let aside = [Part::Info, Part::GaugeCount, Part::GaugeSum, Part::Created];
        let has = |part| family.samples.iter().any(|sample| sample.part == part);
        let main = |sample: &&Sample| !aside.contains(&sample.part);
        if family.samples.is_empty() || family.samples.iter().any(|sample| main(&sample)) {
            self.head(out, heads, family, &with_suffix(&name, own), word)?;
            for sample in family.samples.iter().filter(main) {
                self.sample(out, &name, sample)?;
            }
        }
        for part in aside {
            if has(part) {
                self.head(out, heads, family, &with_suffix(&name, part), "gauge")?;
                for sample in family.samples.iter().filter(|sample| sample.part == part) {
                    self.sample(out, &name, sample)?;
                }
            }
        }
        Ok(())
    }

    /// `family` in `OpenMetrics`, `heads` as for
    /// [`text_family`](Self::text_family).
    fn open_family(
        self,
        out: &mut String,
        heads: &mut BTreeSet<String>,
        family: &Family,
    ) -> Result<(), WriteKind> {
        let whole = self.metric(&family.name);
        let (suffix, own) = match family.kind {
            MetricType::Counter => ("_total", Part::Total),
            MetricType::Info => ("_info", Part::Info),
            _ => ("", Part::Value),
        };
        let name = whole.strip_suffix(suffix).unwrap_or(&whole);
        fits(name, family)?;
        self.head(out, heads, family, name, family.kind.name())?;
        if let Some(unit) = &family.unit
            && name
                .strip_suffix(unit.as_str())
                .is_some_and(|before| before.ends_with('_'))
        {
            let _ = writeln!(out, "# UNIT {} {unit}", self.quoted_name(name));
        }
        for sample in &family.samples {
            if sample.part == Part::Value && own != Part::Value {
                let sample = Sample {
                    part: own,
                    ..sample.clone()
                };
                self.sample(out, name, &sample)?;
            } else {
                self.sample(out, name, sample)?;
            }
        }
        Ok(())
    }

    /// The lines that say what `family` is: its help, where it has any, and
    /// its type, by the word the format has for it. A name among `heads` is
    /// an earlier family's, and a reader takes no second `# TYPE` of it.
    fn head(
        self,
        out: &mut String,
        heads: &mut BTreeSet<String>,
        family: &Family,
        name: &str,
        word: &str,
    ) -> Result<(), WriteKind> {
        if !heads.insert(name.to_owned()) {
            return Err(WriteKind::WrittenAlike);
        }
        let name = self.quoted_name(name);
        if let Some(help) = family.help.as_deref().filter(|help| !help.is_empty()) {
            let _ = write!(out, "# HELP {name} ");
            escape(out, help, self.format == Format::OpenMetrics);
            out.push('\n');
        }
        let _ = writeln!(out, "# TYPE {name} {word}");
        Ok(())
    }

    /// One line: `sample` of the family `base`.
    fn sample(self, out: &mut String, base: &str, sample: &Sample) -> Result<(), WriteKind> {
        let name = with_suffix(base, sample.part);
        let labels = self.joined(&sample.labels);
        named(&labels)?;
        let plain = name::is_metric(&name);
        if plain {
            out.push_str(&name);
        }
        if !plain || !labels.is_empty() {
            out.push('{');
            if !plain {
                quote(out, &name);
                if !labels.is_empty() {
                    out.push(',');
                }
            }
            self.labels(out, &labels);
            out.push('}');
        }
        out.push(' ');
        value(out, sample.value);
        match self.format {
            Format::Text => {
                if let Some(at) = sample.at.filter(|at| *at >= 0) {
                    let _ = write!(out, " {at}");
                }
            }
            Format::OpenMetrics => {
                if let Some(at) = sample.at {
                    let _ = write!(out, " {}", number::seconds(at));
                }
                if let Some(exemplar) = &sample.exemplar
                    && matches!(sample.part, Part::Total | Part::Bucket)
                {
                    self.exemplar(out, exemplar)?;
                }
            }
        }
        out.push('\n');
        Ok(())
    }

    /// ` # {…} value` and the moment, where the labels are no longer than
    /// the format allows. Their names are checked only where it is written.
    fn exemplar(self, out: &mut String, exemplar: &Exemplar) -> Result<(), WriteKind> {
        let labels = self.joined(&exemplar.labels);
        let long = labels
            .iter()
            .flat_map(|(name, value)| name.chars().chain(value.chars()))
            .nth(MOST_EXEMPLAR_CHARS)
            .is_some();
        if long {
            return Ok(());
        }
        named(&labels)?;
        out.push_str(" # {");
        self.labels(out, &labels);
        out.push_str("} ");
        value(out, exemplar.value);
        if let Some(at) = exemplar.at {
            let _ = write!(out, " {}", number::seconds(at));
        }
        Ok(())
    }

    /// `labels` with each name as it is written, and those written alike
    /// one label.
    fn joined<'l>(self, labels: &'l [(String, String)]) -> Vec<(Cow<'l, str>, Cow<'l, str>)> {
        let mut joined: Vec<(Cow<'l, str>, Cow<'l, str>)> = Vec::with_capacity(labels.len());
        for (name, value) in labels {
            let name = if self.utf8 || name::is_label(name) {
                Cow::Borrowed(name.as_str())
            } else {
                Cow::Owned(name::label(name))
            };
            match joined.iter_mut().find(|(held, _)| *held == name) {
                Some((_, held)) => {
                    let held = held.to_mut();
                    held.push(';');
                    held.push_str(value);
                }
                None => joined.push((name, Cow::Borrowed(value))),
            }
        }
        joined
    }

    /// `labels` between their braces.
    fn labels(self, out: &mut String, labels: &[(Cow<'_, str>, Cow<'_, str>)]) {
        for (place, (name, value)) in labels.iter().enumerate() {
            if place > 0 {
                out.push(',');
            }
            if name::is_label(name) {
                out.push_str(name);
            } else {
                quote(out, name);
            }
            out.push('=');
            let bound = self.format == Format::OpenMetrics && matches!(&**name, "le" | "quantile");
            match number::read(value).filter(|_| bound) {
                Some(read) => quote(out, &number::bound(read)),
                None => quote(out, value),
            }
        }
    }

    /// A metric's name as it is written.
    fn metric(self, name: &str) -> String {
        if self.utf8 {
            name.to_owned()
        } else {
            name::metric(name)
        }
    }

    /// `name` where a line says something of the metric: between quotes
    /// where it needs them.
    fn quoted_name(self, name: &str) -> String {
        if name::is_metric(name) || !self.utf8 {
            return name.to_owned();
        }
        let mut out = String::new();
        quote(&mut out, name);
        out
    }
}

/// Refuses `family`, whose name is written `name`, where no reader takes it
/// whatever its samples' labels: it has no name, or a sample of a part its
/// type has not. A part is judged as `OpenMetrics` has it, since the text
/// format writes each part it has no type for as a gauge of its own.
fn fits(name: &str, family: &Family) -> Result<(), WriteKind> {
    if name.is_empty() {
        return Err(WriteKind::EmptyName);
    }
    let foreign = family
        .samples
        .iter()
        .any(|sample| !sample.part.is_of(family.kind, Format::OpenMetrics));
    if foreign {
        return Err(WriteKind::ForeignPart);
    }
    Ok(())
}

/// Refuses `labels`, each name as it is written, where a reader takes one
/// of their names for none: one that is empty, or `__name__`, which holds
/// the metric's own name.
fn named(labels: &[(Cow<'_, str>, Cow<'_, str>)]) -> Result<(), WriteKind> {
    for (name, _) in labels {
        match &**name {
            "" => return Err(WriteKind::EmptyLabel),
            NAME => return Err(WriteKind::NameLabel),
            _ => {}
        }
    }
    Ok(())
}

/// `name` with the suffix of `part`, unless a counter's has it already.
fn with_suffix(name: &str, part: Part) -> String {
    if part == Part::Total && name.ends_with(part.suffix()) {
        name.to_owned()
    } else {
        format!("{name}{}", part.suffix())
    }
}

/// `text` between quotes, onto the end of `out`.
fn quote(out: &mut String, text: &str) {
    out.push('"');
    escape(out, text, true);
    out.push('"');
}

/// `text` with a `\` before each `\` and, where `quotes` says so, each `"`,
/// and each line end as `\n`.
fn escape(out: &mut String, text: &str, quotes: bool) {
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '"' if quotes => out.push_str("\\\""),
            other => out.push(other),
        }
    }
}

/// `value` as every reader reads it, onto the end of `out`.
fn value(out: &mut String, value: Value) {
    match value {
        Value::Whole(whole) => {
            let _ = write!(out, "{whole}");
        }
        Value::Double(double) => match lunarlight_json::number(double) {
            Some(digits) => out.push_str(&digits),
            None => out.push_str(&number::general(double)),
        },
    }
}

#[cfg(test)]
mod tests;
