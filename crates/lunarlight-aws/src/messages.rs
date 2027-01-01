//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A region is where AWS runs a service, such as eu-west-1. A service is one of AWS's, such as dynamodb. The `-` stays as it is.
pub(crate) const fn error_bad_name() -> Message<'static> {
    Message::plain("aws.error.bad_name", "a region is not named in lower case from a letter, with letters, digits and `-` alone, or a service with ASCII letters, digits and `-` alone")
}

/// A host is a computer a request is sent to. A base URL is the one a path is added to.
pub(crate) const fn error_bad_url() -> Message<'static> {
    Message::plain("aws.error.bad_url", "the URL is not the address of a host over HTTP or HTTPS, or a base URL has a query or a fragment")
}

/// A presigned URL is one that carries its own signature, and holds for a while.
pub(crate) const fn error_bad_expires() -> Message<'static> {
    Message::plain("aws.error.bad_expires", "a presigned URL holds for at least a second and at most seven days")
}

/// A key is what signs a request. It may be bound to hosts, and to https alone. Plain http is the unencrypted way to send a request.
pub(crate) const fn error_misdirected() -> Message<'static> {
    Message::plain("aws.error.misdirected", "a key bound to hosts signs a request to no other host, and to none over plain http unless its binding takes it")
}

/// A region is a place AWS runs its services in, such as eu-west-1. The names are of two settings, and stay as they are.
pub(crate) fn region_unset<'m>(region: &'m str, fallback: &'m str) -> Message<'m> {
    let english = format!("neither {region} nor {fallback} is set");
    Message::new("aws.region.unset", english)
        .public("region", region)
        .public("fallback", fallback)
}

/// The event is what Lambda, AWS's service that runs a function, hands the function. Payload 2.0 is the format of an HTTP request it hands one.
pub(crate) const fn payload_unreadable() -> Message<'static> {
    Message::plain("aws.payload.unreadable", "the event is not JSON")
}

/// The event is what Lambda, AWS's service that runs a function, hands the function. Payload 2.0 is the format of an HTTP request it hands one.
pub(crate) const fn payload_too_large() -> Message<'static> {
    Message::plain("aws.payload.too_large", "the event is longer than is read")
}

/// The event is what Lambda, AWS's service that runs a function, hands the function. Payload 2.0 is the format of an HTTP request it hands one.
pub(crate) const fn payload_too_deep() -> Message<'static> {
    Message::plain("aws.payload.too_deep", "the event nests deeper than is read")
}

/// The event is what Lambda, AWS's service that runs a function, hands the function. Payload 2.0 is the format of an HTTP request it hands one.
pub(crate) const fn payload_repeated() -> Message<'static> {
    Message::plain("aws.payload.repeated", "the event names a member twice")
}

/// The event is what Lambda, AWS's service that runs a function, hands the function. Payload 2.0 is the format of an HTTP request it hands one.
pub(crate) const fn payload_not_http() -> Message<'static> {
    Message::plain("aws.payload.not_http", "the event is no HTTP request of payload 2.0")
}

/// The event is what Lambda, AWS's service that runs a function, hands the function. Payload 2.0 is the format of an HTTP request it hands one.
pub(crate) const fn payload_malformed() -> Message<'static> {
    Message::plain("aws.payload.malformed", "the event is not written as Lambda writes a request")
}

/// A response is what the function answers with, and its status the number it answers with.
pub(crate) const fn payload_bad_status() -> Message<'static> {
    Message::plain("aws.payload.bad_status", "a response's status is not from 100 to 599")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
pub(crate) const fn s3_bad_bucket() -> Message<'static> {
    Message::plain("aws.s3.bad_bucket", "the bucket's name is not one S3 gives a bucket: 3 to 63 lower-case letters, digits, `.` and `-`")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
pub(crate) const fn s3_bad_key() -> Message<'static> {
    Message::plain("aws.s3.bad_key", "the key is empty, longer than 1024 bytes, or has a segment that is `.` or `..`, or a listing begins with or goes on after more than a key holds, or a key to upload to holds `${`")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
pub(crate) const fn s3_bad_media_type() -> Message<'static> {
    Message::plain("aws.s3.bad_media_type", "the media type an upload is held to is not one in printable ASCII, such as `image/png`")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key. Its status, its code and its words may follow.
pub(crate) const fn s3_refused() -> Message<'static> {
    Message::plain("aws.s3.refused", "S3 answered")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
pub(crate) const fn s3_too_large() -> Message<'static> {
    Message::plain("aws.s3.too_large", "the object holds more than the read takes")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
pub(crate) const fn s3_undated() -> Message<'static> {
    Message::plain("aws.s3.undated", "S3 answered an object and not when it was last put")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
