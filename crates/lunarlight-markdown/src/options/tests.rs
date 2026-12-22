use super::*;

#[test]
fn the_default_is_commonmark_with_the_default_limits() {
    let options = Options::new();
    assert_eq!(options, Options::default());
    assert!(!options.gfm && !options.mdx && !options.front_matter);
    assert_eq!(options.tags, Tags::Refused);
    assert_eq!(
        options.limits,
        Limits::default().bytes(256 * 1024).depth(128)
    );
    assert_eq!(
        Limits::default(),
        Limits::default().bytes(262_144).depth(128)
    );
}

#[test]
fn each_option_turns_on_its_own_and_keeps_the_rest() {
    let limits = Limits::default().bytes(1).depth(2);
    let options = Options::new().limits(limits).gfm();
    assert_eq!(
        (options.gfm, options.mdx, options.front_matter),
        (true, false, false)
    );
    let options = options.mdx();
    assert_eq!(
        (options.gfm, options.mdx, options.front_matter),
        (true, true, false)
    );
    let options = options.front_matter();
    assert_eq!(
        (options.gfm, options.mdx, options.front_matter),
        (true, true, true)
    );
    assert_eq!(options.limits, limits);
    assert_eq!((limits.most_bytes(), limits.most_depth()), (1, 2));
    assert_eq!(options.tags, Tags::Refused);
    let options = options.yaml_tags();
    assert_eq!(options.tags, Tags::Taken);
    assert!(options.gfm && options.mdx && options.front_matter);
    assert_eq!(options.limits, limits);
}

#[test]
fn yaml_front_matter_is_read_and_quoted_as_these_options_say() {
    let limits = Limits::default().bytes(10).depth(3);
    let options = Options::new().limits(limits);
    let yaml = lunarlight_yaml::Options::new()
        .limits(lunarlight_yaml::Limits::default().bytes(10).depth(3));
    assert_eq!(options.yaml(), yaml);
    assert_eq!(options.yaml_tags().yaml(), yaml.tags(true));
    let quoting = lunarlight_yaml::Quoting::Yaml11;
    assert_eq!(options.yaml_quoting(quoting).yaml(), yaml.quoting(quoting));
}

#[test]
fn each_syntax_turns_on_the_parser_s_constructs() {
    let commonmark = Options::new().parser();
    assert_eq!(commonmark.constructs, Constructs::default());
    assert!(commonmark.mdx_esm_parse.is_none());

    let gfm = Options::new().gfm().parser();
    assert_eq!(gfm.constructs, Constructs::gfm());

    let mdx = Options::new().mdx().parser();
    let constructs = &mdx.constructs;
    assert!(constructs.mdx_jsx_text && constructs.mdx_jsx_flow && constructs.mdx_esm);
    assert!(constructs.mdx_expression_text && constructs.mdx_expression_flow);
    assert!(!constructs.html_text && !constructs.html_flow);
    assert!(!constructs.autolink && !constructs.code_indented);
    assert!(!constructs.gfm_table);
    assert!(mdx.mdx_esm_parse.is_some());

    let both = Options::new().gfm().mdx().parser();
    assert!(both.constructs.gfm_table && both.constructs.mdx_jsx_text);
    assert!(!both.constructs.html_text);
}

#[test]
fn the_parser_s_own_front_matter_is_never_turned_on() {
    for options in [
        Options::new().front_matter(),
        Options::new().gfm().front_matter(),
        Options::new().mdx().front_matter(),
        Options::new().gfm().mdx().front_matter(),
    ] {
        assert!(!options.parser().constructs.frontmatter);
    }
}

#[test]
fn limits_are_debugged_as_their_bytes_and_their_depth() {
    assert_eq!(
        format!("{:?}", Limits::default()),
        "Limits { bytes: 262144, depth: 128 }"
    );
}
