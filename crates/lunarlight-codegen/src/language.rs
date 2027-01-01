//! The languages a generator writes.

use crate::writer::Indent;

/// A language code is generated in.
///
/// These are the languages generated SDKs, typed accessors and plugins are
/// written in: Rust, TypeScript and PHP, and Python, in which a plugin that
/// writes them may itself be written; and Go, Java and Swift, in which a
/// package has its words and its tables. What a [`Generator`](crate::Generator)
/// writes the types of a schema in is
/// [`Generator::LANGUAGES`](crate::Generator::LANGUAGES).
///
/// TypeScript stands for JavaScript too:
/// every name and literal written for it reads the same in JavaScript, and
/// the few type names TypeScript reserves cost a JavaScript name no more
/// than a `_`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Language {
    /// Rust, edition 2024.
    Rust,
    /// TypeScript, and JavaScript as ECMAScript 2025 writes it, in a module.
    TypeScript,
    /// PHP 8.4 and 8.5.
    Php,
    /// Python 3.
    Python,
    /// Go 1.
    Go,
    /// Java, and so the JVM.
    Java,
    /// Swift 6.
    Swift,
}

// `Language::named`, the value whose name is the one asked for.
lunarlight_named::named!(Language);

impl Language {
    /// Every language, in the order of their names.
    pub const ALL: [Self; 7] = [
        Self::Go,
        Self::Java,
        Self::Php,
        Self::Python,
        Self::Rust,
        Self::Swift,
        Self::TypeScript,
    ];

    /// The language's name, as the vectors and a configuration write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::Php => "php",
            Self::Python => "python",
            Self::Go => "go",
            Self::Java => "java",
            Self::Swift => "swift",
        }
    }

    /// How a level of the language's code is indented where nothing else
    /// is asked for: four spaces in Rust (rustfmt), PHP (PSR-12), Python
    /// (PEP 8), Java and Swift, two in TypeScript, as Prettier writes it, and
    /// a tab in Go, as gofmt does.
    #[must_use]
    pub const fn indent(self) -> Indent {
        match self {
            Self::TypeScript => Indent::Spaces(2),
            Self::Go => Indent::Tab,
            Self::Rust | Self::Php | Self::Python | Self::Java | Self::Swift => Indent::Spaces(4),
        }
    }
}
