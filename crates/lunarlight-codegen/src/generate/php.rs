//! The types of a plan in PHP: classes, enums and interfaces, with
//! phpstan's types where PHP's own say less.
//!
//! A file for each class, as PSR-4 asks, in one namespace. PHP has no alias
//! of a type and no union of its own, so an alias and an untagged union are
//! written where they are named, as the union of what they are. One that
//! names itself, which no PHP type can say, is `mixed` where it is reached
//! again. A property named apart from the JSON carries the JSON's name in
//! `#[_Json(…)]`, an attribute `_Json.php` declares, so that a reader or
//! a writer of the JSON finds it by reflection, as it finds what an open
//! union tells apart in `#[_Known(…)]`, which `_Known.php` declares.

use lunarlight_schema::Constant;

use super::plan::{Body, Fields, Item, Member, Plan, Planned, Reference, Remaining, whole};
use super::preset::{Given, given};
use super::secret::{REDACTED, hides, reaches};
use super::{File, HEADER};
use crate::language::Language;
use crate::literal::{Quote, Style};
use crate::writer::Writer;

/// The type and the default of a field that may be left out.
const UNSET: &str = "_Unset";

/// The value of a field that is left out.
const UNSET_CASE: &str = "_Unset::Unset";

/// The attribute that holds a property's name in the JSON.
const JSON: &str = "_Json";

/// Where `_Json` may stand: on a promoted parameter, and so on its property.
const JSON_TARGETS: &str =
    "#[\\Attribute(\\Attribute::TARGET_PARAMETER | \\Attribute::TARGET_PROPERTY)]";

/// The attribute that holds what a union tells apart, on the value it was
/// not generated with.
const KNOWN: &str = "_Known";

/// What keeps an argument out of a trace, and so out of what an exception
/// prints: of every parameter that holds a secret anywhere, as what is
/// refused for its type is none of a class that hides it.
const SENSITIVE: &str = "#[\\SensitiveParameter]";

/// The files of `plan`: one for each class, enum and interface,
/// `_Unset.php` where a field may be left out, `_Json.php` where one is
/// named apart from the JSON, and `_Known.php` where a union is open.
pub(super) fn files(plan: &Plan, namespace: &str) -> Vec<File> {
    let writing = Php { plan, namespace };
    let mut files = Vec::with_capacity(plan.items.len().saturating_add(2));
    let mut unset = false;
    let mut json = false;
    for item in &plan.items {
        if let Some((text, wanted)) = writing.item(item) {
            unset |= wanted.unset;
            json |= wanted.json;
            files.push(File::new(format!("{}.php", item.stem), text));
        }
    }
    if json {
        let mut writer = head(namespace);
        writer.doc("The name a property has in the JSON, where it is named apart from it.");
        writer.line(JSON_TARGETS);
        writer.line(&format!("final readonly class {JSON}"));
        writer.open("{");
        writer.open("public function __construct(");
        writer.line("public string $name,");
        writer.dedent();
        writer.open(") {");
        writer.close("}");
        writer.close("}");
        files.push(File::new(format!("{JSON}.php"), writer.finish()));
    }
    let open = |item: &Item| matches!(item.body, Body::Unrecognised { .. });
    if plan.items.iter().any(open) {
        let mut writer = head(namespace);
        writer.doc(
            "What a union tells its values apart by, which this one has none of: `$tag`, or a key of its own.",
        );
        writer.line(JSON_TARGETS);
        writer.line(&format!("final readonly class {KNOWN}"));
        writer.open("{");
        writer.doc("@param list<string> $values");
        writer.open("public function __construct(");
        writer.line("public array $values,");
        writer.line("public ?string $tag = null,");
        writer.dedent();
        writer.open(") {");
        writer.close("}");
        writer.close("}");
        files.push(File::new(format!("{KNOWN}.php"), writer.finish()));
    }
    if unset {
        let mut writer = head(namespace);
        writer.doc("The value of a field that is left out, which no JSON value is.");
        writer.line("enum _Unset");
        writer.open("{");
        writer.line("case Unset;");
        writer.close("}");
        files.push(File::new("_Unset.php".to_owned(), writer.finish()));
    }
    files
}

