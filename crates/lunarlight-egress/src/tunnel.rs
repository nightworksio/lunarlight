//! A tunnel asked for with HTTP's `CONNECT`, read, judged and answered.
//!
//! A service that has no route off its host reaches outside only through a
//! proxy it is handed: it asks for a tunnel to a host's port with `CONNECT`
//! (RFC 9110, section 9.3.6), and runs its own TLS to that host through it,
//! so nothing in the proxy reads what the tunnel carries. What the proxy
//! decides is where a tunnel may go, and that is decided here, by the policy
//! a request and a dial pass and by no second one: the host list before
//! anything is looked up, then the name, looked up once and refused where
//! any address it stands for is internal, and the addresses that passed
//! written onto the dial. The tunnel connects to those addresses, never to
//! the name, so the name is not asked again and cannot stand for somewhere
//! else a moment later.
//!
//! Nothing here reads a socket or writes one. [`Tunnels::read`] is handed
//! the bytes received so far and says whether they are a whole head, what
//! it asks for or why it is refused; [`Egress::tunnelling`] judges what it
//! asks for; and [`OPENED`] and [`TunnelError::answer`] are the bytes to answer
//! with. The caller connects, copies each side to the other, and hands the
//! host first whatever the client sent after the head.
//!
//! A tunnel goes only to the ports it is allowed to: RFC 9110 asks a proxy
//! to keep `CONNECT` to a set of known ports, since a tunnel to any port
//! turns the proxy into a relay for mail, databases and whatever else
//! listens. HTTPS's port is the one allowed unless the caller says others.
//!
//! Who may ask is said with the ports, by [`Admits`]: anyone, or whoever
//! sends one of the logins it holds. A client without one is refused before
//! its target is read, and told how to say who it is and nothing else.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_http::base::{AuthorityError, has_login, host_and_port};
use lunarlight_http::{
    Headers, HostNameError, ShownHeaders, UnansweredKind, UnconnectedKind, is_token,
};
use lunarlight_said::{Message, Sentence};
use lunarlight_secret::REDACTED;
use lunarlight_socket::{Dial, DialError, SocketError};

use crate::egress::Egress;
use crate::login::Admits;
use crate::messages;
use crate::outward::InwardError;
use crate::resolver::Resolver;

/// What a tunnel opened is answered with: a `2xx` to a `CONNECT` has no
/// content and no length, and every byte after it is the tunnel's.
pub const OPENED: &[u8] = b"HTTP/1.1 200 Connection established\r\n\r\n";

/// Where a request's head ends: the empty line after its fields.
const END: &[u8] = b"\r\n\r\n";

/// The line end of HTTP/1.1, the one a head is read with.
const LINE_END: &str = "\r\n";

/// How a client that is not let in is asked who it is (RFC 9110, section
/// 11.7.1): HTTP Basic, whose realm RFC 7617 has it name, and whose
/// `charset` tells a client to write a login in UTF-8, as it is compared.
const CHALLENGE: &str = "Proxy-Authenticate: Basic realm=\"proxy\", charset=\"UTF-8\"\r\n";

/// The method that asks for a tunnel.
const CONNECT: &str = "CONNECT";

/// HTTPS's port, the one a tunnel goes to unless the caller allows others.
const HTTPS: u16 = 443;

/// Who may ask for a tunnel, the ports it may be opened to, and how long a
/// request's head may be.
///
/// Its `Debug` shows no login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tunnels {
    admits: Admits,
    ports: BTreeSet<u16>,
    most: usize,
    hostless: bool,
    shown: ShownHeaders,
}

impl Tunnels {
    /// The most bytes of a head read before it is refused, where the caller
    /// sets no other: a `CONNECT` is one line and a few fields, and a head
    /// longer than this is somebody filling the proxy's memory.
    pub const MOST_HEAD: usize = 8 * 1024;

    /// The most bytes of a head a caller may have read, whatever it asks
    /// [`within`](Self::within) for. [`read`](Self::read) is handed every
    /// byte received so far and searches them from the first for where
    /// the head ends, so a client that sends a byte at a time costs a
    /// search of all it sent for each: this bounds that work as well as
    /// the memory.
    pub const MOST_ALLOWED: usize = 64 * 1024;

