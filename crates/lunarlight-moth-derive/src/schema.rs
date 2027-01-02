//! `Typed`, written from a struct: its name, and the JSON Schema its
//! fields say, each member by the type and the rules of its field.

use lunarlight_json::New;
use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use syn::ext::IdentExt;
use syn::{Error, Field, Type};

use crate::input::{Faults, Shape, bare, inner};
use crate::mirror::{Container, Field as Serde};
use crate::words::{Derive, Words};

/// The derive of `lunarlight-typed`'s `Typed`.
pub(crate) const TYPED: Derive = Derive {
    name: "Typed",
    attribute: "schema",
    words: &[
        "name",
        "optional",
        "min_length",
        "max_length",
        "minimum",
        "maximum",
        "format",
    ],
    example: "min_length = 1, max_length = 80",
    housed: true,
};

/// The words that hold a member's value to a rule, each a keyword of its
/// schema. The others say what the member is called and whether it may
/// be left out.
const RULES: [&str; 5] = ["min_length", "max_length", "minimum", "maximum", "format"];

/// Every format a schema asserts, as `lunarlight-schema`'s `FORMATS`
/// names them: a test holds the two lists to each other. A format of any
/// other name would be a word that checks nothing, so it is refused.
pub(crate) const FORMATS: [&str; 19] = [
    "date-time",
    "date",
    "time",
    "duration",
    "email",
    "idn-email",
    "hostname",
    "idn-hostname",
    "ipv4",
    "ipv6",
    "uri",
    "uri-reference",
    "iri",
    "iri-reference",
    "uuid",
    "uri-template",
    "json-pointer",
    "relative-json-pointer",
    "regex",
];

/// A whole number of Rust's, as a schema says it.
struct Whole {
    /// The type's name.
    rust: &'static str,
    /// The type, as a message says it.
    what: &'static str,
    /// The `format` that names its width, as a client's generator reads
    /// it. An `i64` is what a whole number with no `format` is read as.
    format: Option<&'static str>,
    /// The least value it holds.
    low: i128,
    /// The most it holds.
    high: i128,
    /// Whether its schema says `low` as its `minimum` where the field
    /// gives none.
    lowest: bool,
    /// Whether its schema says `high` as its `maximum` where the field
    /// gives none.
    highest: bool,
}

/// The least an `i64` holds.
const I64_LOW: i128 = -9_223_372_036_854_775_808;

/// The most an `i64` holds.
const MOST_I64: i128 = 9_223_372_036_854_775_807;

/// The most a `u64` holds.
const MOST_U64: i128 = 18_446_744_073_709_551_615;

/// The whole numbers a member is. A schema says the bounds of each but
/// those of 64 bits, whose far ends are past what every reader of JSON
/// holds exactly: of those, only the `0` an unsigned one starts at.
static WHOLES: [Whole; 10] = [
    Whole {
        rust: "i8",
        what: "an `i8`",
        format: Some("int8"),
        low: -128,
        high: 127,
        lowest: true,
        highest: true,
    },
    Whole {
        rust: "i16",
        what: "an `i16`",
        format: Some("int16"),
        low: -32_768,
        high: 32_767,
        lowest: true,
        highest: true,
    },
    Whole {
        rust: "i32",
        what: "an `i32`",
        format: Some("int32"),
        low: -2_147_483_648,
        high: 2_147_483_647,
        lowest: true,
        highest: true,
    },
    Whole {
        rust: "i64",
        what: "an `i64`",
        format: None,
        low: I64_LOW,
        high: MOST_I64,
        lowest: false,
        highest: false,
    },
    Whole {
        rust: "isize",
        what: "an `isize`",
        format: Some("int"),
        low: I64_LOW,
        high: MOST_I64,
        lowest: false,
        highest: false,
    },
    Whole {
        rust: "u8",
        what: "a `u8`",
        format: Some("uint8"),
        low: 0,
        high: 255,
        lowest: true,
        highest: true,
    },
    Whole {
        rust: "u16",
        what: "a `u16`",
        format: Some("uint16"),
        low: 0,
        high: 65_535,
        lowest: true,
        highest: true,
    },
    Whole {
        rust: "u32",
        what: "a `u32`",
        format: Some("uint32"),
        low: 0,
        high: 4_294_967_295,
        lowest: true,
        highest: true,
    },
    Whole {
        rust: "u64",
        what: "a `u64`",
        format: Some("uint64"),
        low: 0,
        high: MOST_U64,
        lowest: true,
        highest: false,
    },
    Whole {
        rust: "usize",
        what: "a `usize`",
        format: Some("uint"),
        low: 0,
        high: MOST_U64,
        lowest: true,
        highest: false,
    },
];

