//! `Lunarlight\ActivityPub\Ids`, what an id may be, `Limits`, how much of a
//! document is read, `Context`, whether a document must name Activity
//! Streams, and `Rules`, which hold them all.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::http::MediaReading;
use crate::http::refusal::kinds;
use crate::number::{limit, whole};

/// What an id may be: an `https` URL on a host name with no port, unless it
/// is taken over plain HTTP or with a port, as a server under test is. An
/// id is taken only as the URL parser writes it, so ids are compared as
/// they are written. Each setting answers new ids.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Ids")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Ids(pub(super) lunarlight_activitypub::Ids);

#[php_impl]
impl Ids {
    /// Ids over `https`, on a host name with no port.
    pub fn __construct() -> Self {
        Self(lunarlight_activitypub::Ids::new())
    }

    /// The same ids, taken over plain HTTP too.
    pub fn with_http(&self) -> Self {
        Self(self.0.with_http())
    }

    /// The same ids, taken with a port too.
    pub fn with_ports(&self) -> Self {
        Self(self.0.with_ports())
    }

    /// Whether an id over plain HTTP is taken.
    #[php(getter)]
    pub fn get_http(&self) -> bool {
        self.0.http()
    }

    /// Whether an id with a port is taken.
    #[php(getter)]
    pub fn get_ports(&self) -> bool {
        self.0.ports()
    }

    /// The origin of `id`, its scheme, host and any port, where it is an id
    /// these take.
    pub fn origin(&self, id: &str) -> Option<String> {
        self.0.origin(id)
    }

    /// Whether `one` and `other` are ids these take, on the same origin.
    pub fn same_origin(&self, one: &str, other: &str) -> bool {
        self.0.same_origin(one, other)
    }
}

kinds!(
    /// Whether a document must name the Activity Streams context, by the
    /// name each has in every language.
    Context = "Lunarlight\\ActivityPub\\Context", default Required, into lunarlight_activitypub::Context, [
        /// A document that names no Activity Streams context is refused.
        Required = "Required": "required",
        /// A document that names no context is read as Activity Streams, as
        /// some servers write theirs.
        Assumed = "Assumed": "assumed",
    ]
);

/// How much of a document is read: how many bytes, and how deep. One past
/// a limit is refused whole. Each setting answers new limits.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(lunarlight_activitypub::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of a document that are read unless the limits say
    /// otherwise: 256 KiB.
    const MOST_BYTES: i64 = 256 * 1024;

    /// How deep a document is read unless the limits say otherwise.
    const MOST_DEPTH: i64 = 32;

    /// The reader's own limits, each its `MOST_` constant.
    pub fn __construct() -> Self {
        Self(lunarlight_activitypub::Limits::new())
    }

    /// The same limits, reading at most `bytes` bytes of a document.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, reading a document at most `depth` deep.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `depth` is below 0.
    pub fn depth(&self, depth: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.depth(limit(depth)?)))
    }

    /// The most bytes of a document that are read.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// How deep a document is read.
    pub fn most_depth(&self) -> i64 {
        whole(self.0.most_depth())
    }
}

impl Limits {
    /// The limits PHP handed over, or the reader's own where it handed none.
    pub(super) fn or_own(limits: Option<&Self>) -> lunarlight_activitypub::Limits {
        limits.map_or_else(lunarlight_activitypub::Limits::new, |limits| limits.0)
    }
}

/// What a document is read with: the ids it may name, the limits it is read
/// within, whether it must name the Activity Streams context, and how
/// strictly the media type a server answers it as is read.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Rules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Rules {
    ids: lunarlight_activitypub::Ids,
    limits: lunarlight_activitypub::Limits,
    context: Context,
    media: MediaReading,
}

#[php_impl]
impl Rules {
    /// The rules of `ids`, `https` alone where it is left out, `limits`, the
    /// reader's own where they are left out, `context`, and `media`.
    #[php(defaults(context = Context::Required, media = MediaReading::Strict))]
    pub fn __construct(
        ids: Option<&Ids>,
        limits: Option<&Limits>,
        context: Context,
        media: MediaReading,
    ) -> Self {
        Self {
            ids: ids.map_or_else(lunarlight_activitypub::Ids::new, |ids| ids.0),
            limits: Limits::or_own(limits),
            context,
            media,
        }
    }

    /// The ids a document may name.
    #[php(getter)]
    pub fn get_ids(&self) -> Ids {
        Ids(self.ids)
    }

    /// How much of a document is read.
    #[php(getter)]
    pub fn get_limits(&self) -> Limits {
        Limits(self.limits)
    }

    /// Whether a document must name the Activity Streams context.
    #[php(getter)]
    pub fn get_context(&self) -> Context {
        self.context
    }

    /// How strictly the media type a server answers a document as is read.
    #[php(getter)]
    pub fn get_media(&self) -> MediaReading {
        self.media
    }
}

impl Rules {
    /// The crate's rules.
    pub(super) const fn read(&self) -> lunarlight_activitypub::Rules {
        lunarlight_activitypub::Rules {
            limits: self.limits,
            ids: self.ids,
            context: self.context.read(),
            media: self.media.read(),
        }
    }

    /// The crate's rules of those PHP handed over, or its own where it handed
    /// none.
    pub(super) fn or_own(rules: Option<&Self>) -> lunarlight_activitypub::Rules {
        rules.map_or_else(lunarlight_activitypub::Rules::new, Self::read)
    }
}