    /// Tunnels to HTTPS's port, 443, alone, for those `admits` lets in: what
    /// a service asks for to reach a host over TLS of its own.
    #[must_use]
    pub fn https(admits: Admits) -> Self {
        Self::to([HTTPS], admits)
    }

    /// Tunnels to `ports` alone, for those `admits` lets in. No port at all
    /// lets no tunnel through: a list that came out empty is a mistake, and
    /// reading it as any port would open them all.
    #[must_use]
    pub fn to(ports: impl IntoIterator<Item = u16>, admits: Admits) -> Self {
        Self {
            admits,
            ports: ports.into_iter().collect(),
            most: Self::MOST_HEAD,
            hostless: false,
            shown: ShownHeaders::STANDARD,
        }
    }

    /// The same, with a request of HTTP/1.1 read that has no `Host`, as some
    /// clients ask for a tunnel without one.
    ///
    /// RFC 9112 has a server refuse one, so a request is read two ways by no
    /// two servers. A tunnel goes where its target says and its `Host` is
    /// read by nobody, so nothing is read two ways here. A `Host` that does
    /// come is held to the same rules: one, whose value is a host.
    #[must_use]
    pub fn without_host(self) -> Self {
        Self {
            hostless: true,
            ..self
        }
    }

    /// The same, with a request's head read to `most` bytes before it is
    /// refused, the empty lines before it and the one that ends it
    /// included, and to no more than [`MOST_ALLOWED`](Self::MOST_ALLOWED)
    /// however many `most` says.
    #[must_use]
    pub fn within(self, most: usize) -> Self {
        Self {
            most: most.min(Self::MOST_ALLOWED),
            ..self
        }
    }

    /// The same, with the headers of a request that are shown where it is
    /// printed being those of `shown`, rather than the
    /// [standard](ShownHeaders::STANDARD) ones.
    #[must_use]
    pub fn showing(self, shown: ShownHeaders) -> Self {
        Self { shown, ..self }
    }

    /// The ports a tunnel may be opened to, in order.
    pub fn ports(&self) -> impl Iterator<Item = u16> + '_ {
        self.ports.iter().copied()
    }

    /// The most bytes of a head that are read.
    #[must_use]
    pub const fn most(&self) -> usize {
        self.most
    }

    /// The tunnel `received` asks for, where it holds a whole head, or
    /// nothing where the head has not ended yet and more is to be read.
    ///
    /// `received` is every byte the client sent so far, from the first.
    /// A head is HTTP/1.1's: a request line, its fields, each line ended by
    /// `\r\n`, and an empty line; any empty lines before the request line
    /// are passed over, as RFC 9112 asks. What follows the head is the
    /// client's first bytes through the tunnel, a TLS hello as a rule,
    /// from [`Tunnel::head`] on.
    ///
    /// It is read strictly. A line ended by a bare `\r` or `\n`, a field
    /// folded onto a second line, a space before a field's colon and a
    /// byte that is no UTF-8 are each refused, as RFC 9112 lets a server
    /// refuse them: nothing past the head is HTTP, so nothing is gained by
    /// reading a head two ways.
    ///
    /// A client that is not let in is refused as soon as its head is known
    /// to be a `CONNECT` of HTTP/1, before its target is read, so it learns
    /// neither which ports are allowed nor anything the policy says.
    ///
    /// # Errors
    ///
    /// Where the head is no request, longer than [`most`](Self::most),
    /// of another version of HTTP, of another method, from a client that is
    /// not let in, names no host and port as `CONNECT` names them, or a port
    /// not allowed, has no `Host`, unless it may be [left
    /// out](Self::without_host), or two of them, or carries content, as
    /// [`TunnelError`] says.
    pub fn read(&self, received: &[u8]) -> Result<Option<Tunnel>, TunnelError> {
        let start = blank_lines(received);
        let Some(found) = received
            .get(start..)
            .and_then(|rest| rest.windows(END.len()).position(|window| window == END))
        else {
            return if received.len() >= self.most {
                Err(TunnelError::TooLong)
            } else {
                Ok(None)
            };
        };
        let lines_end = start.saturating_add(found);
        // The head ends after its empty line, within what was received.
        let head = lines_end.saturating_add(END.len());
        if head > self.most {
            return Err(TunnelError::TooLong);
        }
        let lines = received.get(start..lines_end).unwrap_or_default();
        let text = std::str::from_utf8(lines).map_err(|_| TunnelError::Head)?;
        let mut lines = text.split(LINE_END);
        let asked = Line::read(lines.next().unwrap_or_default())?;
        let fields = lines.map(field).collect::<Result<Vec<_>, _>>()?;
        if asked.major != b'1' {
            return Err(TunnelError::Version);
        }
        if asked.method != CONNECT {
            return Err(TunnelError::Method);
        }
        let fields = self.admits.admitted(fields).ok_or(TunnelError::Login)?;
        let dial = target(asked.target)?;
        hosted(&fields, self.hostless || asked.minor == b'0')?;
        let content = ["content-length", "transfer-encoding"];
        if fields
            .iter()
            .any(|(name, _)| content.iter().any(|one| name.eq_ignore_ascii_case(one)))
        {
            return Err(TunnelError::Content);
        }
        if !self.ports.contains(&dial.port()) {
            return Err(TunnelError::UnlistedPort {
                host: dial.host().to_owned(),
                port: dial.port(),
            });
        }
        Ok(Some(Tunnel {
            dial,
            head,
            headers: Headers::received_showing(fields, &self.shown),
        }))
    }
}

