//! `Typed` derived and written by hand for the same struct say the same
//! schema, and an application holds a body to either alike.

#[cfg(test)]
mod typed {
    use std::task::Poll;

    use lunarlight_moth::App;
    use lunarlight_moth_contract::{Contract, Described, Operation, Typed, Types, Valid};

    /// The types as an application writes them by hand.
    mod by_hand {
        use lunarlight_moth_contract::{Typed, Types};
        use serde::Deserialize;

        #[derive(Deserialize)]
        pub struct Owner {
            pub name: String,
            #[serde(default)]
            pub email: Option<String>,
        }

        impl Typed for Owner {
            const NAME: &str = "Owner";
            const SCHEMA: &str = concat!(
                r#"{"type":"object","properties":{"#,
                r#""name":{"type":"string","minLength":1},"#,
                r#""email":{"type":"string","format":"email"}"#,
                r#"},"required":["name"]}"#,
            );
        }

        #[derive(Deserialize)]
        pub struct NewNote {
            pub text: String,
            pub stars: u8,
            #[serde(default)]
            pub tags: Vec<String>,
            #[serde(default, rename = "pinnedBy")]
            pub pinned: Option<Owner>,
            #[serde(default)]
            pub weight: f64,
            pub owner: Owner,
        }

        impl Typed for NewNote {
            const NAME: &str = "NewNote";
            const SCHEMA: &str = concat!(
                r#"{"type":"object","properties":{"#,
                r#""text":{"type":"string","minLength":1,"maxLength":8},"#,
                r#""stars":{"type":"integer","format":"uint8","minimum":1,"maximum":5},"#,
                r#""tags":{"type":"array","items":{"type":"string"}},"#,
                r##""pinnedBy":{"$ref":"#/$defs/Owner"},"##,
                r#""weight":{"type":"number","minimum":0,"maximum":1},"#,
                r##""owner":{"$ref":"#/$defs/Owner"}"##,
                r#"},"required":["text","stars","owner"]}"#,
            );

            fn uses(types: &mut Types) {
                types.add::<Owner>();
            }
        }

        /// A member of a format of each family, each of which may be
        /// left out.
        #[derive(Deserialize)]
        pub struct Formed {
            #[serde(default)]
            pub when: Option<String>,
            #[serde(default)]
            pub mail: Option<String>,
            #[serde(default)]
            pub host: Option<String>,
            #[serde(default)]
            pub address: Option<String>,
            #[serde(default)]
            pub link: Option<String>,
            #[serde(default)]
            pub id: Option<String>,
            #[serde(default)]
            pub place: Option<String>,
            #[serde(default)]
            pub pattern: Option<String>,
        }

        impl Typed for Formed {
            const NAME: &str = "Formed";
            const SCHEMA: &str = concat!(
                r#"{"type":"object","properties":{"#,
                r#""when":{"type":"string","format":"date-time"},"#,
                r#""mail":{"type":"string","format":"email"},"#,
                r#""host":{"type":"string","format":"hostname"},"#,
                r#""address":{"type":"string","format":"ipv4"},"#,
                r#""link":{"type":"string","format":"uri"},"#,
                r#""id":{"type":"string","format":"uuid"},"#,
                r#""place":{"type":"string","format":"json-pointer"},"#,
                r#""pattern":{"type":"string","format":"regex"}"#,
                r#"}}"#,
            );
        }
    }

    /// The same types, their schemas derived.
    mod derived {
        use lunarlight_moth_derive::Typed;
        use serde::Deserialize;

        #[derive(Deserialize, Typed)]
        pub struct Owner {
            #[schema(min_length = 1)]
            pub name: String,
            #[serde(default)]
            #[schema(format = "email")]
            pub email: Option<String>,
        }

        #[derive(Deserialize, Typed)]
        pub struct NewNote {
            #[schema(min_length = 1, max_length = 8)]
            pub text: String,
            #[schema(minimum = 1, maximum = 5)]
            pub stars: u8,
            #[serde(default)]
            #[schema(optional)]
            pub tags: Vec<String>,
            #[serde(default, rename = "pinnedBy")]
            #[schema(name = "pinnedBy")]
            pub pinned: Option<Owner>,
            #[serde(default)]
            #[schema(optional, minimum = 0, maximum = 1)]
            pub weight: f64,
            pub owner: Owner,
        }

