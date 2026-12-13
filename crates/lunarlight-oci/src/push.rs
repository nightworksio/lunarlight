//! Pushing to a repository: a blob, uploaded whole, and a manifest put under
//! a tag.

use lunarlight_http::base::{has_login, origin_of};
use lunarlight_http::{Flow, Method, Request, Response, Step, status};
use lunarlight_secret::SecretText;

use crate::digest::Digest;
use crate::error::{Error, Kind};
use crate::flow::{Asking, joined, led_to};
use crate::manifest::Descriptor;
use crate::media;
use crate::reference::{repository_written, target_of};
use crate::session::{Answer, Session};

impl Session {
    /// The flow that uploads `bytes` as a blob of `media_type`: an upload
    /// begun, and its content put in one request under its digest. It
    /// finds the blob's descriptor, for the manifest that names it.
    #[must_use]
    pub fn upload(&mut self, media_type: &str, bytes: Vec<u8>) -> Upload<'_> {
        let url = self.url("/blobs/uploads/");
        let request = self.request(Method::Post, SecretText::plain(url.clone()));
        let asking = Asking::new(self, request);
        Upload {
            descriptor: Descriptor::of(media_type, &bytes),
            session: self,
            asking,
            url,
            bytes: Some(bytes),
        }
    }

    /// The flow that mounts the blob `digest` addresses from `from`,
    /// another repository of the same registry, so that it need not be
    /// uploaded. It finds whether the repository holds the blob now.
    ///
    /// The token the session asks for from then on is for reading `from`
    /// too, and one it holds without that is asked for again. A registry
    /// that does not mount the blob, because `from` does not hold it, the
    /// credential may not read it, or it mounts nothing, begins an upload
    /// instead: the flow finds `false`, leaves that upload, and the caller
    /// [`upload`](Self::upload)s the blob. A caller that holds the blob's
    /// bytes hands them to [`Mount::or_upload`], whose flow carries on
    /// with the upload the registry began.
    ///
    /// # Errors
    ///
    /// [`Kind::BadRepository`] where `from` is not written as a registry
    /// names a repository.
    pub fn mount(&mut self, digest: &Digest, from: &str) -> Result<Mount<'_>, Error> {
        if !repository_written(from) {
            return Err(Error::new(Kind::BadRepository));
        }
        self.widen(format!("repository:{from}:pull"));
        let url = self.url(&format!("/blobs/uploads/?mount={digest}&from={from}"));
        let request = self.request(Method::Post, SecretText::plain(url.clone()));
        let asking = Asking::new(self, request);
        Ok(Mount {
            session: self,
            asking,
            url,
            digest: digest.clone(),
        })
    }

    /// The flow that puts `manifest`, of `media_type`, under `target`, a tag
    /// or its own digest, once every blob it names is pushed. It finds the
    /// manifest's digest, computed over its bytes.
    ///
    /// # Errors
    ///
    /// As [`manifest`](Self::manifest) refuses `target`, and
    /// [`Kind::WrongDigest`] where `target` is a digest that is not the
    /// manifest's.
    pub fn put(
        &mut self,
        target: &str,
        media_type: &str,
        manifest: Vec<u8>,
    ) -> Result<Put<'_>, Error> {
        let digest = match target_of(target)? {
            Ok(digest) => digest.check(&manifest).map(|()| digest)?,
            Err(_) => Digest::sha256(&manifest),
        };
        let request = self
            .request(
                Method::Put,
                SecretText::plain(self.url(&format!("/manifests/{target}"))),
            )
            .header("Content-Type", SecretText::plain(media_type))
            .body(manifest);
        let asking = Asking::new(self, request);
        Ok(Put {
            session: self,
            asking,
            digest,
        })
    }
}

/// The flow of [`Session::upload`].
#[derive(Debug)]
pub struct Upload<'s> {
    session: &'s mut Session,
    asking: Asking,
    url: String,
    descriptor: Descriptor,
    /// The content, until it is put.
    bytes: Option<Vec<u8>>,
}

impl Flow for Upload<'_> {
    type Output = Descriptor;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.asking.first()
    }

    /// # Errors
    ///
    /// [`Kind::NoLocation`] where the registry begins the upload without
    /// saying where its content goes, [`Kind::Elsewhere`] where that is at
    /// another origin, and [`Kind::Answered`] where it begins or takes no
    /// upload.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let response = match self.asking.answer(self.session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if !response.succeeded() {
            return Err(Error::answered(Kind::Answered, response.status));
        }
        let Some(bytes) = self.bytes.take() else {
            return Ok(Step::Done(self.descriptor.clone()));
        };
        self.asking = put_to(
            self.session,
            &self.url,
            &response,
            self.descriptor.digest(),
            bytes,
        )?;
        Ok(Step::Send(self.asking.first()))
    }
}

/// The request that puts `bytes` under `digest` to the upload `begun`
/// began, its `Location` read against `url`, where it was begun.
///
/// # Errors
///
/// [`Kind::NoLocation`] where the registry begins the upload without
/// saying where its content goes, and [`Kind::Elsewhere`] where that is at
/// another origin, or carries a login, which is at none: the content and
/// the registry's credential go only to the registry, and a login is sent
/// on as a credential of its own, beside the registry's.
fn put_to(
    session: &Session,
    url: &str,
    begun: &Response,
    digest: &Digest,
    bytes: Vec<u8>,
) -> Result<Asking, Error> {
    let location = begun
        .headers
        .get("location")
        .ok_or_else(|| Error::new(Kind::NoLocation))?;
    let mut at = joined(url, &location.expose()).ok_or_else(|| Error::new(Kind::NoLocation))?;
    let origin = (!has_login(at.as_str()))
        .then(|| origin_of(at.as_str()))
        .flatten();
    if origin.as_deref() != Some(session.registry().origin()) {
        return Err(Error::at(Kind::Elsewhere, origin));
    }
    at.query_pairs_mut()
        .append_pair("digest", &digest.to_string());
    let request = session
        .request(Method::Put, led_to(at.as_str()))
        .header("Content-Type", SecretText::plain(media::OCTET_STREAM))
        .body(bytes);
    Ok(Asking::new(session, request))
}

