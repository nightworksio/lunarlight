//! The keywords taken, and where each holds schemas.

/// The dialect a schema is read as, which `$schema` may name, with or
/// without an empty fragment.
pub const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

/// Every keyword a schema may use, in the order a check applies them,
/// those that assert nothing after.
///
/// It is every keyword of the 2020-12 vocabularies but `$dynamicRef`,
/// `$dynamicAnchor`, `$vocabulary`, `unevaluatedItems` and
/// `unevaluatedProperties`. A schema that uses any other keyword, one of
/// those five, a misspelling or one of an older dialect, is refused by its
/// name, since a keyword passed over is a promise that silently checks
/// nothing.
pub const KEYWORDS: [&str; 52] = [
    "$ref",
    "type",
    "const",
    "enum",
    "multipleOf",
    "maximum",
    "exclusiveMaximum",
    "minimum",
    "exclusiveMinimum",
    "maxLength",
    "minLength",
    "pattern",
    "maxItems",
    "minItems",
    "uniqueItems",
    "prefixItems",
    "items",
    "contains",
    "minContains",
    "maxContains",
    "maxProperties",
    "minProperties",
    "required",
    "dependentRequired",
    "properties",
    "patternProperties",
    "additionalProperties",
    "propertyNames",
    "dependentSchemas",
    "allOf",
    "anyOf",
    "oneOf",
    "not",
    "if",
    "then",
    "else",
    "$schema",
    "$id",
    "$anchor",
    "$defs",
    "$comment",
    "title",
    "description",
    "default",
    "deprecated",
    "readOnly",
    "writeOnly",
    "examples",
    "format",
    "contentEncoding",
    "contentMediaType",
    "contentSchema",
];

/// Where a keyword holds schemas, and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holds {
    /// None: its value is data, a number, a name or words.
    Nothing,
    /// One schema.
    One,
    /// A list of schemas, which is never empty.
    List,
    /// An object whose members' values are schemas, by names that are not
    /// keywords.
    Named,
}

/// Where `keyword` holds schemas. A keyword that is not taken holds none.
pub(crate) fn holds(keyword: &str) -> Holds {
    match keyword {
        "not"
        | "if"
        | "then"
        | "else"
        | "items"
        | "contains"
        | "additionalProperties"
        | "propertyNames"
        | "contentSchema" => Holds::One,
        "allOf" | "anyOf" | "oneOf" | "prefixItems" => Holds::List,
        "$defs" | "properties" | "patternProperties" | "dependentSchemas" => Holds::Named,
        _ => Holds::Nothing,
    }
}

/// Whether `keyword` is taken.
pub(crate) fn taken(keyword: &str) -> bool {
    KEYWORDS.contains(&keyword)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_keyword_is_taken_once() {
        let mut sorted = KEYWORDS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), KEYWORDS.len());
        for keyword in KEYWORDS {
            assert!(taken(keyword), "{keyword}");
        }
        for refused in [
            "$dynamicRef",
            "$dynamicAnchor",
            "$vocabulary",
            "$recursiveRef",
            "unevaluatedItems",
            "unevaluatedProperties",
            "definitions",
            "dependencies",
            "additionalItems",
            "minimun",
            "",
        ] {
            assert!(!taken(refused), "{refused}");
        }
    }

    #[test]
    fn each_keyword_says_where_it_holds_schemas() {
        let ones: Vec<&str> = KEYWORDS
            .into_iter()
            .filter(|keyword| holds(keyword) == Holds::One)
            .collect();
        assert_eq!(
            ones,
            [
                "items",
                "contains",
                "additionalProperties",
                "propertyNames",
                "not",
                "if",
                "then",
                "else",
                "contentSchema",
            ]
        );
        let lists: Vec<&str> = KEYWORDS
            .into_iter()
            .filter(|keyword| holds(keyword) == Holds::List)
            .collect();
        assert_eq!(lists, ["prefixItems", "allOf", "anyOf", "oneOf"]);
        let named: Vec<&str> = KEYWORDS
            .into_iter()
            .filter(|keyword| holds(keyword) == Holds::Named)
            .collect();
        assert_eq!(
            named,
            [
                "properties",
                "patternProperties",
                "dependentSchemas",
                "$defs"
            ]
        );
        assert_eq!(holds("const"), Holds::Nothing);
        assert_eq!(holds("unknown"), Holds::Nothing);
    }
}
