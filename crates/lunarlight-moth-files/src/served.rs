//! The routes that serve a directory by its grants.

use std::fmt;
use std::sync::Arc;

use http::header::CONTENT_SECURITY_POLICY;
use http::{HeaderValue, StatusCode};
use lunarlight_clock::Clock;
use lunarlight_files::{
    Below, DynStaged, Files, FilesError, GrantError, Granted, Grants, Kept, Receiving, StagedFiles,
};
use lunarlight_http::CacheControl;
use lunarlight_moth::{
    Answer, Answered, App, BodyStream, File, FileAsked, Hold, Logger, Refusal, RouteError,
};

use crate::FileRefused;
use crate::asked::{Asked, DEPTH, template};

/// The policy a file is served with: shown all the same, it loads nothing,
/// runs nothing, and is of no origin.
const POLICY: HeaderValue = HeaderValue::from_static("default-src 'none'; sandbox");

/// The most bytes of a file that are read, unless the application says.
const MOST_READ: u64 = 64 << 20;

/// What the application says a file is, by its path.
type Media = Box<dyn Fn(&Below) -> Option<&'static str> + Send + Sync>;

/// The files a route serves, `F`, and the grants it checks, at `T`'s time.
pub struct Served<F, T> {
    files: F,
    grants: Grants<T>,
    kept: Kept,
    most: u64,
    media: Option<Media>,
}

/// The grants' route and how files are kept: nothing of the files.
impl<F, T> fmt::Debug for Served<F, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Served")
            .field("grants", &self.grants)
            .field("kept", &self.kept)
            .field("most", &self.most)
            .finish_non_exhaustive()
    }
}

impl<F, T> Served<F, T> {
    /// `files`, each read or written by a request with a grant of `grants`
    /// for it.
    #[must_use]
    pub const fn new(files: F, grants: Grants<T>) -> Self {
        Self {
            files,
            grants,
            kept: Kept::PRIVATE,
            most: MOST_READ,
            media: None,
        }
    }

    /// The same, each file written made as `kept` says: [`Kept::PRIVATE`]
    /// unless this does, read by its owner alone, the directories on the way
    /// made.
    #[must_use]
    pub const fn kept(mut self, kept: Kept) -> Self {
        self.kept = kept;
        self
    }

    /// The same, reading at most `most` bytes of a file, 64 MiB unless this
    /// says: each is held in memory while it is sent.
    #[must_use]
    pub const fn most_read(mut self, most: u64) -> Self {
        self.most = most;
        self
    }

    /// The same, a file said to be the media type `media` answers of its path,
    /// and `application/octet-stream` where it answers none.
    ///
    /// Answer by an extension the application itself gave the file, and only a
    /// type that runs nothing, such as `image/png`: what the bytes are is the
    /// word of who sent them. Each is an attachment under a policy that runs
    /// nothing all the same.
    #[must_use]
    pub fn media(
        mut self,
        media: impl Fn(&Below) -> Option<&'static str> + Send + Sync + 'static,
    ) -> Self {
        self.media = Some(Box::new(media));
        self
    }
}

/// A file as it is served.
struct Sent(File);

impl Answer for Sent {
    fn answer(self) -> Answered {
        self.0.answer().header(CONTENT_SECURITY_POLICY, POLICY)
    }
}

/// The refusal of a file by its platform, whose words are a line of the
/// request's.
fn failed(error: &FilesError, logger: &Logger) -> Refusal {
    logger.error(&format!("a file could not be read or written: {error}"));
    FileRefused::from(error).into()
}

impl<F: Files + StagedFiles, T: Clock> Served<F, T> {
    /// What the grant of `asked` lets it do to the file it names.
    fn granted(&self, asked: &Asked) -> Result<Granted, FileRefused> {
        let grant = asked.grant.as_deref().unwrap_or_default();
        let granted = self.grants.check(grant, &asked.method, &asked.path);
        granted.map_err(FileRefused::from)
    }

