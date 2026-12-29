//! A type of the contract a field names is referred to by the `NAME` it is
//! held by, however the field writes it.

#[cfg(test)]
mod refers {
    use lunarlight_moth_contract::{Described, Typed};
    use lunarlight_moth_derive::Typed;

    #[derive(Typed)]
    struct Money {
        cents: i64,
    }

    /// Another name of `Money`, which is held as `Money`.
    type Total = Money;

    /// A type whose `NAME`, written by hand, is not its name in Rust.
    struct Owner;

    impl Typed for Owner {
        const NAME: &str = "Person";
        const SCHEMA: &str =
            r#"{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}"#;
    }

    #[derive(Typed)]
    struct Order {
        total: Total,
        owner: Owner,
        seen: Vec<Owner>,
        payer: Option<Owner>,
    }

    #[derive(Typed)]
    struct Tree {
        name: String,
        children: Vec<Self>,
    }

    #[test]
    fn an_alias_and_a_name_written_by_hand_are_referred_to_as_they_are_held() {
        assert_eq!(
            Order::SCHEMA,
            concat!(
                r#"{"type":"object","properties":{"#,
                r##""total":{"$ref":"#/$defs/Money"},"##,
                r##""owner":{"$ref":"#/$defs/Person"},"##,
                r##""seen":{"type":"array","items":{"$ref":"#/$defs/Person"}},"##,
                r##""payer":{"$ref":"#/$defs/Person"}"##,
                r#"},"required":["total","owner","seen"]}"#,
            )
        );
        let order = Described::of::<Order>();
        let names: Vec<&str> = order.types().each().map(|(name, _)| name).collect();
        assert_eq!(names, ["Order", "Money", "Person"]);
        // A schema with a reference that names no type of its `$defs` is
        // refused as one that is not read.
        let document = order.document().expect("each reference names a type");
        assert!(
            document.contains(r#""$defs":{"Money":"#) && document.contains(r#""Person":"#),
            "{document}"
        );
        // They are structs like any other beside it.
        let order = Order {
            total: Total { cents: 250 },
            owner: Owner,
            seen: vec![Owner],
            payer: None,
        };
        assert_eq!((order.total.cents, order.seen.len()), (250, 1));
        assert!(order.payer.is_none());
        let Owner = order.owner;
    }

    #[test]
    fn a_field_of_self_refers_to_the_struct_itself() {
        assert_eq!(
            Tree::SCHEMA,
            concat!(
                r#"{"type":"object","properties":{"name":{"type":"string"},"#,
                r##""children":{"type":"array","items":{"$ref":"#/$defs/Tree"}}},"##,
                r#""required":["name","children"]}"#,
            )
        );
        let document = Described::of::<Tree>()
            .document()
            .expect("the reference names the struct");
        assert!(document.contains(r#""$defs":{"Tree":"#), "{document}");
        let tree = Tree {
            name: "root".to_owned(),
            children: Vec::new(),
        };
        assert_eq!((&*tree.name, tree.children.len()), ("root", 0));
    }
}