/// A file's opening, up to its `namespace` and a line after it.
pub(super) fn head(namespace: &str) -> Writer {
    let mut writer = Writer::new(Language::Php);
    writer.line("<?php");
    writer.blank();
    writer.comment(HEADER);
    writer.blank();
    writer.line("declare(strict_types=1);");
    writer.blank();
    writer.line(&format!("namespace {namespace};"));
    writer.blank();
    writer
}

/// A plan, written in PHP in a namespace.
struct Php<'a> {
    plan: &'a Plan,
    namespace: &'a str,
}

/// What a file names beside its own types: `_Unset`, where a field may be
/// left out, and `_Json`, where one is named apart from the JSON.
#[derive(Default)]
struct Wants {
    unset: bool,
    json: bool,
}

/// A parameter of a constructor: its doc, its name in the JSON where it is
/// named apart from it, its line, and its phpstan type where PHP's own
/// says less, whether it is a secret, or holds one no class of its own
/// leaves out, and whether it holds one anywhere, and so what is handed over
/// for it may.
struct Parameter {
    doc: Option<String>,
    json: Option<String>,
    line: String,
    phpstan: Option<String>,
    name: String,
    hidden: bool,
    sensitive: bool,
}

impl Php<'_> {
    /// The file of `item`, and what it names beside its own types; nothing
    /// for an alias or an untagged union, which are written where they are
    /// named.
    fn item(&self, item: &Item) -> Option<(String, Wants)> {
        let mut writer = head(self.namespace);
        if let Some(doc) = &item.doc {
            writer.doc(doc);
        }
        let mut wants = Wants::default();
        match &item.body {
            Body::Struct(fields) => {
                writer.line(&format!("final readonly class {}", item.name));
                wants = self.class(&mut writer, item, None, fields);
            }
            Body::Variant {
                union,
                tag,
                member,
                value,
                fields,
            } => {
                writer.line(&format!(
                    "final readonly class {} implements {}",
                    item.name, union.name
                ));
                wants = self.class(&mut writer, item, Some((member, value, tag)), fields);
            }
            Body::Tagged { .. } => {
                writer.line(&format!("interface {}", item.name));
                writer.open("{");
                writer.close("}");
            }
            Body::Words(words) => {
                writer.line(&format!("enum {}: string", item.name));
                writer.open("{");
                for word in words {
                    writer.line(&format!("case {} = {};", word.name, literal(&word.value)));
                }
                writer.close("}");
            }
            Body::Unrecognised { of, tag, known } => {
                let kind = if tag.is_some() {
                    writer.line(&format!(
                        "final readonly class {} implements {}",
                        item.name, of.name
                    ));
                    ("array", "array<string, mixed>")
                } else {
                    writer.line(&format!("final readonly class {}", item.name));
                    ("array|string", "array<string, mixed>|string")
                };
                writer.open("{");
                writer.doc(&format!("@param {} $value", kind.1));
                writer.open("public function __construct(");
                let known: Vec<String> = known.iter().map(|value| literal(value)).collect();
                let tag = tag.as_ref().map(|tag| format!(", {}", literal(tag)));
                if item.secret {
                    writer.line(SENSITIVE);
                }
                writer.line(&format!(
                    "#[{KNOWN}([{}]{})]",
                    known.join(", "),
                    tag.unwrap_or_default()
                ));
                writer.line(&format!("public {} $value,", kind.0));
                writer.dedent();
                writer.open(") {");
                writer.close("}");
                if item.secret {
                    printed(&mut writer, &[("value", true)]);
                }
                writer.close("}");
            }
            Body::Untagged(_) | Body::Alias(_) => return None,
        }
        Some((writer.finish(), wants))
    }

    /// Writes the body of a class of `fields`, its tag's field, value and
    /// name in the JSON among them where it is a variant's, and answers what
    /// it names beside its own types.
    fn class(
        &self,
        writer: &mut Writer,
        item: &Item,
        tag: Option<(&String, &String, &String)>,
        fields: &Fields,
    ) -> Wants {
        // A parameter with a default before one without is deprecated, so
        // the fields that must be there come first.
        let mut parameters = Vec::with_capacity(fields.fields.len().saturating_add(2));
        for field in fields.fields.iter().filter(|field| field.required) {
            parameters.push(self.parameter(field, item.secret));
        }
        if let Some((member, value, json)) = tag {
            let value = literal(value);
            parameters.push(Parameter {
                doc: None,
                json: (json != member).then(|| json.clone()),
                line: format!("public string ${member} = {value},"),
                phpstan: Some(value),
                name: member.clone(),
                hidden: item.secret,
                sensitive: item.secret,
            });
        }
        let mut wants = Wants::default();
        for field in fields.fields.iter().filter(|field| !field.required) {
            wants.unset |= given(self.plan, field).is_none();
            parameters.push(self.parameter(field, item.secret));
        }
        if let Remaining::Typed { name, ty } = &fields.rest {
            let value = self.phpstan(ty, &mut Vec::new());
            parameters.push(Parameter {
                doc: None,
                json: None,
                line: format!("public array ${name} = [],"),
                phpstan: Some(format!("array<string, {}>", union(value))),
                name: name.clone(),
                hidden: item.secret || hides(self.plan, ty),
                sensitive: item.secret || reaches(self.plan, ty),
            });
        }
        writer.open("{");
        if !parameters.is_empty() {
            let tags: Vec<String> = parameters
                .iter()
                .filter_map(|parameter| {
                    let phpstan = parameter.phpstan.as_ref()?;
                    Some(format!("@param {phpstan} ${}", parameter.name))
                })
                .collect();
            if !tags.is_empty() {
                writer.doc(&tags.join("\n"));
            }
            writer.open("public function __construct(");
            for parameter in &parameters {
                if let Some(doc) = &parameter.doc {
                    writer.doc(doc);
                }
                if let Some(json) = &parameter.json {
                    wants.json = true;
                    writer.line(&format!("#[{JSON}({})]", literal(json)));
                }
                if parameter.sensitive {
                    writer.line(SENSITIVE);
                }
                writer.line(&parameter.line);
            }
            writer.dedent();
            writer.open(") {");
            writer.close("}");
            if parameters.iter().any(|parameter| parameter.hidden) {
                let properties: Vec<(&str, bool)> = parameters
                    .iter()
                    .map(|parameter| (parameter.name.as_str(), parameter.hidden))
                    .collect();
                printed(writer, &properties);
            }
        }
        writer.close("}");
        wants
    }

    /// The parameter of `field`, promoted to its property, hidden where its
    /// class is written in place in a `secret`.
    fn parameter(&self, field: &Member, secret: bool) -> Parameter {
        let mut native = self.native(&field.ty, &mut Vec::new());
        let mut phpstan = self.phpstan(&field.ty, &mut Vec::new());
        let default = if let Some(given) = given(self.plan, field) {
            format!(" = {}", preset(given))
        } else if field.required {
            String::new()
        } else {
            native.push(UNSET.to_owned());
            phpstan.push(UNSET.to_owned());
            format!(" = {UNSET_CASE}")
        };
        let said = same(&native, &phpstan);
        let native = declared(native);
        Parameter {
            doc: field.doc.clone(),
            json: (field.json != field.name).then(|| field.json.clone()),
            line: format!("public {native} ${}{default},", field.name),
            phpstan: (!said).then(|| union(phpstan)),
            name: field.name.clone(),
            hidden: secret || hides(self.plan, &field.ty),
            sensitive: secret || reaches(self.plan, &field.ty),
        }
    }

    /// The types PHP itself says `planned` is, of a union; `seen` holds the
    /// aliases and unions being written, each of which is `mixed` where
    /// it is reached again.
    fn native(&self, planned: &Planned, seen: &mut Vec<usize>) -> Vec<String> {
        match planned {
            Planned::Constants(values) => values.iter().map(kind).map(str::to_owned).collect(),
            Planned::List(_) | Planned::Tuple(_) | Planned::Map(_) => vec!["array".to_owned()],
            Planned::Nullable(inner) => {
                let mut parts = self.native(inner, seen);
                parts.push("null".to_owned());
                parts
            }
            Planned::Secret(inner) => self.native(inner, seen),
            Planned::Item(item) => self.resolved(item, seen, Self::native),
            Planned::Any
            | Planned::Null
            | Planned::Boolean
            | Planned::Integer(_)
            | Planned::Number
            | Planned::String => self.phpstan(planned, seen),
        }
    }

    /// The types phpstan reads `planned` as, of a union; `seen` as
    /// [`Php::native`] keeps it.
    fn phpstan(&self, planned: &Planned, seen: &mut Vec<usize>) -> Vec<String> {
        read(planned, "float", &mut |item| {
            self.resolved(item, seen, Self::phpstan)
        })
    }

    /// The types of `item`, of a union, each part as `part` writes it: its
    /// name, where it is written as a type of its own, and what it is where
    /// it is an alias or an untagged union.
    fn resolved(
        &self,
        item: &Reference,
        seen: &mut Vec<usize>,
        part: fn(&Self, &Planned, &mut Vec<usize>) -> Vec<String>,
    ) -> Vec<String> {
        let taken = self.plan.item(item.id);
        let options: &[Planned] = match taken.map(|taken| &taken.body) {
            Some(Body::Alias(ty)) => std::slice::from_ref(ty),
            Some(Body::Untagged(options)) => options,
            // A backed enum holds its own cases alone, so any other string is
            // beside it.
            Some(Body::Words(_)) if taken.is_some_and(|taken| taken.open) => {
                return vec![item.name.clone(), "string".to_owned()];
            }
            _ => return vec![item.name.clone()],
        };
        if seen.contains(&item.id) {
            return vec!["mixed".to_owned()];
        }
        seen.push(item.id);
        let parts = options
            .iter()
            .flat_map(|option| part(self, option, seen))
            .collect();
        seen.pop();
        parts
    }
}