pub(crate) const fn s3_bad_listing() -> Message<'static> {
    Message::plain("aws.s3.bad_listing", "S3 answered a listing of keys that is not one, or not whole")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
pub(crate) const fn s3_bad_part() -> Message<'static> {
    Message::plain("aws.s3.bad_part", "an upload has 1 to 10000 parts, and S3 names each upload and tags each part")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
pub(crate) const fn s3_changed() -> Message<'static> {
    Message::plain("aws.s3.changed", "another object, or none, is at the key than the one being read")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
pub(crate) const fn s3_unversioned() -> Message<'static> {
    Message::plain("aws.s3.unversioned", "S3 answered an object with no length or no strong entity tag")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
pub(crate) const fn s3_bad_piece() -> Message<'static> {
    Message::plain("aws.s3.bad_piece", "S3 answered other bytes of the object than those asked for")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is.
pub(crate) const fn secrets_bad_request() -> Message<'static> {
    Message::plain("aws.secrets.bad_request", "the secret is asked for with an id, a version or a stage of a length Secrets Manager does not take")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is.
pub(crate) const fn secrets_refused() -> Message<'static> {
    Message::plain("aws.secrets.refused", "Secrets Manager answered")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is.
pub(crate) const fn secrets_too_long() -> Message<'static> {
    Message::plain("aws.secrets.too_long", "Secrets Manager's answer is longer than is read")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is.
pub(crate) const fn secrets_malformed() -> Message<'static> {
    Message::plain("aws.secrets.malformed", "Secrets Manager's answer is not a secret's value as it writes one")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is.
pub(crate) const fn secrets_not_an_object() -> Message<'static> {
    Message::plain("aws.secrets.not_an_object", "the secret holds no JSON object of names and their values, each named once")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is. The name is that of a member of the secret, and true and false stay as they are.
pub(crate) fn secrets_not_text(name: &str) -> Message<'_> {
    let english = format!("the secret holds {name} as something other than text, a number, true or false");
    Message::new("aws.secrets.not_text", english)
        .private("name", name)
}

/// What is one of the messages that ends in `answered`. The status is the number the service answered with.
pub(crate) fn part_status(what: &dyn Says, status: impl Into<Whole>) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("{what} {status}");
    Message::new("aws.part.status", english)
        .public("what", what.said())
        .public("status", status)
}

/// What is one of the messages that ends in `answered`, or one around it. The code is the service's name for the error, such as `AccessDenied`, and stays as it is.
pub(crate) fn part_code<'m>(what: &'m dyn Says, code: &'m str) -> Message<'m> {
    let english = format!("{what}, {code}");
    Message::new("aws.part.code", english)
        .public("what", what.said())
        .private("code", code)
}

/// What is one of the messages that ends in `answered`, or one around it. The words are what the service said, in its own language.
pub(crate) fn part_words<'m>(what: &'m dyn Says, words: &'m str) -> Message<'m> {
    let english = format!("{what}: {words}");
    Message::new("aws.part.words", english)
        .public("what", what.said())
        .private("words", words)
}

/// AWS is Amazon Web Services, and its name stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsent() -> Sentence<'static> {
    Sentence::plain("aws.explained.unsent", "Nothing was sent to AWS, so nothing was changed there.")
}

/// AWS is Amazon Web Services, and its name stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unasked() -> Sentence<'static> {
    Sentence::plain("aws.explained.unasked", "Nothing was sent to AWS.")
}

/// A region is where AWS runs a service. A service is one of AWS's.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.name.what", "The AWS region or service is not named as AWS names one.")
}

/// eu-west-1 is a region and dynamodb a service, and both stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.name.todo", "Set the region as AWS writes it, such as eu-west-1, and the service as it signs, such as dynamodb.")
}

/// The endpoint is the address of AWS's service.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.url.what", "The AWS endpoint is not a URL this can reach.")
}

/// A login is a user name and password in a URL.
#[cfg(feature = "problem")]
pub(crate) const fn explained_url_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.url.todo", "Set the endpoint to an http or https URL of a host, without a login, a query or a fragment.")
}

/// A presigned URL is one that carries its own signature, and holds for a while.
#[cfg(feature = "problem")]
pub(crate) const fn explained_expires_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.expires.what", "A presigned AWS URL is asked to hold for a time AWS does not honour.")
}

/// It is a presigned URL that is asked for.
#[cfg(feature = "problem")]
pub(crate) const fn explained_expires_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.expires.todo", "Ask for a URL that holds for at least a second and at most seven days.")
}

/// A key is what signs a request. It may be bound to hosts.
#[cfg(feature = "problem")]
pub(crate) const fn explained_misdirected_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.misdirected.what", "An AWS key is bound to hosts, and the request is to another.")
}

