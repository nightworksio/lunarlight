//! `Lunarlight\Http\Validators`, `Stamped`, `Cursor`, `ReadBack` and
//! `After`: a listing read back by a poll, a page at a time, to where the
//! poll before stopped.
//!
//! An id is whatever tells an item apart, which a feed's entry with no
//! identifier is told apart by its link, and a private feed's link carries
//! its credential: so an id is behind a method, and a dump shows how many
//! ids are held and never one. A time is an RFC 3339 timestamp to the
//! nanosecond, as a cursor is stored and read back.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use jiff::Timestamp;
use lunarlight_http::poll;

use super::refusal::kinds;
use super::{Request, Response, held, text_of};
use crate::{failure, number, time};

kinds!(
    /// The page after one a listing read, as that page names it.
    After = "Lunarlight\\Http\\After", default End, [
        /// There is one, which the caller asks for.
        Page = "Page": "page",
        /// There is one, which the caller does not follow, as it leads
        /// somewhere the caller does not ask.
        Unfollowed = "Unfollowed": "unfollowed",
        /// There is none: the listing ends.
        End = "End": "end",
    ]
);

/// What a request asks only for a change since, and what an answer gives
/// to ask that with: its `ETag` and its `Last-Modified`, each kept only
/// where a request can carry it back.
#[php_class]
#[php(name = "Lunarlight\\Http\\Validators")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Validators(poll::Validators);

#[php_impl]
impl Validators {
    /// `etag` and `last_modified`, each where an earlier answer gave it, as
    /// the caller kept them, and where a request can carry it back; none
    /// where both are left out.
    pub fn __construct(etag: Option<&str>, last_modified: Option<&str>) -> Self {
        Self(poll::Validators::given(etag, last_modified))
    }

    /// The validators `response` carries, each where a request can carry
    /// it back.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made `response` with no constructor, which it
    /// never does.
    pub fn of(response: &Response) -> Result<Self, PhpException> {
        Ok(Self(poll::Validators::of(held(response.0.as_ref())?)))
    }

    /// The `ETag`, or `null`.
    #[php(getter)]
    pub fn get_etag(&self) -> Option<String> {
        self.0.etag().map(str::to_owned)
    }

    /// The `Last-Modified`, or `null`.
    #[php(getter)]
    pub fn get_last_modified(&self) -> Option<String> {
        self.0.last_modified().map(str::to_owned)
    }

    /// `request`, asking only for what changed since these.
    ///
    /// # Errors
    ///
    /// As `of()`.
    pub fn asked(&self, request: &Request) -> Result<Request, PhpException> {
        let asked = self.0.asked(held(request.0.as_ref())?.clone());
        Ok(Request(Some(asked)))
    }

    /// Whether `response`, the answer to a request asked with these, says
    /// that nothing changed since them: a `304`, where there is one of them
    /// to ask with. A `304` to a request that carried none says nothing.
    ///
    /// # Errors
    ///
    /// As `of()`.
    pub fn unchanged(&self, response: &Response) -> Result<bool, PhpException> {
        Ok(self.0.unchanged(held(response.0.as_ref())?))
    }
}

/// An item a page lists: its id, and when it was made or last changed,
/// where the page says. Its id is behind `id()`.
#[php_class]
#[php(name = "Lunarlight\\Http\\Stamped")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Stamped(Option<poll::Stamped>);

#[php_impl]
impl Stamped {
    /// The item `id`, made or last changed `at`: a `DateTimeInterface`, or
    /// a text read as an RFC 3339 timestamp, as an API writes one, a text
    /// that names none being no time, so the item is weighed by its id.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is neither, or a date outside what the
    /// engine reads.
    #[php(sensitive(id))]
    pub fn __construct(id: &str, at: Option<&Zval>) -> Result<Self, PhpException> {
        Ok(Self(Some(match at.filter(|at| !at.is_null()) {
            Some(at) => match at.str() {
                Some(written) => poll::Stamped::written(id, written),
                None => poll::Stamped::new(id, Some(time::given(at)?)),
            },
            None => poll::Stamped::new(id, None),
        })))
    }

    /// When it was made or last changed, as an RFC 3339 timestamp in UTC,
    /// or `null` where the page says not.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_at(&self) -> Result<Option<String>, PhpException> {
        Ok(held(self.0.as_ref())?.at().map(written))
    }

    /// Its id.
    ///
    /// # Errors
    ///
    /// As `at`.
    pub fn id(&self) -> Result<String, PhpException> {
        super::text_from(self.0.as_ref(), poll::Stamped::id)
    }

    /// What a dump shows of it: its time, and not its id.
    ///
    /// # Errors
    ///
    /// As `at`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("at", self.get_at()?)?;
        Ok(shown)
    }
}

/// How far a poll read a listing: the validators the server last answered
/// with, when the newest item it listed was made or last changed (its
/// mark), and the ids it has seen, newest first. A caller keeps one for
/// each listing it polls, by its parts, and makes it again from them.
#[php_class]
#[php(name = "Lunarlight\\Http\\Cursor")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Cursor(poll::Cursor);