/// Writes what `var_dump` and `print_r` show of a class of `properties`,
/// each with whether it is hidden: what stands for it then, and otherwise
/// its value.
fn printed(writer: &mut Writer, properties: &[(&str, bool)]) {
    writer.blank();
    writer.doc("@return array<string, mixed>");
    writer.line("public function __debugInfo(): array");
    writer.open("{");
    writer.open("return [");
    for (name, hidden) in properties {
        let value = if *hidden {
            format!("'{REDACTED}'")
        } else {
            format!("$this->{name}")
        };
        writer.line(&format!("'{name}' => {value},"));
    }
    writer.close("];");
    writer.close("}");
}

/// What a field is where it is left out, as PHP writes it.
fn preset(given: Given<'_>) -> String {
    match given {
        Given::Null => "null".to_owned(),
        Given::Boolean(value) => value.to_string(),
        Given::Integer(value) => value.to_string(),
        Given::Number(written) => written.to_owned(),
        Given::String(text) => literal(text),
        Given::Word { set, word } => format!("{set}::{}", word.name),
        Given::List | Given::Map => "[]".to_owned(),
    }
}

/// The types phpstan reads `planned` as, of a union: `number` for a number,
/// and for a type written by its name what `named` says of it.
pub(super) fn read(
    planned: &Planned,
    number: &str,
    named: &mut dyn FnMut(&Reference) -> Vec<String>,
) -> Vec<String> {
    let one = match planned {
        Planned::Any => "mixed".to_owned(),
        Planned::Null => "null".to_owned(),
        Planned::Boolean => "bool".to_owned(),
        Planned::Integer(_) => "int".to_owned(),
        Planned::Number => number.to_owned(),
        Planned::String => "string".to_owned(),
        Planned::Constants(values) => return values.iter().map(constant).collect(),
        Planned::List(item) => format!("list<{}>", union(read(item, number, named))),
        Planned::Tuple(items) => {
            let items: Vec<String> = items
                .iter()
                .map(|item| union(read(item, number, named)))
                .collect();
            format!("array{{{}}}", items.join(", "))
        }
        Planned::Map(value) => {
            format!("array<string, {}>", union(read(value, number, named)))
        }
        Planned::Nullable(inner) => {
            let mut parts = read(inner, number, named);
            parts.push("null".to_owned());
            return parts;
        }
        Planned::Secret(inner) => return read(inner, number, named),
        Planned::Item(item) => return named(item),
    };
    vec![one]
}