/// The endpoint is the address of AWS's service, and the key is read where the application is set up.
#[cfg(feature = "problem")]
pub(crate) const fn explained_misdirected_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.misdirected.todo", "Set the endpoint to a host the key is bound to, over https, or bind the key to the endpoint's host where it is read.")
}

/// A region is a place AWS runs its services in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_region_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.region.what", "No AWS region is set.")
}

/// The names between backticks are of settings, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_region_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.region.todo", "Set `AWS_REGION` or `AWS_DEFAULT_REGION` to the region to reach, such as `eu-west-1`.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.means", "The request was not signed, so nothing was sent to the AWS service it was for.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_unset_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.unset.what", "A setting the AWS credentials are found by is not there.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_unset_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.unset.todo", "Set what the detail names, or run the program where its platform gives it the credentials of a role.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_unreadable_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.unreadable.what", "A secret the AWS credentials are read from, or asked for with, cannot be used.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_unreadable_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.unreadable.todo", "Write the secret again as it was issued, and let the program read the file it is in.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_not_allowed_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.not_allowed.what", "The address the AWS credentials are asked of is not one they may be asked of.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_not_allowed_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.not_allowed.todo", "Give the address as the platform set it: one over HTTPS, or over HTTP to this machine or a container's own endpoint.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_unavailable_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.unavailable.what", "The source of the AWS credentials gives none at the moment.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_unavailable_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.unavailable.todo", "Try again in a moment; if it stays so, check that the program can reach the source.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_refused_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.refused.what", "The source of the AWS credentials did not give them to this program.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_refused_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.refused.todo", "Check that the role is there and trusts this program, that the token it shows is still valid, and that the program is allowed to reach the source.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_malformed_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.malformed.what", "What the source answered is not AWS credentials.")
}

/// Credentials are the keys a program signs its requests to AWS with. Their source is a setting, a secret or a service that gives them out.
#[cfg(feature = "problem")]
pub(crate) const fn explained_credentials_malformed_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.credentials.malformed.todo", "Check that the address is the one of the source itself: a proxy or another service may have answered in its place.")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_asked_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.asked.what", "The secret is asked for in a way Secrets Manager does not take.")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is. An ARN is the name AWS gives a thing, and a stage a label of a version.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_asked_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.asked.todo", "Name the secret by its ARN or its name, and a version or a stage as Secrets Manager writes them.")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_refused_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.refused.what", "Secrets Manager refused to give the secret's value.")
}

/// The secret is one kept by Secrets Manager.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_refused_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.refused.means", "No secret was read.")
}

/// The role is the identity the application runs as at AWS, and the key the one the secret is encrypted with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_refused_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.refused.todo", "Check that the secret exists in the region asked, and that the role may read it and decrypt it with its key.")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_too_long_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.too_long.what", "Secrets Manager's answer is longer than a secret's value can be.")
}

/// The answer is Secrets Manager's.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_too_long_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.too_long.means", "The answer was not read, so no secret was taken from it.")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_malformed_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.malformed.what", "Secrets Manager's answer is not a secret's value.")
}

/// It is the answer that nothing was taken from.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_malformed_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.malformed.means", "Nothing was taken from it.")
}

/// Secrets Manager is AWS's service that keeps secrets, and its name stays as it is. The endpoint is the address it is reached at.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_endpoint() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.endpoint", "Check that the endpoint is Secrets Manager's.")
}

/// The secret is one kept by Secrets Manager.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_not_an_object_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.not_an_object.what", "The secret holds no JSON object of names and their values.")
}

/// The console is AWS's web site, which writes a secret as key/value pairs.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_not_an_object_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.not_an_object.todo", "Write the secret as one JSON object of each name and its value, each name once, as the console writes key/value pairs.")
}

/// It is the secret that no value was taken from.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_untaken() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.untaken", "No value was taken from it.")
}

/// The secret is one kept by Secrets Manager. True and false stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_not_text_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.not_text.what", "The secret holds a value that is not text, a number, true or false.")
}

/// A list or an object is a JSON value, which can be written as text.
#[cfg(feature = "problem")]
pub(crate) const fn explained_secrets_not_text_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.secrets.not_text.todo", "Write each value of the secret as text; a list or an object is held as text of its own.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_named_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.named.what", "The S3 object is named in a way S3 does not take.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key. A segment is a part of a key between two `/`.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_named_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.named.todo", "Name the bucket as S3 names one, and the object by a key of at most 1024 bytes with no segment that is . or ..")
}

/// A media type says what a file holds, and an upload is held to one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_media_type_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.media_type.what", "The media type an upload is held to is not one.")
}

/// AWS is Amazon Web Services, and its name stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_media_type_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.media_type.means", "Nothing was signed, and nothing was sent to AWS.")
}

