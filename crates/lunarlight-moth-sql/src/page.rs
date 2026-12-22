//! Pages of the rows a statement answers: by a page's number, and by a
//! cursor that says where the last page ended.
//!
//! Nothing here writes SQL. A page is two values an application binds to
//! the `LIMIT` and the `OFFSET` it wrote, or to the comparison its
//! `WHERE` makes with the last row of the page before, and a shape its
//! rows are answered in. Both are the same in every dialect, as `LIMIT`
//! and `OFFSET` are.
//!
//! Each asks the statement for one row more than a page holds, and that
//! row is not answered: it says whether more follow, so no page needs a
//! count of all rows to know it is the last.

use std::fmt;

use lunarlight_crypto::{Hash, SharedKey, decode_base64url, encode_base64url, hmac, hmac_holds};
use lunarlight_store::Value;
use serde::ser::{Serialize, SerializeStruct, Serializer};

use crate::value::{Params, Row};

/// The most characters of a cursor that are read, and the most one that
/// is made has: a cursor carries the values a page is ordered by, an id
/// and a time or a name, which are far shorter.
pub const MOST_CURSOR: usize = 1024;

/// What a cursor's tag is made over before the query's name and the
/// cursor's values: the tag of no other format, and of no later version of
/// this one, is a cursor's. The NUL ends it, which no text holds.
const DOMAIN: &[u8] = b"lunarlight-moth-sql.cursor.v1\0";

/// The bytes of a cursor's tag: an HMAC over SHA-256, whole.
const TAG: usize = 32;

/// What begins a value written in a cursor: `NULL`.
const NULL: u8 = 0;
/// An integer, and after it its eight bytes, the highest first.
const INTEGER: u8 = 1;
/// Text, and after it the count of its bytes in four, and the bytes.
const TEXT: u8 = 2;
/// Bytes, written as text is.
const BYTES: u8 = 3;

/// `asked` rows a page, held to at least one and at most `most`, which is
/// itself at least one.
fn bounded(asked: u32, most: u32) -> u32 {
    asked.clamp(1, most.max(1))
}

/// One row more than a page of `per_page` holds, as a statement's `LIMIT`
/// is bound.
fn peeked(per_page: u32) -> i64 {
    i64::from(per_page).saturating_add(1)
}

/// Cuts `rows` to a page of `per_page`, and answers whether more were
/// read: the row past the page, which says that more follow.
fn kept<T>(rows: &mut Vec<T>, per_page: u32) -> bool {
    let most = usize::try_from(per_page).unwrap_or(usize::MAX);
    let more = rows.len() > most;
    rows.truncate(most);
    more
}

/// A page asked for by its number: which page, and how many rows each
/// holds.
///
/// A client names both, so both are held to bounds as it is made: a page
/// below the first is the first, and a page of no rows, or of more than
/// the application allows, is one of a row or of that many.
///
/// ```
/// use lunarlight_moth_sql::Offset;
///
/// // What a statement ending `LIMIT $1 OFFSET $2` is bound with.
/// let third = Offset::new(3, 20, 100);
/// assert_eq!((third.limit(), third.offset()), (21, 40));
///
/// // Twenty-one rows were read, so twenty are answered, and more follow.
/// let page = third.page((0..21).collect::<Vec<i64>>(), Some(75));
/// assert_eq!((page.items.len(), page.more, page.total), (20, true, Some(75)));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offset {
    page: u32,
    per_page: u32,
}

impl Offset {
    /// The page `page`, counted from 1, of `per_page` rows, of which a
    /// page holds `most` at most.
    #[must_use]
    pub fn new(page: u32, per_page: u32, most: u32) -> Self {
        Self {
            page: page.max(1),
            per_page: bounded(per_page, most),
        }
    }

    /// The page's number, counted from 1.
    #[must_use]
    pub const fn number(self) -> u32 {
        self.page
    }

    /// How many rows a page holds.
    #[must_use]
    pub const fn per_page(self) -> u32 {
        self.per_page
    }

    /// What the statement's `LIMIT` is bound with: one row more than the
    /// page holds, which [`page`](Self::page) reads as more to follow.
    #[must_use]
    pub fn limit(self) -> i64 {
        peeked(self.per_page)
    }

    /// What the statement's `OFFSET` is bound with: the rows of the pages
    /// before this one.
    #[must_use]
    pub fn offset(self) -> i64 {
        i64::from(self.page.saturating_sub(1)).saturating_mul(i64::from(self.per_page))
    }

