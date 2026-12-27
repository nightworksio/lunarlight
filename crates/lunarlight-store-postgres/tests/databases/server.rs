//! A server that speaks enough of Postgres's protocol to be connected to and
//! asked the questions of one test, so that the default run needs no database.
//! What a real one does is in `live.rs`.

use std::sync::{Arc, Mutex};

use rustls::ServerConfig;
use rustls::pki_types::PrivatePkcs8KeyDer;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

/// What the server answers one statement with.
#[derive(Debug, Clone, Default)]
pub struct Reply {
    /// How many parameters it has.
    pub parameters: i16,
    /// The columns it returns, by the number of their type.
    pub columns: Vec<i32>,
    /// The one row it returns, where it returns any.
    pub row: Vec<Option<Vec<u8>>>,
    /// The word for what it did, with the count. As the reply to `STANDBY`,
    /// what the server says of being one as it takes a login, `off` where there
    /// is no such reply, and nothing where the word is empty.
    pub tag: &'static str,
    /// When it fails, and with which code and constraint.
    pub fails: Option<(When, &'static str, Option<&'static str>)>,
}

/// When a statement fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// As it is read.
    Read,
    /// As it runs.
    Run,
    /// The connection closes as it is read.
    ClosedReading,
    /// The connection closes as it runs.
    Closed,
    /// Nothing is answered from then on, and the connection stays open. As
    /// the reply to `LOGIN`, the login itself is never answered, and as the
    /// reply to `CHECK`, the first check of the connection is not.
    Silent,
    /// The database ends the connection as it runs: it is answered with a
    /// fatal error, and the connection closes.
    Terminated,
    /// It runs, and the database ends the connection once the transaction is
    /// over: whatever the client sends next is answered with a fatal error,
    /// and the connection closes.
    Ending,
}

/// What a server was sent: each startup message, each text of SQL and each bound
/// value, as text.
pub type Sent = Arc<Mutex<Vec<String>>>;

/// The code every login is refused with from now on, or nothing where every
/// login is taken, as the reply to `LOGIN` says.
pub type Logins = Arc<Mutex<Option<&'static str>>>;

/// How the server takes a connection.
pub enum Door {
    /// In plain text.
    Plain,
    /// Over TLS, with this certificate.
    Tls(TlsAcceptor),
}

/// `der` in PEM, which the tool that makes certificates writes only with a feature
/// that brings more crates.
fn pem(der: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = "-----BEGIN CERTIFICATE-----\n".to_owned();
    for group in der.chunks(3) {
        let byte = |at: usize| u32::from(group.get(at).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for (at, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            let digit = DIGITS[(bits >> shift & 63) as usize];
            text.push(if at > group.len() {
                '='
            } else {
                char::from(digit)
            });
        }
    }
    text + "\n-----END CERTIFICATE-----\n"
}

/// A certificate for `localhost` and `127.0.0.1` in PEM, and a door that has
/// it. Tests name the address the server listens on (see [`serving`]), and
/// its certificate holds it as an IP address, as a client checks one.
pub fn certified() -> (String, Door) {
    let names = ["localhost".to_owned(), "127.0.0.1".to_owned()];
    let made = rcgen::generate_simple_self_signed(names).unwrap();
    let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![made.cert.der().clone()], key.into())
        .unwrap();
    (pem(made.cert.der()), Door::Tls(Arc::new(config).into()))
}

