//! A strict reader of a message as RFC 5322, RFC 2045, RFC 2046, RFC 2047
//! and RFC 2387 read it, written apart from the writer it judges: it reads only what those
//! documents say a reader reads, and panics on anything they do not allow.

/// A message as a reader sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    /// Each header field's name and its value, unfolded, with the
    /// whitespace before it removed.
    pub fields: Vec<(String, String)>,
    /// Each body part's media type and its decoded body.
    pub parts: Vec<(String, String)>,
    /// Each attachment's media type, its name as both of its parameters
    /// give it, and its decoded bytes.
    pub attachments: Vec<(String, String, Vec<u8>)>,
    /// Each inline part beside the HTML: its media type, its name, its
    /// content id and its decoded bytes.
    pub inline: Vec<(String, String, String, Vec<u8>)>,
}

impl Read {
    /// The header fields' names, in order.
    pub fn names(&self) -> Vec<&str> {
        self.fields.iter().map(|(name, _)| name.as_str()).collect()
    }

    /// The value of the one field named `name`.
    pub fn value(&self, name: &str) -> &str {
        let values: Vec<&str> = self
            .fields
            .iter()
            .filter(|(field, _)| field.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
            .collect();
        assert_eq!(values.len(), 1, "{name} stands once");
        values[0]
    }
}

/// A mailbox as a reader sees it: its display name and address.
pub type Seen = (Option<String>, String);

/// `message` read, every rule the RFCs give a writer checked, its header
/// holding UTF-8 only where `utf8` says an address beyond ASCII is written
/// (RFC 6532), its body 7-bit always.
pub fn read(message: &str, utf8: bool) -> Read {
    let head_ends = message.find("\r\n\r\n").unwrap_or(message.len());
    for (at, byte) in message.bytes().enumerate() {
        assert!(
            (b' '..=b'~').contains(&byte)
                || matches!(byte, b'\r' | b'\n' | b'\t')
                || (utf8 && byte >= 0x80 && at < head_ends),
            "byte {byte:#04x} at {at} is not 7-bit text"
        );
        if byte == b'\r' {
            assert_eq!(
                message.as_bytes().get(at + 1),
                Some(&b'\n'),
                "a CR ends a line"
            );
        }
        if byte == b'\n' {
            assert_eq!(
                message.as_bytes().get(at.wrapping_sub(1)),
                Some(&b'\r'),
                "an LF ends a line"
            );
        }
    }
    assert!(message.ends_with("\r\n"), "the message ends its last line");
    let (head, body) = message
        .split_once("\r\n\r\n")
        .expect("a blank line ends the header");
    let lines: Vec<&str> = head.split("\r\n").collect();
    for line in message.split("\r\n") {
        assert!(line.len() <= 998, "a line holds at most 998 characters");
    }
    for line in &lines {
        if line
            .split([' ', '\t'])
            .any(|token| token.starts_with("=?") && token.ends_with("?="))
        {
            assert!(
                line.len() <= 76,
                "a line with an encoded-word holds at most 76"
            );
        }
    }
    let fields = fields(&lines);
    let content_type = fields
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("Content-Type"))
        .map(|(_, value)| value.clone())
        .expect("a message names its type");
    let mut attachments = Vec::new();
    let mut inline = Vec::new();
    let parts = if content_type.starts_with("multipart/mixed;") {
        let mut inside = multipart(&content_type, body).into_iter();
        let (fields, body) = inside.next().expect("the text stands first");
        let parts = text(&fields, &body, &mut inline);
        for (fields, body) in inside {
            let (media, name, id, bytes) = attachment(&fields, &body);
            assert_eq!(id, None, "an attachment after the text has no content id");
            attachments.push((media, name, bytes));
        }
        parts
    } else {
        text(&fields, body, &mut inline)
    };
    Read {
        fields,
        parts,
        attachments,
        inline,
    }
}

/// The value of the one field named `wanted`.
fn field(fields: &[(String, String)], wanted: &str) -> String {
    let values: Vec<&str> = fields
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(wanted))
        .map(|(_, value)| value.as_str())
        .collect();
    assert_eq!(values.len(), 1, "a part names its {wanted} once");
    values[0].to_owned()
}