    /// The page of `rows`, which the statement answered for
    /// [`limit`](Self::limit) and [`offset`](Self::offset), with the count
    /// of all rows where the application asked for one.
    #[must_use]
    pub fn page<T>(self, mut rows: Vec<T>, total: Option<u64>) -> Page<T> {
        let more = kept(&mut rows, self.per_page);
        Page {
            items: rows,
            page: self.page,
            per_page: self.per_page,
            total,
            more,
        }
    }
}

/// A page of rows asked for by its number, as an answer carries it.
///
/// Written as JSON it is `{"items": […], "page": 1, "per_page": 20,
/// "total": 75, "more": true}`, with no `total` where none was counted;
/// [`page_schema!`](crate::page_schema) is its JSON Schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    /// The page's rows, in the statement's order.
    pub items: Vec<T>,
    /// The page's number, counted from 1.
    pub page: u32,
    /// How many rows a page holds.
    pub per_page: u32,
    /// How many rows there are on all pages, where they were counted.
    pub total: Option<u64>,
    /// Whether a page follows this one.
    pub more: bool,
}

impl<T: Serialize> Serialize for Page<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut page = serializer.serialize_struct("Page", 5)?;
        page.serialize_field("items", &self.items)?;
        page.serialize_field("page", &self.page)?;
        page.serialize_field("per_page", &self.per_page)?;
        match self.total {
            Some(total) => page.serialize_field("total", &total)?,
            None => page.skip_field("total")?,
        }
        page.serialize_field("more", &self.more)?;
        page.end()
    }
}

/// The JSON Schema of a [`Page`] of the type the contract names `$item`,
/// for a type of the application's that describes one. It names the item
/// as `#/$defs/` and its name, as a contract's schemas name each other.
///
/// ```
/// const NOTES: &str = lunarlight_moth_sql::page_schema!("Note");
/// assert!(NOTES.contains(r##""items": {"$ref": "#/$defs/Note"}"##));
/// ```
#[macro_export]
macro_rules! page_schema {
    ($item:literal) => {
        concat!(
            r##"{"type": "object", "properties": {"items": {"type": "array", "items": {"$ref": "#/$defs/"##,
            $item,
            r##""}}, "page": {"type": "integer"}, "per_page": {"type": "integer"}, "total": {"type": "integer"}, "more": {"type": "boolean"}}, "required": ["items", "page", "per_page", "more"]}"##
        )
    };
}

/// Why a cursor was not read, or not made.
///
/// A cursor comes back from a client, so each of these but
/// [`Long`](Self::Long) as it is made is the client's to mend, by asking
/// for the first page again. None holds a byte of the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CursorError {
    /// The cursor is longer than [`MOST_CURSOR`] characters: one that was
    /// sent is not read, and one whose values are that long is not made,
    /// as it would not be read back.
    Long,
    /// The cursor is not one this crate writes: not base64url, or shorter
    /// than its tag.
    Unreadable,
    /// The cursor's tag does not hold: it was changed, made under another
    /// key, or made for another query.
    Forged,
    /// The cursor holds, and its values are not those the query reads: the
    /// query's order was changed under the name it keeps.
    Unfit,
}

impl CursorError {
    /// The kind of the error, in `snake_case`: the name a caller matches,
    /// whatever its message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Long => "long",
            Self::Unreadable => "unreadable",
            Self::Forged => "forged",
            Self::Unfit => "unfit",
        }
    }
}

impl fmt::Display for CursorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Long => "the cursor is longer than a cursor is",
            Self::Unreadable => "the cursor is not one that was handed out",
            Self::Forged => "the cursor was changed, or was made for another query",
            Self::Unfit => "the cursor's values are not those the query is ordered by",
        })
    }
}

impl std::error::Error for CursorError {}