#[php_impl]
impl Cursor {
    /// The cursor of `validators`, none where left out, `mark`, a
    /// `DateTimeInterface` or an RFC 3339 timestamp, and `seen`, the ids
    /// seen, newest first. The default has read nothing.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `mark` is neither or an id no text, and a
    /// `ValueError` where a text `mark` names no time.
    #[php(sensitive(seen))]
    pub fn __construct(
        validators: Option<&Validators>,
        mark: Option<&Zval>,
        seen: Option<&ZendHashTable>,
    ) -> Result<Self, PhpException> {
        let validators = validators.map(|given| given.0.clone()).unwrap_or_default();
        let mark = mark
            .filter(|mark| !mark.is_null())
            .map(moment)
            .transpose()?;
        let seen = seen
            .into_iter()
            .flat_map(ZendHashTable::values)
            .map(text_of);
        Ok(Self(poll::Cursor::new(
            validators,
            mark,
            seen.collect::<Result<_, PhpException>>()?,
        )))
    }

    /// The validators the server last answered with.
    #[php(getter)]
    pub fn get_validators(&self) -> Validators {
        Validators(self.0.validators().clone())
    }

    /// When the newest item read was made or last changed, as an RFC 3339
    /// timestamp in UTC, or `null` where no item said.
    #[php(getter)]
    pub fn get_mark(&self) -> Option<String> {
        self.0.mark().map(written)
    }

    /// The ids seen, newest first.
    pub fn seen(&self) -> Vec<String> {
        self.0.seen().to_vec()
    }

    /// `request` for the first page, asking only for what changed since
    /// the poll before.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made `request` with no constructor, which it
    /// never does.
    pub fn asked(&self, request: &Request) -> Result<Request, PhpException> {
        Ok(Request(Some(
            self.0.asked(held(request.0.as_ref())?.clone()),
        )))
    }

    /// Whether the poll before had read `item`: made or changed before the
    /// mark, or at it with an id seen; or, with no time to compare, an id
    /// seen.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made `item` with no constructor, which it
    /// never does.
    pub fn knows(&self, item: &Stamped) -> Result<bool, PhpException> {
        Ok(self.0.knows(held(item.0.as_ref())?))
    }

    /// Whether a poll reads past the first page: not where the cursor has
    /// read nothing to reach.
    pub fn reads_back(&self) -> bool {
        self.0.reads_back()
    }

    /// What a dump shows of it: its validators, its mark and how many ids
    /// it has seen, and not the ids.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("etag", self.0.validators().etag())?;
        shown.insert("last_modified", self.0.validators().last_modified())?;
        shown.insert("mark", self.get_mark())?;
        shown.insert("seen", number::whole(self.0.seen().len()))?;
        Ok(shown)
    }
}

/// The read of a listing by one poll, a page at a time. The caller asks
/// for the first page as `asked()` writes it, hands each answer to
/// `page()` with every item it lists, and where that says to read on,
/// names the page after it to `onward()`. Once it stops, `cursor()` is the
/// cursor the next poll reads with.
#[php_class]
#[php(name = "Lunarlight\\Http\\ReadBack")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct ReadBack(Option<poll::ReadBack>);

#[php_impl]
impl ReadBack {
    /// The read of a listing ordered by time, newest first, after the poll
    /// that left `before`, reading at most `most_pages`, one where it is
    /// none.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `most_pages` is below zero.
    pub fn __construct(before: &Cursor, most_pages: i64) -> Result<Self, PhpException> {
        let most = number::limit(most_pages)?;
        Ok(Self(Some(poll::ReadBack::new(before.0.clone(), most))))
    }

    /// The read of a listing in whatever order it is listed: every page up
    /// to `most_pages`, whatever a page holds. Its first page is asked for
    /// whatever it holds, or, where the read is `conditional`, only where it
    /// changed since the poll before.
    ///
    /// # Errors
    ///
    /// As the constructor.
    #[php(defaults(conditional = false))]
    pub fn whole(
        before: &Cursor,
        most_pages: i64,
        conditional: bool,
    ) -> Result<Self, PhpException> {
        let read = poll::ReadBack::whole(before.0.clone(), number::limit(most_pages)?);
        Ok(Self(Some(if conditional {
            read.conditional()
        } else {
            read
        })))
    }