/// The text of a message or of its first part: one part, or alternatives,
/// the HTML among them where it stands with the inline parts it shows,
/// which are put in `inline`.
fn text(
    fields: &[(String, String)],
    body: &str,
    inline: &mut Vec<(String, String, String, Vec<u8>)>,
) -> Vec<(String, String)> {
    let content_type = field(fields, "Content-Type");
    if !content_type.starts_with("multipart/") {
        return vec![part(fields, body)];
    }
    assert!(
        content_type.starts_with("multipart/alternative;"),
        "the text is one part or alternatives"
    );
    let mut parts = Vec::new();
    for (fields, body) in multipart(&content_type, body) {
        let content_type = field(&fields, "Content-Type");
        if !content_type.starts_with("multipart/related;") {
            parts.push(part(&fields, &body));
            continue;
        }
        // RFC 2387 §3: the root is the first part, unless `start` names
        // another, and `type` names its media type.
        assert!(
            !content_type.contains("start="),
            "the root is the first part"
        );
        let mut related = multipart(&content_type, &body).into_iter();
        let (root_fields, root_body) = related.next().expect("a related part has its root");
        let root = part(&root_fields, &root_body);
        assert!(
            content_type.contains(&format!("type=\"{}\"", root.0)),
            "the related part names its root's type"
        );
        assert_eq!(
            root.0, "text/html",
            "the root is the HTML that shows the rest"
        );
        parts.push(root);
        for (fields, body) in related {
            let (media, name, id, bytes) = attachment(&fields, &body);
            inline.push((
                media,
                name,
                id.expect("an inline part has its content id"),
                bytes,
            ));
        }
        assert!(
            !inline.is_empty(),
            "a related part holds more than its root"
        );
    }
    parts
}

fn fields(lines: &[&str]) -> Vec<(String, String)> {
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in lines {
        if line.starts_with([' ', '\t']) {
            assert!(
                !line.trim().is_empty(),
                "a folded line holds more than whitespace"
            );
            let (_, value) = fields.last_mut().expect("a folded line follows a field");
            value.push_str(line);
        } else {
            let (name, value) = line.split_once(':').expect("a field names itself");
            assert!(!name.is_empty(), "a field's name is not empty");
            assert!(
                name.bytes()
                    .all(|byte| (b'!'..=b'~').contains(&byte) && byte != b':'),
                "a field's name is printable ASCII"
            );
            fields.push((name.to_owned(), value.to_owned()));
        }
    }
    fields
        .into_iter()
        .map(|(name, value)| (name, value.trim_start_matches([' ', '\t']).to_owned()))
        .collect()
}

/// The parts of a multipart body, each its fields and its body.
fn multipart(content_type: &str, body: &str) -> Vec<(Vec<(String, String)>, String)> {
    let boundary = content_type
        .split_once("boundary=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(boundary, _)| boundary)
        .expect("a multipart type names its boundary");
    assert!(
        (1..=70).contains(&boundary.len()),
        "a boundary holds 1 to 70 characters"
    );
    let delimiter = format!("--{boundary}\r\n");
    let close = format!("\r\n--{boundary}--\r\n");
    let inside = body
        .strip_prefix(delimiter.as_str())
        .expect("the body starts at its first delimiter");
    let inside = inside
        .strip_suffix(close.as_str())
        .expect("the body ends at its close delimiter");
    inside
        .split(&format!("\r\n{delimiter}"))
        .map(|part| {
            assert!(
                !part.starts_with(&format!("--{boundary}"))
                    && !part.contains(&format!("\r\n--{boundary}")),
                "a part holds no delimiter"
            );
            let (head, body) = part.split_once("\r\n\r\n").expect("a part's header ends");
            let lines: Vec<&str> = head.split("\r\n").collect();
            (fields(&lines), body.to_owned())
        })
        .collect()
}

/// An attachment's media type, its name, which its two parameters give
/// alike, its content id where it is an inline part, and its bytes in
/// base64 decoded.
fn attachment(
    fields: &[(String, String)],
    body: &str,
) -> (String, String, Option<String>, Vec<u8>) {
    use base64::Engine as _;
    let id = fields
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("Content-ID"))
        .then(|| {
            let id = field(fields, "Content-ID");
            let inside = id
                .strip_prefix('<')
                .and_then(|id| id.strip_suffix('>'))
                .expect("a content id stands between angle brackets");
            assert!(
                !inside.contains(['<', '>', ' ', '\t']),
                "a content id is one msg-id"
            );
            inside.to_owned()
        });
    let field = |wanted: &str| field(fields, wanted);
    assert_eq!(
        fields.len(),
        if id.is_some() { 4 } else { 3 },
        "an attachment has three fields, and an inline part its content id too"
    );
    assert_eq!(field("Content-Transfer-Encoding"), "base64");
    let content_type = field("Content-Type");
    let (media, name) = content_type
        .split_once("; name=\"")
        .expect("a type names its file");
    let name = name.strip_suffix('"').expect("a name is quoted");
    let name = if name.starts_with("=?") {
        name.split(' ')
            .map(|word| decoded(word).expect("an encoded-word"))
            .collect::<String>()
    } else {
        name.to_owned()
    };
    let disposition = field("Content-Disposition");
    let filename = disposition
        .strip_prefix(if id.is_some() {
            "inline; "
        } else {
            "attachment; "
        })
        .expect("a part is disposed as an attachment, or inline where it has a content id");
    let filename = if let Some(quoted) = filename.strip_prefix("filename=\"") {
        quoted
            .strip_suffix('"')
            .expect("a filename is quoted")
            .to_owned()
    } else {
        extended(filename)
    };
    assert_eq!(name, filename, "both parameters name the same file");
    let mut bytes = Vec::new();
    if !body.is_empty() {
        let body = body.strip_suffix("\r\n").expect("base64 ends its line");
        for line in body.split("\r\n") {
            assert!(line.len() <= 76, "a line of base64 holds at most 76");
            bytes.extend(
                base64::engine::general_purpose::STANDARD
                    .decode(line)
                    .unwrap(),
            );
        }
    }
    (media.to_owned(), filename, id, bytes)
}

