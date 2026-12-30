//! `Lunarlight\Codegen\Writer` and the `Indent` it indents each level by.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendClassObject;

use super::{Language, Style};
use crate::failure;
use crate::thrown::made_by_factories;

/// What one level of indentation is: a number of spaces, from 0 to 255 as
/// the crate counts them, or one tab. Only `Indent::spaces()`,
/// `Indent::tab()` and `Language::indent()` make one.
#[php_class]
#[php(name = "Lunarlight\\Codegen\\Indent")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Debug, Clone)]
pub struct Indent(pub(super) lunarlight_codegen::Indent);

/// No indentation at all, which PHP never makes of a final class of an
/// extension with no constructor. It is no tab, so that `Indent::tab()`
/// answering this in its place would be told apart.
impl Default for Indent {
    fn default() -> Self {
        Self(lunarlight_codegen::Indent::Spaces(0))
    }
}

#[php_impl]
impl Indent {
    /// A level of `spaces` spaces.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `spaces` is not from 0 to 255.
    pub fn spaces(spaces: i64) -> Result<Self, PhpException> {
        let indent = u8::try_from(spaces).ok();
        let spaces = indent.ok_or(spaces).map_err(no_indent)?;
        Ok(Self(lunarlight_codegen::Indent::Spaces(spaces)))
    }

    /// A level of one tab.
    pub fn tab() -> Self {
        Self(lunarlight_codegen::Indent::Tab)
    }

    /// How many spaces a level is, or null where it is a tab.
    #[php(getter)]
    pub fn get_spaces(&self) -> Option<u8> {
        match self.0 {
            lunarlight_codegen::Indent::Spaces(spaces) => Some(spaces),
            lunarlight_codegen::Indent::Tab => None,
        }
    }
}

/// The `ValueError` of `spaces`, which are not from 0 to 255. It is cold
/// and passed by its name, so an indent that holds makes nothing of it.
#[cold]
pub(crate) fn no_indent(spaces: i64) -> PhpException {
    failure::value_error(format!("an indent is 0 to 255 spaces, not {spaces}"))
}

/// A file of one language written a line at a time, each at the depth it
/// is opened to, as the crate's `Writer` writes it: the code on each line
/// is the caller's, and a doc comment or a comment holds text from anywhere
/// that nothing in it can end early or hide in.
///
/// Each call that writes or indents answers the writer itself, so calls
/// chain, as in every other language. What has been written is a method's
/// answer rather than a property, as it holds whatever the caller wrote,
/// and every text a call is handed is a `SensitiveParameter`: a line holds
/// the literals its caller wrote, which `Language::literal()` keeps out of
/// a trace too.
#[php_class]
#[php(name = "Lunarlight\\Codegen\\Writer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Writer(lunarlight_codegen::Writer);

#[php_impl]
impl Writer {
    /// A writer of `language`, indenting each level by `indent`, or as
    /// `Language::indent()` says.
    pub fn __construct(language: Language, indent: Option<&Indent>) -> Self {
        let indent = indent.map_or_else(|| language.read().indent(), |indent| indent.0);
        Self(lunarlight_codegen::Writer::indented(
            language.read(),
            indent,
        ))
    }