        #[derive(Deserialize, Typed)]
        pub struct Formed {
            #[serde(default)]
            #[schema(format = "date-time")]
            pub when: Option<String>,
            #[serde(default)]
            #[schema(format = "email")]
            pub mail: Option<String>,
            #[serde(default)]
            #[schema(format = "hostname")]
            pub host: Option<String>,
            #[serde(default)]
            #[schema(format = "ipv4")]
            pub address: Option<String>,
            #[serde(default)]
            #[schema(format = "uri")]
            pub link: Option<String>,
            #[serde(default)]
            #[schema(format = "uuid")]
            pub id: Option<String>,
            #[serde(default)]
            #[schema(format = "json-pointer")]
            pub place: Option<String>,
            #[serde(default)]
            #[schema(format = "regex")]
            pub pattern: Option<String>,
        }

        /// A member of each kind the derive writes a format for: every
        /// whole number by its width, and a text of each format.
        #[derive(Default, PartialEq, Deserialize, Typed)]
        pub struct Wide {
            pub tiny: i8,
            pub short: i16,
            pub whole: i32,
            pub long: i64,
            pub own: isize,
            pub byte: u8,
            pub word: u16,
            pub count: u32,
            pub large: u64,
            pub size: usize,
            pub single: f32,
            pub double: f64,
            pub maybe: Option<u16>,
            pub many: Vec<u64>,
            #[schema(format = "date-time")]
            pub when: String,
            #[schema(format = "date")]
            pub day: String,
            #[schema(format = "time")]
            pub clock: String,
            #[schema(format = "duration")]
            pub span: String,
            #[schema(format = "email")]
            pub mail: String,
            #[schema(format = "idn-email")]
            pub idn_mail: String,
            #[schema(format = "hostname")]
            pub host: String,
            #[schema(format = "idn-hostname")]
            pub idn_host: String,
            #[schema(format = "ipv4")]
            pub v4: String,
            #[schema(format = "ipv6")]
            pub v6: String,
            #[schema(format = "uri")]
            pub link: String,
            #[schema(format = "uri-reference")]
            pub link_to: String,
            #[schema(format = "iri")]
            pub iri: String,
            #[schema(format = "iri-reference")]
            pub iri_to: String,
            #[schema(format = "uuid")]
            pub id: String,
            #[schema(format = "uri-template")]
            pub template: String,
            #[schema(format = "json-pointer")]
            pub place: String,
            #[schema(format = "relative-json-pointer")]
            pub place_from: String,
            #[schema(format = "regex")]
            pub pattern: String,
        }
    }

    /// A struct declared by a macro, its field's type handed on as one
    /// token: the derive reads through the group the type is handed in.
    macro_rules! wrapped {
        ($name:ident, $field:ident: $ty:ty) => {
            #[derive(lunarlight_moth_derive::Typed)]
            struct $name {
                $field: $ty,
            }
        };
    }

    wrapped!(Maybe, text: Option<String>);
    wrapped!(Many, counts: Vec<u16>);

    /// A handler that takes a note of `$module`'s and says what it read.
    macro_rules! handler {
        ($name:ident, $module:ident) => {
            async fn $name(Valid(note): Valid<$module::NewNote>) -> String {
                let pinned = note.pinned.map(|owner| owner.name).unwrap_or_default();
                let email = note.owner.email.unwrap_or_default();
                format!(
                    "{} {} {} {pinned} {} {} {email}",
                    note.text,
                    note.stars,
                    note.tags.len(),
                    note.weight,
                    note.owner.name
                )
            }
        };
    }

    handler!(write_by_hand, by_hand);
    handler!(write_derived, derived);

    /// A handler that takes the formats of `$module`'s and says each
    /// member it read.
    macro_rules! formed {
        ($name:ident, $module:ident) => {
            async fn $name(Valid(read): Valid<$module::Formed>) -> String {
                let members = [
                    read.when,
                    read.mail,
                    read.host,
                    read.address,
                    read.link,
                    read.id,
                    read.place,
                    read.pattern,
                ];
                members.into_iter().flatten().collect()
            }
        };
    }

    formed!(formed_by_hand, by_hand);
    formed!(formed_derived, derived);

    /// A member of a format of each family, with a text that is of the
    /// format and one that is not, as the shared vectors of `schema`
    /// have them.
    const FORMS: [(&str, &str, &str); 8] = [
        (
            "when",
            "1963-06-19T08:30:06Z",
            "1990-02-31T15:59:59.123-08:00",
        ),
        ("mail", "joe.bloggs@example.com", ".test@example.com"),
        ("host", "www.example.com", "not_a_valid_host_name"),
        ("address", "192.168.0.1", "256.256.256.256"),
        (
            "link",
            "http://foo.bar/?baz=qux#quux",
            "//foo.bar/?baz=qux#quux",
        ),
        (
            "id",
            "2eb8aa08-aa98-11ea-b4aa-73b441d16380",
            "2eb8aa08aa9811eab4aa73b441d16380",
        ),
        ("place", "/foo/bar~0/baz~1/%a", "/foo/bar~"),
        ("pattern", "[a-z]+", "^(abc]"),
    ];

