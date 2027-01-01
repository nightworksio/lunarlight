//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A reference names an image, such as registry/repository:tag. It may be a reference, a digest or a platform.
pub(crate) const fn kind_empty() -> Message<'static> {
    Message::plain("oci.kind.empty", "it is empty")
}

/// It may be a text such as a reference, or an answer of the registry.
pub(crate) const fn kind_too_long() -> Message<'static> {
    Message::plain("oci.kind.too_long", "it is longer than is read")
}

/// A registry is where images are kept, named in a reference by its host, such as ghcr.io, with any port.
pub(crate) const fn kind_bad_registry() -> Message<'static> {
    Message::plain("oci.kind.bad_registry", "the registry is not a host name or an address, with any port")
}

/// A repository holds the versions of an image at a registry. The marks in backticks stay as they are.
pub(crate) const fn kind_bad_repository() -> Message<'static> {
    Message::plain("oci.kind.bad_repository", "the repository is not lower-case names joined by `/`, each of letters and digits parted by `.`, `_`, `__` or dashes")
}

/// A tag names a version of an image, such as latest.
pub(crate) const fn kind_bad_tag() -> Message<'static> {
    Message::plain("oci.kind.bad_tag", "the tag is not one a registry takes")
}

/// A digest is the hash that names content, such as sha256:ab12. The colon in backticks stays as it is.
pub(crate) const fn kind_bad_digest() -> Message<'static> {
    Message::plain("oci.kind.bad_digest", "the digest is not an algorithm, `:` and its encoded value")
}

/// A digest is the hash that names content. SHA-256 and SHA-512 are the names of algorithms, and stay as they are.
pub(crate) const fn kind_unsupported_algorithm() -> Message<'static> {
    Message::plain("oci.kind.unsupported_algorithm", "the digest is of an algorithm other than SHA-256 and SHA-512, so it cannot be checked")
}

/// A platform is what an image is built for, such as linux/amd64. `os/architecture` stays as it is.
pub(crate) const fn kind_bad_platform() -> Message<'static> {
    Message::plain("oci.kind.bad_platform", "the platform is not `os/architecture` with any variant")
}

/// The URL is that of a registry.
pub(crate) const fn kind_bad_url() -> Message<'static> {
    Message::plain("oci.kind.bad_url", "the URL is not the address of a host over HTTP or HTTPS on its own")
}

/// HTTP Basic is a way to send a username and a password, and stays as it is. The colon in backticks stays as it is.
pub(crate) const fn kind_bad_credentials() -> Message<'static> {
    Message::plain("oci.kind.bad_credentials", "the username holds a `:`, or the username or the password a control character, which HTTP Basic cannot carry")
}

/// The answer is the registry's, which should be JSON.
pub(crate) const fn kind_malformed() -> Message<'static> {
    Message::plain("oci.kind.malformed", "the registry's answer is not the JSON it should be")
}

/// A manifest says what an image is made of. Its media type says which kind of manifest it is.
pub(crate) const fn kind_unknown_media_type() -> Message<'static> {
    Message::plain("oci.kind.unknown_media_type", "the manifest is of a media type that is not read")
}

/// A manifest says what an image is made of. An index lists the images for several platforms.
pub(crate) const fn kind_wrong_form() -> Message<'static> {
    Message::plain("oci.kind.wrong_form", "the manifest is an index where an image was asked for, or an image where an index was")
}

/// An index lists the images for several platforms, such as linux/amd64.
pub(crate) const fn kind_no_platform() -> Message<'static> {
    Message::plain("oci.kind.no_platform", "the index lists no image for the platform")
}

/// A digest is the hash that names content, which it was asked for by.
pub(crate) const fn kind_wrong_digest() -> Message<'static> {
    Message::plain("oci.kind.wrong_digest", "the content's digest is not the one it was asked for by")
}

/// A descriptor names content and says how long it is.
pub(crate) const fn kind_wrong_size() -> Message<'static> {
    Message::plain("oci.kind.wrong_size", "the content is not as long as its descriptor says")
}

/// A tag names a version of an image, and a repository holds those versions.
pub(crate) const fn kind_too_many() -> Message<'static> {
    Message::plain("oci.kind.too_many", "the registry lists more tags or repositories than are read")
}

/// A tag names a version of an image, and a repository holds those versions.
pub(crate) const fn kind_repeated() -> Message<'static> {
    Message::plain("oci.kind.repeated", "the registry's listing names a tag or a repository twice")
}

