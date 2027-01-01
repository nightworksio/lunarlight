//! The words each language keeps for itself, and names kept clear of them.
//!
//! Each list is written out from the source it cites, so every
//! implementation keeps exactly the same words, and `vectors/codegen/reserved/`
//! holds each whole.

use std::borrow::Cow;

use crate::Casing;
use crate::language::Language;

#[cfg(test)]
mod tests;

/// What a name names, which decides the words it cannot be.
///
/// A language keeps more words from some places than from others: a PHP
/// class cannot be called `string`, and a method can be called `list`; a
/// TypeScript property can be called `class`, and a variable cannot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Place {
    /// A type: a struct, class, interface, trait, enum or type alias.
    Type,
    /// A function, or a constant outside a type.
    Function,
    /// A local variable or a parameter.
    Variable,
    /// What is reached through a value or a type: a field, a property, a
    /// method, an enum's case or a type's constant.
    Member,
}

impl Place {
    /// Every place, in the order of their names.
    pub const ALL: [Self; 4] = [Self::Function, Self::Member, Self::Type, Self::Variable];

    /// The place's name, as the vectors write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::Function => "function",
            Self::Variable => "variable",
            Self::Member => "member",
        }
    }
}

/// Rust's keywords, from the Rust Reference's "Keywords" for edition 2024:
/// the strict keywords and the reserved ones, which no name may be but as
/// a raw identifier. The weak keywords (`union`, `raw`, `safe`,
/// `macro_rules`) are names like any other. `_` is added, which the
/// Reference's "Identifiers" says is no identifier.
const RUST: &[&str] = &[
    "Self", "_", "abstract", "as", "async", "await", "become", "box", "break", "const", "continue",
    "crate", "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if",
    "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// The keywords a raw identifier cannot be, from the Rust Reference's
/// "Identifiers", and `_`.
const RUST_NOT_RAW: &[&str] = &["Self", "_", "crate", "self", "super"];

/// ECMAScript 2025's `ReservedWord` (section 12.7.2), which no binding
/// may be.
const ECMASCRIPT: &[&str] = &[
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// What strict mode code, which every module is, adds to them: the words
/// section 12.7.2 keeps from it, and `arguments` and `eval`, which section
/// 13.1.1 keeps from a binding there.
const ECMASCRIPT_STRICT: &[&str] = &[
    "arguments",
    "eval",
    "implements",
    "interface",
    "let",
    "package",
    "private",
    "protected",
    "public",
    "static",
];

/// The names TypeScript's checker refuses a class, an interface, an enum
/// or a type alias (its diagnostics 2414, 2427, 2431 and 2457): the
/// predefined types.
const TYPESCRIPT_TYPES: &[&str] = &[
    "any",
    "bigint",
    "boolean",
    "never",
    "number",
    "object",
    "string",
    "symbol",
    "undefined",
    "unknown",
];

/// The property names ECMAScript gives a meaning of their own: `__proto__`
/// in an object literal sets its prototype (Annex B.3.1), and a class field
/// called `constructor` or a static one called `prototype` is a syntax
/// error (section 15.7.1).
const ECMASCRIPT_MEMBERS: &[&str] = &["__proto__", "constructor", "prototype"];

/// PHP's keywords and compile-time constants, from the PHP Manual's "List
/// of Keywords", which none of a class, a function or a constant may be.
/// PHP reads them in any case.
const PHP: &[&str] = &[
    "__CLASS__",
    "__DIR__",
    "__FILE__",
    "__FUNCTION__",
    "__LINE__",
    "__METHOD__",
    "__NAMESPACE__",
    "__PROPERTY__",
    "__TRAIT__",
    "__halt_compiler",
    "abstract",
    "and",
    "array",
    "as",
    "break",
    "callable",
    "case",
    "catch",
    "class",
    "clone",
    "const",
    "continue",
    "declare",
    "default",
    "die",
    "do",
    "echo",
    "else",
    "elseif",
    "empty",
    "enddeclare",
    "endfor",
    "endforeach",
    "endif",
    "endswitch",
    "endwhile",
    "eval",
    "exit",
    "extends",
    "final",
    "finally",
    "fn",
    "for",
    "foreach",
    "function",
    "global",
    "goto",
    "if",
    "implements",
    "include",
    "include_once",
    "instanceof",
    "insteadof",
    "interface",
    "isset",
    "list",
    "match",
    "namespace",
    "new",
    "or",
    "print",
    "private",
    "protected",
    "public",
    "readonly",
    "require",
    "require_once",
    "return",
    "static",
    "switch",
    "throw",
    "trait",
    "try",
    "unset",
    "use",
    "var",
    "while",
    "xor",
    "yield",
];

/// The names the PHP Manual's "Other reserved words" keeps from a class,
/// an interface, a trait or an enum, the two it reserves softly
/// (`resource`, `numeric`) among them, with `enum`, `self` and `parent`,
/// which PHP refuses there too.
const PHP_TYPES: &[&str] = &[
    "bool", "enum", "false", "float", "int", "iterable", "mixed", "never", "null", "numeric",
    "object", "parent", "resource", "self", "string", "true", "void",
];

/// The one name a PHP variable or parameter cannot have.
const PHP_VARIABLES: &[&str] = &["this"];

/// The one name a PHP class constant or enum case cannot have, since
/// `Name::class` is the class's name.
const PHP_MEMBERS: &[&str] = &["class"];

/// Python's keywords, as `keyword.kwlist` lists them in Python 3.13, which
/// no name may be, an attribute's among them, and `__debug__`, which
/// nothing may be assigned to. The soft keywords (`match`, `case`, `type`,
/// `_`) are names like any other.
const PYTHON: &[&str] = &[
    "False",
    "None",
    "True",
    "__debug__",
    "and",
    "as",
    "assert",
    "async",
    "await",
    "break",
    "class",
    "continue",
    "def",
    "del",
    "elif",
    "else",
    "except",
    "finally",
    "for",
    "from",
    "global",
    "if",
    "import",
    "in",
    "is",
    "lambda",
    "nonlocal",
    "not",
    "or",
    "pass",
    "raise",
    "return",
    "try",
    "while",
    "with",
    "yield",
];

/// Go's keywords, from "Keywords" of its specification, which are no name
/// in any place, and `_`, the blank identifier, which names nothing that can
/// be asked for.
const GO: &[&str] = &[
    "_",
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "type",
    "var",
];

/// What a type, a function or a constant of a Go package cannot be: the names
/// Go declares before any package does, from "Predeclared identifiers", as
/// one of the package's own hides it in the whole package, and the two
/// functions Go runs itself, `init` and `main`. A variable or a field of the
/// name hides nothing beyond itself.
const GO_DECLARED: &[&str] = &[
    "any",
    "append",
    "bool",
    "byte",
    "cap",
    "clear",
    "close",
    "comparable",
    "complex",
    "complex128",
    "complex64",
    "copy",
    "delete",
    "error",
    "false",
    "float32",
    "float64",
    "imag",
    "init",
    "int",
    "int16",
    "int32",
    "int64",
    "int8",
    "iota",
    "len",
    "main",
    "make",
    "max",
    "min",
    "new",
    "nil",
    "panic",
    "print",
    "println",
    "real",
    "recover",
    "rune",
    "string",
    "true",
    "uint",
    "uint16",
    "uint32",
    "uint64",
    "uint8",
    "uintptr",
];

/// Java's reserved keywords, `_` among them, and its literals, from sections
/// 3.9 and 3.10 of the language's specification, which are no name in any
/// place.
const JAVA: &[&str] = &[
    "_",
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
];

/// The contextual keywords section 3.9 keeps from the name of a type.
const JAVA_TYPES: &[&str] = &["permits", "record", "sealed", "var", "yield"];

/// The methods every class has from `java.lang.Object`. A method of the name
/// cannot take the place of one where it is static or the one it has is
/// final, and no component of a record may have it.
const JAVA_INHERITED: &[&str] = &[
    "clone",
    "equals",
    "finalize",
    "getClass",
    "hashCode",
    "notify",
    "notifyAll",
    "toString",
    "wait",
];

/// The words that are no name in Swift, from "Keywords and Punctuation" of
/// the language's reference: those of declarations, statements, expressions
/// and patterns, and those that mean something before a name alone, such as
/// `await`, which a value of that name would be read as.
const SWIFT: &[&str] = &[
    "Any",
    "Self",
    "_",
    "any",
    "as",
    "associatedtype",
    "async",
    "await",
    "borrowing",
    "break",
    "case",
    "catch",
    "class",
    "consume",
    "consuming",
    "continue",
    "copy",
    "default",
    "defer",
    "deinit",
    "discard",
    "do",
    "each",
    "else",
    "enum",
    "extension",
    "fallthrough",
    "false",
    "fileprivate",
    "for",
    "func",
    "guard",
    "if",
    "import",
    "in",
    "init",
    "inout",
    "internal",
    "is",
    "isolated",
    "let",
    "macro",
    "nil",
    "nonisolated",
    "open",
    "operator",
    "package",
    "precedencegroup",
    "private",
    "protocol",
    "public",
    "repeat",
    "rethrows",
    "return",
    "self",
    "sending",
    "some",
    "static",
    "struct",
    "subscript",
    "super",
    "switch",
    "then",
    "throw",
    "throws",
    "true",
    "try",
    "typealias",
    "unowned",
    "unsafe",
    "var",
    "where",
    "while",
    "yield",
];

/// The names a type in Swift cannot have beside them, since `Name.Type` and
/// `Name.Protocol` are the type of a type.
const SWIFT_TYPES: &[&str] = &["Protocol", "Type"];

/// The lists a name in `place` cannot be in, and whether case is folded
/// to compare with them.
const fn kept(language: Language, place: Place) -> (&'static [&'static [&'static str]], bool) {
    match (language, place) {
        (Language::Rust, _) => (&[RUST], false),
        (Language::TypeScript, Place::Type) => {
            (&[ECMASCRIPT, ECMASCRIPT_STRICT, TYPESCRIPT_TYPES], false)
        }
        (Language::TypeScript, Place::Function | Place::Variable) => {
            (&[ECMASCRIPT, ECMASCRIPT_STRICT], false)
        }
        (Language::TypeScript, Place::Member) => (&[ECMASCRIPT_MEMBERS], false),
        (Language::Php, Place::Type) => (&[PHP, PHP_TYPES], true),
        (Language::Php, Place::Function) => (&[PHP], true),
        // A variable is `$this` in that case alone: PHP's variables keep
        // their case.
        (Language::Php, Place::Variable) => (&[PHP_VARIABLES], false),
        (Language::Php, Place::Member) => (&[PHP_MEMBERS], true),
        (Language::Python, _) => (&[PYTHON], false),
        (Language::Go, Place::Type | Place::Function) => (&[GO, GO_DECLARED], false),
        (Language::Go, Place::Variable | Place::Member) => (&[GO], false),
        (Language::Java, Place::Type) => (&[JAVA, JAVA_TYPES], false),
        (Language::Java, Place::Function | Place::Member) => (&[JAVA, JAVA_INHERITED], false),
        (Language::Java, Place::Variable) => (&[JAVA], false),
        (Language::Swift, Place::Type) => (&[SWIFT, SWIFT_TYPES], false),
        (Language::Swift, _) => (&[SWIFT], false),
    }
}

impl Language {
    /// Every word a name in `place` cannot be, in the order of their bytes.
    ///
    /// ```
    /// use lunarlight_codegen::{Language, Place};
    ///
    /// assert!(Language::Php.reserved(Place::Type).contains(&"string"));
    /// assert_eq!(Language::Php.reserved(Place::Variable), ["this"]);
    /// ```
    #[must_use]
    pub fn reserved(self, place: Place) -> Vec<&'static str> {
        let (lists, _) = kept(self, place);
        let mut words: Vec<&'static str> =
            lists.iter().flat_map(|list| list.iter().copied()).collect();
        words.sort_unstable();
        words
    }

    /// Whether `word` cannot be a name in `place`. PHP's keywords are read
    /// in any case, so `Class` is one; the other languages' only as they
    /// are written.
    #[must_use]
    pub fn is_reserved(self, word: &str, place: Place) -> bool {
        let (lists, folded) = kept(self, place);
        lists.iter().flat_map(|list| list.iter()).any(|kept| {
            if folded {
                kept.eq_ignore_ascii_case(word)
            } else {
                *kept == word
            }
        })
    }

    /// `word`, written so that it can be a name in `place`: as it is where
    /// it is not reserved there, and otherwise as a raw identifier in Rust
    /// (`r#type`), or with `_` after it (`class_`), as PEP 8 writes it and
    /// as Rust does where a raw identifier cannot be (`self_`).
    ///
    /// The word is not otherwise checked: a caller that hands its own
    /// names here hands names its language takes.
    ///
    /// ```
    /// use lunarlight_codegen::{Language, Place};
    ///
    /// assert_eq!(Language::Rust.unreserved("type", Place::Member), "r#type");
    /// assert_eq!(Language::Rust.unreserved("self", Place::Variable), "self_");
    /// assert_eq!(Language::TypeScript.unreserved("class", Place::Member), "class");
    /// ```
    #[must_use]
    pub fn unreserved(self, word: &str, place: Place) -> Cow<'_, str> {
        if !self.is_reserved(word, place) {
            return Cow::Borrowed(word);
        }
        if self == Self::Rust && !RUST_NOT_RAW.contains(&word) {
            return Cow::Owned(format!("r#{word}"));
        }
        Cow::Owned(format!("{word}_"))
    }

    /// `text` as a name in `place`: its words joined in `casing`, with `_`
    /// before it where it starts with a digit, and kept clear of the words
    /// the language reserves there ([`Language::unreserved`]).
    ///
    /// `None` where `text` holds no ASCII letter or digit, so there is no
    /// word to name it by, and in [`Casing::Kebab`], whose `-` no language
    /// here takes in a name. Two texts may give one name (`user id` and
    /// `userId`); a generator that names several things from a stranger's
    /// words checks that their names differ.
    ///
    /// ```
    /// use lunarlight_codegen::{Casing, Language, Place};
    ///
    /// let name = |language: Language, text, casing, place| language.identifier(text, casing, place);
    /// assert_eq!(name(Language::Rust, "Type", Casing::Snake, Place::Member).as_deref(), Some("r#type"));
    /// assert_eq!(name(Language::Php, "class", Casing::Pascal, Place::Type).as_deref(), Some("Class_"));
    /// assert_eq!(name(Language::Python, "2FA code", Casing::Snake, Place::Variable).as_deref(), Some("_2fa_code"));
    /// assert_eq!(name(Language::TypeScript, "--", Casing::Camel, Place::Variable), None);
    /// ```
    #[must_use]
    pub fn identifier(self, text: &str, casing: Casing, place: Place) -> Option<String> {
        if casing == Casing::Kebab {
            return None;
        }
        let cased = casing.of(text);
        (!cased.is_empty()).then(|| self.spelled(&cased, place))
    }

    /// `name`, a name already cased that holds a word, as a name in
    /// `place`: with `_` before it where it starts with a digit, and kept
    /// clear of the words the language reserves there. A generator that
    /// names a text it knows holds a word calls it, as
    /// [`identifier`](Self::identifier) does once it has the words.
    pub(crate) fn spelled(self, name: &str, place: Place) -> String {
        let name = if name.starts_with(|first: char| first.is_ascii_digit()) {
            format!("_{name}")
        } else {
            name.to_owned()
        };
        self.unreserved(&name, place).into_owned()
    }
}
