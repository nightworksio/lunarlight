//! `Lunarlight\ActivityPub\Activity`, who sends an activity and what it is
//! about, `ActivityObject`, what it is about, `Document`, a document fetched
//! by its id and its answer read, and `Media`, the media types documents
//! are served as.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_activitypub::media;

use super::{ActivityPubError, Rules};
use crate::http::{MediaReading, Request, Response, held};
use crate::thrown::{made_by_factories, never_made};

/// What an activity is about: an id alone, or an object it carries, read
/// one level deep, as an `Undo` carries the `Follow` it undoes.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\ActivityObject")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct ActivityObject(lunarlight_activitypub::Object);

#[php_impl]
impl ActivityObject {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// Its id, where it has one.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.0.id().map(str::to_owned)
    }

    /// Its type, where it is carried and has one.
    #[php(getter)]
    pub fn get_kind(&self) -> Option<String> {
        self.0.kind().map(str::to_owned)
    }

    /// The actor it names, where it is carried and names one.
    #[php(getter)]
    pub fn get_actor(&self) -> Option<String> {
        self.0.actor().map(str::to_owned)
    }

    /// The id of what it is about in turn, where it is carried and names
    /// one.
    #[php(getter)]
    pub fn get_object(&self) -> Option<String> {
        self.0.object().map(str::to_owned)
    }
}

/// An activity: who sends it, and what it is about. Before its delivery is
/// verified, it is nobody's word.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Activity")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Activity(pub(super) lunarlight_activitypub::Activity);

#[php_impl]
impl Activity {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The activity `body` is, read within `rules`, the crate's own where
    /// they are left out.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` where the document cannot be read, has no
    /// `type` or `actor`, or a member read is not of its type.
    pub fn read(body: BinarySlice<u8>, rules: Option<&Rules>) -> Result<Self, PhpException> {
        let read = lunarlight_activitypub::Activity::read(body.into(), &Rules::or_own(rules));
        read.map(Self).map_err(ActivityPubError::thrown)
    }

    /// Its type.
    #[php(getter)]
    pub fn get_kind(&self) -> String {
        self.0.kind().to_owned()
    }

    /// Its id, where it has one.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.0.id().map(str::to_owned)
    }

    /// The actor that sends it.
    #[php(getter)]
    pub fn get_actor(&self) -> String {
        self.0.actor().to_owned()
    }

    /// What it is about, where it names anything.
    #[php(getter)]
    pub fn get_object(&self) -> Option<ActivityObject> {
        self.0.object().cloned().map(ActivityObject)
    }
}

/// A document fetched by its id, and the server's answer read. Only its
/// static methods are called. The request reaches whatever host the id
/// names, which a stranger chose, so send it through a client that reaches
/// only public addresses, such as `egress`'s.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Document")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Document;

#[php_impl]
impl Document {
    /// The document `id` is in: the id without its fragment, as a key's id
    /// names the actor's document it is listed in.
    pub fn of(id: &str) -> String {
        lunarlight_activitypub::document_of(id).to_owned()
    }

    /// The request for the document `id` names: a `GET` of the id without
    /// its fragment, asking for `ActivityPub` JSON, saying it is sent by
    /// `agent`, and reading no more of the answer than `rules` read of a
    /// document. An agent that cannot be written as one header is a fault
    /// the request names, which no client sends.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::BadId` where `id` is no id the
    /// rules take.
    pub fn fetch(id: &str, rules: &Rules, agent: &str) -> Result<Request, PhpException> {
        let request = lunarlight_activitypub::fetch(id, &rules.read(), agent);
        request
            .map(|request| Request(Some(request)))
            .map_err(ActivityPubError::thrown)
    }

    /// The body of `response`, the answer to a fetch, where it is a
    /// document, its `Content-Type` read as `rules` say, the crate's own
    /// where they are left out.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::Status` where the server did not
    /// answer with a success, of `Reason::NotActivityJson` where it answered
    /// another media type, and of `Reason::TooLarge` where the body was
    /// longer than was read, naming the limit that held; an `Error` where
    /// the response was not made by the extension, which PHP never makes of
    /// a final class of it.
    pub fn answered(
        response: &Response,
        rules: Option<&Rules>,
    ) -> Result<Binary<u8>, PhpException> {
        let response = held(response.0.as_ref())?;
        let body = lunarlight_activitypub::answered(response, &Rules::or_own(rules));
        let body = body.map_err(ActivityPubError::thrown)?;
        Ok(Binary::from(body.to_vec()))
    }
}

/// The media types and the names `ActivityPub`'s documents are served and
/// written with. Only its constants and its static method are read.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Media")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Media;

#[php_impl]
impl Media {
    /// The media type an activity is sent as and a document is served and
    /// asked for as.
    const ACTIVITY_JSON: &str = media::ACTIVITY_JSON;
    /// The other media type a document is served as: JSON-LD under the
    /// Activity Streams profile.
    const LD_JSON: &str = media::LD_JSON;
    /// The media type a `WebFinger` answer is served as (RFC 7033).
    const JRD_JSON: &str = media::JRD_JSON;
    /// The Activity Streams context, which a document names as its
    /// `@context`, alone or among others.
    const STREAMS: &str = media::STREAMS;
    /// The same context written over plain HTTP, which some servers write.
    const STREAMS_HTTP: &str = media::STREAMS_HTTP;
    /// Everyone, as an activity addresses them.
    const PUBLIC: &str = media::PUBLIC;

    /// Whether a document answered with the `Content-Type` `content_type`
    /// is an `ActivityPub` document: `application/activity+json` with any
    /// parameters, or `application/ld+json` with a `profile` that names the
    /// Activity Streams context among its URIs, read as `reading` says. A
    /// field that is none is no document.
    #[php(defaults(reading = MediaReading::Strict))]
    pub fn is_activity_json(content_type: Option<&str>, reading: MediaReading) -> bool {
        media::is_activity_json(content_type, reading.read())
    }
}
