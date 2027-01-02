//! The facts of one source, the same for every language.

use lunarlight_withheld::Quoted;

use crate::messages;
use crate::{Comment, Location, Text, Value};

/// What one source says, in the order it says it.
///
/// Each list is in source order, with the outer fact before the facts inside
/// it. A fact names the declaration it is in by its place in
/// [`declarations`](Self::declarations).
///
/// A name is as the source writes it. What it stands for follows from
/// [`imports`](Self::imports) and from the module it is in.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Facts {
    /// Everything the source declares.
    pub declarations: Vec<Declaration>,
    /// Every call.
    pub calls: Vec<Call>,
    /// Every attribute or decorator.
    pub attributes: Vec<Attribute>,
    /// Every string literal, and every text outside the code that is not
    /// blank.
    pub strings: Vec<Literal>,
    /// Everything that is returned or thrown.
    pub exits: Vec<Exit>,
    /// Every name that is given a value.
    pub bindings: Vec<Binding>,
    /// Everything that is imported.
    pub imports: Vec<Import>,
    /// Every comment, Blade's and a Vue template's too.
    pub comments: Vec<Comment>,
    /// What could not be read. The facts are then those of the rest of the
    /// source, and may lack some of what surrounds the error.
    pub errors: Vec<Error>,
}

/// Something a source declares.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Declaration {
    /// What is declared.
    pub kind: DeclarationKind,
    /// Its name, where it has one.
    pub name: Option<String>,
    /// What it extends, implements or uses.
    pub parents: Vec<Parent>,
    /// What a function, a method or a closure takes, in its order. A value
    /// inside it that is one of them says so with
    /// [`Kind::Parameter`](crate::Kind::Parameter).
    pub parameters: Vec<Parameter>,
    /// The whole declaration, its body too.
    pub at: Location,
    /// The declaration it is in.
    pub within: Option<usize>,
}

/// What a [`Declaration`] declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DeclarationKind {
    /// A module or a namespace.
    Module,
    /// A class.
    Class,
    /// A struct or a union.
    Struct,
    /// An interface.
    Interface,
    /// A trait.
    Trait,
    /// An enum.
    Enum,
    /// One case of an enum.
    Case,
    /// What is implemented for a type, apart from the type: the `impl` of
    /// Rust.
    Implementation,
    /// A function, named or not.
    Function,
    /// A function of a class, a trait or an implementation.
    Method,
    /// A property or a field.
    Property,
    /// A constant.
    Constant,
    /// A variable of a module.
    Variable,
    /// Another name for a type.
    Type,
    /// A macro.
    Macro,
}

impl DeclarationKind {
    /// The kind's name, in `snake_case`: the same in every language, as a
    /// vector spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Module => "module",
            Self::Class => "class",
            Self::Struct => "struct",
            Self::Interface => "interface",
            Self::Trait => "trait",
            Self::Enum => "enum",
            Self::Case => "case",
            Self::Implementation => "implementation",
            Self::Function => "function",
            Self::Method => "method",
            Self::Property => "property",
            Self::Constant => "constant",
            Self::Variable => "variable",
            Self::Type => "type",
            Self::Macro => "macro",
        }
    }
}

/// One parameter of a function, a method or a closure.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Parameter {
    /// Its name, without the `$` of PHP. A parameter that is a pattern, such
    /// as `{ a, b }`, has none, and the names in it are
    /// [`bindings`](Facts::bindings) whose value is the parameter.
    pub name: Option<String>,
    /// What it is when a call leaves it out. Rust has no such value.
    pub default: Option<Value>,
    /// Whether it is passed by reference: the `&$a` of PHP.
    pub reference: bool,
    /// Whether it takes every argument from its place on: `...$a` in PHP,
    /// `...a` in JavaScript, and the `...` of a foreign function in Rust.
    pub variadic: bool,
    /// The whole parameter, its type and default too.
    pub at: Location,
}

