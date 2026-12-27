//! Why a request for a file was refused.

use http::header::RETRY_AFTER;
use http::{HeaderValue, StatusCode};
use lunarlight_files::{FilesError, GrantError, UploadError};
use lunarlight_moth::{Answer, Answered, FeatureRefusal, Refusal};
use lunarlight_said::Sentence;

use crate::messages;

/// How many seconds a client is told to wait where there is no place for its
/// upload: longer than a small file takes, and short beside a large one.
const WAIT: &str = "5";

/// Why a request for a file was not done, which an application names a problem
/// of its own for by its [`kind`](Self::kind).
///
/// It says nothing of the file: its path may name whose it is. The reason
/// beneath it, by the name `lunarlight-files` gives it, is in the request's
/// log and not in its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FileRefused {
    /// The request has no grant that lets it: `403`.
    Ungranted(GrantError),
    /// The upload is not what its grant holds it to: `415` for its media
    /// type, `400` for its checksum, and `413` for its size.
    Upload(UploadError),
    /// As many uploads are under way as may be, in all or by its grant, as this
    /// name says: `503`, with a `Retry-After`.
    Crowded(&'static str),
    /// The platform refused the file, for the reason of this name: `500`.
    Failed(&'static str),
}

impl FileRefused {
    /// Its kind, in `snake_case`: what a caller matches on.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Ungranted(_) => "file_ungranted",
            Self::Upload(UploadError::TooLarge) => "too_large",
            Self::Upload(UploadError::MediaType) => "file_media_type",
            Self::Upload(_) => "file_checksum",
            Self::Crowded(_) => "file_crowded",
            Self::Failed(_) => "file_failed",
        }
    }

    /// The status it is answered with.
    const fn status(self) -> StatusCode {
        match self {
            Self::Ungranted(_) => StatusCode::FORBIDDEN,
            Self::Upload(UploadError::TooLarge) => StatusCode::PAYLOAD_TOO_LARGE,
            Self::Upload(UploadError::MediaType) => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::Upload(_) => StatusCode::BAD_REQUEST,
            Self::Crowded(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Failed(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The reason beneath it, by its own name.
    const fn cause(self) -> &'static str {
        match self {
            Self::Ungranted(grant) => grant.kind(),
            Self::Upload(upload) => upload.kind(),
            Self::Crowded(reason) | Self::Failed(reason) => reason,
        }
    }

    /// What happened, what it means and what to do.
    pub(crate) const fn explained(self) -> [Sentence<'static>; 3] {
        match self {
            Self::Ungranted(_) => [
                messages::explained_ungranted_what(),
                messages::explained_ungranted_means(),
                messages::explained_ungranted_todo(),
            ],
            Self::Upload(_) => [
                messages::explained_upload_what(),
                messages::explained_upload_means(),
                messages::explained_upload_todo(),
            ],
            Self::Crowded(_) => [
                messages::explained_crowded_what(),
                messages::explained_crowded_means(),
                messages::explained_crowded_todo(),
            ],
            Self::Failed(_) => [
                messages::explained_failed_what(),
                messages::explained_failed_means(),
                messages::explained_failed_todo(),
            ],
        }
    }

    /// It in one sentence, which says nothing of the file.
    const fn message(self) -> Sentence<'static> {
        match self {
            Self::Ungranted(_) => messages::refused_ungranted(),
            Self::Upload(UploadError::TooLarge) => messages::refused_too_large(),
            Self::Upload(UploadError::MediaType) => messages::refused_media_type(),
            Self::Upload(_) => messages::refused_checksum(),
            Self::Crowded(_) => messages::refused_crowded(),
            Self::Failed(_) => messages::refused_failed(),
        }
    }
}

lunarlight_said::says!(FileRefused);

impl std::error::Error for FileRefused {}

impl From<GrantError> for FileRefused {
    fn from(refused: GrantError) -> Self {
        Self::Ungranted(refused)
    }
}

impl From<UploadError> for FileRefused {
    fn from(refused: UploadError) -> Self {
        Self::Upload(refused)
    }
}

impl From<&FilesError> for FileRefused {
    fn from(refused: &FilesError) -> Self {
        Self::Failed(refused.kind())
    }
}

impl From<FileRefused> for FeatureRefusal {
    fn from(refused: FileRefused) -> Self {
        let feature = Self::new(refused, refused.kind(), refused.status())
            .because(Some(refused.cause()))
            .saying(refused.message(), refused.explained());
        if let FileRefused::Crowded(_) = refused {
            return feature.header(RETRY_AFTER, HeaderValue::from_static(WAIT));
        }
        feature
    }
}

impl From<FileRefused> for Refusal {
    fn from(refused: FileRefused) -> Self {
        FeatureRefusal::from(refused).into()
    }
}

impl Answer for FileRefused {
    fn answer(self) -> Answered {
        Refusal::from(self).answer()
    }
}

#[cfg(test)]
mod tests {
    use http::Request;
    use lunarlight_files::{Below, FilesErrorKind};
    use lunarlight_moth::{App, TestHost};
    use lunarlight_testkit::answered;

    use super::*;

    #[test]
    fn a_refusal_is_answered_by_its_kind_and_its_cause_is_for_the_log() {
        let failed = FilesError::new(FilesErrorKind::NotOwned, &Below::new("ada/a").unwrap(), "");
        for (refused, status, kind, cause) in [
            (
                FileRefused::from(GrantError::Forged),
                403,
                "file_ungranted",
                "forged",
            ),
            (UploadError::TooLarge.into(), 413, "too_large", "too_large"),
            (
                UploadError::MediaType.into(),
                415,
                "file_media_type",
                "other_media_type",
            ),
            (
                UploadError::Checksum.into(),
                400,
                "file_checksum",
                "checksum",
            ),
            (FileRefused::Crowded("full"), 503, "file_crowded", "full"),
            ((&failed).into(), 500, "file_failed", failed.kind()),
        ] {
            let answered = FeatureRefusal::from(refused);
            assert_eq!(answered.status().as_u16(), status);
            assert_eq!((answered.kind(), refused.kind()), (kind, kind));
            assert_eq!(answered.cause(), Some(cause));
            let waits = answered.headers().get(RETRY_AFTER);
            assert_eq!(waits.is_some_and(|wait| wait == "5"), status == 503);
            for said in answered.explanation() {
                assert!(said.ends_with('.'), "{said:?}");
            }
            let said = refused.to_string();
            assert!(!said.is_empty() && !said.contains("ada"), "{said}");
        }
        // What is wrong with an upload is said in the words of its check.
        for upload in [
            UploadError::TooLarge,
            UploadError::MediaType,
            UploadError::Checksum,
        ] {
            assert_eq!(FileRefused::from(upload).to_string(), upload.to_string());
        }
        let forged = FileRefused::from(GrantError::Forged).to_string();
        assert_eq!(forged, FileRefused::from(GrantError::Expired).to_string());
    }

    #[test]
    fn a_handler_answers_with_a_refusal_as_it_is() {
        let app = App::new(()).get("/", || async { FileRefused::Crowded("full") });
        let host = answered(TestHost::start(app.unwrap())).unwrap().unwrap();
        let request = Request::get("/").header("host", "localhost");
        let refused = answered(host.answer(request.body(Vec::new()).unwrap())).unwrap();
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(refused.headers()[RETRY_AFTER], WAIT);
        let document: serde_json::Value = serde_json::from_slice(refused.body()).unwrap();
        assert_eq!(document["kind"], "file_crowded");
    }
}
