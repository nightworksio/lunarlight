//! The `structured/dictionary/` cases: a field read as an RFC 9651
//! dictionary, each member written as the head of `vectors.rs` describes
//! it.

use lunarlight_http::structured::{
    Bare, Item, Member, Parameters, StructuredError, parse_dictionary,
};
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// The answer to a vector below `structured/dictionary/`.
pub(crate) fn dictionary(input: &Input) -> Json {
    let field = input.field.as_deref().expect("the vector names a field");
    match parse_dictionary(field) {
        Ok(members) => {
            let members = members
                .iter()
                .map(|(key, member)| json!([key, member_of(member)]));
            json!({ "ok": { "members": members.collect::<Vec<_>>() } })
        }
        Err(refused) => {
            let StructuredError::Malformed { at } = refused else {
                panic!("a dictionary is refused as malformed alone")
            };
            json!({ "ok": { "malformed": at } })
        }
    }
}

fn member_of(member: &Member) -> Json {
    match member {
        Member::Item(item) => item_of(item),
        Member::InnerList(list) => json!({
            "inner": list.items.iter().map(item_of).collect::<Vec<_>>(),
            "parameters": parameters_of(&list.parameters),
        }),
    }
}

fn item_of(item: &Item) -> Json {
    json!({ "item": bare_of(&item.bare), "parameters": parameters_of(&item.parameters) })
}

fn parameters_of(parameters: &Parameters) -> Json {
    let each = parameters
        .iter()
        .map(|(key, bare)| json!([key, bare_of(bare)]));
    Json::Array(each.collect())
}

fn bare_of(bare: &Bare) -> Json {
    match bare {
        Bare::Integer(number) => json!({ "integer": number }),
        Bare::Decimal(decimal) => json!({ "decimal": decimal.thousandths() }),
        Bare::String(text) => json!({ "string": text }),
        Bare::Token(token) => json!({ "token": token }),
        Bare::Bytes(bytes) => json!({ "bytes": bytes }),
        Bare::Boolean(flag) => json!({ "boolean": flag }),
        Bare::Date(seconds) => json!({ "date": seconds }),
        Bare::DisplayString(text) => json!({ "display": text }),
    }
}