/// The types of Rust's own that no schema here says: a whole number past
/// 64 bits, and a character or a text that is no `String`.
const UNSAID: [&str; 4] = ["i128", "u128", "char", "str"];

/// Where a member's schema refers to a type of the contract: a raw NUL,
/// which every text [`New`] writes escapes, so that it stands nowhere
/// else. The derive cuts the schema there and puts the JSON string of the
/// type's place in its stead, written from the type's own `NAME` while the
/// application is compiled, so that the reference says the name the type
/// is held by however the field writes the type.
const PLACE: &str = "\0";

/// The fault of a field whose type the derive does not read.
fn unread(ty: &Type) -> Error {
    Error::new_spanned(
        ty,
        "`Typed` is derived over fields that are a `String`, a `bool`, a number of at most 64 bits, a type that is `Typed`, or a `Vec` or an `Option` of one: write `impl Typed` by hand for any other",
    )
}

/// The last name of the path `ty` is written as, where it is a path that
/// is given no type: the `String` of `std::string::String`.
fn plain(ty: &Type) -> Option<&Ident> {
    let Type::Path(path) = bare(ty) else {
        return None;
    };
    let last = path.path.segments.last()?;
    last.arguments.is_none().then_some(&last.ident)
}

/// What a member's value is, read from its field's type as it is written.
enum Kind {
    /// A `String`.
    Text,
    /// A `bool`.
    Flag,
    /// One of [`WHOLES`].
    Whole(&'static Whole),
    /// An `f32` or an `f64`.
    Number,
    /// A `Vec` of these.
    List(Box<Kind>),
    /// Another type of the contract, referred to by its `Typed::NAME`.
    Named,
}

impl Kind {
    /// The kind of `ty`, each type of the contract it names added to
    /// `uses`.
    fn of<'t>(ty: &'t Type, uses: &mut Vec<&'t Type>) -> syn::Result<Self> {
        if let Some(item) = inner(ty, "Vec") {
            return Ok(Self::List(Box::new(Self::of(item, uses)?)));
        }
        let name = plain(ty).ok_or_else(|| unread(ty))?.unraw().to_string();
        if let Some(whole) = WHOLES.iter().find(|whole| whole.rust == name) {
            return Ok(Self::Whole(whole));
        }
        let known = match name.as_str() {
            "String" => Some(Self::Text),
            "bool" => Some(Self::Flag),
            "f32" | "f64" => Some(Self::Number),
            _ => None,
        };
        if let Some(known) = known {
            return Ok(known);
        }
        if UNSAID.contains(&name.as_str()) {
            return Err(unread(ty));
        }
        uses.push(ty);
        Ok(Self::Named)
    }

    /// What it is, as a message says it.
    const fn what(&self) -> &'static str {
        match self {
            Self::Text => "a `String`",
            Self::Flag => "a `bool`",
            Self::Whole(whole) => whole.what,
            Self::Number => "a number",
            Self::List(_) => "a list",
            Self::Named => "a type of its own",
        }
    }

    /// The rules a member of this kind may be held to.
    const fn rules(&self) -> &'static [&'static str] {
        match self {
            Self::Text => &["min_length", "max_length", "format"],
            Self::Whole(_) | Self::Number => &["minimum", "maximum"],
            Self::Flag | Self::List(_) | Self::Named => &[],
        }
    }

    /// The words that bound it, the lower first: a text's length, or a
    /// number's value.
    const fn bounds(&self) -> (&'static str, &'static str) {
        match self {
            Self::Text => ("min_length", "max_length"),
            _ => ("minimum", "maximum"),
        }
    }

    /// The least a bound of it may be, and the most where there is one: a
    /// length is no less than 0, and a whole number's bound is a value
    /// its type holds. Nothing bounds the bound of a fraction.
    const fn holds(&self) -> Option<(i128, Option<i128>)> {
        match self {
            Self::Text => Some((0, None)),
            Self::Whole(whole) => Some((whole.low, Some(whole.high))),
            _ => None,
        }
    }

    /// What its type says of itself, with no word of a field's: the
    /// width of a whole number, and the bounds its schema says.
    fn own(&self) -> Rules {
        match self {
            Self::Whole(whole) => Rules {
                least: whole.lowest.then_some(whole.low),
                most: whole.highest.then_some(whole.high),
                format: whole.format.map(str::to_owned),
            },
            _ => Rules::default(),
        }
    }

    /// Its schema, held to `rules`.
    fn schema(&self, rules: &Rules) -> String {
        let (low, high) = match self {
            Self::Text => ("minLength", "maxLength"),
            _ => ("minimum", "maximum"),
        };
        let item = match self {
            Self::List(item) => Some(item.schema(&item.own())),
            _ => None,
        };
        let place = matches!(self, Self::Named).then_some(PLACE);
        let said = match self {
            Self::Text => Some("string"),
            Self::Flag => Some("boolean"),
            Self::Whole(_) => Some("integer"),
            Self::Number => Some("number"),
            Self::List(_) => Some("array"),
            Self::Named => None,
        };
        let members = [
            ("$ref", place.map(New::Raw)),
            ("type", said.map(New::String)),
            ("format", rules.format.as_deref().map(New::String)),
            (low, rules.least.map(New::from)),
            (high, rules.most.map(New::from)),
            ("items", item.as_deref().map(New::Raw)),
        ];
        let written = members
            .into_iter()
            .filter_map(|(keyword, value)| Some((keyword, value?)));
        New::Object(written.collect()).compact()
    }
}

