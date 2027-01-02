//! `Lunarlight\Secret\Withholder`: keeping a credential out of anything an
//! operator is shown, by the crate's `withheld` rules.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_secret::REDACTED;
use lunarlight_withheld::JWT;

use crate::asked::Asked;
use crate::number::count;
use crate::php::lossy;

/// Keeping a credential out of anything an operator is shown.
///
/// A service that fails while authenticating says so with the credential in
/// hand, and that sentence becomes an error's detail, a condition and a
/// notification. So the withholding happens at the one place every such
/// sentence passes through. A settings line and a sentence are told apart by
/// shape: where there is a name, the name decides, and withholding is the
/// default; where there is none, only the narrow rules that read as
/// configuration wherever they appear fire. What a caller chooses is the
/// marker and the list a settings line is read against, never the
/// splitting.
///
/// Text that is not UTF-8 is read with each piece that is not replaced by
/// U+FFFD.
#[php_class]
#[php(name = "Lunarlight\\Secret\\Withholder")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Withholder {
    marker: String,
    /// Whether it withholds what only may be a credential too.
    strict: bool,
}

#[php_impl]
impl Withholder {
    /// What is shown in place of a value unless a project words it
    /// otherwise: the secret's marker, so a scan for it finds what any
    /// component took out.
    const REDACTED: &str = REDACTED;

    /// The one rule a JWT is told by, as a pattern PCRE, JavaScript and Rust
    /// read alike: what may stand before it, then the token itself as the
    /// first group.
    const JWT: &str = JWT;

    /// The rules, showing `[REDACTED]` in place of a value.
    pub fn standard() -> Self {
        Self {
            marker: REDACTED.to_owned(),
            strict: false,
        }
    }

    /// The rules, showing `marker` in place of a value. Nothing where the
    /// marker is empty or only white space: a value replaced by nothing
    /// reads as a value that was never there, and a later pass could not
    /// tell what an earlier one had taken.
    pub fn marking(marker: String) -> Option<Self> {
        lunarlight_withheld::Withholder::new(&marker)
            .is_some()
            .then_some(Self {
                marker,
                strict: false,
            })
    }

    /// The same, withholding what only may be a credential too: a run of 20
    /// letters and digits or more that holds both, and what follows a path
    /// segment with a word for a credential anywhere in it. For a text that
    /// leaves the house, where a name lost is no harm.
    pub fn strict(&self) -> Self {
        Self {
            marker: self.marker.clone(),
            strict: true,
        }
    }

    /// Whether it withholds what only may be a credential too.
    #[php(getter)]
    pub fn get_is_strict(&self) -> bool {
        self.strict
    }

    /// What is shown in place of a value.
    #[php(getter)]
    pub fn get_marker(&self) -> String {
        self.marker.clone()
    }

    /// Whether a setting's value must be withheld when configuration is
    /// displayed: its name holds a word that names a credential or the
    /// account it belongs to anywhere, read without its `_`, `-` and spaces,
    /// or `SID` or `PHPSESSID` as a word of its own, without regard to case.
    pub fn is_secret(name: BinarySlice<u8>) -> bool {
        lunarlight_withheld::is_secret(&lossy(name))
    }

    /// `name` as a setting's name or a key is compared: in lower case,
    /// without the `_`, `-` and spaces that part its words, so `TO_KEN`,
    /// `to-ken` and `token` are one name.
    #[php(sensitive(name))]
    pub fn plain_name(name: BinarySlice<u8>) -> String {
        lunarlight_withheld::plain_name(&lossy(name))
    }

    /// Where a URL carries a login in front of its host: what stands before
    /// `://`, the login, and the rest of the value from its `@` on.
    #[php(sensitive(value))]
    pub fn login(value: BinarySlice<u8>) -> Option<Vec<String>> {
        lunarlight_withheld::login(&lossy(value)).map(|(before, login, after)| {
            vec![before.to_owned(), login.to_owned(), after.to_owned()]
        })
    }

    /// One line of prose as it is safe to show, with the marker words
    /// answering about names: the door for text no allow-list can answer
    /// for, such as the technical detail under an error.
    #[php(sensitive(line))]
    pub fn withheld(&self, line: BinarySlice<u8>) -> String {
        self.rules().withheld(&lossy(line))
    }

    /// Every line of `text`, each withheld where it carries a credential,
    /// joined with a line feed.
    #[php(sensitive(text))]
    pub fn withheld_text(&self, text: BinarySlice<u8>) -> String {
        self.rules().withheld_text(&lossy(text))
    }

    /// At most `most` characters of `said`, withheld before it is cut, so
    /// that a credential the cut goes through is withheld whole, and the cut
    /// withheld again. A character is a Unicode scalar value.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `most` is below zero, which no count is.
    #[php(sensitive(said))]
    pub fn excerpt(&self, said: BinarySlice<u8>, most: i64) -> Result<String, PhpException> {
        let most = count(most, "the most characters kept")?;
        Ok(self.rules().excerpt(&lossy(said), most))
    }

    /// One line as it is safe to show: a setting whose name `vouches`
    /// does not answer `true` for keeps its name and loses its value.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `vouches` is no callable or answers no
    /// bool, and what it throws.
    #[php(sensitive(line))]
    pub fn withheld_by(
        &self,
        line: BinarySlice<u8>,
        vouches: &Zval,
    ) -> Result<String, PhpException> {
        let asked = Asked::of(vouches, "what vouches for a name is a callable")?;
        let withheld = self.rules().withheld_by(&lossy(line), &|name| {
            asked.ask(&name, Zval::bool, "what vouches for a name answers a bool")
        });
        asked.answered(withheld)
    }

    /// A value with anything after its question mark withheld: an address
    /// is worth showing and the key riding in its query string is not.
    #[php(sensitive(value))]
    pub fn without_query(&self, value: BinarySlice<u8>) -> String {
        self.rules().without_query(&lossy(value))
    }

    /// A value with every place a URL can carry a credential in withheld:
    /// the query, a fragment of parameters, the login in front of each host,
    /// and a path segment that is a key.
    #[php(sensitive(value))]
    pub fn without_credentials(&self, value: BinarySlice<u8>) -> String {
        self.rules().without_credentials(&lossy(value))
    }

    /// A path held without its address, such as a request's target, with
    /// every place it can carry a credential in withheld, as
    /// `withoutCredentials()` withholds them in the whole address.
    #[php(sensitive(path))]
    pub fn path_without_credentials(&self, path: BinarySlice<u8>) -> String {
        self.rules().path_without_credentials(&lossy(path))
    }
}

impl Withholder {
    /// The crate's rules, as strict as this, with this marker, which `marking` checked.
    fn rules(&self) -> lunarlight_withheld::Withholder<'_> {
        // The crate's default is of a marker that lives for ever, which the
        // shorter-lived rules of this marker take only as a value of their
        // own type.
        let standard: lunarlight_withheld::Withholder<'_> =
            lunarlight_withheld::Withholder::default();
        let rules = lunarlight_withheld::Withholder::new(&self.marker).unwrap_or(standard);
        if self.strict { rules.strict() } else { rules }
    }
}