    /// How many pages were weighed.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_pages(&self) -> Result<i64, PhpException> {
        Ok(number::whole(held(self.0.as_ref())?.pages()))
    }

    /// Whether the listing changed since the poll before.
    ///
    /// # Errors
    ///
    /// As `pages`.
    #[php(getter)]
    pub fn get_changed(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.changed())
    }

    /// Whether it stopped before it reached what the poll before had read.
    ///
    /// # Errors
    ///
    /// As `pages`.
    #[php(getter)]
    pub fn get_cut(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.cut())
    }

    /// When the newest item the pages read list was made or last changed,
    /// as an RFC 3339 timestamp in UTC, or `null` where none said.
    ///
    /// # Errors
    ///
    /// As `pages`.
    #[php(getter)]
    pub fn get_newest(&self) -> Result<Option<String>, PhpException> {
        Ok(held(self.0.as_ref())?.newest().map(written))
    }

    /// `request` for the first page, asking only for what changed since
    /// the poll before, or as it is where the read is whole and not
    /// conditional.
    ///
    /// # Errors
    ///
    /// As `pages`.
    pub fn asked(&self, request: &Request) -> Result<Request, PhpException> {
        let request = held(request.0.as_ref())?.clone();
        Ok(Request(Some(held(self.0.as_ref())?.asked(request))))
    }

    /// Whether `response`, the answer to the request for the first page,
    /// says that nothing changed since the poll before: not where it was
    /// asked with no validators, nor of a later page.
    ///
    /// # Errors
    ///
    /// As `pages`.
    pub fn unchanged(&self, response: &Response) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.unchanged(held(response.0.as_ref())?))
    }

    /// Weighs the page `response` answered, which lists `items`, each a
    /// `Stamped`, and says whether to read the page after it.
    ///
    /// # Errors
    ///
    /// As `pages`, and a `TypeError` where an item is no `Stamped`.
    pub fn page(
        &mut self,
        response: &Response,
        items: &ZendHashTable,
    ) -> Result<bool, PhpException> {
        let items = items
            .values()
            .map(|item| {
                let item = item.extract::<ext_php_rs::types::ClassRef<Stamped>>();
                let item = item.ok_or_else(|| failure::type_error("each item is a Stamped"))?;
                held(item.0.as_ref()).cloned()
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        let response = held(response.0.as_ref())?;
        Ok(self.read()?.page(response, &items))
    }

    /// Whether `item`, which a page this read weighed lists, is fresh to
    /// this poll: one the poll before had not read, and the first time
    /// this read is asked of it.
    ///
    /// # Errors
    ///
    /// As `pages`.
    pub fn fresh(&mut self, item: &Stamped) -> Result<bool, PhpException> {
        let item = held(item.0.as_ref())?;
        Ok(self.read()?.fresh(item))
    }

    /// Whether a page this read weighed listed an item of the id `id`.
    ///
    /// # Errors
    ///
    /// As `pages`.
    #[php(sensitive(id))]
    pub fn listed(&self, id: &str) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.listed(id))
    }

    /// Cuts the read, where the caller finds that nothing proves it reached
    /// what the poll before had read.
    ///
    /// # Errors
    ///
    /// As `pages`.
    pub fn cut_short(&mut self) -> Result<(), PhpException> {
        self.read()?.cut_short();
        Ok(())
    }

    /// Whether to ask for the page after the one last weighed, as `after`
    /// names it: where the last page said to read on, the listing goes on
    /// and fewer than the most pages are read. A next page not followed,
    /// or one past the most pages, cuts the read.
    ///
    /// # Errors
    ///
    /// As `pages`.
    pub fn onward(&mut self, after: After) -> Result<bool, PhpException> {
        let after = match after {
            After::Page => poll::After::Page(()),
            After::Unfollowed => poll::After::Unfollowed,
            After::End => poll::After::End,
        };
        Ok(self.read()?.onward(after).is_some())
    }

    /// The cursor the next poll reads with, remembering the newest
    /// `remembered` ids, and those at the newest time past them.
    ///
    /// # Errors
    ///
    /// As `pages`, and a `ValueError` where `remembered` is below zero.
    pub fn cursor(&self, remembered: i64) -> Result<Cursor, PhpException> {
        let remembered = number::limit(remembered)?;
        Ok(Cursor(held(self.0.as_ref())?.cursor(remembered)))
    }

    /// What a dump shows of it: how far it read, and no id.
    ///
    /// # Errors
    ///
    /// As `pages`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("pages", self.get_pages()?)?;
        shown.insert("changed", self.get_changed()?)?;
        shown.insert("cut", self.get_cut()?)?;
        shown.insert("newest", self.get_newest()?)?;
        Ok(shown)
    }
}

impl ReadBack {
    /// The read, to be changed.
    ///
    /// # Errors
    ///
    /// As `pages`.
    fn read(&mut self) -> Result<&mut poll::ReadBack, PhpException> {
        self.0.as_mut().ok_or_else(crate::thrown::unmade_object)
    }
}

/// `at` as a cursor is stored: an RFC 3339 timestamp in UTC, to the
/// nanosecond where it has one.
fn written(at: Timestamp) -> String {
    at.to_string()
}

/// The instant `mark` names: a `DateTimeInterface`, or an RFC 3339
/// timestamp.
///
/// # Errors
///
/// A `ValueError` where a text names no time, and as `time::given()`.
fn moment(mark: &Zval) -> Result<Timestamp, PhpException> {
    match mark.str() {
        Some(text) => text
            .parse()
            .map_err(|_| failure::value_error("a mark is an RFC 3339 timestamp")),
        None => time::given(mark),
    }
}
