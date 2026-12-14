use super::*;

#[test]
fn the_options_are_the_crate_s_own_until_set() {
    let options = Options::new();
    assert_eq!(options.most_html_depth(), 512);
    assert_eq!(options.most_depth(), 6);
    assert_eq!(options.json_limits(), Limits::new());
    assert_eq!(
        options.vocabulary_iris(),
        ["https://schema.org/", "http://schema.org/"]
    );
    assert_eq!(Options::default(), options);
}

#[test]
fn each_option_is_set_alone() {
    let options = Options::new()
        .html_depth(3)
        .depth(0)
        .json(Limits::new().bytes(10).depth(2))
        .vocabularies(["https://example.com/vocab#"]);
    assert_eq!(options.most_html_depth(), 3);
    assert_eq!(options.most_depth(), 0);
    assert_eq!(options.json_limits(), Limits::new().bytes(10).depth(2));
    assert_eq!(options.vocabulary_iris(), ["https://example.com/vocab#"]);
    let other = Options::new().depth(2);
    assert_eq!(other.most_html_depth(), HTML_DEPTH);
    assert_eq!(other.vocabulary_iris().len(), 2);
}

#[test]
fn a_type_in_a_vocabulary_is_named_by_its_name() {
    let options = Options::new();
    assert_eq!(options.term("https://schema.org/Recipe"), "Recipe");
    assert_eq!(options.term("http://schema.org/Recipe"), "Recipe");
    assert_eq!(options.term("Recipe"), "Recipe");
    // An IRI of another vocabulary, the vocabulary alone, and a name that
    // only looks like one are as they are written.
    assert_eq!(options.term("https://example.com/Recipe"), "https://example.com/Recipe");
    assert_eq!(options.term("https://schema.org/"), "https://schema.org/");
    assert_eq!(options.term("schema:Recipe"), "schema:Recipe");
    assert_eq!(options.term("HTTPS://SCHEMA.ORG/Recipe"), "HTTPS://SCHEMA.ORG/Recipe");
    // The first vocabulary that begins it is taken.
    let nested = Options::new().vocabularies(["https://a.example/", "https://a.example/b/"]);
    assert_eq!(nested.term("https://a.example/b/C"), "b/C");
    let none = Options::new().vocabularies(Vec::<String>::new());
    assert_eq!(none.term("https://schema.org/Recipe"), "https://schema.org/Recipe");
}
