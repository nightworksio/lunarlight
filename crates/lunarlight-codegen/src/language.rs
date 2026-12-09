//! The languages a generator writes.

use crate::writer::Indent;

/// A language code is generated in.
///
/// These are the languages generated SDKs, typed accessors and plugins are
/// written in: Rust, TypeScript and PHP, and Python, in which a plugin that
/// writes them may itself be written. TypeScript stands for JavaScript too:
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
}

impl Language {
    /// Every language, in the order of their names.
    pub const ALL: [Self; 4] = [Self::Php, Self::Python, Self::Rust, Self::TypeScript];

    /// The language's name, as the vectors and a configuration write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::Php => "php",
            Self::Python => "python",
        }
    }

    /// The language [`Language::name`] calls `name`, if one does.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|language| language.name() == name)
    }

    /// How a level of the language's code is indented where nothing else
    /// is asked for: four spaces in Rust (rustfmt), PHP (PSR-12) and Python
    /// (PEP 8), and two in TypeScript, as Prettier writes it.
    #[must_use]
    pub const fn indent(self) -> Indent {
        match self {
            Self::TypeScript => Indent::Spaces(2),
            Self::Rust | Self::Php | Self::Python => Indent::Spaces(4),
        }
    }
}