/// An origin is a scheme, a host and a port, such as https://ghcr.io.
pub(crate) const fn kind_elsewhere() -> Message<'static> {
    Message::plain("oci.kind.elsewhere", "the registry leads to another origin than its own")
}

/// An upload sends content to the registry.
pub(crate) const fn kind_no_location() -> Message<'static> {
    Message::plain("oci.kind.no_location", "the registry began an upload without saying where to send it")
}

/// A blob is content an image is made of. An origin is a scheme, a host and a port.
pub(crate) const fn kind_redirected() -> Message<'static> {
    Message::plain("oci.kind.redirected", "the blob was redirected to an origin the registry was not given")
}

/// The links of a listing lead to its next page. RFC 8288 is a standard, and stays as it is.
pub(crate) const fn kind_bad_link() -> Message<'static> {
    Message::plain("oci.kind.bad_link", "the listing's links are not written as RFC 8288 says")
}

/// A credential is what says who asks, such as a token.
pub(crate) const fn kind_unauthorized() -> Message<'static> {
    Message::plain("oci.kind.unauthorized", "the credential was refused, or is asked for in a way this does not answer")
}

/// HTTP Basic is a way to send a username and a password, and stays as it is.
pub(crate) const fn kind_no_credentials() -> Message<'static> {
    Message::plain("oci.kind.no_credentials", "the registry asks for credentials by HTTP Basic, and none were given")
}

/// A registry may send the tokens that say who asks from another place. An origin is a scheme, a host and a port.
pub(crate) const fn kind_untrusted_realm() -> Message<'static> {
    Message::plain("oci.kind.untrusted_realm", "the registry sends its tokens from an origin that is neither its own nor one it was given")
}

/// A challenge is what a registry answers to say how it wants a credential.
pub(crate) const fn kind_bad_challenge() -> Message<'static> {
    Message::plain("oci.kind.bad_challenge", "the registry's challenge cannot be read")
}

/// The token service is where a registry sends its tokens from.
pub(crate) const fn kind_no_token() -> Message<'static> {
    Message::plain("oci.kind.no_token", "the token service answered without a token")
}

/// A status is the number a registry answers a request with.
pub(crate) const fn kind_answered() -> Message<'static> {
    Message::plain("oci.kind.answered", "the registry answered with a status that is no answer to what was asked")
}

/// It is said where a registry gave no answer, and a message of the client follows it.
pub(crate) const fn kind_unanswered() -> Message<'static> {
    Message::plain("oci.kind.unanswered", "nothing answered")
}

/// What is one of the messages under `kind`, with the status after it. The origin is the scheme, the host and the port a registry led to, such as https://cdn.example.
pub(crate) fn part_origin<'m>(what: &'m dyn Says, origin: &'m str) -> Message<'m> {
    let english = format!("{what} at {origin}");
    Message::new("oci.part.origin", english)
        .public("what", what.said())
        .private("origin", origin)
}

/// What is one of the messages under `kind`, with the status and the origin after it. The seconds are how long the registry asked to be sent nothing.
pub(crate) fn part_wait(what: &dyn Says, seconds: impl Into<Whole>) -> Message<'_> {
    let seconds: Whole = seconds.into();
    let english = format!("{what}; it asks to be left alone for {seconds}s");
    Message::new("oci.part.wait", english)
        .public("what", what.said())
        .public("seconds", seconds)
}

/// A registry is where images are kept.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unasked() -> Sentence<'static> {
    Sentence::plain("oci.explained.unasked", "Nothing was asked of the registry.")
}

/// A registry is where images are kept.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused() -> Sentence<'static> {
    Sentence::plain("oci.explained.refused", "Nothing the registry answered was used.")
}

/// An image is named by a reference, at a registry, for a platform.
#[cfg(feature = "problem")]
pub(crate) const fn explained_written_what() -> Sentence<'static> {
    Sentence::plain("oci.explained.written.what", "The image, the registry or the platform is not written as a registry reads it.")
}

/// `registry/repository:tag@sha256:…` and `os/architecture` are the forms of a reference and a platform, and stay as they are. An origin is a scheme, a host and a port.
#[cfg(feature = "problem")]
pub(crate) const fn explained_written_todo() -> Sentence<'static> {
    Sentence::plain("oci.explained.written.todo", "Write it as `registry/repository:tag@sha256:…`, the registry as a URL of its origin, and the platform as `os/architecture`.")
}