/// The name RFC 2231's `filename*` parameters write, joined and decoded.
fn extended(parameters: &str) -> String {
    let mut bytes = Vec::new();
    let single = parameters.strip_prefix("filename*=UTF-8''");
    let segments: Vec<&str> = match single {
        Some(value) => vec![value],
        None => parameters
            .split("; ")
            .enumerate()
            .map(|(at, segment)| {
                let prefix = format!("filename*{at}*=");
                let value = segment
                    .strip_prefix(&prefix)
                    .expect("segments are numbered");
                if at == 0 {
                    value
                        .strip_prefix("UTF-8''")
                        .expect("the first names its charset")
                } else {
                    value
                }
            })
            .collect(),
    };
    for value in segments {
        let mut rest = value.as_bytes();
        while let Some((&byte, after)) = rest.split_first() {
            if byte == b'%' {
                let hex = std::str::from_utf8(&after[..2]).unwrap();
                bytes.push(u8::from_str_radix(hex, 16).unwrap());
                rest = &after[2..];
            } else {
                assert!(
                    byte.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&byte),
                    "an RFC 2231 value holds attr-chars"
                );
                bytes.push(byte);
                rest = after;
            }
        }
    }
    String::from_utf8(bytes).expect("a name is UTF-8")
}

fn part(fields: &[(String, String)], body: &str) -> (String, String) {
    let field = |wanted: &str| {
        fields
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
            .map_or_else(
                || panic!("a part names its {wanted}"),
                |(_, value)| value.clone(),
            )
    };
    let media = field("Content-Type");
    assert_eq!(field("Content-Transfer-Encoding"), "quoted-printable");
    let (media, charset) = media
        .split_once("; ")
        .expect("a text part names its charset");
    assert_eq!(charset, "charset=utf-8");
    (media.to_owned(), quoted_printable(body))
}

/// `body` decoded from quoted-printable (RFC 2045 §6.7).
pub fn quoted_printable(body: &str) -> String {
    let body = body
        .strip_suffix("\r\n")
        .expect("a body ends its last line");
    let mut bytes = Vec::new();
    for line in body.split("\r\n") {
        assert!(
            line.len() <= 76,
            "an encoded line holds at most 76 characters"
        );
        let (line, soft) = match line.strip_suffix('=') {
            Some(line) => (line, true),
            None => (line, false),
        };
        if !soft {
            assert!(
                !line.ends_with([' ', '\t']),
                "no whitespace ends a line as itself"
            );
        }
        let mut rest = line.as_bytes();
        while let Some((&byte, after)) = rest.split_first() {
            if byte == b'=' {
                let hex = std::str::from_utf8(after.get(..2).expect("two digits")).unwrap();
                assert!(
                    hex.bytes()
                        .all(|digit| matches!(digit, b'0'..=b'9' | b'A'..=b'F')),
                    "= is followed by two upper-case hexadecimal digits"
                );
                bytes.push(u8::from_str_radix(hex, 16).unwrap());
                rest = &after[2..];
            } else {
                bytes.push(byte);
                rest = after;
            }
        }
        if !soft {
            bytes.extend_from_slice(b"\r\n");
        }
    }
    String::from_utf8(bytes).expect("the body is UTF-8")
}

