use super::*;
use crate::testing::{hex, now, root};

/// The AAGUID of the models here, and its text.
const AAGUID: [u8; 16] = *b"0123456789abcdef";
const UUID: &str = "30313233-3435-3637-3839-616263646566";

/// Section 16.1's root with another serial number, so another certificate.
fn another() -> Certificate {
    let written = crate::testing::ROOT.replacen("7f905d8b", "7f905d8c", 1);
    Certificate::read(&hex(&written)).unwrap()
}

/// `model`, reported as `status`, on no day.
fn reported(model: Model, status: ModelStatus) -> Model {
    dated(model, status, None)
}

/// `model`, reported as `status` on the day `effective`.
fn dated(mut model: Model, status: ModelStatus, effective: Option<&str>) -> Model {
    model.reports.push(Report {
        status,
        effective: effective.map(ToOwned::to_owned),
    });
    model.reports = in_order(model.reports);
    model
}

/// The roots `models` give for the model of `AAGUID`, or why there are none.
fn roots(models: &Models) -> Result<Vec<Certificate>, Kind> {
    models
        .roots_for(Named::Aaguid(&AAGUID), now())
        .map_err(|error| error.reason())
}

#[test]
fn each_status_is_found_by_the_name_fido_writes() {
    let mut names = Vec::new();
    for status in ModelStatus::ALL {
        assert_eq!(ModelStatus::named(status.name()), Some(status));
        assert!(!names.contains(&status.name()), "{status:?}");
        names.push(status.name());
    }
    assert_eq!(ModelStatus::named("revoked"), None);
    assert_eq!(ModelStatus::Revoked.name(), "REVOKED");
    let plus = ModelStatus::FidoCertifiedL3Plus.name();
    assert_eq!(plus, "FIDO_CERTIFIED_L3plus");
    assert_eq!(
        ModelStatus::Fips140CertifiedL2.name(),
        "FIPS140_CERTIFIED_L2"
    );
}

#[test]
fn a_model_says_what_names_it_and_what_it_was_reported_as() {
    let model = Model::of_aaguid(AAGUID, &[root(), another()]);
    assert_eq!(model.aaguid(), Some(&AAGUID));
    assert_eq!(model.keys(), &[] as &[[u8; 20]]);
    assert_eq!(model.roots().collect::<Vec<_>>(), [&root(), &another()]);
    assert_eq!(model.reports(), []);
    assert_eq!(model.statuses_at(now()), []);
    assert_eq!(model.description(), None);
    let shown = format!("{:?}", reported(model, ModelStatus::Revoked));
    assert!(shown.contains(UUID), "{shown}");
    assert!(shown.contains("roots: 2"), "{shown}");
    assert!(shown.contains("Revoked"), "{shown}");
    let model = Model::of_keys(&[[7; 20]], &[]);
    assert_eq!((model.aaguid(), model.keys()), (None, &[[7; 20]][..]));
    let described = Model {
        description: Some("A key".to_owned()),
        attachments: vec![Attachment::External],
        ..model
    };
    assert_eq!(described.description(), Some("A key"));
    assert_eq!(described.attachments(), [Attachment::External]);
    assert!(format!("{described:?}").contains("External"));
}

#[test]
fn a_model_is_found_by_what_names_it_alone() {
    let models = Models::new()
        .and(Model::of_keys(&[[7; 20], [8; 20]], &[another()]))
        .and(Model::of_aaguid(AAGUID, &[root()]));
    assert_eq!(roots(&models), Ok(vec![root()]));
    let by_key = |key: &[u8]| {
        models
            .roots_for(Named::Key(key), now())
            .map_err(|error| error.reason())
    };
    assert_eq!(by_key(&[8; 20]), Ok(vec![another()]));
    assert_eq!(by_key(&[9; 20]), Err(Kind::Model));
    assert_eq!(by_key(&[]), Err(Kind::Model));
    assert_eq!(roots(&Models::default()), Err(Kind::Model));
}

#[test]
fn models_named_alike_are_taken_together_and_refused_together() {
    let models = Models::new()
        .and(Model::of_aaguid(AAGUID, &[root()]))
        .and(Model::of_aaguid(AAGUID, &[another()]));
    assert_eq!(roots(&models), Ok(vec![root(), another()]));
    let revoked = reported(Model::of_aaguid(AAGUID, &[]), ModelStatus::Revoked);
    assert!(models.refuses(&revoked, now()));
    assert_eq!(roots(&models.and(revoked)), Err(Kind::ModelStatus));
}

