use super::*;

fn pieces(text: &str) -> Result<Vec<Piece>, Error> {
    let ceilings = Ceilings::default();
    let mut source = Source::new(text, &ceilings);
    let mut found = Vec::new();
    loop {
        let piece = source.piece()?;
        let ended = piece == Piece::End;
        found.push(piece);
        if ended {
            return Ok(found);
        }
    }
}

fn tree_within(text: &str, ceilings: &Ceilings) -> Result<Node, Error> {
    let mut source = Source::new(text, ceilings);
    loop {
        if let Piece::Open(root) = source.piece()? {
            return source.subtree(root);
        }
    }
}

fn tree(text: &str) -> Node {
    tree_within(text, &Ceilings::default()).unwrap()
}

fn open(name: &str, at: usize) -> Piece {
    Piece::Open(Node {
        name: name.to_owned(),
        at,
        ..Node::default()
    })
}

fn text(text: &str) -> Piece {
    Piece::Text(text.to_owned())
}

#[test]
fn a_document_is_read_as_elements_opening_and_closing_around_text() {
    let read = pieces("<?xml version=\"1.0\"?>\n<!-- note --><a><b>x</b><?pi y?></a>").unwrap();
    let expected = [
        text("\n"),
        open("a", 35),
        open("b", 38),
        text("x"),
        Piece::Close,
        Piece::Close,
        Piece::End,
    ];
    assert_eq!(read, expected);
}

#[test]
fn an_empty_element_opens_and_closes() {
    assert_eq!(
        pieces("<a/>").unwrap(),
        [open("a", 0), Piece::Close, Piece::End]
    );
}

#[test]
fn a_prefix_is_not_part_of_a_name_and_the_currency_attribute_is_kept() {
    let read = tree("<ns2:Amt xmlns:ns2=\"urn:x\" ns2:Ccy=\"EUR\" other='1'>1.00</ns2:Amt>");
    assert_eq!(read.name, "Amt");
    assert_eq!(read.currency.as_deref(), Some("EUR"));
    assert_eq!(read.text, "1.00");
    assert_eq!(tree("<Amt>1.00</Amt>").currency, None);
}

#[test]
fn the_entities_xml_defines_and_numbered_characters_are_resolved() {
    let read = tree("<a>Jansen &amp; Zn &lt;&gt;&apos;&quot; &#233;&#xE9;<![CDATA[<&>]]></a>");
    assert_eq!(read.text, "Jansen & Zn <>'\" éé<&>");
}

#[test]
fn an_entity_a_document_would_have_to_declare_is_refused() {
    assert_eq!(pieces("<a>\n&bank;</a>"), Err(Error::Entity { line: 2 }));
    assert_eq!(pieces("<a>&nbsp;</a>"), Err(Error::Entity { line: 1 }));
    assert_eq!(pieces("<a>\n\n&#0;</a>"), Err(Error::Malformed { line: 3 }));
    assert_eq!(pieces("<a>&#xZZ;</a>"), Err(Error::Malformed { line: 1 }));
}

#[test]
fn a_document_type_is_refused_before_anything_it_declares_is_read() {
    let bomb = "<?xml version=\"1.0\"?>\n<!DOCTYPE a [\n<!ENTITY x \"xxxxxxxxxx\">\n\
                <!ENTITY y \"&x;&x;&x;&x;&x;&x;&x;&x;\">\n]>\n<a>&y;</a>";
    assert_eq!(pieces(bomb), Err(Error::Dtd { line: 2 }));
    let external = "<!DOCTYPE a SYSTEM \"file:///etc/passwd\"><a/>";
    assert_eq!(pieces(external), Err(Error::Dtd { line: 1 }));
}

#[test]
fn a_document_that_is_not_well_formed_is_refused_with_its_line() {
    assert_eq!(pieces("<a>\n<b>\n</a>"), Err(Error::Malformed { line: 3 }));
    assert_eq!(pieces("<a>\n<b></b>"), Err(Error::Malformed { line: 2 }));
    assert_eq!(pieces("<a></a>\n</a>"), Err(Error::Malformed { line: 2 }));
    assert_eq!(pieces("<a>\n<b"), Err(Error::Malformed { line: 2 }));
    assert_eq!(
        pieces("<a b=\"1\" b=\"2\"/>"),
        Err(Error::Malformed { line: 1 })
    );
    assert_eq!(pieces("\n<a b=1/>"), Err(Error::Malformed { line: 2 }));
}

#[test]
fn elements_nest_no_deeper_than_the_ceiling() {
    let ceilings = Ceilings {
        depth: 2,
        ..Ceilings::default()
    };
    assert_eq!(
        tree_within("<a><b>x</b><b/></a>", &ceilings).map(|node| node.children.len()),
        Ok(2)
    );
    assert_eq!(
        tree_within("<a><b><c/></b></a>", &ceilings),
        Err(Error::TooDeep { limit: 2 })
    );
}

#[test]
fn the_text_of_one_element_is_no_longer_than_the_field_ceiling() {
    let ceilings = Ceilings {
        field: 4,
        ..Ceilings::default()
    };
    assert_eq!(
        tree_within("<a>ab&amp;c</a>", &ceilings).map(|node| node.text),
        Ok("ab&c".to_owned())
    );
    let refused = tree_within("<a>\nabc&amp;c</a>", &ceilings);
    assert_eq!(refused, Err(Error::FieldTooLong { line: 2, limit: 4 }));
    // The ceiling is on one element's own text, not on its children's.
    assert_eq!(
        tree_within("<a>ab<b>cd</b>ef</a>", &ceilings).map(|node| node.text),
        Ok("abef".to_owned())
    );
}

#[test]
fn a_tree_holds_each_element_under_the_one_it_is_in() {
    let read = tree(
        "<Ntry><Amt Ccy=\"EUR\">1</Amt><Dt> <Dt>a</Dt> </Dt><Dt><Dt>b</Dt></Dt><E> </E></Ntry>",
    );
    assert_eq!(read.children.len(), 4);
    assert_eq!(
        read.child("Amt").map(|amount| amount.text.as_str()),
        Some("1")
    );
    assert_eq!(read.child("Nope"), None);
    assert_eq!(
        read.at(&["Dt", "Dt"]).map(|inner| inner.text.as_str()),
        Some("a")
    );
    assert_eq!(read.at(&[]).map(|same| same.name.as_str()), Some("Ntry"));
    assert_eq!(read.at(&["Dt", "Nope"]), None);
    let days: Vec<Option<String>> = read.all("Dt").map(|day| day.stated(&["Dt"])).collect();
    assert_eq!(days, [Some("a".to_owned()), Some("b".to_owned())]);
    assert_eq!(read.stated(&["E"]), None);
    assert_eq!(read.stated(&["Nope"]), None);
    assert_eq!(read.stated(&["Dt"]), None);
    assert_eq!(read.at(&["Dt"]).map(|day| day.at), Some(28));
}

#[test]
fn a_tree_ends_where_its_own_element_closes() {
    let ceilings = Ceilings::default();
    let mut source = Source::new("<a><b><c/></b><d/></a>", &ceilings);
    assert_eq!(source.piece(), Ok(open("a", 0)));
    let Ok(Piece::Open(b)) = source.piece() else {
        panic!("b opens");
    };
    assert_eq!(source.subtree(b).map(|b| b.children.len()), Ok(1));
    assert_eq!(source.piece(), Ok(open("d", 14)));
    assert_eq!(source.line(0), 1);
}