/// `value` as unstructured text (RFC 5322 §3.2.5), its encoded-words decoded
/// and the whitespace between two of them dropped (RFC 2047 §6.2).
pub fn unstructured(value: &str) -> String {
    let mut text = String::new();
    let mut after_word = false;
    for (at, token) in value.split(' ').enumerate() {
        assert!(
            value.is_empty() || !token.is_empty(),
            "one space between tokens"
        );
        let word = decoded(token);
        if at > 0 && !(after_word && word.is_some()) {
            text.push(' ');
        }
        after_word = word.is_some();
        text.push_str(word.as_deref().unwrap_or(token));
    }
    text
}

/// `token` decoded where it is an encoded-word (RFC 2047 §2, §4.2).
pub fn decoded(token: &str) -> Option<String> {
    let text = token.strip_prefix("=?")?.strip_suffix("?=")?;
    let (charset, rest) = text.split_once('?')?;
    let (encoding, encoded) = rest.split_once('?')?;
    assert!(
        token.len() <= 75,
        "an encoded-word holds at most 75 characters"
    );
    assert_eq!(charset, "UTF-8");
    assert_eq!(encoding, "Q");
    assert!(
        encoded
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!*+-/=_".contains(&byte)),
        "Q text in a phrase holds only what RFC 2047 §5(3) allows"
    );
    let mut bytes = Vec::new();
    let mut rest = encoded.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        match byte {
            b'=' => {
                let hex = std::str::from_utf8(after.get(..2).expect("two digits")).unwrap();
                bytes.push(u8::from_str_radix(hex, 16).expect("hexadecimal"));
                rest = &after[2..];
            }
            b'_' => {
                bytes.push(b' ');
                rest = after;
            }
            _ => {
                bytes.push(byte);
                rest = after;
            }
        }
    }
    Some(String::from_utf8(bytes).expect("each encoded-word holds whole characters"))
}

/// `value` as an address list (RFC 5322 §3.4): each mailbox's display name,
/// from one quoted string or a run of encoded-words, and its address.
pub fn mailboxes(value: &str) -> Vec<Seen> {
    let mut seen = Vec::new();
    let mut name: Option<String> = None;
    let mut rest = value;
    loop {
        rest = rest.trim_start_matches(' ');
        if rest.is_empty() {
            assert!(name.is_none(), "a name is followed by its address");
            return seen;
        }
        if let Some(quoted) = rest.strip_prefix('"') {
            let (quoted, after) = quoted.split_once('"').expect("a quoted string ends");
            assert!(!quoted.contains('\\'), "a name needs no escape");
            assert!(name.is_none(), "a name is one quoted string");
            name = Some(quoted.to_owned());
            rest = after;
        } else if rest.starts_with("=?") {
            let end = rest.find(' ').unwrap_or(rest.len());
            let word = decoded(&rest[..end]).expect("an encoded-word");
            name.get_or_insert_with(String::new).push_str(&word);
            rest = &rest[end..];
        } else {
            let angled = rest
                .strip_prefix('<')
                .expect("an address stands between angle brackets");
            let (address, after) = angled.split_once('>').expect("an angle address ends");
            assert!(
                !address.is_empty()
                    && address.chars().all(|character| {
                        if character.is_ascii() {
                            ('!'..='~').contains(&character) && !"<>,\"()[]\\;:".contains(character)
                        } else {
                            !character.is_control() && !character.is_whitespace()
                        }
                    }),
                "an address holds no space, quote or delimiter"
            );
            seen.push((name.take(), address.to_owned()));
            rest = after.strip_prefix(',').unwrap_or_else(|| {
                assert!(
                    after.trim_start().is_empty(),
                    "mailboxes are joined by commas"
                );
                after
            });
        }
    }
}

/// `text` as its lines read back: each ended by CRLF, LF or CR written as
/// CRLF, the last ended where the text does not end one.
pub fn as_lines(text: &str) -> String {
    let mut text = text.replace("\r\n", "\n").replace('\r', "\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.replace('\n', "\r\n")
}