#[test]
fn a_model_is_refused_for_what_the_list_refuses_and_for_being_revoked() {
    assert_eq!(Models::new().refused(), REFUSED_STATUSES);
    for status in ModelStatus::ALL {
        let model = reported(Model::of_aaguid(AAGUID, &[root()]), status);
        let listed = Models::new().and(model);
        let refused = REFUSED_STATUSES.contains(&status);
        assert_eq!(roots(&listed).is_err(), refused, "{status:?}");
        // Whatever a relying party refuses, it refuses a model revoked.
        let lenient = listed.clone().refusing(&[]);
        assert_eq!(lenient.refused(), [ModelStatus::Revoked]);
        let revoked = status == ModelStatus::Revoked;
        assert_eq!(roots(&lenient).is_err(), revoked, "{status:?}");
        assert_eq!(roots(&listed.refusing(&[status])), Err(Kind::ModelStatus));
    }
}

#[test]
fn a_model_is_judged_by_the_reports_in_force_at_the_moment() {
    use ModelStatus::{
        AttestationKeyCompromise, FidoCertified, FidoCertifiedL1, Fips140CertifiedL2, Revoked,
        UpdateAvailable, UserKeyPhysicalCompromise, UserKeyRemoteCompromise,
        UserVerificationBypass,
    };
    // The examples' moment is on 2027-01-15.
    let of = |reports: &[(ModelStatus, Option<&str>)]| {
        let model = Model::of_aaguid(AAGUID, &[root()]);
        let model = reports
            .iter()
            .fold(model, |model, (status, day)| dated(model, *status, *day));
        (
            model.statuses_at(now()),
            roots(&Models::new().and(model)).is_err(),
        )
    };
    // A report of a later day is not in force yet; one of that day is.
    assert_eq!(
        of(&[(UserVerificationBypass, Some("2027-01-16"))]),
        (vec![], false)
    );
    assert_eq!(
        of(&[(UserVerificationBypass, Some("2027-01-15"))]),
        (vec![UserVerificationBypass], true)
    );
    // Each compromise is cleared by a certification of a later day.
    for compromise in [
        UserVerificationBypass,
        AttestationKeyCompromise,
        UserKeyRemoteCompromise,
        UserKeyPhysicalCompromise,
    ] {
        assert_eq!(
            of(&[
                (compromise, Some("2026-03-01")),
                (UpdateAvailable, Some("2026-04-01")),
                (FidoCertifiedL1, Some("2026-05-01")),
            ]),
            (vec![FidoCertifiedL1, UpdateAvailable], false),
            "{compromise:?}"
        );
    }
    let bypassed = (UserVerificationBypass, Some("2026-03-01"));
    // Not by one of the same day, an earlier one, one not in force yet, one
    // of no day, an update alone or a certification other than FIDO's.
    for clearing in [
        (FidoCertified, Some("2026-03-01")),
        (FidoCertified, Some("2026-02-28")),
        (FidoCertified, Some("2027-01-16")),
        (FidoCertified, None),
        (UpdateAvailable, Some("2026-04-01")),
        (Fips140CertifiedL2, Some("2026-04-01")),
    ] {
        let (statuses, refused) = of(&[bypassed, clearing]);
        assert!(statuses.contains(&UserVerificationBypass), "{clearing:?}");
        assert!(refused, "{clearing:?}");
    }
    // By any of FIDO's certifications, at any level.
    let certifications = ModelStatus::ALL
        .into_iter()
        .filter(|status| status.name().starts_with("FIDO_CERTIFIED"));
    for certified in certifications {
        assert_eq!(
            of(&[bypassed, (certified, Some("2026-03-02"))]),
            (vec![certified], false),
            "{certified:?}"
        );
    }
    // A compromise of no day is cleared by nothing, nor is one revoked.
    assert!(
        of(&[
            (UserVerificationBypass, None),
            (FidoCertified, Some("2026-03-02"))
        ])
        .1
    );
    assert!(
        of(&[
            (Revoked, Some("2026-03-01")),
            (FidoCertified, Some("2026-03-02"))
        ])
        .1
    );
    // A compromise reported again after the certification holds again.
    assert!(
        of(&[
            bypassed,
            (FidoCertified, Some("2026-04-01")),
            (UserVerificationBypass, Some("2026-05-01")),
        ])
        .1
    );
}

