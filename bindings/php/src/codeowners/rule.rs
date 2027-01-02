//! What a file says, line by line: a `Rule` with each `Owner` it names, a
//! `Section` of GitLab's, and a line `Skipped`. Only the extension makes
//! one of each.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::failure;
use crate::number::whole;
use crate::thrown::made_by_factories;

/// What a line names as an owner, by the word every language spells it
/// with.
#[php_enum]
#[php(name = "Lunarlight\\Codeowners\\OwnerKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OwnerKind {
    /// A person by login: `@login` on GitHub and Forgejo.
    #[php(value = "user")]
    User,
    /// An organisation's team: `@org/team` on GitHub and Forgejo.
    #[php(value = "team")]
    Team,
    /// A GitLab group or subgroup: `@group/subgroup`.
    #[php(value = "group")]
    Group,
    /// A GitLab `@name`: a person or a top-level group, which the file alone
    /// does not tell apart.
    #[default]
    #[php(value = "name")]
    Name,
    /// A person by email address.
    #[php(value = "email")]
    Email,
    /// A GitLab role, such as `@@maintainer`.
    #[php(value = "role")]
    Role,
}

impl OwnerKind {
    /// The kind `owner` is of. Each of the crate's is named, so that one
    /// added to it is one the build asks for here.
    const fn of(owner: &lunarlight_codeowners::Owner) -> Self {
        match owner {
            lunarlight_codeowners::Owner::User(_) => Self::User,
            lunarlight_codeowners::Owner::Team(_) => Self::Team,
            lunarlight_codeowners::Owner::Group(_) => Self::Group,
            lunarlight_codeowners::Owner::Name(_) => Self::Name,
            lunarlight_codeowners::Owner::Email(_) => Self::Email,
            lunarlight_codeowners::Owner::Role(_) => Self::Role,
        }
    }
}

/// An owner a line names, as its forge writes it. Whether it exists, and
/// may own anything, is the forge's to say.
#[php_class]
#[php(name = "Lunarlight\\Codeowners\\Owner")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Owner {
    kind: OwnerKind,
    written: String,
}

#[php_impl]
impl Owner {
    /// What it names.
    #[php(getter)]
    pub fn get_kind(&self) -> OwnerKind {
        self.kind
    }

    /// The owner as its forge writes it: `@octocat`, `@org/team`,
    /// `docs@example.com`, `@@maintainer`.
    #[php(getter)]
    pub fn get_written(&self) -> String {
        self.written.clone()
    }

    /// The owner as its forge writes it.
    pub fn __to_string(&self) -> String {
        self.written.clone()
    }
}

impl Owner {
    /// Each owner of the crate's, as PHP holds one.
    pub(super) fn each<'a>(
        owners: impl IntoIterator<Item = &'a lunarlight_codeowners::Owner>,
    ) -> Vec<Self> {
        let owners = owners.into_iter().map(|owner| Self {
            kind: OwnerKind::of(owner),
            written: owner.as_str().to_owned(),
        });
        owners.collect()
    }
}

/// A line the file's forge reads: its pattern and its owners.
#[php_class]
#[php(name = "Lunarlight\\Codeowners\\Rule")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default, Clone)]
pub struct Rule {
    /// The crate's own, and the name of the section it is in. None where PHP
    /// made it with no constructor, which it never does.
    held: Option<lunarlight_codeowners::Rule>,
    section: Option<String>,
}

#[php_impl]
impl Rule {
    /// The line's number, from 1.
    #[php(getter)]
    pub fn get_line(&self) -> i64 {
        self.held.as_ref().map_or(0, |rule| whole(rule.line()))
    }

    /// The pattern as the line writes it, without the `!` that negates it.
    #[php(getter)]
    pub fn get_pattern(&self) -> String {
        let pattern = self.held.as_ref().map(lunarlight_codeowners::Rule::pattern);
        pattern.unwrap_or_default().to_owned()
    }

    /// Whether a `!` opens the pattern: on GitLab an exemption, which takes a
    /// path it matches out of its section; on Forgejo a rule that applies to
    /// each path its expression does not match.
    #[php(getter)]
    pub fn get_negated(&self) -> bool {
        let rule = self.held.as_ref();
        rule.is_some_and(lunarlight_codeowners::Rule::negated)
    }

    /// The name of the GitLab section it is in, or nothing on GitHub and
    /// Forgejo.
    #[php(getter)]
    pub fn get_section(&self) -> Option<String> {
        self.section.clone()
    }

    /// Whether its heading is optional, `^[Name]`, so that its owners'
    /// approval is not required: GitLab's alone.
    #[php(getter)]
    pub fn get_optional(&self) -> bool {
        let rule = self.held.as_ref();
        rule.is_some_and(lunarlight_codeowners::Rule::optional)
    }

    /// How many approvals its heading asks for, `[Name][2]`, and 0 where it
    /// asks for no number: GitLab's alone.
    #[php(getter)]
    pub fn get_approvals(&self) -> i64 {
        let rule = self.held.as_ref();
        rule.map_or(0, |rule| i64::from(rule.approvals()))
    }