/// The flow of [`Session::mount`].
#[derive(Debug)]
pub struct Mount<'s> {
    session: &'s mut Session,
    asking: Asking,
    url: String,
    digest: Digest,
}

impl<'s> Mount<'s> {
    /// The flow that mounts the blob, or, where the registry begins an
    /// upload instead of mounting it, puts `bytes` to that upload, of
    /// `media_type`. It finds the blob's descriptor, as [`Pushed`] says
    /// how it arrived.
    ///
    /// So a blob that may be in another repository is pushed with one
    /// request where it is, and with no second upload begun where it is
    /// not. The upload is held as [`Session::upload`] holds its own: its
    /// content goes only to the registry's origin, under the digest the
    /// mount names, which is checked against `bytes` first.
    ///
    /// # Errors
    ///
    /// [`Kind::WrongDigest`] where `bytes` are not the blob the mount
    /// names.
    pub fn or_upload(self, media_type: &str, bytes: Vec<u8>) -> Result<MountOrUpload<'s>, Error> {
        self.digest.check(&bytes)?;
        Ok(MountOrUpload {
            session: self.session,
            asking: self.asking,
            url: self.url,
            descriptor: Descriptor::addressed(media_type, self.digest, &bytes),
            bytes: Some(bytes),
        })
    }
}

impl Flow for Mount<'_> {
    type Output = bool;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.asking.first()
    }

    /// # Errors
    ///
    /// [`Kind::Answered`] where the registry neither mounts the blob nor
    /// begins an upload.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let response = match self.asking.answer(self.session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if response.status == status::ACCEPTED {
            Ok(Step::Done(false))
        } else if response.succeeded() {
            Ok(Step::Done(true))
        } else {
            Err(Error::answered(Kind::Answered, response.status))
        }
    }
}

/// The flow of [`Mount::or_upload`].
#[derive(Debug)]
pub struct MountOrUpload<'s> {
    session: &'s mut Session,
    asking: Asking,
    /// Where the mount is asked, which the upload's `Location` is read
    /// against.
    url: String,
    descriptor: Descriptor,
    /// The content, until the registry answers the mount.
    bytes: Option<Vec<u8>>,
}

/// How [`MountOrUpload`] pushed a blob, and its descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pushed {
    /// The registry mounted it from the other repository.
    Mounted(Descriptor),
    /// The registry began an upload instead, and the bytes were put to it.
    Uploaded(Descriptor),
}

impl Pushed {
    /// The blob's descriptor, for the manifest that names it.
    #[must_use]
    pub const fn descriptor(&self) -> &Descriptor {
        match self {
            Self::Mounted(descriptor) | Self::Uploaded(descriptor) => descriptor,
        }
    }

    /// Whether the registry mounted it, so no bytes were sent.
    #[must_use]
    pub const fn mounted(&self) -> bool {
        matches!(self, Self::Mounted(_))
    }
}

impl From<Pushed> for Descriptor {
    fn from(pushed: Pushed) -> Self {
        match pushed {
            Pushed::Mounted(descriptor) | Pushed::Uploaded(descriptor) => descriptor,
        }
    }
}

impl Flow for MountOrUpload<'_> {
    type Output = Pushed;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.asking.first()
    }

    /// # Errors
    ///
    /// [`Kind::NoLocation`] where the registry begins an upload without
    /// saying where its content goes, [`Kind::Elsewhere`] where that is at
    /// another origin, and [`Kind::Answered`] where it neither mounts the
    /// blob nor begins an upload, or does not take the upload.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let response = match self.asking.answer(self.session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if !response.succeeded() {
            return Err(Error::answered(Kind::Answered, response.status));
        }
        let Some(bytes) = self.bytes.take() else {
            return Ok(Step::Done(Pushed::Uploaded(self.descriptor.clone())));
        };
        if response.status != status::ACCEPTED {
            return Ok(Step::Done(Pushed::Mounted(self.descriptor.clone())));
        }
        self.asking = put_to(
            self.session,
            &self.url,
            &response,
            self.descriptor.digest(),
            bytes,
        )?;
        Ok(Step::Send(self.asking.first()))
    }
}

/// The flow of [`Session::put`].
#[derive(Debug)]
pub struct Put<'s> {
    session: &'s mut Session,
    asking: Asking,
    digest: Digest,
}

impl Flow for Put<'_> {
    type Output = Digest;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.asking.first()
    }

    /// # Errors
    ///
    /// [`Kind::Answered`] where the registry does not take the manifest.
    fn answer(&mut self, response: Response) -> Result<Step<Self::Output>, Error> {
        let response = match self.asking.answer(self.session, response)? {
            Answer::Send(request) => return Ok(Step::Send(request)),
            Answer::Final(response) => response,
        };
        if response.succeeded() {
            Ok(Step::Done(self.digest.clone()))
        } else {
            Err(Error::answered(Kind::Answered, response.status))
        }
    }
}

#[cfg(test)]
mod tests;
