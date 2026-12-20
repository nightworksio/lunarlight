use super::*;

#[test]
fn an_svg_element_may_close_itself_and_holds_cdata() {
    let text = "<svg><path d=\"M0 0\"/><circle r=1></circle><![CDATA[a<b]]></svg>";
    assert_eq!(
        steps(text),
        [
            "<<svg>",
            "<<path d=\"M0 0\"/>",
            ">@21",
            "<<circle r=1>",
            "></circle>",
            "ca<b",
            "></svg>",
            "eof"
        ]
    );
    let svg = tree(text);
    let path = svg.child("path").expect("a path");
    assert!(path.is_self_closing());
    assert!(!path.is_void());
    assert_eq!(path.end_tag(), None);
    assert_eq!(steps("<SVG/>"), ["<<SVG/>", ">@6", "eof"]);
    assert_eq!(steps("<math/>x"), ["<<math/>", ">@7", "tx", "eof"]);
    // In HTML a slash closes nothing, and `<![CDATA[` starts a comment.
    assert_eq!(
        steps("<div/>a</div><p><![CDATA[x]]></p>"),
        [
            "<<div/>",
            "ta",
            "></div>",
            "<<p>",
            "![CDATA[x]]",
            "></p>",
            "eof"
        ]
    );
    assert_eq!(steps("<svg><![CDATA[a"), ["<<svg>", "ca", ">@15", "eof"]);
}

#[test]
fn an_html_element_in_svg_ends_the_svg() {
    assert_eq!(
        steps("<svg><g><p>x</svg>"),
        [
            "<<svg>", "<<g>", ">@8", ">@8", "<<p>", "tx", "x</svg>", ">@18", "eof"
        ]
    );
    assert_eq!(
        steps("<svg></br></svg>"),
        ["<<svg>", ">@5", "x</br>", "x</svg>", "eof"]
    );
    assert_eq!(
        steps("<svg><g></p>"),
        ["<<svg>", "<<g>", ">@8", ">@8", "x</p>", "eof"]
    );
    // `font` breaks out only when it is styled.
    assert_eq!(
        steps("<svg><font>x</font></svg>"),
        ["<<svg>", "<<font>", "tx", "></font>", "></svg>", "eof"]
    );
    assert_eq!(
        steps("<svg><font color=red>x</font></svg>"),
        [
            "<<svg>",
            ">@5",
            "<<font color=red>",
            "tx",
            "></font>",
            "x</svg>",
            "eof"
        ]
    );
}

#[test]
fn html_is_read_where_svg_and_mathml_hold_it() {
    assert_eq!(
        steps("<svg><foreignObject><p>b</p></FOREIGNOBJECT></svg>"),
        [
            "<<svg>",
            "<<foreignObject>",
            "<<p>",
            "tb",
            "></p>",
            "></FOREIGNOBJECT>",
            "></svg>",
            "eof"
        ]
    );
    // An SVG title is no title of HTML: what it holds is markup.
    assert_eq!(
        steps("<svg><title><b>x</b></title></svg>"),
        [
            "<<svg>",
            "<<title>",
            "<<b>",
            "tx",
            "></b>",
            "></title>",
            "></svg>",
            "eof"
        ]
    );
    assert_eq!(
        steps("<svg><style>&amp;</style></svg>"),
        ["<<svg>", "<<style>", "t&", "></style>", "></svg>", "eof"]
    );
    assert_eq!(
        steps("<math><mi><b>x</b><mglyph/></mi></math>"),
        [
            "<<math>",
            "<<mi>",
            "<<b>",
            "tx",
            "></b>",
            "<<mglyph/>",
            ">@27",
            "></mi>",
            "></math>",
            "eof"
        ]
    );
    // `mglyph` within `mi` is MathML's, so its slash closes it.
    assert_eq!(
        steps("<math><mi><mglyph/>y</mi></math>"),
        [
            "<<math>",
            "<<mi>",
            "<<mglyph/>",
            ">@19",
            "ty",
            "></mi>",
            "></math>",
            "eof"
        ]
    );
    assert_eq!(
        steps("<math><annotation-xml encoding=\"Text/HTML\"><div>x</div></annotation-xml></math>"),
        [
            "<<math>",
            "<<annotation-xml encoding=\"Text/HTML\">",
            "<<div>",
            "tx",
            "></div>",
            "></annotation-xml>",
            "></math>",
            "eof"
        ]
    );
    assert_eq!(
        steps("<math><annotation-xml><div>x</div></annotation-xml></math>"),
        [
            "<<math>",
            "<<annotation-xml>",
            ">@22",
            ">@22",
            "<<div>",
            "tx",
            "></div>",
            "x</annotation-xml>",
            "x</math>",
            "eof"
        ]
    );
    assert_eq!(
        steps("<math><annotation-xml><svg><rect/></svg></annotation-xml></math>"),
        [
            "<<math>",
            "<<annotation-xml>",
            "<<svg>",
            "<<rect/>",
            ">@34",
            "></svg>",
            "></annotation-xml>",
            "></math>",
            "eof"
        ]
    );
}