/// How many bytes of empty lines `received` opens with.
fn blank_lines(received: &[u8]) -> usize {
    let mut at = 0_usize;
    while received
        .get(at..)
        .is_some_and(|rest| rest.starts_with(LINE_END.as_bytes()))
    {
        at = at.saturating_add(LINE_END.len());
    }
    at
}

/// A request line, read: `method SP request-target SP HTTP-version`.
struct Line<'h> {
    method: &'h str,
    target: &'h str,
    major: u8,
    minor: u8,
}

impl<'h> Line<'h> {
    /// `line` read, with each part one space from the next, the method a
    /// token and the version `HTTP/` a digit, a point and a digit.
    fn read(line: &'h str) -> Result<Self, TunnelError> {
        let mut parts = line.split(' ');
        let (Some(method), Some(target), Some(version), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(TunnelError::Head);
        };
        let digits =
            version
                .strip_prefix("HTTP/")
                .map(str::as_bytes)
                .and_then(|digits| match digits {
                    [major, b'.', minor] if major.is_ascii_digit() && minor.is_ascii_digit() => {
                        Some((*major, *minor))
                    }
                    _ => None,
                });
        let Some((major, minor)) = digits else {
            return Err(TunnelError::Head);
        };
        let graphic = !target.is_empty() && target.bytes().all(|byte| byte.is_ascii_graphic());
        if !is_token(method) || !graphic {
            return Err(TunnelError::Head);
        }
        Ok(Self {
            method,
            target,
            major,
            minor,
        })
    }
}

/// A field line read as its name and its value, the space around the value
/// left out.
fn field(line: &str) -> Result<(&str, &str), TunnelError> {
    // A line that opens with a space or a tab is folded onto the field
    // before it, which RFC 9112 lets a server refuse, and a name with a
    // space before its colon is refused by its rule.
    let (name, value) = line.split_once(':').ok_or(TunnelError::Head)?;
    let value = value.trim_matches([' ', '\t']);
    match Headers::malformed(name, value) {
        None => Ok((name, value)),
        Some(_) => Err(TunnelError::Head),
    }
}

/// The dial `target` asks for: a host and a port, as `CONNECT` names them
/// (RFC 9112, section 3.2.3), and nothing else of a URL.
fn target(target: &str) -> Result<Dial, TunnelError> {
    // A login is refused as a request's URL that names one is: readers
    // disagree about where it ends and the host begins, and a credential
    // for the proxy goes in `Proxy-Authorization`.
    if has_login(&format!("//{target}")) {
        return Err(TunnelError::Inward(InwardError::Addressed));
    }
    if target.contains(['/', '?', '#']) {
        return Err(TunnelError::Target);
    }
    let (host, port) = host_and_port(target).map_err(|why| match why {
        AuthorityError::Port => TunnelError::Port,
        _ => TunnelError::Target,
    })?;
    // No port is assumed: RFC 9110 has a client name it, and a server
    // refuse one that does not, or names an empty or invalid one. A dial
    // refuses port 0 before it reads the host.
    let port = port.ok_or(TunnelError::Port)?;
    Dial::plain(host, port).map_err(|why| match why {
        DialError::Host(why) => TunnelError::Host(why),
        _ => TunnelError::Port,
    })
}