    /// Writes `code`, each of its lines at the current depth.
    ///
    /// # Errors
    ///
    /// An `Error` where the writer is in use by a call of its own, which
    /// none makes.
    #[php(sensitive(code))]
    pub fn line<'a>(
        self_: &'a ZendClassObject<Writer>,
        code: &str,
    ) -> Result<&'a ZendClassObject<Writer>, PhpException> {
        self_.try_borrow_mut()?.0.line(code);
        Ok(self_)
    }

    /// Writes a line with nothing on it.
    ///
    /// # Errors
    ///
    /// As `line()`.
    pub fn blank(
        self_: &ZendClassObject<Writer>,
    ) -> Result<&ZendClassObject<Writer>, PhpException> {
        self_.try_borrow_mut()?.0.blank();
        Ok(self_)
    }

    /// Writes `code`, such as `fn main() {`, and indents what follows one
    /// level deeper.
    ///
    /// # Errors
    ///
    /// As `line()`.
    #[php(sensitive(code))]
    pub fn open<'a>(
        self_: &'a ZendClassObject<Writer>,
        code: &str,
    ) -> Result<&'a ZendClassObject<Writer>, PhpException> {
        self_.try_borrow_mut()?.0.open(code);
        Ok(self_)
    }

    /// Indents what follows one level less, and writes `code`, such as `}`.
    ///
    /// # Errors
    ///
    /// As `line()`.
    #[php(sensitive(code))]
    pub fn close<'a>(
        self_: &'a ZendClassObject<Writer>,
        code: &str,
    ) -> Result<&'a ZendClassObject<Writer>, PhpException> {
        self_.try_borrow_mut()?.0.close(code);
        Ok(self_)
    }

    /// Indents what follows one level deeper.
    ///
    /// # Errors
    ///
    /// As `line()`.
    pub fn indent(
        self_: &ZendClassObject<Writer>,
    ) -> Result<&ZendClassObject<Writer>, PhpException> {
        self_.try_borrow_mut()?.0.indent();
        Ok(self_)
    }

    /// Indents what follows one level less, and no less than not at all.
    ///
    /// # Errors
    ///
    /// As `line()`.
    pub fn dedent(
        self_: &ZendClassObject<Writer>,
    ) -> Result<&ZendClassObject<Writer>, PhpException> {
        self_.try_borrow_mut()?.0.dedent();
        Ok(self_)
    }

    /// Writes `text` as the doc comment of what follows, or in Python, of
    /// what it follows.
    ///
    /// # Errors
    ///
    /// As `line()`.
    #[php(sensitive(text))]
    pub fn doc<'a>(
        self_: &'a ZendClassObject<Writer>,
        text: &str,
    ) -> Result<&'a ZendClassObject<Writer>, PhpException> {
        self_.try_borrow_mut()?.0.doc(text);
        Ok(self_)
    }

    /// Writes `text` as the doc comment of the module or file it is in: in
    /// Rust after `//!`, and in the other languages as `doc()` writes it.
    ///
    /// # Errors
    ///
    /// As `line()`.
    #[php(sensitive(text))]
    pub fn module_doc<'a>(
        self_: &'a ZendClassObject<Writer>,
        text: &str,
    ) -> Result<&'a ZendClassObject<Writer>, PhpException> {
        self_.try_borrow_mut()?.0.module_doc(text);
        Ok(self_)
    }

    /// Writes `text` as a comment, a line of comment for each of its lines.
    ///
    /// # Errors
    ///
    /// As `line()`.
    #[php(sensitive(text))]
    pub fn comment<'a>(
        self_: &'a ZendClassObject<Writer>,
        text: &str,
    ) -> Result<&'a ZendClassObject<Writer>, PhpException> {
        self_.try_borrow_mut()?.0.comment(text);
        Ok(self_)
    }

    /// `text` written so that whatever reads a doc comment takes it for
    /// plain text, a line for each of its lines, to be handed to `doc()`:
    /// no block rustdoc or `doctest` runs, no tag, no link and no HTML.
    #[php(sensitive(text))]
    pub fn inert(text: &str) -> String {
        lunarlight_codegen::inert(text)
    }

    /// `text` as Markdown's inline code, which nothing in it ends: between
    /// runs of backticks one longer than the longest it holds, on one
    /// line.
    #[php(sensitive(text))]
    pub fn span(text: &str) -> String {
        lunarlight_codegen::span(text)
    }

    /// `name` as the name of a property of TypeScript or JavaScript: bare
    /// where it is ASCII letters, digits, `_` and `$` that no digit
    /// starts, a computed name where ECMAScript gives the name a meaning
    /// of its own, as it does `__proto__`, and otherwise a string literal
    /// in `style`, or in the default one where it is left out.
    pub fn property(name: &str, style: Option<&Style>) -> String {
        let style = style.map(Style::read).unwrap_or_default();
        lunarlight_codegen::property(name, style)
    }

    /// How many levels the next line is indented.
    pub fn depth(&self) -> usize {
        self.0.depth()
    }

    /// What has been written.
    pub fn text(&self) -> String {
        self.0.text().to_owned()
    }
}