    /// The file `asked` names, whole or the range `part` asks of it.
    async fn read(&self, asked: &Asked, part: FileAsked, logger: &Logger) -> Result<Sent, Refusal> {
        self.granted(asked)?;
        let held = self.files.read(&asked.path, self.most).await;
        let held = held.map_err(|error| failed(&error, logger))?;
        let mut file = File::new(held.ok_or(Refusal::NotFound)?);
        if let Some(media) = self.media.as_ref().and_then(|media| media(&asked.path)) {
            file = file.media(media).map_err(|_| Refusal::Unwritten)?;
        }
        let file = file.attachment(asked.path.name());
        let file = file.map_err(|_| Refusal::Unwritten)?;
        Ok(Sent(file.kept(CacheControl::unkept()).asked(part)))
    }

    /// Writes `body` to the file `asked` names, whole or not at all.
    async fn write(
        &self,
        asked: &Asked,
        body: BodyStream,
        logger: &Logger,
    ) -> Result<StatusCode, Refusal> {
        let Granted::Write(upload) = self.granted(asked)? else {
            return Err(FileRefused::from(GrantError::Method).into());
        };
        let receiving = upload.receiving(asked.sent_as.as_deref());
        let receiving = receiving.map_err(FileRefused::from)?;
        let mut body = body.at_most(upload.most());
        // A body refused at its first piece, as one said to be too long is,
        // makes no file.
        let first = body.piece().await?;
        let staged = self.files.stage(&asked.path, self.kept).await;
        let mut staged = staged.map_err(|error| failed(&error, logger))?;
        let filled = filled(staged.as_mut(), first, body, receiving, logger).await;
        if filled.is_err() {
            // One that failed gave itself up, and one that cannot be taken
            // away is left for a sweep.
            staged.abandon_boxed().await.ok();
        }
        filled?;
        let landed = staged.land_boxed().await;
        landed.map_err(|error| failed(&error, logger))?;
        Ok(StatusCode::NO_CONTENT)
    }
}

/// Writes `first` and the rest of `body` to `staged`, each piece held to what
/// `receiving` takes, until all of it came and is what it is held to.
async fn filled(
    staged: &mut dyn DynStaged,
    first: Option<Vec<u8>>,
    mut body: BodyStream,
    mut receiving: Receiving,
    logger: &Logger,
) -> Result<(), Refusal> {
    let mut next = first;
    while let Some(piece) = next.take() {
        receiving.take(&piece).map_err(FileRefused::from)?;
        let added = staged.add_boxed(piece).await;
        added.map_err(|error| failed(&error, logger))?;
        next = body.piece().await?;
    }
    receiving.ended().map_err(FileRefused::from)?;
    Ok(())
}

/// An application that serves a directory by its grants.
pub trait AppFiles: Sized {
    /// The application, reading and writing the files of `served` below
    /// `prefix`, such as `/files`: a `GET` and a `PUT` of each path up to 16
    /// segments below it, by a request whose `grant` lets it.
    ///
    /// `prefix` is where the links of the same grants lead,
    /// `lunarlight_files::GrantedLinks`. It is any path template, inside
    /// [`App::group`] too, without a parameter called `s1` to `s16`.
    ///
    /// The grant is the whole of who may: a guard or an admission the
    /// application adds holds a request besides.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    fn serve_files<F, T>(self, prefix: &str, served: Served<F, T>) -> Result<Self, RouteError>
    where
        F: Files + StagedFiles + Send + 'static,
        T: Clock + Send + 'static;
}

impl<C: Send + Sync + 'static, K: Hold> AppFiles for App<C, K> {
    fn serve_files<F, T>(self, prefix: &str, served: Served<F, T>) -> Result<Self, RouteError>
    where
        F: Files + StagedFiles + Send + 'static,
        T: Clock + Send + 'static,
    {
        let served = Arc::new(served);
        let mut app = self;
        for depth in 1..=DEPTH {
            let template = template(prefix, depth);
            let reading = Arc::clone(&served);
            let read = move |asked: Asked, part: FileAsked, logger: Logger| {
                let served = Arc::clone(&reading);
                async move { served.read(&asked, part, &logger).await }
            };
            let writing = Arc::clone(&served);
            let write = move |asked: Asked, body: BodyStream, logger: Logger| {
                let served = Arc::clone(&writing);
                async move { served.write(&asked, body, &logger).await }
            };
            app = app.get(&template, read)?.put(&template, write)?;
        }
        Ok(app)
    }
}

#[cfg(test)]
mod tests;