/// Nothing where `fields` hold the `Host` a request asks for: one, or none
/// where it is `optional`, as it is before HTTP/1.1, whose value is a host
/// and maybe a port (RFC 9112, section 3.2).
fn hosted(fields: &[(&str, &str)], optional: bool) -> Result<(), TunnelError> {
    let hosts: Vec<&str> = fields
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map(|(_, value)| *value)
        .collect();
    let counted = match hosts.len() {
        0 => optional,
        1 => true,
        _ => false,
    };
    if counted && hosts.iter().all(|host| host_and_port(host).is_ok()) {
        Ok(())
    } else {
        Err(TunnelError::HostHeader)
    }
}

/// A tunnel a client asked for: where it goes, how long the head that asked
/// for it is, and the head's fields.
///
/// Its `Debug` shows each field's value redacted, `Proxy-Authorization`'s
/// among them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tunnel {
    dial: Dial,
    head: usize,
    headers: Headers,
}

impl Tunnel {
    /// Where the tunnel goes: a host and a port, opened plain, since what it
    /// carries is the client's own TLS. Once judged by
    /// [`Egress::tunnelling`], it is held to the addresses its host was
    /// checked against, where the policy checks names, and the tunnel is
    /// connected to one of those or to nothing.
    #[must_use]
    pub const fn dial(&self) -> &Dial {
        &self.dial
    }

    /// The bytes of the head, from the first byte received: everything
    /// after them the client sent through the tunnel, and the host is
    /// handed it first once the tunnel is open.
    #[must_use]
    pub const fn head(&self) -> usize {
        self.head
    }

    /// The head's fields, each value held as a secret unless its field is
    /// one that is [shown](Tunnels::showing). A `Proxy-Authorization` is among them only where
    /// [`Admits::Anyone`] let the client in: a login that was asked for was
    /// read, and goes no further.
    #[must_use]
    pub const fn headers(&self) -> &Headers {
        &self.headers
    }
}

impl<C, R: Resolver> Egress<C, R> {
    /// `tunnel`, as the policy lets it be opened, or why it may not be:
    /// judged as a dial to its host and port is, by
    /// [`dialing`](Self::dialing), and held to the addresses its host was
    /// checked against where the policy checks names. Where it leaves names
    /// unchecked or allows internal addresses, the dial is held to none, and
    /// whoever connects looks the name up itself.
    ///
    /// # Errors
    ///
    /// Where the policy does not let it be made, as [`InwardError`] says, in a
    /// [`TunnelError::Inward`].
    pub async fn tunnelling(&self, tunnel: Tunnel) -> Result<Tunnel, TunnelError> {
        let Tunnel {
            dial,
            head,
            headers,
        } = tunnel;
        let dial = self.dialing(dial).await.map_err(TunnelError::Inward)?;
        Ok(Tunnel {
            dial,
            head,
            headers,
        })
    }
}

/// Why a tunnel is not opened, and the answer that says so.
///
/// Each says it by its kind and its status, and its answer's body says it
/// in a sentence. A refusal that came of what the host stands for, an
/// internal address, one of this host's own, none or a name the resolver
/// could not look up, is answered alike, `403` and one sentence, and only
/// [`kind`](Self::kind) tells them apart, for the proxy's own log: whoever
/// asked for the tunnel would otherwise learn which names stand for the
/// network's inside, one name at a time, and what the resolver said may
/// name the network's nameservers.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TunnelError {
    /// The head is no HTTP/1 request: a line not ended by `\r\n`, a request
    /// line that is not three parts one space apart, a field that is no
    /// name, colon and value, a field folded onto a second line, or a byte
    /// that is no UTF-8.
    Head,
    /// The connection ended before the head did: for the caller to answer
    /// with, where the client closed its side.
    Cut,
    /// The head did not arrive in time: for the caller to answer with, when
    /// its own wait runs out.
    Late,
    /// The head is longer than [`Tunnels::most`] allows.
    TooLong,
    /// The request is of a version of HTTP other than 1.
    Version,
    /// The method is not `CONNECT`.
    Method,
    /// The client sent no login that is let in: none, two of them, one that
    /// cannot be read, or another. Which of these it was is not said, nor
    /// where it asked to go, which was not read.
    Login,
    /// The target is not a host and a port alone, as `CONNECT` names them.
    Target,
    /// The target names no port, or one that is empty, 0 or past 65535.
    Port,
    /// The target's host is neither a host name nor an address written as
    /// one, as the host name's own error says.
    Host(HostNameError),
    /// An HTTP/1.1 request has no `Host`, where it may not be
    /// [left out](Tunnels::without_host), or any request has two, or one
    /// whose value is no host.
    HostHeader,
    /// The request says it carries content, which a `CONNECT` has none of:
    /// whether what follows is content or the tunnel's would be read two
    /// ways.
    Content,
    /// The port is not one a tunnel is opened to. Where the client asked to
    /// go is kept for the proxy's log, and its answer does not repeat it.
    UnlistedPort {
        /// The host it asked for, as [`Dial::host`] writes it.
        host: String,
        /// The port it asked for.
        port: u16,
    },
    /// The policy does not let the tunnel be made.
    Inward(InwardError),
    /// The tunnel could not be connected: for the caller to answer with.
    Unreached,
    /// The host did not take the connection in time: for the caller to
    /// answer with.
    TimedOut,
}

