//! What is asked of an image registry: a repository's tags, a manifest and
//! what refers to it.

use lunarlight_http::Http;
use lunarlight_http::run;
use lunarlight_oci::{
    Credentials, Descriptor, Error, Fetched, Image, Kind, Limits, Manifest, PAGE_TAGS, Platform,
    Reference, Registry, Session,
};
use lunarlight_problem::{Code, Problem};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::call::{
    AGENT, API, Call, MOST, MOST_ENTRIES, MOST_TAGS, OfImage, PAGE, PLATFORM, TOKEN_SERVICE, TYPE,
    USER,
};
use super::explain::{
    ASK_MISSING, ASK_REFUSED, ASK_TOO_LONG, ASK_UNREADABLE, answered, missing, refused, unanswered,
    unasked, usage, waiting,
};
use super::reach::secure;

use crate::messages;

/// What `call` is answered by the registry its image is on.
///
/// # Errors
///
/// Where the image is not written as one, is not there, or the registry
/// does not answer it.
pub(super) async fn answer<H: Http>(
    call: &Call,
    asked: OfImage,
    secret: Option<&Secret<String>>,
    http: &H,
) -> Result<Value, Problem> {
    let reference = Reference::parse(call.word(0)).map_err(|error| unasked(&error))?;
    let registry = registry(call, asked, &reference, secret)?;
    let mut session =
        Session::pull(&registry, reference.repository()).map_err(|error| unasked(&error))?;
    let image = format!("{}/{}", reference.registry(), reference.repository());
    match asked {
        OfImage::Tags => {
            let listed = run(session.tags(), http)
                .await
                .map_err(|error| told(&error))?;
            let listed =
                listed.ok_or_else(|| missing(&messages::explained_missing_repository()))?;
            Ok(json!({
                "image": image,
                "whole": !listed.more(),
                "tags": listed.entries().iter().map(ToString::to_string).collect::<Vec<_>>(),
            }))
        }
        OfImage::Manifest => {
            if let Some(platform) = call.one(PLATFORM) {
                let platform = Platform::parse(platform).map_err(|error| unasked(&error))?;
                let resolving = session
                    .image(&reference.target(), platform)
                    .map_err(|error| unasked(&error))?;
                let found = run(resolving, http).await.map_err(|error| told(&error))?;
                let found = found.ok_or_else(|| missing(&messages::explained_missing_image()))?;
                Ok(json!({
                    "image": image,
                    "digest": found.digest().to_string(),
                    "index": found.index_digest().map(ToString::to_string),
                    "manifest": described(&Manifest::Image(Box::new(found.image().clone()))),
                }))
            } else {
                let fetched = fetched(&mut session, &reference, http).await?;
                Ok(json!({
                    "image": image,
                    "digest": fetched.digest().to_string(),
                    "index": null,
                    "manifest": described(fetched.manifest()),
                }))
            }
        }
        OfImage::Referrers => {
            // A tag is resolved first, as only a digest is referred to.
            let subject = match reference.digest() {
                Some(digest) => digest.clone(),
                None => fetched(&mut session, &reference, http)
                    .await?
                    .digest()
                    .clone(),
            };
            let listing = session.referrers(&subject, call.one(TYPE));
            let found = run(listing, http).await.map_err(|error| told(&error))?;
            Ok(json!({
                "image": image,
                "digest": subject.to_string(),
                "referrers": found.iter().map(entry).collect::<Vec<_>>(),
            }))
        }
    }
}

/// The registry `reference` is on, or the one `--api` says is asked in its
/// place, with the credential and the bounds of `call`.
fn registry(
    call: &Call,
    asked: OfImage,
    reference: &Reference,
    secret: Option<&Secret<String>>,
) -> Result<Registry, Problem> {
    let mut registry = match call.one(API) {
        Some(api) => {
            secure(call, api)?;
            Registry::under(api).map_err(|error| unasked(&error))?
        }
        None => Registry::of(reference),
    };
    for service in call.each(TOKEN_SERVICE) {
        secure(call, service)?;
        registry = registry
            .trusting([service])
            .map_err(|error| unasked(&error))?;
    }
    if let Some(secret) = secret {
        let user = call
            .one(USER)
            .ok_or_else(|| usage(&messages::explained_usage_account()))?;
        let credentials = Credentials::new(user, secret).map_err(|error| unasked(&error))?;
        registry = registry.credentials(credentials);
    }
    if let Some(agent) = call.one(AGENT) {
        registry = registry.identified(agent);
    }
    let mut limits = Limits::new();
    let bound = match asked {
        OfImage::Tags => MOST_TAGS,
        OfImage::Manifest | OfImage::Referrers => MOST_ENTRIES,
    };
    if let Some(most) = call.count(MOST, bound)? {
        limits = limits.tags(most).referrers(most);
    }
    if let Some(page) = call.count(PAGE, PAGE_TAGS)? {
        limits = limits.page(page);
    }
    Ok(registry.limits(limits))
}

/// The manifest `reference` names, as the registry holds it.
async fn fetched<H: Http>(
    session: &mut Session,
    reference: &Reference,
    http: &H,
) -> Result<Fetched, Problem> {
    let reading = session
        .manifest(&reference.target())
        .map_err(|error| unasked(&error))?;
    let found = run(reading, http).await.map_err(|error| told(&error))?;
    found.ok_or_else(|| missing(&messages::explained_missing_image()))
}

/// `manifest`, in one shape whichever it is: the images an index lists, or
/// what an image is made of, and the other's members empty.
fn described(manifest: &Manifest) -> Value {
    let index = match manifest {
        Manifest::Index(index) => Some(index),
        _ => None,
    };
    let image: Option<&Image> = match manifest {
        Manifest::Image(image) => Some(image),
        _ => None,
    };
    let entries = |listed: &[Descriptor]| listed.iter().map(entry).collect::<Vec<_>>();
    json!({
        "kind": if index.is_some() { "index" } else { "image" },
        "media_type": manifest.media_type(),
        "annotations": manifest.annotations(),
        "manifests": index.map(|index| entries(index.manifests())),
        "artifact_type": image.and_then(Image::artifact_type),
        "config": image.map(|image| entry(image.config())),
        "layers": image.map(|image| entries(image.layers())),
        "subject": image.and_then(Image::subject).map(entry),
    })
}

/// What `descriptor` says of the content it names.
fn entry(descriptor: &Descriptor) -> Value {
    json!({
        "media_type": descriptor.media_type(),
        "digest": descriptor.digest().to_string(),
        "size": descriptor.size(),
        "platform": descriptor.platform().map(ToString::to_string),
        "artifact_type": descriptor.artifact_type(),
        "annotations": descriptor.annotations(),
    })
}

/// `error`, of what the registry answered.
fn told(error: &Error) -> Problem {
    let code: Code = match error.reason() {
        Kind::Unauthorized | Kind::NoCredentials | Kind::UntrustedRealm | Kind::NoToken => {
            ASK_REFUSED
        }
        Kind::NoPlatform => ASK_MISSING,
        Kind::TooLong | Kind::TooMany => ASK_TOO_LONG,
        Kind::Answered => answered(error.status()),
        Kind::Unanswered(kind) => unanswered(kind),
        _ => ASK_UNREADABLE,
    };
    let problem = refused(error, code, error.status());
    waiting(problem, error.retry_after())
}