/// Pages of one query asked for by a cursor: where the page before ended,
/// as the values its last row is ordered by.
///
/// The statement orders its rows by columns that together are unique, and
/// asks for those after the cursor's values, as `WHERE (created, id) >
/// ($2, $3) ORDER BY created, id LIMIT $4` does in every dialect. A page
/// then costs the same however far it is from the first, and a row added
/// while a client pages moves none.
///
/// A cursor is opaque to a client and cannot be made or changed by one:
/// it is the values and an HMAC-SHA256 of them under the application's
/// key, with the name of the query it pages, in base64url. One made for
/// another query, under another key, or changed since, is refused as
/// [`CursorError::Forged`]. It is signed and not sealed: whoever holds a
/// cursor can read the values in it, which are columns of the row the
/// client was answered.
///
/// ```
/// use lunarlight_crypto::SharedKey;
/// use lunarlight_moth_sql::{CursorError, Keyset};
/// use lunarlight_secret::Secret;
///
/// let key = SharedKey::new(Secret::named("CURSOR_KEY", vec![7_u8; 32]))?;
/// let notes = Keyset::new(key.clone(), "notes by id", 2, 100);
///
/// // No cursor is the first page, and its statement is bound `LIMIT 3`.
/// assert_eq!(notes.after::<(i64,)>(None), Ok(None));
/// assert_eq!(notes.limit(), 3);
///
/// // Three rows were read: two are answered, with a cursor to the rest.
/// let slice = notes.slice(vec![10_i64, 11, 12], |id| (*id,))?;
/// assert_eq!(slice.items, [10, 11]);
/// let cursor = slice.next.ok_or("more rows follow")?;
/// assert_eq!(notes.after::<(i64,)>(Some(cursor.as_str())), Ok(Some((11,))));
///
/// // Another query does not read it.
/// let tags = Keyset::new(key, "tags by id", 2, 100);
/// assert_eq!(tags.after::<(i64,)>(Some(cursor.as_str())), Err(CursorError::Forged));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct Keyset {
    key: SharedKey,
    query: String,
    per_page: u32,
}

impl Keyset {
    /// Pages of `per_page` rows, `most` at most, of the query the
    /// application names `query`, their cursors signed under `key`.
    ///
    /// The name is what a cursor is made for: a query of another name
    /// reads none of this one's. Give each query that pages a name of its
    /// own, and a new one where its order changes.
    #[must_use]
    pub fn new(key: SharedKey, query: impl Into<String>, per_page: u32, most: u32) -> Self {
        Self {
            key,
            query: query.into(),
            per_page: bounded(per_page, most),
        }
    }

    /// How many rows a page holds.
    #[must_use]
    pub const fn per_page(&self) -> u32 {
        self.per_page
    }

    /// What the statement's `LIMIT` is bound with: one row more than the
    /// page holds, which [`slice`](Self::slice) reads as more to follow.
    #[must_use]
    pub fn limit(&self) -> i64 {
        peeked(self.per_page)
    }

    /// What a cursor's tag is made over: the domain, the query's name
    /// with its length before it, so that no name and values read as
    /// another name's, and the values as they are written.
    fn signed(&self, body: &[u8]) -> Vec<u8> {
        let query = self.query.as_bytes();
        let length = u64::try_from(query.len()).unwrap_or(u64::MAX);
        [DOMAIN, length.to_be_bytes().as_slice(), query, body].concat()
    }

    /// The cursor whose values are written as `body`.
    fn sealed(&self, body: &[u8]) -> String {
        let tag = hmac(&self.key, Hash::Sha256, &self.signed(body));
        encode_base64url(&[body, tag.as_slice()].concat())
    }

    /// The cursor of the row ordered by `keys`: what a client sends back
    /// to be answered the rows after it.
    ///
    /// # Errors
    ///
    /// [`CursorError::Long`] where the values make a cursor longer than
    /// [`MOST_CURSOR`], which would not be read back.
    pub fn cursor(&self, keys: impl Params) -> Result<String, CursorError> {
        let cursor = self.sealed(&written(&keys.values()));
        if cursor.len() > MOST_CURSOR {
            return Err(CursorError::Long);
        }
        Ok(cursor)
    }

    /// The values `cursor` holds, read as the `R` the query's rows are
    /// ordered by, a tuple as a row is read as one.
    ///
    /// # Errors
    ///
    /// As [`CursorError`] says: a cursor that is too long, is not one,
    /// does not hold for this query and key, or holds other values than
    /// an `R`.
    pub fn read<R: Row>(&self, cursor: &str) -> Result<R, CursorError> {
        if cursor.len() > MOST_CURSOR {
            return Err(CursorError::Long);
        }
        let bytes = decode_base64url(cursor).ok_or(CursorError::Unreadable)?;
        let (body, tag) = bytes
            .split_last_chunk::<TAG>()
            .ok_or(CursorError::Unreadable)?;
        if !hmac_holds(&self.key, Hash::Sha256, &self.signed(body), tag) {
            return Err(CursorError::Forged);
        }
        let values = values(body).ok_or(CursorError::Unfit)?;
        R::row(values).map_err(|_| CursorError::Unfit)
    }

    /// Where the page asked for begins: the values of `cursor`, or `None`
    /// for the first page, which a request with no cursor asks for.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read).
    pub fn after<R: Row>(&self, cursor: Option<&str>) -> Result<Option<R>, CursorError> {
        cursor.map(|cursor| self.read(cursor)).transpose()
    }