#[test]
fn an_end_tag_in_svg_closes_the_nearest_of_its_name() {
    assert_eq!(
        steps("<div><svg><g><a></G></div>"),
        [
            "<<div>", "<<svg>", "<<g>", "<<a>", ">@16", "></G>", ">@20", "></div>", "eof"
        ]
    );
    assert_eq!(
        steps("<svg><g></x></svg>"),
        ["<<svg>", "<<g>", "x</x>", ">@12", "></svg>", "eof"]
    );
    assert_eq!(
        steps("<div><svg></x></div>"),
        ["<<div>", "<<svg>", "x</x>", ">@14", "></div>", "eof"]
    );
}

#[test]
fn html_is_read_where_mathml_text_and_an_annotation_hold_it() {
    let cases: &[(&str, &[&str])] = &[
        // A void HTML element in MathML text is void.
        (
            "<math><mi><input>x</mi></math>",
            &[
                "<<math>", "<<mi>", "<<input>", ">@17", "tx", "></mi>", "></math>", "eof",
            ],
        ),
        // An svg in an annotation is SVG, in whose foreignObject HTML is read.
        (
            "<math><annotation-xml><svg><foreignObject><div>x</div></foreignObject></svg></annotation-xml></math>",
            &[
                "<<math>",
                "<<annotation-xml>",
                "<<svg>",
                "<<foreignObject>",
                "<<div>",
                "tx",
                "></div>",
                "></foreignObject>",
                "></svg>",
                "></annotation-xml>",
                "></math>",
                "eof",
            ],
        ),
        // An annotation holds HTML only where its encoding says so.
        (
            "<math><annotation-xml x=text/html><p>x</p></annotation-xml></math>",
            &[
                "<<math>",
                "<<annotation-xml x=text/html>",
                ">@34",
                ">@34",
                "<<p>",
                "tx",
                "></p>",
                "x</annotation-xml>",
                "x</math>",
                "eof",
            ],
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(steps(text), *expected, "{text}");
    }
}

#[test]
fn breaking_out_of_svg_stops_at_html_and_at_mathml_text() {
    assert_eq!(
        steps("<div><svg><b>x</b></svg></div>"),
        [
            "<<div>", "<<svg>", ">@10", "<<b>", "tx", "></b>", "x</svg>", "></div>", "eof"
        ]
    );
    assert_eq!(
        steps("<math><mi><svg><b>x</b></svg></mi></math>"),
        [
            "<<math>", "<<mi>", "<<svg>", ">@15", "<<b>", "tx", "></b>", "x</svg>", "></mi>",
            "></math>", "eof"
        ]
    );
    // An end tag in SVG looks for its element no further than the nearest
    // HTML one, and then HTML's rules decide.
    assert_eq!(
        steps("<b><div><svg></b></svg></div></b>"),
        [
            "<<b>", "<<div>", "<<svg>", "x</b>", "></svg>", "></div>", "></b>", "eof"
        ]
    );
}
