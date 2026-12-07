//! Pushing to a repository: a blob, uploaded whole, and a manifest put under
//! a tag.

use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::SecretText;

use crate::digest::Digest;
use crate::error::{Error, Kind};
use crate::flow::{Asking, Flow, Step, joined, led};
use crate::manifest::Descriptor;
use crate::media;
use crate::reference::target_of;
use crate::registry::origin_of;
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
        let location = response
            .headers
            .get("location")
            .ok_or_else(|| Error::new(Kind::NoLocation))?;
        let mut at =
            joined(&self.url, &location.expose()).ok_or_else(|| Error::new(Kind::NoLocation))?;
        let origin = origin_of(at.as_str());
        if origin.as_deref() != Some(self.session.registry().base()) {
            return Err(Error::at(Kind::Elsewhere, origin));
        }
        at.query_pairs_mut()
            .append_pair("digest", &self.descriptor.digest().to_string());
        let request = self
            .session
            .request(Method::Put, led(&at))
            .header("Content-Type", SecretText::plain(media::OCTET_STREAM))
            .body(bytes);
        self.asking = Asking::new(self.session, request);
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