/// Serves `replies` by the text of their statement, and answers the port and what
/// was sent.
///
/// Each connection is served on its own, so that one left open, as one that has
/// gone silent is, does not keep the next from being answered.
pub async fn serve(door: Door, replies: Vec<(&'static str, Reply)>) -> (u16, Sent) {
    let (port, sent, _) = serving(door, replies).await;
    (port, sent)
}

/// As [`serve`], with the logins it refuses from then on.
///
/// It listens on `127.0.0.1` alone, so a test names that address: where
/// `localhost` is also `::1`, as on macOS, a client tries each address and
/// answers with the last one's error, from the address nothing listens on.
pub async fn serving(door: Door, replies: Vec<(&'static str, Reply)>) -> (u16, Sent, Logins) {
    let logins = Logins::default();
    let refusing = Arc::clone(&logins);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let sent = Sent::default();
    let told = Arc::clone(&sent);
    let replies = Arc::new(replies);
    let door = Arc::new(door);
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let (door, replies, told) =
                (Arc::clone(&door), Arc::clone(&replies), Arc::clone(&told));
            let refused = *refusing.lock().unwrap();
            // A connection that breaks off is the client's to tell of.
            tokio::spawn(async move {
                match &*door {
                    Door::Plain => drop(served(stream, &replies, &told, refused).await),
                    Door::Tls(acceptor) => {
                        let mut asked = [0; 8];
                        stream.read_exact(&mut asked).await.unwrap();
                        stream.write_all(b"S").await.unwrap();
                        if let Ok(stream) = acceptor.accept(stream).await {
                            drop(served(stream, &replies, &told, refused).await);
                        }
                    }
                }
            });
        }
    });
    (port, sent, logins)
}

fn message(kind: u8, body: &[u8]) -> Vec<u8> {
    let length = i32::try_from(body.len() + 4).unwrap().to_be_bytes();
    [&[kind], &length[..], body].concat()
}

fn short(length: usize) -> [u8; 2] {
    i16::try_from(length).unwrap().to_be_bytes()
}

/// An error, with a message, a detail and a hint that have what no error may
/// tell in them.
fn error(code: &str, constraint: Option<&str>) -> Vec<u8> {
    let constraint = constraint.map_or_else(String::new, |name| format!("n{name}\0"));
    let detail = "DKey (id)=(a value) already exists.\0";
    let hint = "HGive an id other than a value.\0";
    let body = format!("SERROR\0C{code}\0M\"a value\" is wrong\0{detail}{hint}{constraint}\0");
    message(b'E', body.as_bytes())
}

/// The error a database ends a connection with, as an administrator's
/// `pg_terminate_backend` has it do.
fn fatal(code: &str) -> Vec<u8> {
    let body = format!(
        "SFATAL\0VFATAL\0C{code}\0Mterminating connection due to administrator command\0\0"
    );
    message(b'E', body.as_bytes())
}

fn described(reply: &Reply) -> Vec<u8> {
    let mut parameters = reply.parameters.to_be_bytes().to_vec();
    for _ in 0..reply.parameters {
        parameters.extend(25_i32.to_be_bytes());
    }
    [message(b't', &parameters), rows_of(reply)].concat()
}

/// The columns of the rows `reply` returns, or that it returns none.
fn rows_of(reply: &Reply) -> Vec<u8> {
    let mut columns = short(reply.columns.len()).to_vec();
    for kind in &reply.columns {
        columns.extend(b"c\0\0\0\0\0\0\0");
        columns.extend(kind.to_be_bytes());
        columns.extend([0xff, 0xff, 0, 0, 0, 0, 0, 1]);
    }
    if reply.columns.is_empty() {
        message(b'n', &[])
    } else {
        message(b'T', &columns)
    }
}