/// What a member's value is held to: the bounds of its length or of its
/// value, and its format.
#[derive(Default)]
struct Rules {
    least: Option<i128>,
    most: Option<i128>,
    format: Option<String>,
}

impl Rules {
    /// The rules `words` hold `field` of `kind` to, with those its type
    /// says of itself where the field gives none.
    fn read(kind: &Kind, words: &Words, field: &Ident) -> syn::Result<Self> {
        let off = words
            .keys()
            .filter(|key| RULES.iter().any(|rule| *key == rule))
            .find(|key| !kind.rules().iter().any(|rule| *key == rule));
        if let Some(key) = off {
            return Err(Error::new(
                key.span(),
                format!(
                    "`{key}` is no rule of {}, which `{field}` is: leave it out, or write `impl Typed` by hand",
                    kind.what()
                ),
            ));
        }
        let (low, high) = kind.bounds();
        let (least, most) = (words.whole(low)?, words.whole(high)?);
        if let Some((lowest, highest)) = kind.holds() {
            let written = [(low, least), (high, most)];
            let written = written
                .into_iter()
                .filter_map(|(word, bound)| Some((word, bound?)));
            for (word, (bound, at)) in written {
                if bound < lowest || highest.is_some_and(|highest| bound > highest) {
                    let top = highest
                        .map_or_else(String::new, |highest| format!(" and {highest} at most"));
                    return Err(Error::new(
                        at,
                        format!(
                            "`{word}` of {} is {lowest} at least{top}, and this is {bound}: write one within that",
                            kind.what()
                        ),
                    ));
                }
            }
        }
        if let (Some((least, _)), Some((most, at))) = (least, most)
            && least > most
        {
            return Err(Error::new(
                at,
                format!(
                    "`{high}` is below `{low}`, so no value meets both: write `{high}` as {least} or more"
                ),
            ));
        }
        let format = match words.text("format")? {
            Some(text) if !FORMATS.contains(&text.value().as_str()) => {
                return Err(Error::new(
                    text.span(),
                    format!(
                        "`{}` is no format a schema asserts: write one of `{}`",
                        text.value(),
                        FORMATS.join("`, `")
                    ),
                ));
            }
            text => text.map(syn::LitStr::value),
        };
        let own = kind.own();
        Ok(Self {
            least: least.map(|(least, _)| least).or(own.least),
            most: most.map(|(most, _)| most).or(own.most),
            format: format.or(own.format),
        })
    }
}

/// One member of the schema: a field as the contract names it.
struct Member {
    /// Its name in the body.
    name: String,
    /// Where the name is written: at `name`'s text, or at the field.
    at: Span,
    /// Whether a body without it is off.
    required: bool,
    /// Its schema.
    schema: String,
}

impl Member {
    /// The member `field` is, `ident` its name, inside a struct of which
    /// serde says `container`, each type of the contract it names added to
    /// `uses`: none, where serde skips the field.
    fn read<'f>(
        ident: &Ident,
        field: &'f Field,
        container: &Container,
        uses: &mut Vec<&'f Type>,
    ) -> syn::Result<Option<Self>> {
        let words = Words::read(&field.attrs, &TYPED)?;
        let serde = Serde::read(&field.attrs)?;
        if serde.skipped.is_some() {
            return match words.keys().next() {
                Some(key) => Err(Error::new(
                    key.span(),
                    format!("serde skips `{ident}`, so it is no member: leave `#[schema(…)]` out"),
                )),
                None => Ok(None),
            };
        }
        let wrapped = inner(&field.ty, "Option");
        let optional = words.flag("optional")?;
        if let (Some(_), Some(at)) = (wrapped, optional) {
            return Err(Error::new(
                at,
                format!(
                    "`{ident}` is an `Option`, which may be left out already: leave `optional` out"
                ),
            ));
        }
        let kind = Kind::of(wrapped.unwrap_or(&field.ty), uses)?;
        let rules = Rules::read(&kind, &words, ident)?;
        let read = serde.name(ident, container)?;
        let (name, at) = words.name(ident, "member")?;
        if words.text("name")?.is_some() && name != read {
            return Err(Error::new(
                at,
                format!(
                    "`name` says \"{name}\" and serde reads `{ident}` as \"{read}\": leave `name` out, as the derive takes serde's"
                ),
            ));
        }
        let defaulted = serde.default || container.default || serde.left_out;
        Ok(Some(Self {
            name: read,
            at,
            required: wrapped.is_none() && optional.is_none() && !defaulted,
            schema: kind.schema(&rules),
        }))
    }
}

