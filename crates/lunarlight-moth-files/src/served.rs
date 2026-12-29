//! The routes that serve a directory by its grants.

use std::fmt;
use std::sync::Arc;

use http::header::CONTENT_SECURITY_POLICY;
use http::{HeaderValue, StatusCode};
use lunarlight_clock::Clock;
use lunarlight_files::{
    Below, DynOpened, DynStaged, FilesError, GrantError, Granted, Grants, Kept, OpenedFiles,
    Receiving, StagedFiles,
};
use lunarlight_http::CacheControl;
use lunarlight_moth::{
    Answer, AnswerStream, Answered, App, BodyFault, BodyStream, File, FileAsked, Hold, Logger,
    PieceWriter, Refusal, RouteError, Written,
};

use crate::FileRefused;
use crate::asked::{Asked, MOST_DEPTH, template};
use crate::places::Places;

/// The policy a file is served with: shown all the same, it loads nothing,
/// runs nothing, and is of no origin.
const POLICY: HeaderValue = HeaderValue::from_static("default-src 'none'; sandbox");

/// What the application says a file is, by its path.
type Media = Box<dyn Fn(&Below) -> Option<&'static str> + Send + Sync>;

/// The files a route serves, `F`, and the grants it checks, at `T`'s time.
pub struct Served<F, T> {
    files: F,
    grants: Grants<T>,
    kept: Kept,
    media: Option<Media>,
    places: Places,
}

/// The grants' route and how files are kept: nothing of the files.
impl<F, T> fmt::Debug for Served<F, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Served")
            .field("grants", &self.grants)
            .field("kept", &self.kept)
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
            media: None,
            places: Places::new(),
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

    /// The same, `most` uploads under way at once: 8 unless this says, and one
    /// more is refused as [`FileRefused::Crowded`], a `503` with a
    /// `Retry-After`. With none, every upload is.
    ///
    /// Each is a file half written, of up to the size of its grant and of
    /// [`Limits::reading`](lunarlight_moth::Limits::reading), so this many of
    /// that size are the most of a disk that uploads hold before they land; in
    /// a bucket each holds one part in memory. An upload has its place from the
    /// moment its grant was checked until it ended, however it did.
    ///
    /// They are counted by the program that serves them. A host that starts an
    /// instance for each request, as Spin and Fastly Compute do, counts one in
    /// each, and how many run at once is its platform's to bound.
    #[must_use]
    pub const fn uploads_at_once(mut self, most: usize) -> Self {
        self.places.at_once = most;
        self
    }

    /// The same, `most` uploads under way at once by one grant: 2 unless this
    /// says, so that a client may begin again before its server saw the first
    /// break off. One more is refused as
    /// [`uploads_at_once`](Self::uploads_at_once) says, and so is one that
    /// would leave no place for any other grant, wherever there are two.
    #[must_use]
    pub const fn uploads_by_one_grant(mut self, most: usize) -> Self {
        self.places.of_a_grant = most;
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
struct Sent(File<Written>);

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

/// Writes the bytes of `opened` from `first` on to `writer`, as many as it
/// takes, a piece read while the one before it waits for the client.
///
/// Every piece is of the version whose head was sent. Where the file is another
/// by then the answer breaks off, and its client asks for the rest again, by
/// the tag it holds.
async fn written(
    mut opened: Box<dyn DynOpened>,
    mut first: u64,
    mut writer: PieceWriter,
    logger: Logger,
) -> Result<(), BodyFault> {
    while let Some(left @ 1..) = writer.left() {
        let piece = opened.read_boxed(first, left).await.map_err(|error| {
            logger.error(&format!("a file could not be read on: {error}"));
            BodyFault::Broken
        })?;
        if piece.is_empty() {
            break;
        }
        first = first.saturating_add(u64::try_from(piece.len()).unwrap_or(u64::MAX));
        writer.send(piece).await?;
    }
    writer.end()
}

impl<F: OpenedFiles + StagedFiles, T: Clock> Served<F, T> {
    /// What the grant of `asked` lets it do to the file it names.
    fn granted(&self, asked: &Asked) -> Result<Granted, FileRefused> {
        let grant = asked.grant.as_deref().unwrap_or_default();
        let granted = self.grants.check(grant, &asked.method, &asked.path);
        granted.map_err(FileRefused::from)
    }

    /// The file `asked` names, whole or the range `part` asks of it.
    async fn read(
        &self,
        asked: &Asked,
        part: FileAsked,
        answer: AnswerStream,
        logger: &Logger,
    ) -> Result<Sent, Refusal> {
        self.granted(asked)?;
        let opened = self.files.open(&asked.path).await;
        let opened = opened.map_err(|error| failed(&error, logger))?;
        let opened = opened.ok_or(Refusal::NotFound)?;
        let version = opened.version_erased();
        let own = logger.clone();
        let file = File::written(answer, version.length, move |first, writer| {
            written(opened, first, writer, own)
        });
        // Its tag alone tells its version. The second it was last changed at
        // may be two versions', and a client would join them by an `If-Range`
        // of it.
        let mut file = file.etag(&version.tag)?;
        if let Some(media) = self.media.as_ref().and_then(|media| media(&asked.path)) {
            file = file.media(media)?;
        }
        let file = file.attachment(asked.path.name())?;
        Ok(Sent(file.kept(CacheControl::unkept()).asked(part)))
    }

    /// Writes `body` to the file `asked` names, whole or not at all, where
    /// there is a place for one more.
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
        // Dropped after what is staged below, so that a place is free once
        // what was written of the upload is let go of.
        let _place = self
            .places
            .take(asked.grant.as_deref().unwrap_or_default())?;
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
    /// `prefix`, such as `/files`: a `GET` and a `PUT` of each path up to
    /// [`MOST_DEPTH`](crate::MOST_DEPTH) segments below it, by a request whose
    /// `grant` lets it.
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
        F: OpenedFiles + StagedFiles + Send + 'static,
        T: Clock + Send + 'static;
}

impl<C: Send + Sync + 'static, K: Hold> AppFiles for App<C, K> {
    fn serve_files<F, T>(self, prefix: &str, served: Served<F, T>) -> Result<Self, RouteError>
    where
        F: OpenedFiles + StagedFiles + Send + 'static,
        T: Clock + Send + 'static,
    {
        let served = Arc::new(served);
        let mut app = self;
        for depth in 1..=MOST_DEPTH {
            let template = template(prefix, depth);
            let reading = Arc::clone(&served);
            let read =
                move |asked: Asked, part: FileAsked, answer: AnswerStream, logger: Logger| {
                    let served = Arc::clone(&reading);
                    async move { served.read(&asked, part, answer, &logger).await }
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