#[test]
fn reports_are_kept_by_day_and_status_each_once() {
    let model = [
        (ModelStatus::Revoked, Some("2026-02-01")),
        (ModelStatus::FidoCertifiedL1, Some("2026-01-01")),
        (ModelStatus::UpdateAvailable, None),
        (ModelStatus::FidoCertified, Some("2026-01-01")),
        (ModelStatus::FidoCertifiedL1, Some("2026-01-01")),
    ]
    .into_iter()
    .fold(Model::of_aaguid(AAGUID, &[]), |model, (status, day)| {
        dated(model, status, day)
    });
    let kept: Vec<(ModelStatus, Option<&str>)> = model
        .reports()
        .iter()
        .map(|report| (report.status(), report.effective()))
        .collect();
    assert_eq!(
        kept,
        [
            (ModelStatus::UpdateAvailable, None),
            (ModelStatus::FidoCertified, Some("2026-01-01")),
            (ModelStatus::FidoCertifiedL1, Some("2026-01-01")),
            (ModelStatus::Revoked, Some("2026-02-01")),
        ]
    );
    // They are written in that order, and read back in it however they are
    // written.
    let models = Models::new().and(model.clone());
    let json = models.to_json();
    assert!(
        json.contains(r#""reports":[{"effective":null,"status":"UPDATE_AVAILABLE"},{"effective":"2026-01-01","status":"FIDO_CERTIFIED"}"#),
        "{json}"
    );
    let reversed = json.replace(
        r#"[{"effective":null,"status":"UPDATE_AVAILABLE"},{"effective":"2026-01-01","status":"FIDO_CERTIFIED"}"#,
        r#"[{"effective":"2026-01-01","status":"FIDO_CERTIFIED"},{"effective":null,"status":"UPDATE_AVAILABLE"},{"status":"UPDATE_AVAILABLE","effective":null}"#,
    );
    assert_ne!(reversed, json);
    assert_eq!(Models::from_json(reversed.as_bytes()), Ok(models));
    let refused = |report: &str| {
        let written = json.replace(r#"{"effective":null,"status":"UPDATE_AVAILABLE"}"#, report);
        Models::from_json(written.as_bytes()).map(|_| ())
    };
    assert_eq!(
        refused(r#"{"effective":null,"status":"UPDATE_AVAILABLE"}"#),
        Ok(())
    );
    for report in [
        r#""UPDATE_AVAILABLE""#,
        r#"{"status":"UPDATE_AVAILABLE"}"#,
        r#"{"effective":null}"#,
        r#"{"effective":null,"status":"UPDATE_AVAILABLE","more":1}"#,
        r#"{"effective":"2026-1-1","status":"UPDATE_AVAILABLE"}"#,
        r#"{"effective":20260101,"status":"UPDATE_AVAILABLE"}"#,
        r#"{"effective":null,"status":"update_available"}"#,
        r#"{"effective":null,"status":13}"#,
    ] {
        assert_eq!(refused(report), Err(Error::new(Kind::Models)), "{report}");
    }
}

#[test]
fn a_list_is_cut_to_the_models_a_relying_party_takes() {
    let certified = reported(
        Model::of_aaguid(AAGUID, &[root()]),
        ModelStatus::FidoCertifiedL2,
    );
    let models = Models::new()
        .and(certified.clone())
        .and(Model::of_keys(&[[7; 20]], &[another()]))
        .only(|model| {
            model
                .statuses_at(now())
                .contains(&ModelStatus::FidoCertifiedL2)
        });
    assert_eq!(models.models(), [certified]);
}

#[test]
fn a_list_stands_until_the_day_its_next_is_due_is_over() {
    let mut models = Models::new().and(Model::of_aaguid(AAGUID, &[root()]));
    assert_eq!((models.number(), models.next_update()), (None, None));
    assert!(models.stands_at(Timestamp::MAX));
    models.next_update = Some("2027-01-15".to_owned());
    assert_eq!(models.next_update(), Some("2027-01-15"));
    // The examples' moment is 08:00 on that day.
    for (seconds, stands) in [(0, true), (57_599, true), (57_600, false)] {
        let at = Timestamp::from_second(1_800_000_000 + seconds).unwrap();
        assert_eq!(models.stands_at(at), stands, "{seconds}");
    }
    models.next_update = Some("2027-01-14".to_owned());
    assert_eq!(roots(&models), Err(Kind::ModelsExpired));
    // One that may be overdue vouches, and still says that it is.
    let allowed = models.clone().overdue(Overdue::Allowed);
    assert_eq!(roots(&allowed), Ok(vec![root()]));
    assert!(!allowed.stands_at(now()));
    let refused = allowed.overdue(Overdue::Refused);
    assert_eq!(roots(&refused), Err(Kind::ModelsExpired));
}

#[test]
fn a_model_is_judged_by_its_latest_report_where_the_list_says_so() {
    use ModelStatus::{AttestationKeyCompromise, FidoCertified, Revoked, UpdateAvailable};

    let model = || Model::of_aaguid(AAGUID, &[root()]);
    let judged = |model: Model| {
        let history = Models::new().and(model);
        let latest = history.clone().judging(Judging::Latest);
        (roots(&history).is_ok(), roots(&latest).is_ok())
    };
    let breached = || dated(model(), AttestationKeyCompromise, Some("2026-03-01"));
    assert_eq!(judged(breached()), (false, false));
    // An update reported later clears nothing, and is the latest word.
    let updated = dated(breached(), UpdateAvailable, Some("2026-04-01"));
    assert_eq!(updated.latest_at(now()), [UpdateAvailable]);
    assert_eq!(judged(updated), (false, true));
    let back = dated(model(), Revoked, Some("2026-03-01"));
    let back = dated(back, FidoCertified, Some("2026-04-01"));
    assert_eq!(judged(back), (false, true));
    // Reports of one day are all the latest, one of no day always is, and
    // one of a day to come is not yet.
    let same = dated(breached(), UpdateAvailable, Some("2026-03-01"));
    assert_eq!(
        same.latest_at(now()),
        [UpdateAvailable, AttestationKeyCompromise]
    );
    assert_eq!(judged(same), (false, false));
    let undated = dated(model(), AttestationKeyCompromise, None);
    assert_eq!(undated.latest_at(now()), [AttestationKeyCompromise]);
    let undated = dated(undated, FidoCertified, Some("2026-04-01"));
    assert_eq!(judged(undated), (false, false));
    let coming = dated(breached(), UpdateAvailable, Some("2027-01-16"));
    assert_eq!(judged(coming), (false, false));
    assert_eq!(model().latest_at(now()), []);
}

#[test]
fn each_choice_and_hint_is_found_by_its_name() {
    assert_eq!(Overdue::ALL.map(Overdue::name), ["refused", "allowed"]);
    assert_eq!(Judging::ALL.map(Judging::name), ["history", "latest"]);
    assert_eq!(
        Attachment::ALL.map(Attachment::name),
        [
            "internal",
            "external",
            "wired",
            "wireless",
            "nfc",
            "bluetooth",
            "network",
            "ready",
            "wifi_direct"
        ]
    );
}

#[test]
fn a_list_is_kept_and_read_again() {
    let mut models = Models::new()
        .and(reported(
            Model::of_aaguid(AAGUID, &[root(), another()]),
            ModelStatus::UpdateAvailable,
        ))
        .and(Model::of_keys(&[[7; 20]], &[another()]))
        .refusing(&[ModelStatus::UpdateAvailable])
        .overdue(Overdue::Allowed)
        .judging(Judging::Latest);
    models.number = Some(312);
    models.next_update = Some("2027-01-15".to_owned());
    let json = models.to_json();
    assert_eq!(Models::from_json(json.as_bytes()), Ok(models.clone()));
    // Each root is written once.
    let written: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(written["roots"].as_array().unwrap().len(), 2);
    let shown = format!("{models:?}");
    assert!(shown.contains("models: 2"), "{shown}");
    assert!(shown.contains("312"), "{shown}");
    assert!(shown.contains("2027-01-15"), "{shown}");
    assert!(shown.contains("overdue: Allowed"), "{shown}");
    assert!(shown.contains("judging: Latest"), "{shown}");
    assert!(!shown.contains(UUID), "{shown}");
}

#[test]
fn a_list_is_read_within_its_bounds() {
    let json = Models::new().to_json();
    let refused = |json: &str| Models::from_json(json.as_bytes()).unwrap_err().reason();
    let padding = MOST_CONFIGURATION_BYTES.saturating_sub(json.len());
    let longest = format!("{json}{}", " ".repeat(padding));
    assert_eq!(Models::from_json(longest.as_bytes()), Ok(Models::new()));
    assert_eq!(refused(&format!("{longest} ")), Kind::Models);
    assert_eq!(refused("not json"), Kind::Models);
    let of = |count: usize| {
        let model = r#"{"aaguid":null,"attachments":[],"description":null,"keys":[],"reports":[],"roots":[]}"#;
        json.replace(
            r#""models":[]"#,
            &format!(r#""models":[{}]"#, vec![model; count].join(",")),
        )
    };
    let read = Models::from_json(of(MOST_MODELS).as_bytes()).unwrap();
    assert_eq!(read.models().len(), MOST_MODELS);
    assert_eq!(refused(&of(MOST_MODELS + 1)), Kind::Models);
}

#[test]
fn a_day_is_read_in_one_spelling() {
    assert_eq!(day("2027-01-15"), Some("2027-01-15".to_owned()));
    for other in [
        "2027-02-29",
        "20270115",
        "2027-1-15",
        "+002027-01-15",
        "-000001-01-15",
        "",
    ] {
        assert_eq!(day(other), None, "{other}");
    }
}
