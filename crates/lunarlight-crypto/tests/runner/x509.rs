//! What `x509/read/`, `x509/chain/` and `x5c/` answer, as the head of the
//! runner writes each.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_crypto::Algorithm;
use lunarlight_crypto::jws::{Compact, JwsError};
use lunarlight_crypto::x509::{Certificate, ChainError, Check, Name, Reading, X509Error};
use lunarlight_crypto_rustcrypto::RustCrypto;
use serde_json::{Value, json};

use super::{algorithm, bytes, hex, text};

/// The attributes of `name` as `x509/read/` writes them.
fn attributes(name: &Name) -> Value {
    name.attributes()
        .iter()
        .map(|attribute| json!([attribute.oid(), attribute.text()]))
        .collect()
}

/// What `x509/read/` answers.
pub(super) fn read(input: &Value) -> Result<Value, &'static str> {
    let der = bytes(&input["der"]);
    let reading = match input.get("reading") {
        None => Reading::Lenient,
        Some(named) if named == "strict" => Reading::Strict,
        Some(named) => panic!("a reading of {named}"),
    };
    let read = Certificate::read_as(&der, reading).map_err(X509Error::kind)?;
    assert_eq!(read.der(), der.as_slice());
    // A lenient reading is what `read` reads.
    if reading == Reading::Lenient {
        assert_eq!(Certificate::read(&der).as_ref(), Ok(&read));
    }
    let sign = if read.negative_serial() { "-" } else { "" };
    let extensions: Vec<Value> = read
        .extensions()
        .iter()
        .map(|extension| {
            json!([
                extension.oid(),
                extension.critical(),
                hex(extension.value())
            ])
        })
        .collect();
    // Each extension is found by its type.
    for extension in read.extensions() {
        assert_eq!(read.extension(extension.oid()), Some(extension));
    }
    let constraints = read.basic_constraints().map(|constraints| {
        json!({
            "authority": constraints.authority(),
            "longest_path": constraints.longest_path(),
        })
    });
    Ok(json!({
        "version": read.version(),
        "serial": format!("{sign}{}", hex(read.serial())),
        "issuer": attributes(read.issuer()),
        "subject": attributes(read.subject()),
        "not_before": read.not_before(),
        "not_after": read.not_after(),
        "key": STANDARD.encode(read.key().to_spki()),
        "extensions": extensions,
        "basic_constraints": constraints,
        "may_sign_certificates": read.may_sign_certificates(),
        "purposes": read.purposes(),
    }))
}

/// The certificates `list` holds, each in base64.
fn certificates(list: &Value) -> Vec<Certificate> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|written| Certificate::read(&bytes(written)).unwrap())
        .collect()
}

fn moment(input: &Value) -> jiff::Timestamp {
    jiff::Timestamp::from_second(input["now"].as_i64().unwrap()).unwrap()
}

/// What `x509/chain/` answers.
pub(super) fn chain(input: &Value) -> Result<Value, &'static str> {
    let (chain, roots) = (certificates(&input["chain"]), certificates(&input["roots"]));
    let accepted: Option<Vec<Algorithm>> = input
        .get("accepted")
        .map(|named| named.as_array().unwrap().iter().map(algorithm).collect());
    let mut check = Check::new(&roots, moment(input));
    if let Some(accepted) = &accepted {
        check = check.accepting(accepted);
    }
    if input.get("keys_dates") == Some(&Value::Bool(false)) {
        check = check.ignoring_the_keys_dates();
    }
    let verifier = RustCrypto::verifying();
    match lunarlight_testkit::poll_once(check.verify(&verifier, &chain)) {
        std::task::Poll::Ready(answer) => {
            answer.map(|()| Value::Bool(true)).map_err(ChainError::kind)
        }
        std::task::Poll::Pending => panic!("the implementation answers at once"),
    }
}

/// What `x5c/` answers.
pub(super) fn x5c(input: &Value) -> Result<Value, &'static str> {
    let token = Compact::read(text(&input["token"])).map_err(JwsError::kind)?;
    let roots = certificates(&input["roots"]);
    let check = Check::new(&roots, moment(input));
    let verifier = RustCrypto::verifying();
    let checked = token.verify_chained(&verifier, algorithm(&input["algorithm"]), &check);
    match lunarlight_testkit::poll_once(checked) {
        std::task::Poll::Ready(answer) => answer
            .map(|own| json!(STANDARD.encode(own.der())))
            .map_err(JwsError::kind),
        std::task::Poll::Pending => panic!("the implementation answers at once"),
    }
}