/// HTTP Basic is a way to send a username and a password, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_what() -> Sentence<'static> {
    Sentence::plain("oci.explained.credentials.what", "The credential cannot be sent as HTTP Basic.")
}

/// The colon in backticks stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_todo() -> Sentence<'static> {
    Sentence::plain("oci.explained.credentials.todo", "Give a username without a `:`, and a username and a password without control characters.")
}

/// A credential is what says who asks, such as a token.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unauthorized_what() -> Sentence<'static> {
    Sentence::plain("oci.explained.unauthorized.what", "The registry asks for a credential this cannot give.")
}

/// A repository holds the versions of an image. The token service is where a registry sends its tokens from.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unauthorized_todo() -> Sentence<'static> {
    Sentence::plain("oci.explained.unauthorized.todo", "Give a username and token that may read or push the repository, and name the registry's token service where it is at another origin.")
}

/// A registry is where images are kept.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_credentials_what() -> Sentence<'static> {
    Sentence::plain("oci.explained.no_credentials.what", "The registry asks for a username and a password, and none were given.")
}

/// A repository holds the versions of an image.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_credentials_todo() -> Sentence<'static> {
    Sentence::plain("oci.explained.no_credentials.todo", "Give the registry credentials that may read or push the repository.")
}

/// An origin is a scheme, a host and a port.
#[cfg(feature = "problem")]
pub(crate) const fn explained_elsewhere_what() -> Sentence<'static> {
    Sentence::plain("oci.explained.elsewhere.what", "The registry leads to an origin it was not given.")
}

/// Storage is where a registry keeps the content of images.
#[cfg(feature = "problem")]
pub(crate) const fn explained_elsewhere_todo() -> Sentence<'static> {
    Sentence::plain("oci.explained.elsewhere.todo", "Name that origin for the registry where it is the registry's own storage.")
}

/// Content is what an image is made of.
#[cfg(feature = "problem")]
pub(crate) const fn explained_content_what() -> Sentence<'static> {
    Sentence::plain("oci.explained.content.what", "The registry answered content other than what was asked for.")
}

/// A digest is the hash that names content.
#[cfg(feature = "problem")]
pub(crate) const fn explained_content_todo() -> Sentence<'static> {
    Sentence::plain("oci.explained.content.todo", "Check the digest asked for, and report the registry if it is right.")
}

/// A platform is what an image is built for, such as linux/amd64.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_platform_what() -> Sentence<'static> {
    Sentence::plain("oci.explained.no_platform.what", "The image is not built for the platform asked for.")
}

/// A platform is what an image is built for, such as linux/amd64.
#[cfg(feature = "problem")]
pub(crate) const fn explained_no_platform_todo() -> Sentence<'static> {
    Sentence::plain("oci.explained.no_platform.todo", "Choose a platform the image is built for, or an image built for it.")
}

/// A tag names a version of an image, and a repository holds those versions.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_many_what() -> Sentence<'static> {
    Sentence::plain("oci.explained.too_many.what", "The registry lists more tags or repositories than are read.")
}

/// A tag names a version of an image, and a repository holds those versions.
#[cfg(feature = "problem")]
pub(crate) const fn explained_too_many_todo() -> Sentence<'static> {
    Sentence::plain("oci.explained.too_many.todo", "Raise the limit on tags or repositories, or name another repository.")
}

/// A registry is where images are kept.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_what() -> Sentence<'static> {
    Sentence::plain("oci.explained.unanswered.what", "The registry did not answer.")
}

/// The request is the one sent to the registry.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_means() -> Sentence<'static> {
    Sentence::plain("oci.explained.unanswered.means", "The request may or may not have reached it.")
}

/// A registry is where images are kept.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unanswered_todo() -> Sentence<'static> {
    Sentence::plain("oci.explained.unanswered.todo", "Check that the registry can be reached from here, then try again.")
}

/// The answer is the registry's.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_what() -> Sentence<'static> {
    Sentence::plain("oci.explained.unread.what", "The registry's answer cannot be read.")
}

/// A registry is where images are kept.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unread_todo() -> Sentence<'static> {
    Sentence::plain("oci.explained.unread.todo", "Try again later, and report the registry if it answers the same.")
}