/// The kind, and never the host a refused port was asked of: the answer
/// does not repeat it, and `{error:?}` is how most applications log an
/// error. A match on [`TunnelError::UnlistedPort`] reads it for the proxy's
/// own log.
impl fmt::Debug for TunnelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Head => f.write_str("Head"),
            Self::Cut => f.write_str("Cut"),
            Self::Late => f.write_str("Late"),
            Self::TooLong => f.write_str("TooLong"),
            Self::Version => f.write_str("Version"),
            Self::Method => f.write_str("Method"),
            Self::Login => f.write_str("Login"),
            Self::Target => f.write_str("Target"),
            Self::Port => f.write_str("Port"),
            Self::Host(error) => f.debug_tuple("Host").field(error).finish(),
            Self::HostHeader => f.write_str("HostHeader"),
            Self::Content => f.write_str("Content"),
            Self::UnlistedPort { port, .. } => f
                .debug_struct("UnlistedPort")
                .field("host", &format_args!("{REDACTED}"))
                .field("port", port)
                .finish(),
            Self::Inward(inward) => f.debug_tuple("TunnelError").field(inward).finish(),
            Self::Unreached => f.write_str("Unreached"),
            Self::TimedOut => f.write_str("TimedOut"),
        }
    }
}

impl TunnelError {
    /// Why `error`, from connecting a tunnel the policy let through, ended
    /// it: [`TimedOut`](Self::TimedOut) where the wait ran out, before a
    /// connection was made or after, and [`Unreached`](Self::Unreached)
    /// otherwise.
    #[must_use]
    pub const fn unreached(error: &SocketError) -> Self {
        match (error.unanswered(), error.unconnected()) {
            (UnansweredKind::TimedOut, _) | (_, Some(UnconnectedKind::TimedOut)) => Self::TimedOut,
            _ => Self::Unreached,
        }
    }