/// What the server says of being a standby as it takes a login, as the reply to
/// `STANDBY` has it.
fn standing(replies: &[(&'static str, Reply)]) -> Vec<u8> {
    let said = replies.iter().find(|(text, _)| *text == "STANDBY");
    match said.map_or("off", |(_, reply)| reply.tag) {
        "" => Vec::new(),
        said => message(b'S', format!("in_hot_standby\0{said}\0").as_bytes()),
    }
}

fn ran(reply: &Reply) -> Vec<u8> {
    let mut answer = Vec::new();
    if !reply.row.is_empty() {
        let mut row = short(reply.row.len()).to_vec();
        for value in &reply.row {
            let length = value
                .as_ref()
                .map_or(-1, |value| i32::try_from(value.len()).unwrap());
            row.extend(length.to_be_bytes());
            row.extend(value.iter().flatten());
        }
        answer = message(b'D', &row);
    }
    answer.extend(message(b'C', format!("{}\0", reply.tag).as_bytes()));
    answer
}

/// The values a `Bind` message has, each with its format: 0 is text.
fn bound(body: &[u8]) -> Vec<String> {
    let mut rest = &body[body.iter().position(|byte| *byte == 0).unwrap() + 1..];
    rest = &rest[rest.iter().position(|byte| *byte == 0).unwrap() + 1..];
    let count = usize::from(rest[1]);
    let formats: Vec<u8> = (0..count).map(|index| rest[2 + 2 * index + 1]).collect();
    rest = &rest[2 + 2 * count + 2..];
    let mut values = Vec::new();
    for format in formats {
        let length = i32::from_be_bytes(rest[..4].try_into().unwrap());
        rest = &rest[4..];
        let Ok(length) = usize::try_from(length) else {
            values.push(format!("{format} null"));
            continue;
        };
        values.push(format!(
            "{format} {}",
            String::from_utf8_lossy(&rest[..length])
        ));
        rest = &rest[length..];
    }
    values
}

/// Takes a login that the client proves with a password, and refuses it.
async fn refused(
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
    code: &str,
    sent: &Sent,
) -> std::io::Result<()> {
    let ways = [&10_i32.to_be_bytes()[..], b"SCRAM-SHA-256\0\0"].concat();
    stream.write_all(&message(b'R', &ways)).await?;
    stream.flush().await?;
    stream.read_u8().await?;
    let proof = told(stream).await?;
    sent.lock()
        .unwrap()
        .push(String::from_utf8_lossy(&proof).replace('\0', " "));
    stream.write_all(&error(code, None)).await?;
    stream.flush().await
}

/// Reads what the client sends and answers none of it, until it closes the
/// connection.
async fn unanswered(stream: &mut (impl AsyncRead + Unpin)) -> std::io::Result<()> {
    let mut rest = Vec::new();
    stream.read_to_end(&mut rest).await.map(drop)
}

/// What a message holds, which its length stands before.
async fn told(stream: &mut (impl AsyncRead + Unpin)) -> std::io::Result<Vec<u8>> {
    let length = usize::try_from(stream.read_i32().await?).unwrap();
    let mut body = vec![0; length - 4];
    stream.read_exact(&mut body).await?;
    Ok(body)
}

/// Reads the startup message and answers the login, and whether it was
/// taken: refused with `refused_with` where that is a code, or as the reply to
/// `LOGIN` says.
async fn logged_in(
    stream: &mut (impl AsyncRead + AsyncWrite + Unpin),
    replies: &[(&'static str, Reply)],
    sent: &Sent,
    refused_with: Option<&'static str>,
) -> std::io::Result<bool> {
    let startup = told(stream).await?;
    sent.lock()
        .unwrap()
        .push(String::from_utf8_lossy(&startup[4..]).replace('\0', " "));
    let login = replies
        .iter()
        .find_map(|(text, reply)| reply.fails.filter(|_| *text == "LOGIN"));
    match (refused_with, login) {
        (None, Some((When::Silent, ..))) => unanswered(stream).await?,
        (Some(code), _) | (None, Some((_, code, _))) => refused(stream, code, sent).await?,
        (None, None) => return Ok(true),
    }
    Ok(false)
}

/// What a message that is no part of a statement is answered with: that the
/// server is ready, but for a check of the connection, which is a Sync with
/// no statement since the last, where the reply to `CHECK` names an error.
fn readied(kind: u8, stated: &mut bool, replies: &[(&'static str, Reply)]) -> Vec<u8> {
    let ready = message(b'Z', b"I");
    if kind != b'S' || std::mem::replace(stated, false) {
        return ready;
    }
    match checked(replies) {
        Some((_, code, constraint)) => [error(code, constraint), ready].concat(),
        None => ready,
    }
}

/// Whether the reply to `CHECK` says a check of the connection goes
/// unanswered.
fn unchecked(replies: &[(&'static str, Reply)]) -> bool {
    checked(replies).is_some_and(|(when, ..)| when == When::Silent)
}

/// How the reply to `CHECK` says a check of the connection fails.
fn checked(
    replies: &[(&'static str, Reply)],
) -> Option<(When, &'static str, Option<&'static str>)> {
    replies
        .iter()
        .find_map(|(text, reply)| reply.fails.filter(|_| *text == "CHECK"))
}

async fn served(
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    replies: &[(&'static str, Reply)],
    sent: &Sent,
    refused_with: Option<&'static str>,
) -> std::io::Result<()> {
    if !logged_in(&mut stream, replies, sent, refused_with).await? {
        return Ok(());
    }
    let ready = message(b'Z', b"I");
    stream
        .write_all(&[message(b'R', &[0; 4]), standing(replies), ready.clone()].concat())
        .await?;
    // The reply to the statement read, whether it failed, and whether a
    // statement was sent since the last Sync.
    let (mut reply, mut failed, mut stated) = (Reply::default(), false, false);
    // A connection is closed once what the client sent with the statement is
    // read: one closed with bytes left unread ends with a reset, which is sent
    // once and may be lost, where a close is sent again until it arrives.
    let mut closing = false;
    // The fatal error the connection is ended with once what was sent with the
    // statement is read.
    let mut terminating = None;
    // Whether the transaction runs a statement after which the connection is
    // ended, and whether it is over.
    let (mut ending, mut over) = (false, false);
    loop {
        let kind = match stream.read_u8().await {
            Ok(kind) => kind,
            Err(end) => {
                sent.lock().unwrap().push(format!("the end: {end}"));
                return Ok(());
            }
        };
        let body = told(&mut stream).await?;
        if over {
            stream.write_all(&fatal("57P01")).await?;
            return stream.flush().await;
        }
        if (failed || closing || terminating.is_some()) && kind != b'S' {
            continue;
        }
        let answer = match kind {
            b'P' | b'Q' => {
                stated |= kind == b'P';
                let text = String::from_utf8(body).unwrap();
                let sql = text.split('\0').nth(usize::from(kind == b'P')).unwrap();
                sent.lock().unwrap().push(sql.to_owned());
                let known = replies.iter().find(|(known, _)| *known == sql);
                reply = known.map(|(_, reply)| reply.clone()).unwrap_or_default();
                match (kind, reply.fails) {
                    (b'Q', Some((_, code, constraint))) => {
                        [error(code, constraint), ready.clone()].concat()
                    }
                    (b'Q', None) if !reply.columns.is_empty() => {
                        [rows_of(&reply), ran(&reply), ready.clone()].concat()
                    }
                    (b'Q', None) => {
                        over = ending && sql == "COMMIT";
                        [message(b'C', b"BEGIN\0"), ready.clone()].concat()
                    }
                    (_, Some((When::Read, code, constraint))) => {
                        failed = true;
                        error(code, constraint)
                    }
                    (_, Some((When::ClosedReading, ..))) => {
                        closing = true;
                        continue;
                    }
                    (_, Some((When::Silent, ..))) => return unanswered(&mut stream).await,
                    _ => message(b'1', &[]),
                }
            }
            b'D' => described(&reply),
            b'B' => {
                sent.lock().unwrap().extend(bound(&body));
                message(b'2', &[])
            }
            b'E' => match reply.fails {
                Some((When::Closed, ..)) => {
                    closing = true;
                    continue;
                }
                Some((When::Terminated, code, _)) => {
                    terminating = Some(code);
                    continue;
                }
                Some((When::Ending, ..)) => {
                    ending = true;
                    ran(&reply)
                }
                Some((_, code, constraint)) => {
                    failed = true;
                    error(code, constraint)
                }
                None => ran(&reply),
            },
            b'C' => message(b'3', &[]),
            // It is about to close the connection, and reads no answer.
            b'X' => continue,
            b'S' if closing => return Ok(()),
            b'S' if !stated && unchecked(replies) => return unanswered(&mut stream).await,
            b'S' if terminating.is_some() => {
                stream.write_all(&fatal(terminating.unwrap())).await?;
                return stream.flush().await;
            }
            _ => {
                failed = false;
                readied(kind, &mut stated, replies)
            }
        };
        stream.write_all(&answer).await?;
        stream.flush().await?;
    }
}