/// What a declaration builds on.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Parent {
    /// How it builds on it.
    pub kind: ParentKind,
    /// Its name.
    pub name: String,
    /// Where the name is.
    pub at: Location,
}

/// How a declaration builds on a [`Parent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ParentKind {
    /// It extends it.
    Extends,
    /// It implements it.
    Implements,
    /// It takes in what it has: the `use` of a trait in PHP.
    Uses,
}

impl ParentKind {
    /// The kind's name, in `snake_case`: the same in every language, as a
    /// vector spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Extends => "extends",
            Self::Implements => "implements",
            Self::Uses => "uses",
        }
    }
}

/// A call.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Call {
    /// What kind of thing is called.
    pub kind: CallKind,
    /// The name of what is called, without what it is called on. `None`
    /// where the name is worked out when the code runs.
    pub name: Option<String>,
    /// What it is called on: an object, or the name of a class.
    pub on: Option<Location>,
    /// What it is called with.
    pub arguments: Vec<Argument>,
    /// The whole call, from what it is called on to its last argument.
    pub at: Location,
    /// The declaration it is in.
    pub within: Option<usize>,
}

/// What kind of thing a [`Call`] calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CallKind {
    /// A function.
    Function,
    /// A method of an object.
    Method,
    /// A function of a class or a type.
    Static,
    /// A class, to make an object.
    New,
    /// A macro.
    Macro,
    /// An element of a page, or a component. Its attributes are the arguments,
    /// and its location is that of the opening tag.
    Element,
    /// A part of the language that is written like a call: `require`,
    /// `eval` and `exit` in PHP, and `import()` in JavaScript.
    Construct,
    /// A directive of a template: the `@include('a')` of Blade. Its name is
    /// written without the `@`, and its location runs from the `@` to the
    /// end of its arguments.
    Directive,
}

impl CallKind {
    /// The kind's name, in `snake_case`: the same in every language, as a
    /// vector spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Method => "method",
            Self::Static => "static",
            Self::New => "new",
            Self::Macro => "macro",
            Self::Element => "element",
            Self::Construct => "construct",
            Self::Directive => "directive",
        }
    }
}

/// One argument.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Argument {
    /// The name it is passed by, where it has one.
    pub name: Option<String>,
    /// What is passed.
    pub value: Value,
    /// Whether `value` holds more arguments, each passed on its own.
    pub spread: bool,
}

/// An attribute or a decorator.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Attribute {
    /// Its name.
    pub name: String,
    /// What it is given.
    pub arguments: Vec<Argument>,
    /// The attribute, without the brackets around it.
    pub at: Location,
    /// The declaration it is on. One on a parameter names the function.
    pub within: Option<usize>,
}

/// A string literal, and what it is there for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Literal {
    /// The literal.
    pub text: Text,
    /// What it is there for.
    pub position: Position,
    /// Whether it is only a part of what is there: joined to something else,
    /// or one of the values that may be there.
    pub partial: bool,
    /// Where it is, its quotes too.
    pub at: Location,
    /// The declaration it is in.
    pub within: Option<usize>,
}

/// What a [`Literal`] is there for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Position {
    /// An argument of a call.
    Argument {
        /// The call, by its place in [`Facts::calls`].
        call: usize,
        /// The argument, by its place in [`Call::arguments`].
        index: usize,
    },
    /// An argument of an attribute.
    Attribute {
        /// The attribute, by its place in [`Facts::attributes`].
        attribute: usize,
        /// The argument, by its place in [`Attribute::arguments`].
        index: usize,
    },
    /// The key of an element.
    Key,
    /// The value of an element.
    Element,
    /// The key something is looked up by.
    Index,
    /// A value that is returned.
    Returned,
    /// A value that is stored in a variable, a property or a constant.
    Assigned,
    /// A value that another one is compared with.
    Compared,
    /// The name of a module that something is imported from.
    Module,
    /// Text that goes straight to the reader of the output.
    Output,
    /// Anywhere else.
    Other,
}