    /// What `app` answers `body` posted to `/notes`: its status and its
    /// text.
    fn posted(app: &App<()>, body: &str) -> (u16, String) {
        let request = http::Request::post("/notes")
            .header("content-type", "application/json")
            .body(body.as_bytes().to_vec())
            .unwrap();
        let Poll::Ready(response) = lunarlight_port::poll_once(app.answer(request)) else {
            panic!("the handler answers at once");
        };
        let text = std::str::from_utf8(response.body()).unwrap().to_owned();
        (response.status().as_u16(), text)
    }

    #[test]
    fn the_derive_says_the_schema_a_hand_writes() {
        assert_eq!(derived::Owner::NAME, by_hand::Owner::NAME);
        assert_eq!(derived::Owner::SCHEMA, by_hand::Owner::SCHEMA);
        assert_eq!(derived::NewNote::NAME, by_hand::NewNote::NAME);
        assert_eq!(derived::NewNote::SCHEMA, by_hand::NewNote::SCHEMA);
    }

    #[test]
    fn the_derive_adds_the_types_a_hand_adds() {
        assert_eq!(
            Described::of::<derived::NewNote>(),
            Described::of::<by_hand::NewNote>()
        );
        assert_eq!(
            Described::of::<derived::Owner>(),
            Described::of::<by_hand::Owner>()
        );
        let mut added = Types::default();
        derived::NewNote::uses(&mut added);
        let mut written = Types::default();
        by_hand::NewNote::uses(&mut written);
        assert_eq!(added, written);
        assert_ne!(added, Types::default());
        // A type that names none adds none.
        let mut none = Types::default();
        derived::Owner::uses(&mut none);
        assert_eq!(none, Types::default());
    }

    #[test]
    fn a_type_a_macro_hands_on_is_read_as_it_is_written() {
        let maybe = Maybe { text: None };
        assert_eq!(maybe.text, None);
        let many = Many { counts: vec![1] };
        assert_eq!(many.counts, [1]);
        assert_eq!(Maybe::NAME, "Maybe");
        assert_eq!(
            Maybe::SCHEMA,
            r#"{"type":"object","properties":{"text":{"type":"string"}}}"#
        );
        assert_eq!(
            Many::SCHEMA,
            concat!(
                r#"{"type":"object","properties":{"counts":{"type":"array","items":"#,
                r#"{"type":"integer","format":"uint16","minimum":0,"maximum":65535}}},"#,
                r#""required":["counts"]}"#,
            )
        );
    }

