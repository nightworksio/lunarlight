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

/// `model`, reported as `status`.
fn reported(mut model: Model, status: ModelStatus) -> Model {
    model.statuses.push(status);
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
    assert_eq!(model.statuses(), []);
    assert_eq!(model.description(), None);
    let shown = format!("{:?}", reported(model, ModelStatus::Revoked));
    assert!(shown.contains(UUID), "{shown}");
    assert!(shown.contains("roots: 2"), "{shown}");
    assert!(shown.contains("Revoked"), "{shown}");
    let model = Model::of_keys(&[[7; 20]], &[]);
    assert_eq!((model.aaguid(), model.keys()), (None, &[[7; 20]][..]));
    let described = Model {
        description: Some("A key".to_owned()),
        ..model
    };
    assert_eq!(described.description(), Some("A key"));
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
    assert!(models.refuses(&revoked));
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
fn a_list_is_cut_to_the_models_a_relying_party_takes() {
    let certified = reported(
        Model::of_aaguid(AAGUID, &[root()]),
        ModelStatus::FidoCertifiedL2,
    );
    let models = Models::new()
        .and(certified.clone())
        .and(Model::of_keys(&[[7; 20]], &[another()]))
        .only(|model| model.statuses().contains(&ModelStatus::FidoCertifiedL2));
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
}

#[test]
fn a_list_is_kept_and_read_again() {
    let mut models = Models::new()
        .and(reported(
            Model::of_aaguid(AAGUID, &[root(), another()]),
            ModelStatus::UpdateAvailable,
        ))
        .and(Model::of_keys(&[[7; 20]], &[another()]))
        .refusing(&[ModelStatus::UpdateAvailable]);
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
        let model = r#"{"aaguid":null,"description":null,"keys":[],"roots":[],"statuses":[]}"#;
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
