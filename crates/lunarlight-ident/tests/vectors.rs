//! The shared vectors of `vectors/ident/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is its first directory, the identifier it reads, and
//! `input` holds `text`, what is read, but in `dialling/` and `date/`. Every answer of
//! an identifier names `written`, the identifier in its normal form; a sum
//! answers what it comes to.
//!
//! - `gtin/…`: `expect` is `{ "ok": { "written", "fourteen", "restricted"
//!   } }`: the digits at their own length, the 14 GS1 keeps them in, and
//!   `region`, `company` or `null`.
//! - `iban/…`: `{ "ok": { "written", "printed", "country", "bban" } }`:
//!   the electronic form, the print form in groups of four, the country's
//!   code and the account after the check digits.
//! - `vat/…`: `input` may hold `country`, an ISO 3166-1 code as an address
//!   writes it (`GR` for Greece), in ASCII letters of either case, and
//!   then the text is read as a number of that country, with its prefix or
//!   without; a code that names no country with VAT numbers is refused as
//!   `country`. `expect` is `{ "ok":
//!   { "written", "country", "iso", "number" } }`: the whole number, its
//!   country's prefix (`EL`), its ISO code (`GR`), and the number after
//!   the prefix.
//! - `kvk/…`: `{ "ok": { "written" } }`.
//! - `postcode/…`: `{ "ok": { "written", "digits", "letters" } }`.
//! - `phone/…`: `input` may hold `plan`, how numbers are dialled where the
//!   text was written, read as it is, and `from`, a second plan the number
//!   is then dialled from; each is `{ "code" }` with `trunk` and `exit`
//!   where they are not `0` and `00`. `expect` is `{ "ok": { "written",
//!   "digits" } }`, and `dialled` beside them where `from` is given: the
//!   international form, its digits without `+`, and the digits dialled
//!   for it in `from`'s country.
//! - `dialling/…`: `input` is a plan as `phone/` writes one, and `expect`
//!   is `{ "ok": { "code", "trunk", "exit" } }`, the plan as it is held,
//!   or `{ "ok": null }` for one that is none: a code outside 1 to 999, or
//!   a prefix that is not digits, longer than four, or an empty exit.
//!
//! - `eleven/…`: `{ "ok": true }` where the text is nine digits that pass
//!   the 11-test, and `false` where not.
//! - `mod97/…`: `{ "ok": 1 }`, what is left of the text modulo 97 by MOD
//!   97-10, or `{ "ok": null }` where a character is neither a digit nor a
//!   capital.
//! - `date/…`: `input` is `{ "year", "month", "day" }`, and `expect` is
//!   `{ "ok": true }` where that is a day of the Gregorian calendar, and
//!   `false` where not.
//!
//! An error is its kind: `too_long`, `character`, `empty`, `country`,
//! `length`, `form`, `unissued`, `check` or `national`.

#[cfg(test)]
mod runner {
    use lunarlight_ident::{
        Country, Dialling, Gtin, Iban, Kvk, Phone, Postcode, Restricted, Vat, eleven_test,
        mod_97_10, real_date,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: Option<String>,
        country: Option<String>,
        plan: Option<Plan>,
        from: Option<Plan>,
        code: Option<u16>,
        trunk: Option<String>,
        exit: Option<String>,
        year: Option<u32>,
        month: Option<u32>,
        day: Option<u32>,
    }

    /// How a vector says numbers are dialled.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Plan {
        code: u16,
        trunk: Option<String>,
        exit: Option<String>,
    }

    impl Plan {
        /// The plan, or nothing where it is none.
        fn dialling(&self) -> Option<Dialling> {
            let mut plan = Dialling::new(self.code)?;
            if let Some(trunk) = &self.trunk {
                plan = plan.trunk(trunk)?;
            }
            if let Some(exit) = &self.exit {
                plan = plan.exit(exit)?;
            }
            Some(plan)
        }
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        let kind = case.split('/').next().unwrap_or_default();
        if kind == "dialling" {
            return dialling(input);
        }
        if kind == "date" {
            let given = (input.year, input.month, input.day);
            let (Some(year), Some(month), Some(day)) = given else {
                panic!("{case} names its year, month and day");
            };
            return json!({ "ok": real_date(year, month, day) });
        }
        let text = input.text.as_deref().expect("the vector names its text");
        let read = match kind {
            "eleven" => return json!({ "ok": eleven_test(text.as_bytes()) }),
            "mod97" => return json!({ "ok": mod_97_10(text.as_bytes()) }),
            "gtin" => Gtin::read(text).map(|gtin| {
                json!({
                    "written": gtin.as_str(),
                    "fourteen": gtin.fourteen(),
                    "restricted": gtin.restricted().map(Restricted::name),
                })
            }),
            "iban" => Iban::read(text).map(|iban| {
                json!({
                    "written": iban.as_str(),
                    "printed": iban.printed(),
                    "country": iban.country(),
                    "bban": iban.bban(),
                })
            }),
            "vat" => return vat(text, input.country.as_deref()),
            "kvk" => Kvk::read(text).map(|kvk| json!({ "written": kvk.as_str() })),
            "postcode" => Postcode::read(text).map(|postcode| {
                json!({
                    "written": postcode.as_str(),
                    "digits": postcode.digits(),
                    "letters": postcode.letters(),
                })
            }),
            "phone" => return phone(text, input),
            _ => panic!("{case} is no kind of case this runner knows"),
        };
        match read {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The VAT number `text` writes, of the country of `iso` where the
    /// vector names one.
    fn vat(text: &str, iso: Option<&str>) -> Json {
        let read = match iso {
            None => Vat::read(text),
            Some(iso) => match Country::of_iso(iso) {
                Some(country) => Vat::read_in(country, text),
                None => return json!({ "error": "country" }),
            },
        };
        match read {
            Ok(vat) => json!({ "ok": {
                "written": vat.as_str(),
                "country": vat.country().prefix(),
                "iso": vat.country().iso(),
                "number": vat.number(),
            } }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The phone number `text` writes, as the vector's plan reads it.
    fn phone(text: &str, input: &Input) -> Json {
        let plan = |plan: &Plan| plan.dialling().expect("the vector's plan is one");
        let read = match &input.plan {
            None => Phone::read(text),
            Some(given) => Phone::read_in(text, &plan(given)),
        };
        match read {
            Ok(phone) => {
                let mut answer = json!({ "written": phone.as_str(), "digits": phone.digits() });
                if let Some(from) = &input.from {
                    answer["dialled"] = json!(phone.dialled_from(&plan(from)));
                }
                json!({ "ok": answer })
            }
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The plan the vector names, as it is held, or `null`.
    fn dialling(input: &Input) -> Json {
        let plan = Plan {
            code: input.code.expect("the vector names its code"),
            trunk: input.trunk.clone(),
            exit: input.exit.clone(),
        };
        let held = plan.dialling().map(|plan| {
            json!({
                "code": plan.code(),
                "trunk": plan.trunk_prefix(),
                "exit": plan.exit_prefix(),
            })
        });
        json!({ "ok": held })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/ident"),
            "ident",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(answered >= 472, "{answered}");
    }
}
