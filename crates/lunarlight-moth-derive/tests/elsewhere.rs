//! `Typed` derived in a program that has the trait from `lunarlight-typed`
//! and names no contract.

#[cfg(test)]
mod elsewhere {
    use lunarlight_moth_derive::Typed;
    use lunarlight_typed::Described;

    #[derive(Typed)]
    #[schema(crate = "lunarlight_typed")]
    struct Mayor {
        #[schema(min_length = 1)]
        name: String,
    }

    #[derive(Typed)]
    #[schema(crate = "::lunarlight_typed")]
    struct City {
        city: String,
        mayor: Mayor,
    }

    /// The path is written wherever the trait and its types are named, the
    /// types a struct uses among them.
    #[test]
    fn a_struct_and_the_one_it_names_are_typed_by_the_crate_they_say() {
        let city = Described::of::<City>();
        let told: Vec<(&str, &str)> = city.types().each().collect();
        let expected = [
            (
                "City",
                r##"{"type":"object","properties":{"city":{"type":"string"},"mayor":{"$ref":"#/$defs/Mayor"}},"required":["city","mayor"]}"##,
            ),
            (
                "Mayor",
                r#"{"type":"object","properties":{"name":{"type":"string","minLength":1}},"required":["name"]}"#,
            ),
        ];
        assert_eq!(told, expected);
        // They are structs like any other beside it.
        let city = City {
            city: "Delft".to_owned(),
            mayor: Mayor {
                name: "Ada".to_owned(),
            },
        };
        assert_eq!((&*city.city, &*city.mayor.name), ("Delft", "Ada"));
    }
}