/// The `impl` of `Typed` for the struct `input` declares.
///
/// # Errors
///
/// As [`Shape::read`] and [`Words::read`] say, a field of a type the
/// derive does not read, a rule its type takes none of, a bound its type
/// does not hold or a lower one above the higher, a format no schema
/// asserts, `optional` on an `Option`, and two fields of one member's
/// name; a `#[serde(…)]` the derive does not mirror, a field serde writes
/// by one name and reads by another, a `name` that is not serde's, and
/// `#[schema(…)]` on a field serde skips.
pub(crate) fn derive(input: TokenStream) -> syn::Result<TokenStream> {
    let shape = Shape::read(input, &TYPED)?;
    let container = Container::read(&shape.attrs)?;
    let mut faults = Faults::default();
    let mut members: Vec<Member> = Vec::new();
    let mut uses: Vec<&Type> = Vec::new();
    for (ident, field) in &shape.fields {
        let read = Member::read(ident, field, &container, &mut uses).and_then(|member| {
            let Some(member) = member else {
                return Ok(None);
            };
            if members.iter().any(|before| before.name == member.name) {
                return Err(Error::new(
                    member.at,
                    format!(
                        "the member `{}` is written by a field above: give one of the two another `name`",
                        member.name
                    ),
                ));
            }
            Ok(Some(member))
        });
        match read {
            Ok(member) => members.extend(member),
            Err(fault) => faults.keep(fault),
        }
    }
    faults.done()?;
    let properties = members
        .iter()
        .map(|member| (member.name.as_str(), New::Raw(&member.schema)));
    let required: Vec<&str> = members
        .iter()
        .filter(|member| member.required)
        .map(|member| member.name.as_str())
        .collect();
    let document = [
        ("type", Some(New::String("object"))),
        ("properties", Some(New::Object(properties.collect()))),
        (
            "required",
            (!required.is_empty()).then(|| New::strings(&required)),
        ),
    ];
    let given = document
        .into_iter()
        .filter_map(|(keyword, value)| Some((keyword, value?)));
    let schema = New::Object(given.collect()).compact();
    let ident = &shape.ident;
    let name = ident.unraw().to_string();
    // The trait is `lunarlight-typed`'s, under the name it is published by,
    // unless the struct says another path to it.
    let home = shape.home.as_ref();
    let home = home.map_or_else(|| quote!(::lunarlight_typed), |home| quote!(#home));
    let schema = written(&schema, &uses, ident, &home);
    let adds = (!uses.is_empty()).then(|| {
        quote! {
            fn uses(types: &mut #home::Types) {
                #(types.add::<#uses>();)*
            }
        }
    });
    Ok(quote! {
        #[automatically_derived]
        impl #home::Typed for #ident {
            const NAME: &'static str = #name;
            const SCHEMA: &'static str = #schema;
            #adds
        }
    })
}

/// The constant `schema` is, each [`PLACE`] in it the place of the type of
/// `uses` at that place in turn, written from its `Typed::NAME` while the
/// application is compiled: by an alias, or a type whose `NAME` is
/// written by hand, the place is the one the type is held at.
///
/// A struct that names no type is its text. A field of `Self` refers to
/// the struct `ident`, as `Self` is not named in a constant of its own.
fn written(schema: &str, uses: &[&Type], ident: &Ident, home: &TokenStream) -> TokenStream {
    if uses.is_empty() {
        return quote!(#schema);
    }
    let mut pieces = schema.split(PLACE);
    let mut joined = Vec::new();
    for (ty, piece) in uses.iter().zip(pieces.by_ref()) {
        let ty = if plain(ty).is_some_and(|name| name == "Self") {
            quote!(#ident)
        } else {
            quote!(#ty)
        };
        joined.push(quote!(#piece));
        joined.push(quote!(<#ty as #home::Typed>::NAME));
    }
    joined.extend(pieces.map(|piece| quote!(#piece)));
    quote! {{
        const PIECES: &[&str] = &[#(#joined),*];
        const BYTES: &[u8] = &#home::Types::join::<{ #home::Types::measure(PIECES) }>(PIECES);
        #home::Types::text(BYTES)
    }}
}

#[cfg(test)]
mod tests;