    /// The page of `rows`, which the statement answered for
    /// [`limit`](Self::limit), with the cursor of its last row where more
    /// follow. `key` gives the values a row is ordered by, in the order
    /// the statement compares them.
    ///
    /// # Errors
    ///
    /// As [`cursor`](Self::cursor).
    pub fn slice<T, K: Params>(
        &self,
        mut rows: Vec<T>,
        key: impl Fn(&T) -> K,
    ) -> Result<Slice<T>, CursorError> {
        let more = kept(&mut rows, self.per_page);
        let last = rows.last().filter(|_| more);
        let next = last.map(|last| self.cursor(key(last))).transpose()?;
        Ok(Slice { items: rows, next })
    }
}

/// The values of a cursor as they are written: each by its kind, an
/// integer in eight bytes, and text and bytes after their length.
fn written(values: &[Value]) -> Vec<u8> {
    let mut body = Vec::new();
    for value in values {
        match value {
            Value::Null => body.push(NULL),
            Value::Integer(integer) => {
                body.push(INTEGER);
                body.extend_from_slice(&integer.to_be_bytes());
            }
            Value::Text(text) => lengthed(&mut body, TEXT, text.as_bytes()),
            Value::Bytes(bytes) => lengthed(&mut body, BYTES, bytes),
        }
    }
    body
}

/// Writes `bytes` to `body` as a value of `kind`, after their length. A
/// value too long to count in four bytes is written with the longest
/// length there is, and makes a cursor far longer than one may be.
fn lengthed(body: &mut Vec<u8>, kind: u8, bytes: &[u8]) {
    let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    body.push(kind);
    body.extend_from_slice(&length.to_be_bytes());
    body.extend_from_slice(bytes);
}

/// The values `body` writes, or `None` where it is not what
/// [`written`] writes.
fn values(mut body: &[u8]) -> Option<Vec<Value>> {
    let mut values = Vec::new();
    while let Some((&kind, rest)) = body.split_first() {
        let (value, rest) = match kind {
            NULL => (Value::Null, rest),
            INTEGER => {
                let (integer, rest) = rest.split_first_chunk::<8>()?;
                (Value::Integer(i64::from_be_bytes(*integer)), rest)
            }
            TEXT => {
                let (text, rest) = counted(rest)?;
                (Value::Text(String::from_utf8(text.to_vec()).ok()?), rest)
            }
            BYTES => {
                let (bytes, rest) = counted(rest)?;
                (Value::Bytes(bytes.to_vec()), rest)
            }
            _ => return None,
        };
        values.push(value);
        body = rest;
    }
    Some(values)
}

/// The bytes `body` begins with after their length, and what follows
/// them.
fn counted(body: &[u8]) -> Option<(&[u8], &[u8])> {
    let (length, rest) = body.split_first_chunk::<4>()?;
    let length = usize::try_from(u32::from_be_bytes(*length)).unwrap_or(usize::MAX);
    rest.split_at_checked(length)
}

/// A page of rows asked for by a cursor, as an answer carries it.
///
/// Written as JSON it is `{"items": […], "next": "…"}`, with no `next`
/// on the last page; [`slice_schema!`](crate::slice_schema) is its JSON
/// Schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slice<T> {
    /// The page's rows, in the statement's order.
    pub items: Vec<T>,
    /// The cursor a client sends back for the page after this one, where
    /// one follows.
    pub next: Option<String>,
}

impl<T: Serialize> Serialize for Slice<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut slice = serializer.serialize_struct("Slice", 2)?;
        slice.serialize_field("items", &self.items)?;
        match &self.next {
            Some(next) => slice.serialize_field("next", next)?,
            None => slice.skip_field("next")?,
        }
        slice.end()
    }
}

/// The JSON Schema of a [`Slice`] of the type the contract names `$item`,
/// as [`page_schema!`](crate::page_schema) is a page's.
///
/// ```
/// const NOTES: &str = lunarlight_moth_sql::slice_schema!("Note");
/// assert!(NOTES.contains(r#""next": {"type": "string"}"#));
/// ```
#[macro_export]
macro_rules! slice_schema {
    ($item:literal) => {
        concat!(
            r##"{"type": "object", "properties": {"items": {"type": "array", "items": {"$ref": "#/$defs/"##,
            $item,
            r##""}}, "next": {"type": "string"}}, "required": ["items"]}"##
        )
    };
}

#[cfg(test)]
mod tests;
