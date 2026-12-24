//! `Typed` derived and written by hand for the same struct say the same
//! schema, and an application holds a body to either alike.

#[cfg(test)]
mod typed {
    use std::task::Poll;

    use lunarlight_moth::App;
    use lunarlight_moth_contract::{Described, Typed, Types, Valid};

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
            pub owner: self::Owner,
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
}