/// Something that is returned or thrown.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Exit {
    /// Whether it is returned or thrown.
    pub kind: ExitKind,
    /// What is returned or thrown, where there is anything.
    pub value: Option<Value>,
    /// The whole statement, or the value where it is returned without one.
    pub at: Location,
    /// The declaration it is in. What has none is what the file returns.
    pub within: Option<usize>,
}

/// How an [`Exit`] leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ExitKind {
    /// It is returned.
    Return,
    /// It is thrown.
    Throw,
}

impl ExitKind {
    /// The kind's name, in `snake_case`: the same in every language, as a
    /// vector spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Return => "return",
            Self::Throw => "throw",
        }
    }
}

/// A name that is given a value: by a declaration, by `=`, or by a pattern
/// that takes it out of a value.
///
/// A call made through a name, `t('cart.title')`, is made through what the
/// name was given, and this is where to look that up. In
/// `const { t, te: exists } = useI18n()`, `t` is the property `t` of the
/// value `useI18n()`, and `exists` is its property `te`.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Binding {
    /// The name, without the `$` of PHP.
    pub name: String,
    /// Where in [`value`](Self::value) the name is taken from, from the
    /// outside in. A name that is given the whole value has no step.
    pub path: Vec<Step>,
    /// The value, where the source gives one: `let a;` gives none, and
    /// neither does the variable of a loop. Where the source writes out the
    /// part the name is given, this is that part, and the path is what is
    /// left: `[$a, $b] = [1, 2]` gives `$b` the `2`.
    pub value: Option<Value>,
    /// What the name is given where the value has nothing at its path: the
    /// `= 1` of `{ a = 1 }`.
    pub default: Option<Value>,
    /// Where the name is.
    pub at: Location,
    /// The declaration it is in.
    pub within: Option<usize>,
}

/// One step of the [`path`](Binding::path) of a binding into its value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Step {
    /// The property, the field or the key of this name.
    Property(String),
    /// The element at this place, counted from 0.
    Index(usize),
    /// The element this many places from the end, the last being 1: what
    /// follows the `..` of a pattern in Rust.
    Back(usize),
    /// All that the steps beside this one leave: `...rest`, or Rust's
    /// `rest @ ..`.
    Rest,
    /// A property whose name is worked out when the code runs:
    /// `{ [key]: a }`.
    Computed,
}

/// Something that is imported.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Import {
    /// The whole name, from the root of what it comes from.
    pub path: String,
    /// The module it comes from, where the language names that apart.
    pub from: Option<String>,
    /// Another name it is given here.
    pub alias: Option<String>,
    /// What is imported.
    pub kind: ImportKind,
    /// Where it is named.
    pub at: Location,
}

/// What an [`Import`] imports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ImportKind {
    /// A name, of whatever kind the language lets it be.
    Name,
    /// A function, where the language imports those apart.
    Function,
    /// A constant, where the language imports those apart.
    Constant,
    /// Everything under the path.
    Everything,
    /// Nothing. The module is loaded for what it does.
    Effects,
}

impl ImportKind {
    /// The kind's name, in `snake_case`: the same in every language, as a
    /// vector spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Function => "function",
            Self::Constant => "constant",
            Self::Everything => "everything",
            Self::Effects => "effects",
        }
    }
}

/// Why something in a source could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reason {
    /// Nothing closes a comment.
    UnclosedComment,
    /// Nothing closes an echo of a template.
    UnclosedEcho,
    /// Nothing closes the parentheses of a directive.
    UnclosedDirective,
    /// Nothing closes a `@verbatim`.
    UnclosedVerbatim,
    /// Nothing closes a `@php`.
    UnclosedPhp,
    /// Nothing closes a tag.
    UnclosedTag,
    /// Nothing closes what starts there.
    Unclosed,
    /// The code is nested too deep to be read.
    TooDeep,
    /// The code is nested too deep, and what stands before is read.
    TooDeepFromHere,
    /// A block is in a language that is not read.
    Language,
    /// An expression cannot be read.
    Expression,
    /// The parser of the language refused it, in these words of its own.
    ///
    /// They may quote the source, and a source holds passwords it should
    /// not, so they are held as another system's words are: what reads as a
    /// credential is withheld before they are kept, in `Debug` and `Display`
    /// alike. [`Quoted::as_str`] hands over what was kept.
    Parser(Quoted),
}