    /// The kind, in `snake_case`: the same in every language, whatever the
    /// answer's body is worded as. A refusal of the policy is the
    /// [`InwardError`]'s own kind.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Cut => "cut",
            Self::Late => "late",
            Self::TooLong => "too_long",
            Self::Version => "version",
            Self::Method => "method",
            Self::Login => "login",
            Self::Target => "target",
            Self::Port => "port",
            Self::Host(_) => "host",
            Self::HostHeader => "host_header",
            Self::Content => "content",
            Self::UnlistedPort { .. } => "unlisted_port",
            Self::Inward(why) => why.kind(),
            Self::Unreached => "unreached",
            Self::TimedOut => "timed_out",
        }
    }

    /// The status it is answered with: `400` for a request written wrong,
    /// `403` for a tunnel that may not go where it asks, whatever its host
    /// stands for, `502` where the connection to a host it may go to
    /// failed, and `504` where that host did not answer in time; `405`,
    /// `407`, `408`, `431` and `505` as HTTP names them.
    #[must_use]
    pub const fn status(&self) -> u16 {
        match self {
            Self::Head
            | Self::Cut
            | Self::Target
            | Self::Port
            | Self::Host(_)
            | Self::HostHeader
            | Self::Content
            | Self::Inward(InwardError::Nameless | InwardError::Addressed) => 400,
            Self::UnlistedPort { .. }
            | Self::Inward(
                InwardError::Internal(_)
                | InwardError::SpecialUse(_)
                | InwardError::OneLabel
                | InwardError::Unlisted(_)
                | InwardError::Cleartext
                | InwardError::Own(_)
                | InwardError::Misdirected(_)
                | InwardError::Unresolved(_)
                | InwardError::Nowhere,
            ) => 403,
            Self::Method => 405,
            Self::Login => 407,
            Self::Late => 408,
            Self::TooLong => 431,
            Self::Unreached => 502,
            Self::TimedOut => 504,
            Self::Version => 505,
        }
    }

    /// The answer to write, which closes the connection: its status, the
    /// `Allow` a `405` names or the `Proxy-Authenticate` a `407` does, and a
    /// body of plain text that says why. It repeats nothing of the request:
    /// not where it asked to go, and no field of its head.
    #[must_use]
    pub fn answer(&self) -> Vec<u8> {
        self.answer_saying(&self.to_string())
    }

    /// The same answer, its body `said` in place of this crate's own words:
    /// for an application that words its refusals itself.
    ///
    /// The client reads all of `said`. Match on the refusal to word it, and
    /// leave out what it holds for the proxy's log alone: where a port was
    /// refused ([`UnlistedPort`](Self::UnlistedPort)), and the address or the
    /// resolver's words in an [`InwardError`]. The refusal's `Display` is what may
    /// be said of each.
    #[must_use]
    pub fn answer_saying(&self, said: &str) -> Vec<u8> {
        let status = self.status();
        let instead = match status {
            405 => "Allow: CONNECT\r\n",
            407 => CHALLENGE,
            _ => "",
        };
        format!(
            "HTTP/1.1 {status} {}\r\n{instead}Content-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}",
            reason(status),
            said.len()
        )
        .into_bytes()
    }
}

/// The reason phrase HTTP writes after `status`.
const fn reason(status: u16) -> &'static str {
    match status {
        403 => "Forbidden",
        405 => "Method Not Allowed",
        407 => "Proxy Authentication Required",
        408 => "Request Timeout",
        431 => "Request Header Fields Too Large",
        502 => "Bad Gateway",
        504 => "Gateway Timeout",
        505 => "HTTP Version Not Supported",
        _ => "Bad Request",
    }
}

/// Whether the policy refused it for what the host stands for, which the
/// client is not told: an address inside or one of this host's own, none,
/// or no answer from the resolver.
pub(crate) const fn looked_up(why: &InwardError) -> bool {
    matches!(
        why,
        InwardError::Internal(_)
            | InwardError::Own(_)
            | InwardError::Nowhere
            | InwardError::Unresolved(_)
    )
}

impl TunnelError {
    /// What it says to the client, who may read all of it. A refusal for
    /// what the host stands for says one sentence whatever it stood for,
    /// and any refusal whose words are not all public says the same: the
    /// client is not to learn the network's inside, its nameservers or its
    /// search domains.
    pub(crate) fn sentence(&self) -> Sentence<'_> {
        let said = match self {
            Self::Inward(why) if looked_up(why) => None,
            _ => Sentence::of(self.whole()),
        };
        said.unwrap_or(messages::tunnel_refused())
    }

    /// What it says, before the words the client may not read are left
    /// out.
    fn whole(&self) -> Message<'_> {
        match self {
            Self::Head => messages::tunnel_head(),
            Self::Cut => messages::tunnel_cut(),
            Self::Late => messages::tunnel_late(),
            Self::TooLong => messages::tunnel_too_long(),
            Self::Version => messages::tunnel_version(),
            Self::Method => messages::tunnel_method(),
            Self::Login => messages::tunnel_login(),
            Self::Target => messages::tunnel_target(),
            Self::Port => messages::tunnel_port(),
            Self::Host(why) => messages::tunnel_host(why),
            Self::HostHeader => messages::tunnel_host_header(),
            Self::Content => messages::tunnel_content(),
            Self::UnlistedPort { .. } => messages::tunnel_unlisted_port(),
            Self::Inward(why) => messages::tunnel_inward(why),
            Self::Unreached => messages::tunnel_unreached(),
            Self::TimedOut => messages::tunnel_timed_out(),
        }
    }

    fn message(&self) -> Message<'_> {
        self.sentence().into()
    }
}

lunarlight_said::says!(TunnelError);

impl std::error::Error for TunnelError {}

#[cfg(test)]
mod tests;