    /// The owners it names, in the order the forge reads them. It may name
    /// none, and then the paths it decides have no owner.
    pub fn owners(&self) -> Vec<Owner> {
        let rule = self.held.as_ref();
        Owner::each(rule.map_or(&[][..], lunarlight_codeowners::Rule::owners))
    }
}

impl Rule {
    /// `rule` of `file`, as PHP holds one.
    pub(super) fn of(
        rule: &lunarlight_codeowners::Rule,
        file: &lunarlight_codeowners::Codeowners,
    ) -> Self {
        let section = rule.section().and_then(|at| file.sections().get(at));
        Self {
            held: Some(rule.clone()),
            section: section.map(|section| section.name().to_owned()),
        }
    }
}

/// A GitLab section: the entries under one or more headings of its name.
#[php_class]
#[php(name = "Lunarlight\\Codeowners\\Section")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Section {
    name: String,
    optional: bool,
}

#[php_impl]
impl Section {
    /// Its name, as its first heading writes it: `codeowners` for the
    /// entries before any heading.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    /// Whether it is optional: it has entries, and every one of them is
    /// under an optional heading.
    #[php(getter)]
    pub fn get_optional(&self) -> bool {
        self.optional
    }
}

impl Section {
    /// The crate's section, as PHP holds one.
    pub(super) fn of(section: &lunarlight_codeowners::Section) -> Self {
        Self {
            name: section.name().to_owned(),
            optional: section.optional(),
        }
    }
}

/// Why a line is skipped, by the name each has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Codeowners\\SkippedReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkippedReason {
    /// The line is longer than is read.
    #[default]
    #[php(value = "too_long")]
    TooLong,
    /// The line names more owners than are read.
    #[php(value = "too_many_owners")]
    TooManyOwners,
    /// GitHub: the pattern starts with `!`.
    #[php(value = "negated")]
    Negated,
    /// GitHub: the pattern starts with `\#`.
    #[php(value = "escaped_comment")]
    EscapedComment,
    /// GitHub: the pattern holds `[`.
    #[php(value = "class")]
    CharacterClass,
    /// GitHub: the pattern holds `\`.
    #[php(value = "escape")]
    Escape,
    /// GitHub: the pattern names no path, or holds `//`.
    #[php(value = "no_path")]
    NoPath,
    /// GitHub: a word after the pattern is no `@login`, `@org/team` or email
    /// address.
    #[php(value = "not_an_owner")]
    NotAnOwner,
    /// Forgejo: the line names no owner Forgejo reads.
    #[php(value = "no_owner")]
    NoOwner,
    /// GitLab: the line opens a section heading and never closes it.
    #[php(value = "unclosed_heading")]
    UnclosedHeading,
    /// GitLab: a later entry of the same section writes the same pattern.
    #[php(value = "replaced")]
    Replaced,
    /// Forgejo: the pattern is no regular expression that is read.
    #[php(value = "regex")]
    Regex,
    /// Forgejo: the expression compiles to more than is held.
    #[php(value = "compiled")]
    Compiled,
    /// The pattern is longer than is read.
    #[php(value = "pattern_too_long")]
    PatternTooLong,
    /// Forgejo: the line is 64 KiB or longer, at which Forgejo stops reading
    /// the file.
    #[php(value = "ends_reading")]
    EndsReading,
}

/// A line of the file that gives no owner, and why. It matches no path, so
/// on GitHub and GitLab the matching line before it decides instead.
#[php_class]
#[php(name = "Lunarlight\\Codeowners\\Skipped")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Skipped {
    line: usize,
    reason: SkippedReason,
    because: String,
    by: Option<usize>,
}

#[php_impl]
impl Skipped {
    /// The line's number, from 1.
    #[php(getter)]
    pub fn get_line(&self) -> i64 {
        whole(self.line)
    }

    /// Why it is skipped.
    #[php(getter)]
    pub fn get_reason(&self) -> SkippedReason {
        self.reason
    }

    /// Why, in the crate's words, which quote at most an owner the line
    /// writes or what is wrong with a regular expression.
    #[php(getter)]
    pub fn get_because(&self) -> String {
        self.because.clone()
    }

    /// The number of the line that replaces it, for
    /// `SkippedReason::Replaced` alone.
    #[php(getter)]
    pub fn get_by(&self) -> Option<i64> {
        self.by.map(whole)
    }
}

impl Skipped {
    /// The crate's skipped line, as PHP holds one.
    ///
    /// # Errors
    ///
    /// An `Error` where the crate skips it for a reason PHP has no case for
    /// yet, which no build of the extension's own crate does.
    pub(super) fn of(skipped: &lunarlight_codeowners::Skipped) -> Result<Self, PhpException> {
        let reason = skipped.reason();
        Ok(Self {
            line: skipped.line(),
            reason: failure::cased(reason.kind())?,
            because: reason.to_string(),
            by: match reason {
                lunarlight_codeowners::Reason::Replaced { by } => Some(*by),
                _ => None,
            },
        })
    }
}