/// Whether `one` and `other` say the same types, in any order.
fn same(one: &[String], other: &[String]) -> bool {
    let mut one = parts(one.to_vec());
    let mut other = parts(other.to_vec());
    one.sort();
    other.sort();
    one == other
}

/// The parts of a union, each once, `null` last; `mixed` alone where it is
/// among them, since it holds every other and stands in no union.
fn parts(written: Vec<String>) -> Vec<String> {
    if written.iter().any(|part| part == "mixed") {
        return vec!["mixed".to_owned()];
    }
    let mut kept: Vec<String> = Vec::with_capacity(written.len());
    let mut null = false;
    for part in written {
        if part == "null" {
            null = true;
        } else if !kept.contains(&part) {
            kept.push(part);
        }
    }
    if null {
        kept.push("null".to_owned());
    }
    kept
}

/// A union of `written`, as phpstan reads one.
pub(super) fn union(written: Vec<String>) -> String {
    parts(written).join("|")
}

/// A union of `written`, as PHP declares one: a type or `null` as `?type`.
fn declared(written: Vec<String>) -> String {
    match parts(written).as_slice() {
        [one, null] if null == "null" => format!("?{one}"),
        parts => parts.join("|"),
    }
}

/// The PHP type of a constant.
fn kind(value: &Constant) -> &'static str {
    match value {
        Constant::Null => "null",
        Constant::Bool(_) => "bool",
        Constant::Number(written) if whole(written) => "int",
        Constant::Number(_) => "float",
        Constant::String(_) => "string",
        // A constant of a kind this generator does not know is any value.
        _ => "mixed",
    }
}

/// A constant as phpstan's type of it: the value itself where it has one,
/// and `float` for a number with a fraction or an exponent.
fn constant(value: &Constant) -> String {
    match value {
        Constant::Null => "null".to_owned(),
        Constant::Bool(true) => "true".to_owned(),
        Constant::Bool(false) => "false".to_owned(),
        Constant::Number(written) if whole(written) => written.clone(),
        Constant::Number(_) => "float".to_owned(),
        Constant::String(text) => documented(text),
        // A constant of a kind this generator does not know is any value.
        _ => "mixed".to_owned(),
    }
}

/// `text` as a PHP string literal, in single quotes where it can be, as
/// PSR-12's tools write one.
fn literal(text: &str) -> String {
    Language::Php.literal(text, Style::default().prefer(Quote::Single))
}

/// `text` as a string literal of a type in a doc comment, which phpstan
/// reads by rules of its own: it has no `\$`, and a `*/` would end the
/// comment.
pub(super) fn documented(text: &str) -> String {
    let written = literal(text);
    if !written.starts_with('\'') {
        return written.replace("\\$", "$").replace("*/", "*\\x2F");
    }
    if !text.contains("*/") {
        return written;
    }
    let text = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", text.replace("*/", "*\\x2F"))
}
