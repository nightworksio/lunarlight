//! `Lunarlight\Problem\Problem`, and `Repeated`, a problem with how many
//! times it happened.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::{Code, Remedy, Severity, State, Step};
use crate::failure;
use crate::number::{count, whole};
use crate::thrown::made_by_factories;

/// A problem: what happened, what it means and what to do about it, under
/// the code it is a kind of. It is written as an RFC 9457 problem document
/// by `document()`, answered with its status as
/// `application/problem+json`. Its technical detail, any credential in it
/// withheld, is for whoever runs the service, behind `detail()`, and never
/// in the document. An extension member is no property of it: its value
/// leaves in the document and through `members()`, which are asked for.
#[php_class]
#[php(name = "Lunarlight\\Problem\\Problem")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Problem(lunarlight_problem::Problem);

#[php_impl]
impl Problem {
    /// The problem `code`: `what` happened, in one plain sentence, what it
    /// `means` for the reader, and `todo`, phrased as something to do.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `code` is retired: it stays in the index, and
    /// nothing raises it, as the crate makes no constant of one.
    pub fn __construct(
        code: &Code,
        what: &str,
        means: &str,
        todo: &str,
    ) -> Result<Self, PhpException> {
        if let Some(when) = code.0.declaration().retired {
            return Err(failure::value_error(format!(
                "{} was retired in {when}, and nothing raises it; give the problem a code of its own",
                code.0.as_str()
            )));
        }
        Ok(Self(lunarlight_problem::Problem::new(
            code.0, what, means, todo,
        )))
    }

    /// The same problem with the technical `detail`, any credential in it
    /// withheld. A text that is not UTF-8 is read with U+FFFD for what is
    /// not.
    #[php(sensitive(detail))]
    pub fn with_detail(&self, detail: BinarySlice<u8>) -> Self {
        let detail = String::from_utf8_lossy(detail.into());
        Self(self.0.clone().with_detail(&detail))
    }

