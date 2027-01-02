//! Short signed tokens, and one-time codes.

use lunarlight_bridge::token;
use serde_json::json;
use zeroize::Zeroizing;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::secret::{Secret, SecretBorrow};
use crate::bindings::exports::nightworksio::lunarlight::time::Instant;
use crate::bindings::exports::nightworksio::lunarlight::token::{
    Claims, Coded, Coding, Drawn, Failure, Guest, Minted, Minting, Reading, Refusal, Totp,
};
use crate::crossing::{Answer, Request, answered, handle, quiet};
use crate::shapes::place;

refused!(Failure, Refusal);

/// The codes `coding` describes, and the code a call is asked about, under
/// the name the bridge has for it.
#[derive(serde::Serialize)]
struct About<'a> {
    #[serde(flatten)]
    coding: Coding<'a>,
    #[serde(with = "place")]
    code: SecretBorrow<'a>,
}

/// A TOTP secret, and the code presented for it.
#[derive(serde::Serialize)]
struct Presented<'a> {
    #[serde(flatten)]
    totp: Totp<'a>,
    #[serde(with = "place")]
    presented: SecretBorrow<'a>,
}

/// A token, to hash or to hold to a hash.
#[derive(serde::Serialize)]
struct Hashed<'a> {
    #[serde(rename = "token", with = "place")]
    lent: SecretBorrow<'a>,
}

impl Guest for Component {
    fn mint(minting: Minting<'_>, random: Vec<u8>) -> Result<Minted, Failure> {
        let request = Request::of(&minting)?;
        let random = Zeroizing::new(random);
        let minted = token::mint(&request.text(), &random, &request.secrets())?;
        let mut answer = Answer::holding(minted)?;
        Ok(Minted {
            token: answer.secret("token")?,
            hash: answer.field("hash")?,
            issued: answer.field("issued")?,
            expires: answer.field("expires")?,
        })
    }

    fn read_token(reading: Reading<'_>) -> Result<Claims, Failure> {
        let request = Request::of(&reading)?;
        let claims = token::read_token(&request.text(), &request.secrets())?;
        Ok(answered(&claims)?)
    }

    fn random(random: Vec<u8>) -> Result<Drawn, Failure> {
        quiet();
        let drawn = token::random(&Zeroizing::new(random))?;
        let mut answer = Answer::holding(drawn)?;
        Ok(Drawn {
            token: answer.secret("token")?,
            hash: answer.field("hash")?,
        })
    }

    fn hash(token: SecretBorrow<'_>) -> Result<String, Failure> {
        let request = Request::of(&Hashed { lent: token })?;
        Ok(answered(&token::hash(
            &request.text(),
            &request.secrets(),
        )?)?)
    }

    fn holds(token: SecretBorrow<'_>, written: String) -> Result<bool, Failure> {
        let request = Request::of(&Hashed { lent: token })?.with("written", written);
        Ok(answered(&token::hash(
            &request.text(),
            &request.secrets(),
        )?)?)
    }

    fn holds_hex(token: SecretBorrow<'_>, hex: String) -> Result<bool, Failure> {
        let request = Request::of(&Hashed { lent: token })?.with("hex", hex);
        Ok(answered(&token::hash(
            &request.text(),
            &request.secrets(),
        )?)?)
    }

    fn code_mint(coding: Coding<'_>, random: Vec<u8>) -> Result<Coded, Failure> {
        let request = Request::of(&coding)?;
        let random = Zeroizing::new(random);
        let coded = token::code_mint(&request.text(), &random, &request.secrets())?;
        let mut answer = Answer::holding(coded)?;
        Ok(Coded {
            code: answer.secret("code")?,
            kept: answer.field("kept")?,
        })
    }

    fn code_kept(coding: Coding<'_>, code: SecretBorrow<'_>) -> Result<String, Failure> {
        let request = Request::of(&About { coding, code })?;
        Ok(answered(&token::code_kept(
            &request.text(),
            &request.secrets(),
        )?)?)
    }

    fn code_holds(
        coding: Coding<'_>,
        kept: String,
        presented: SecretBorrow<'_>,
    ) -> Result<bool, Failure> {
        let code = presented;
        let mut request = Request::of(&About { coding, code })?.with("kept", kept);
        request.renamed("code", "presented");
        Ok(answered(&token::code_holds(
            &request.text(),
            &request.secrets(),
        )?)?)
    }

    fn totp_code(totp: Totp<'_>, step: u64) -> Result<Secret, Failure> {
        let request = Request::of(&totp)?.with("step", step);
        Ok(handle(token::totp_code(
            &request.text(),
            &request.secrets(),
        )?))
    }

    fn totp_check(
        totp: Totp<'_>,
        now: Instant,
        presented: SecretBorrow<'_>,
        after: Option<u64>,
    ) -> Result<Option<u64>, Failure> {
        let mut request = Request::of(&Presented { totp, presented })?.with("now", json!(now));
        if let Some(after) = after {
            request = request.with("after", after);
        }
        Ok(answered(&token::totp_check(
            &request.text(),
            &request.secrets(),
        )?)?)
    }
}