    #[test]
    fn a_body_is_held_to_either_alike() {
        let written = App::new(()).post("/notes", write_by_hand).unwrap();
        let derived = App::new(()).post("/notes", write_derived).unwrap();
        let owner = r#""owner":{"name":"Ada"}"#;
        let bodies = [
            // Of its type, with every member and with the required alone.
            format!(
                r#"{{"text":"hi","stars":5,"tags":["a","b"],"pinnedBy":{{"name":"Bo"}},"weight":1,{owner}}}"#
            ),
            format!(r#"{{"text":"h","stars":1,{owner}}}"#),
            format!(r#"{{"text":"12345678","stars":3,"weight":0,{owner}}}"#),
            // Each bound, one past it.
            format!(r#"{{"text":"","stars":1,{owner}}}"#),
            format!(r#"{{"text":"123456789","stars":1,{owner}}}"#),
            format!(r#"{{"text":"hi","stars":0,{owner}}}"#),
            format!(r#"{{"text":"hi","stars":6,{owner}}}"#),
            format!(r#"{{"text":"hi","stars":1,"weight":-1,{owner}}}"#),
            format!(r#"{{"text":"hi","stars":1,"weight":2,{owner}}}"#),
            // Each kind, another in its place.
            format!(r#"{{"text":1,"stars":"1","tags":"a","weight":"1",{owner}}}"#),
            format!(r#"{{"text":"hi","stars":1.5,"tags":[1],{owner}}}"#),
            // A required member left out, of the note and of a type it names.
            "{}".to_owned(),
            r#"{"text":"hi","stars":1,"owner":{}}"#.to_owned(),
            format!(r#"{{"text":"hi","stars":1,"pinnedBy":{{"name":""}},{owner}}}"#),
            // No object at all.
            "[]".to_owned(),
        ];
        let mut answered = Vec::new();
        for body in &bodies {
            let answer = posted(&written, body);
            assert_eq!(posted(&derived, body), answer, "{body}");
            answered.push(answer.0);
        }
        assert_eq!(
            answered,
            [
                200, 200, 200, 422, 422, 422, 422, 422, 422, 422, 422, 422, 422, 422, 422
            ]
        );
        assert_eq!(
            posted(&derived, &bodies[0]),
            (200, "hi 5 2 Bo 1 Ada ".to_owned())
        );
        let (_, refused) = posted(&derived, &bodies[5]);
        assert!(
            refused.ends_with(
                r#""errors":[{"pointer":"/stars","reason":"minimum"}],"errors_cut":false}"#
            ),
            "{refused}"
        );
    }

    #[test]
    fn a_format_is_held_by_either_alike() {
        assert_eq!(derived::Formed::SCHEMA, by_hand::Formed::SCHEMA);
        let written = App::new(()).post("/notes", formed_by_hand).unwrap();
        let derived = App::new(()).post("/notes", formed_derived).unwrap();
        // A member with a format that is left out holds.
        assert_eq!(posted(&derived, "{}"), (200, String::new()));
        assert_eq!(posted(&written, "{}"), (200, String::new()));
        for (member, good, bad) in FORMS {
            let body = format!(r#"{{"{member}":"{good}"}}"#);
            assert_eq!(posted(&derived, &body), (200, good.to_owned()), "{member}");
            assert_eq!(posted(&written, &body), (200, good.to_owned()), "{member}");

            let body = format!(r#"{{"{member}":"{bad}"}}"#);
            let (status, refused) = posted(&derived, &body);
            assert_eq!(status, 422, "{member}");
            let places = format!(
                r#""errors":[{{"pointer":"/{member}","reason":"format"}}],"errors_cut":false}}"#
            );
            assert!(refused.ends_with(&places), "{refused}");
            assert!(!refused.contains(bad), "{refused}");
            assert_eq!(posted(&written, &body), (status, refused), "{member}");
        }
    }

    async fn widen(Valid(read): Valid<derived::Wide>) -> String {
        read.mail
    }

    #[test]
    fn every_format_the_derive_writes_is_one_a_contract_takes() {
        // Each member is read, so that none is written for nothing.
        let wide = derived::Wide {
            mail: "ada@example.com".to_owned(),
            ..derived::Wide::default()
        };
        assert!(wide != derived::Wide::default());
        let schema = derived::Wide::SCHEMA;
        let widths = [
            "int8", "int16", "int32", "int", "uint8", "uint16", "uint32", "uint64", "uint",
        ];
        for format in widths.into_iter().chain(lunarlight_schema::FORMATS) {
            let named = format!(r#""format":"{format}""#);
            assert!(schema.contains(&named), "{format}");
        }
        let contract =
            Contract::new().with(Operation::post("widen", "/wide").body::<derived::Wide>());
        assert_eq!(contract.map(|_| ()), Ok(()));
        // A body is held to it where no contract describes the route: one
        // that is off it is refused as the request's fault, and not as a
        // type's whose schema cannot be read.
        let app = App::new(()).post("/notes", widen).unwrap();
        let (status, refused) = posted(&app, "{}");
        assert_eq!(status, 422, "{refused}");
        assert!(refused.contains(r#""kind":"invalid_body""#), "{refused}");
    }

    #[test]
    fn a_format_of_a_type_a_body_names_is_held() {
        let derived = App::new(()).post("/notes", write_derived).unwrap();
        let written = App::new(()).post("/notes", write_by_hand).unwrap();
        let good = r#"{"text":"hi","stars":1,"owner":{"name":"Ada","email":"ada@example.com"}}"#;
        let answer = (200, "hi 1 0  0 Ada ada@example.com".to_owned());
        assert_eq!(posted(&derived, good), answer);
        assert_eq!(posted(&written, good), answer);

        let bad = r#"{"text":"hi","stars":1,"owner":{"name":"Ada","email":"ada at home"}}"#;
        let (status, refused) = posted(&derived, bad);
        assert_eq!(status, 422);
        assert!(
            refused.ends_with(
                r#""errors":[{"pointer":"/owner/email","reason":"format"}],"errors_cut":false}"#
            ),
            "{refused}"
        );
        assert_eq!(posted(&written, bad), (status, refused));
    }
}