/// Content-Type is the name of a header and image/png a media type, and both stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_media_type_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.media_type.todo", "Name one as a Content-Type writes it, such as image/png.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_refused_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.refused.what", "S3 refused the request for an object.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key. What stands before it is what passes a request on to it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_refused_failed() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.refused.failed", "S3, or what stands before it, failed: a write or a removal may still have been done, though nothing was read.")
}

/// It is the request that was refused.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_refused_unchanged() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.refused.unchanged", "Nothing was read or changed by it.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key. The endpoint is the address it is reached at, and the role the identity the application runs as at AWS.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_refused_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.refused.todo", "Check that the bucket exists at the endpoint asked, and that the role may read, write and list it.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_too_large_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.too_large.what", "The S3 object holds more than the read takes.")
}

/// It is the object that was not read.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_too_large_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.too_large.means", "It was not read.")
}

/// A bound is the most bytes that are read.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_too_large_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.too_large.todo", "Read it with a larger bound, where the object is one to read whole.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_undated_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.undated.what", "S3 answered that the object is there, and not when it was last written.")
}

/// It is the object S3 answered of.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_undated_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.undated.means", "The object is there, and nothing was changed.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key. Last-Modified is the name of a header, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_undated_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.undated.todo", "Check that the endpoint is S3's or one that speaks its API whole: it leaves out Last-Modified.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_listing_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.listing.what", "S3 answered a listing of keys that is not one, or not whole.")
}

/// It is the listing that no key was read from.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_listing_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.listing.means", "No key was read from it, and nothing was changed.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key. `ListObjectsV2` and `ListBucketResult` are names in its API, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_listing_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.listing.todo", "Check that the endpoint is S3's or one that speaks its API whole: it answers ListObjectsV2 with a ListBucketResult.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key. A large object is put in parts.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_part_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.part.what", "An S3 object was not put in parts.")
}

/// It is an object that was to be put in parts.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_part_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.part.means", "No object was put, and any that was there is there still.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key. A tag is what S3 answers a part with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_part_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.part.todo", "Put 1 to 10000 parts, at an endpoint that is S3's or speaks its API whole: it names each upload and tags each part.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_changed_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.changed.what", "The S3 object was replaced or taken away while it was being read.")
}

/// The old one is the object as it was when its reading began.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_changed_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.changed.means", "What was read of it is the start of the old one, and nothing of the new one was read.")
}

/// It is the object that is read again.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_changed_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.changed.todo", "Read it again from its start.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key. A piece is a range of an object's bytes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_piece_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.piece.what", "The S3 object cannot be read a piece at a time.")
}

/// It is the answer of S3's that nothing was read from.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_piece_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.piece.means", "Nothing was read from the answer, and nothing was changed.")
}

/// S3 is AWS's service that keeps objects, each in a bucket under a key. HEAD, Content-Length, `ETag` and Range are names of HTTP's, and stay as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_s3_piece_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.s3.piece.todo", "Check that the endpoint is S3's or one that speaks its API whole: it answers a HEAD with a Content-Length and an ETag, and a Range with those bytes.")
}

/// Lambda is AWS's service that runs a function, and an event what it hands the function. Payload 2.0 is the format of an HTTP request.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_not_http_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.payload.not_http.what", "The Lambda event is not an HTTP request of payload 2.0.")
}

/// A function URL and an HTTP API are ways to invoke a function. Payload format 2.0 stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_not_http_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.payload.not_http.todo", "Invoke the function through its function URL, or an HTTP API whose integration sends payload format 2.0.")
}

/// It is the event that was not answered.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_unanswered() -> Sentence<'static> {
    Sentence::plain("aws.explained.payload.unanswered", "It was not answered as a request.")
}

/// A response is what the function answers with, and its status the number it answers with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_status_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.payload.status.what", "The response's status is one Lambda does not answer with.")
}

/// It is the response that was not written.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_status_means() -> Sentence<'static> {
    Sentence::plain("aws.explained.payload.status.means", "No response was written.")
}

/// A status is the number a response answers with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_status_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.payload.status.todo", "Answer with a status from 100 to 599.")
}

/// Lambda is AWS's service that runs a function, and an event what it hands the function.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_event_what() -> Sentence<'static> {
    Sentence::plain("aws.explained.payload.event.what", "The Lambda event is not a request as Lambda writes one.")
}

/// The limits are those the event is read within.
#[cfg(feature = "problem")]
pub(crate) const fn explained_payload_event_todo() -> Sentence<'static> {
    Sentence::plain("aws.explained.payload.event.todo", "Check what invoked the function: Lambda writes no such event, and a larger one is read where the limits are raised.")
}

/// The name is that of a member of the secret.
#[cfg(feature = "problem")]
pub(crate) fn detail_secrets_not_text(name: &str) -> Message<'_> {
    let english = format!("The value of {name} is not text.");
    Message::new("aws.detail.secrets.not_text", english)
        .private("name", name)
}