impl Reason {
    /// The parser's refusal, its words withheld as they are kept.
    #[cfg(any(test, feature = "php", feature = "rust", feature = "script"))]
    pub(crate) fn parser(words: &(impl std::fmt::Display + ?Sized)) -> Self {
        Self::Parser(Quoted::new(words))
    }

    pub(crate) fn message(&self) -> lunarlight_said::Message<'_> {
        match self {
            Self::UnclosedComment => messages::unclosed_comment(),
            Self::UnclosedEcho => messages::unclosed_echo(),
            Self::UnclosedDirective => messages::unclosed_directive(),
            Self::UnclosedVerbatim => messages::unclosed_verbatim(),
            Self::UnclosedPhp => messages::unclosed_php(),
            Self::UnclosedTag => messages::unclosed_tag(),
            Self::Unclosed => messages::unclosed_other(),
            Self::TooDeep => messages::too_deep(),
            Self::TooDeepFromHere => messages::too_deep_from_here(),
            Self::Language => messages::language(),
            Self::Expression => messages::expression(),
            Self::Parser(words) => messages::parser(words.as_str()),
        }
    }
}

lunarlight_said::says!(Reason);

/// What is wrong in a source, in one of the words every language shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorKind {
    /// It is not written as its language is.
    Syntax,
    /// The language reads it and refuses it, as PHP does a property in an
    /// enum. The facts hold what it says.
    Refused,
    /// It nests too deep to be read.
    NestingTooDeep,
    /// It is not made of the language's tokens: a bracket is never closed, or
    /// closes nothing.
    UnreadableToken,
    /// It is in a language that is not read.
    UnknownLanguage,
}

impl ErrorKind {
    /// The kind's name, in `snake_case`: the same in every language, as a
    /// vector spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Refused => "refused",
            Self::NestingTooDeep => "nesting_too_deep",
            Self::UnreadableToken => "unreadable_token",
            Self::UnknownLanguage => "unknown_language",
        }
    }
}

/// Something in a source that could not be read.
///
/// Its `Display` is what is wrong, in a sentence, without the place.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Error {
    /// What is wrong.
    pub(crate) kind: ErrorKind,
    /// The parser's own word for it, where it has one.
    pub(crate) parser: Option<&'static str>,
    /// Why.
    pub(crate) reason: Reason,
    /// Where it is wrong.
    pub(crate) at: Location,
}

impl Error {
    /// An error the parser has no word of its own for.
    #[cfg(any(test, feature = "php", feature = "rust", feature = "script"))]
    pub(crate) const fn new(kind: ErrorKind, reason: Reason, at: Location) -> Self {
        Self {
            kind,
            parser: None,
            reason,
            at,
        }
    }

    /// What is wrong, as a name that stays the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// What is wrong, to match on.
    #[must_use]
    pub const fn unread(&self) -> ErrorKind {
        self.kind
    }

    /// The parser's own word for what is wrong, where it has one: PHP's has,
    /// such as `unclosed-delimiter`. Another version of the parser may have
    /// another.
    #[must_use]
    pub const fn parser_code(&self) -> Option<&'static str> {
        self.parser
    }

    /// Why.
    #[must_use]
    pub const fn reason(&self) -> &Reason {
        &self.reason
    }

    /// Where it is wrong.
    #[must_use]
    pub const fn at(&self) -> &Location {
        &self.at
    }

    fn message(&self) -> lunarlight_said::Message<'_> {
        self.reason.message()
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
