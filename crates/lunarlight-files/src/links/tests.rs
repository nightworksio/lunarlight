use std::sync::Arc;

use super::*;

/// Signs with nothing, and says what it was asked.
struct Plain;

fn link(method: LinkMethod, path: &Below, held: Lifetime) -> SignedLink {
    let url = Secret::new(format!("https://files.example/{path}?signed"));
    SignedLink::new(method, url, Vec::new(), i64::from(held.seconds()))
}

impl SignedReads for Plain {
    fn read_link(&self, path: &Below, held: Lifetime) -> Result<SignedLink, LinkError> {
        Ok(link(LinkMethod::Get, path, held))
    }
}

impl SignedUploads for Plain {
    fn upload(
        &self,
        path: &Below,
        upload: &Upload,
        held: Lifetime,
    ) -> Result<SignedUpload, LinkError> {
        if upload.media_type().is_empty() {
            return Err(LinkError::new(LinkErrorKind::MediaType, "none"));
        }
        Ok(SignedUpload::Link(link(LinkMethod::Put, path, held)))
    }
}

impl UnboundedUploads for Plain {
    fn unbounded_upload(
        &self,
        path: &Below,
        _: &str,
        held: Lifetime,
    ) -> Result<SignedLink, LinkError> {
        Ok(link(LinkMethod::Put, path, held))
    }
}

fn minute() -> Lifetime {
    Lifetime::new(Duration::from_secs(60)).unwrap()
}

/// Asks each port, as an implementation or as any wrapper of one.
fn asked(files: &(impl SignedReads + SignedUploads + UnboundedUploads)) {
    let path = Below::new("in/a.png").unwrap();
    let read = files.read_link(&path, minute()).unwrap();
    assert_eq!(read, link(LinkMethod::Get, &path, minute()));
    let put = files.upload(&path, &Upload::new("image/png", 1), minute());
    let wrote = link(LinkMethod::Put, &path, minute());
    assert_eq!(put, Ok(SignedUpload::Link(wrote.clone())));
    let refused = files.upload(&path, &Upload::new("", 1), minute());
    assert_eq!(refused.unwrap_err().reason(), LinkErrorKind::MediaType);
    let unbounded = files.unbounded_upload(&path, "image/png", minute());
    assert_eq!(unbounded, Ok(wrote));
}

#[test]
fn each_port_is_asked_as_an_implementation_and_as_a_wrapper_of_one() {
    asked(&Plain);
    asked(&&Plain);
    asked(&Arc::new(Plain));
    let path = Below::new("a").unwrap();
    let read: Box<dyn DynSignedReads> = Box::new(Plain);
    assert!(read.read_link(&path, minute()).is_ok());
    let upload: Box<dyn DynSignedUploads> = Box::new(Plain);
    assert!(
        upload
            .upload(&path, &Upload::new("a/b", 1), minute())
            .is_ok()
    );
    let unbounded: Box<dyn DynUnboundedUploads> = Box::new(Plain);
    assert!(unbounded.unbounded_upload(&path, "a/b", minute()).is_ok());
}

#[test]
fn a_link_holds_from_a_second_to_seven_days() {
    let seconds = |lasts: Duration| Lifetime::new(lasts).map(Lifetime::seconds);
    assert_eq!(seconds(Duration::from_secs(1)), Ok(1));
    assert_eq!(seconds(Duration::from_millis(1_999)), Ok(1));
    assert_eq!(seconds(Lifetime::MOST), Ok(604_800));
    assert_eq!(Lifetime::MOST_SECONDS, 604_800);
    for refused in [
        Duration::ZERO,
        Duration::from_millis(999),
        Lifetime::MOST + Duration::from_nanos(1),
        Duration::from_secs(604_801),
        Duration::MAX,
    ] {
        let error = seconds(refused).unwrap_err();
        assert_eq!(error.reason(), LinkErrorKind::Lifetime, "{refused:?}");
    }
}

#[test]
fn an_upload_says_what_it_is_held_to() {
    let upload = Upload::new("image/png", 9);
    assert_eq!((upload.media_type(), upload.most()), ("image/png", 9));
    assert_eq!(upload.checksum(), None);
    let held = upload.clone().sha256([7; 32]);
    assert_eq!(held.checksum(), Some(&[7; 32]));
    assert_eq!((held.media_type(), held.most()), ("image/png", 9));
}

#[test]
fn a_link_and_a_form_are_handed_on_and_never_shown() {
    let signed = SignedLink::new(
        LinkMethod::Put,
        Secret::new("https://files.example/in/hunter2"),
        vec![("Content-Type", "image/png".to_owned())],
        99,
    );
    assert_eq!(signed.method().as_str(), "PUT");
    assert_eq!(LinkMethod::Get.as_str(), "GET");
    assert_eq!(signed.url().expose(), "https://files.example/in/hunter2");
    assert_eq!(signed.headers(), [("Content-Type", "image/png".to_owned())]);
    assert_eq!(signed.expires(), 99);
    let form = SignedForm::new(
        "https://files.example/".to_owned(),
        vec![("policy", Secret::new("hunter2"))],
        "file",
        98,
    );
    assert_eq!(
        (form.url(), form.file()),
        ("https://files.example/", "file")
    );
    assert_eq!(form.fields(), [("policy", Secret::new("hunter2"))]);
    assert_eq!(form.expires(), 98);
    let shown = format!("{signed:?} {form:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
}

#[test]
fn an_error_names_its_reason_and_what_the_signer_said() {
    let told = [
        (
            LinkErrorKind::Lifetime,
            "bad_lifetime",
            "a link holds for at least a second and at most seven days",
        ),
        (
            LinkErrorKind::Path,
            "bad_path",
            "the path is not a name the store takes in a link",
        ),
        (
            LinkErrorKind::MediaType,
            "bad_media_type",
            "the media type of the upload is not one, such as `image/png`, in printable ASCII",
        ),
        (
            LinkErrorKind::Refused,
            "refused",
            "the link cannot be signed",
        ),
    ];
    // A reason that is added stops this from compiling until it is told of.
    let after = |reason: &LinkErrorKind| match reason {
        LinkErrorKind::Lifetime => Some(LinkErrorKind::Path),
        LinkErrorKind::Path => Some(LinkErrorKind::MediaType),
        LinkErrorKind::MediaType => Some(LinkErrorKind::Refused),
        LinkErrorKind::Refused => None,
    };
    let every = std::iter::successors(Some(LinkErrorKind::Lifetime), after);
    assert!(every.eq(told.map(|(reason, ..)| reason)));
    for (reason, name, said) in told {
        let error = LinkError::new(reason, "");
        assert_eq!((error.reason(), error.kind()), (reason, name));
        assert_eq!(error.to_string(), said);
        assert_eq!(
            lunarlight_said::Says::said(&error).id(),
            format!("files.link.{}", error.kind())
        );
        let why = LinkError::new(reason, "why");
        assert_eq!(why.detail(), "why");
        assert_eq!(why.to_string(), format!("{said}: why"));
    }
}