    /// The same problem, saying that asking again may succeed once
    /// `milliseconds` have passed, held in whole seconds, a part of one
    /// rounded up, as a `Retry-After` header says it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn with_retry_after(&self, milliseconds: i64) -> Result<Self, PhpException> {
        let wait =
            core::time::Duration::from_millis(count(milliseconds, "a wait in milliseconds")?);
        Ok(Self(self.0.clone().with_retry_after(wait)))
    }

    /// The same problem, standing where `state` says, and `State::Actionable`
    /// until it is said.
    pub fn in_state(&self, state: State) -> Self {
        Self(self.0.clone().in_state(state.read()))
    }

    /// The same problem, naming where what to do is done: a command, a page
    /// or a setting, for its reader to see. Any credential in it is
    /// withheld.
    pub fn todo_at(&self, place: &str) -> Self {
        Self(self.0.clone().todo_at(place))
    }

    /// The same problem, with `remedy` to try where those before it did not
    /// help.
    pub fn or_try(&self, remedy: &Remedy) -> Self {
        Self(self.0.clone().or_try(remedy.0.clone()))
    }

    /// The same problem, with what each step of the work it ended came to, a
    /// list of `Step`s in the order of the work, in place of any it was given
    /// before.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of them is no `Step`.
    pub fn with_steps(&self, steps: &ZendHashTable) -> Result<Self, PhpException> {
        let steps = steps
            .values()
            .map(|value| {
                let step = value.extract::<ClassRef<Step>>();
                let step = step.map(|step| step.0.clone());
                step.ok_or_else(|| failure::type_error("a Step was expected"))
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        Ok(Self(self.0.clone().with_steps(steps)))
    }

    /// The same problem, its document saying in `detail_withheld` that there
    /// is a technical detail which is not in it, where there is one.
    pub fn marking_detail(&self) -> Self {
        Self(self.0.clone().marking_detail())
    }

    /// Each thing to do about it, the most likely first: `todo`, and each
    /// given with `orTry()`.
    pub fn remedies(&self) -> Vec<Remedy> {
        self.0.remedies().into_iter().map(Remedy).collect()
    }

    /// What each step of the work it ended came to, in the order of the
    /// work.
    pub fn steps(&self) -> Vec<Step> {
        self.0.steps().iter().cloned().map(Step).collect()
    }

    /// Whether its document says that it has a detail which is not in it.
    pub fn marks_detail(&self) -> bool {
        self.0.marks_detail()
    }

    /// The same problem, led to by `cause`.
    pub fn caused_by(&self, cause: &Problem) -> Self {
        Self(self.0.clone().caused_by(cause.0.clone()))
    }

    /// The same problem, its document holding the member `name` of `value`
    /// beside its own: an extension member, as RFC 9457 names one. `value`
    /// is one JSON value, as text, written into the document as it is
    /// given, without the whitespace around it, after the document's own
    /// members and the extension members given before.
    ///
    /// # Errors
    ///
    /// A `ValueError` that says why, in the crate's words: the name is
    /// none every language writes, is one the document writes itself or
    /// one given before, the problem holds as many as it may, or the value
    /// is too long, nests too deep or is not JSON, as one that is not
    /// UTF-8 is not.
    #[php(sensitive(value))]
    pub fn with_member(&self, name: &str, value: BinarySlice<u8>) -> Result<Self, PhpException> {
        let value = std::str::from_utf8(value.into())
            .map_err(|_| failure::value_error(lunarlight_problem::MemberError::Json.to_string()))?;
        let taken = self.0.clone().with_member(name, value);
        taken
            .map(Self)
            .map_err(|refused| failure::value_error(refused.to_string()))
    }

    /// Its extension members, the JSON text of each by its name, in the
    /// order they were given.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the array.
    pub fn members(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut members = ZendHashTable::new();
        for (name, value) in self.0.members() {
            members.insert(name, value)?;
        }
        Ok(members)
    }

    /// The kind of problem it is.
    #[php(getter)]
    pub fn get_code(&self) -> Code {
        Code(self.0.code())
    }

    /// What happened.
    #[php(getter)]
    pub fn get_what(&self) -> String {
        self.0.what().to_owned()
    }

    /// What it means for the reader.
    #[php(getter)]
    pub fn get_means(&self) -> String {
        self.0.means().to_owned()
    }

    /// What to do about it.
    #[php(getter)]
    pub fn get_todo(&self) -> String {
        self.0.todo().to_owned()
    }

    /// How long until asking again may succeed, in milliseconds of whole
    /// seconds, where it is known.
    #[php(getter)]
    pub fn get_retry_after(&self) -> Option<i64> {
        self.0.retry_after().map(|wait| whole(wait.as_millis()))
    }

    /// The problem that led to this one, where there is one.
    #[php(getter)]
    pub fn get_cause(&self) -> Option<Problem> {
        self.0.cause().cloned().map(Self)
    }

    /// The status it is answered with, its code's.
    #[php(getter)]
    pub fn get_status(&self) -> i64 {
        i64::from(self.0.status())
    }

    /// How much it matters, its code's.
    #[php(getter)]
    pub fn get_severity(&self) -> Severity {
        Severity::of(self.0.severity())
    }

    /// Where it stands with respect to being put right.
    #[php(getter)]
    pub fn get_state(&self) -> State {
        State::of(self.0.state())
    }

    /// What a process that ends on it exits with, its code's.
    #[php(getter)]
    pub fn get_exit(&self) -> i64 {
        i64::from(self.0.exit())
    }

    /// The technical detail, any credential in it withheld, where it was
    /// given one.
    pub fn detail(&self) -> Option<String> {
        self.0.detail().map(str::to_owned)
    }

    /// Its problem document, as the text a surface answers a request with:
    /// `type`, `title`, `status`, `detail` (what happened), `code`, `means`,
    /// `todo`, `severity`, `state`, `retry_after` in whole seconds,
    /// `remedies`, `steps`, `detail_withheld`, `cause` and each extension
    /// member, in that order, each from `state` on where there is something
    /// to say, and the technical detail left out.
    pub fn document(&self) -> String {
        self.0.document()
    }

    /// The code and what happened, on one line, for a log.
    pub fn __to_string(&self) -> String {
        self.0.to_string()
    }
}

#[cfg(any(
    feature = "codegen",
    feature = "codeowners",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "http",
    feature = "ical",
    feature = "ident",
    feature = "json",
    feature = "jsonld",
    feature = "locale",
    feature = "merge",
    feature = "messageformat",
    feature = "openid",
    feature = "redact",
    feature = "schedule",
    feature = "sse",
    feature = "statement",
    feature = "yaml"
))]
impl Problem {
    /// The crate's problem, as PHP holds it.
    pub(crate) const fn of(problem: lunarlight_problem::Problem) -> Self {
        Self(problem)
    }
}

/// One problem, with how many times it happened, as `Repeated::folded()`
/// counts it. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Problem\\Repeated")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Repeated {
    problem: lunarlight_problem::Problem,
    times: usize,
    said: Option<String>,
}

/// A problem of no code that happened once, which PHP never makes of a
/// final class of an extension with no constructor.
impl Default for Repeated {
    fn default() -> Self {
        let code = Code::default().0;
        Self {
            problem: lunarlight_problem::Problem::new(code, "", "", ""),
            times: 1,
            said: None,
        }
    }
}

#[php_impl]
impl Repeated {
    /// `problems` with each that is the same as one before it, the same code
    /// and the same account of what happened, folded into that one, which
    /// keeps its place and counts it.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of them is no `Problem`.
    pub fn folded(problems: &ZendHashTable) -> Result<Vec<Repeated>, PhpException> {
        let problems = problems
            .values()
            .map(|value| {
                let problem = value.extract::<ClassRef<Problem>>();
                let problem = problem.map(|problem| problem.0.clone());
                problem.ok_or_else(|| failure::type_error("a Problem was expected"))
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        let folded = lunarlight_problem::folded(problems)
            .into_iter()
            .map(|one| Self {
                problem: one.problem().clone(),
                times: one.times(),
                said: one.times_said().map(|said| said.to_string()),
            });
        Ok(folded.collect())
    }

    /// The problem, as it was first reported.
    #[php(getter)]
    pub fn get_problem(&self) -> Problem {
        Problem(self.problem.clone())
    }

    /// How many times it happened, at least once.
    #[php(getter)]
    pub fn get_times(&self) -> i64 {
        whole(self.times)
    }

    /// How the count is said, `this happened 2 times`, or `null` where it
    /// happened once.
    #[php(getter)]
    pub fn get_said(&self) -> Option<String> {
        self.said.clone()
    }
}
