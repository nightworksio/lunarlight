//! What a Matrix room's state says of who may do what in it, who may join
//! it and who may read what was said: its power levels, its join rules and
//! its history's visibility.
//!
//! An application that checks its setup reads whether its bot may post and
//! pin before the first post is refused. One that tells one team something
//! meant for it alone asks who else may read the room first: a room anyone
//! may join, or whose history anyone may read, is read by more than the
//! team.
//!
//! Each is a state event of its own
//! (<https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3roomsroomidstateeventtypestatekey>),
//! which a room may never have set. What the specification says holds then
//! is what is read, and an event that is there and is not read whole is
//! refused, so that nothing is taken as a default that the room says
//! otherwise.

use std::collections::BTreeMap;

use lunarlight_http::{Request, Response};
use lunarlight_json::{Node, Value};

use crate::act::{PINNED_EVENTS, matrix_absent};
use crate::error::{Error, Kind};
use crate::history::{MOST_PAGE_BYTES, at, text_at};
use crate::inbox::user_id;
use crate::request::{MATRIX_MESSAGE, room_url};
use crate::target::{Target, Way, room_id};
use crate::vendor::Vendor;

/// The first event of a room, which says its version and who made it
/// (<https://spec.matrix.org/latest/client-server-api/#mroomcreate>).
const CREATE: &str = "m.room.create";
/// The state event of a room's power levels
/// (<https://spec.matrix.org/latest/client-server-api/#mroompower_levels>).
const POWER_LEVELS: &str = "m.room.power_levels";
/// The state event of who may join a room
/// (<https://spec.matrix.org/latest/client-server-api/#mroomjoin_rules>).
const JOIN_RULES: &str = "m.room.join_rules";
/// The state event of who may read a room's history
/// (<https://spec.matrix.org/latest/client-server-api/#mroomhistory_visibility>).
const HISTORY_VISIBILITY: &str = "m.room.history_visibility";
/// The event that redacts another.
const REDACTION: &str = "m.room.redaction";
/// The condition of a restricted room that lets in another's members.
const MEMBERSHIP: &str = "m.room_membership";
/// The first version of a room whose creators have power without end
/// (<https://spec.matrix.org/latest/rooms/v12/>).
const CREATORS_FROM: u32 = 12;
/// The power of the creator of an earlier room that has no power levels.
const CREATOR: i64 = 100;
/// The power that setting state, kicking, banning, redacting another's
/// message and pinging the room take where the room says no other.
const MODERATOR: i64 = 50;

/// The power a member has in a Matrix room, the least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Power {
    /// A level.
    Level(i64),
    /// The power of a room's creator from room version 12 on, above every
    /// level.
    Creator,
}

/// What a member does in a Matrix room that takes power.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RoomAct<'a> {
    /// Sending an event of this type that is no state, such as
    /// `m.room.message`.
    Send(&'a str),
    /// Setting the state of this type, such as `m.room.pinned_events`. A
    /// membership is set by the acts below in place of this one.
    Set(&'a str),
    /// Inviting a user.
    Invite,
    /// Kicking a user, whose own power is below the member's.
    Kick,
    /// Banning a user, whose own power is below the member's.
    Ban,
    /// Redacting another's event; a member redacts their own where they may
    /// send an `m.room.redaction`.
    Redact,
    /// Pinging everyone in the room with `@room`.
    PingRoom,
}

impl RoomAct<'static> {
    /// Sending a message, as a post is.
    pub const MESSAGE: Self = Self::Send(MATRIX_MESSAGE);
    /// Pinning a message, as [`Target::repin`] sets a room's pins.
    pub const PIN: Self = Self::Set(PINNED_EVENTS);
}

/// A Matrix room's power levels: the power each member has, and the power
/// each act takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerLevels {
    /// Who has power without end.
    creators: Vec<String>,
    users: BTreeMap<String, i64>,
    user: i64,
    events: BTreeMap<String, i64>,
    message: i64,
    state: i64,
    invite: i64,
    kick: i64,
    ban: i64,
    redact: i64,
    ping: i64,
}

impl PowerLevels {
    /// The power the member `user` has, by their whole id.
    #[must_use]
    pub fn power(&self, user: &str) -> Power {
        if self.creators.iter().any(|creator| creator == user) {
            return Power::Creator;
        }
        Power::Level(self.users.get(user).copied().unwrap_or(self.user))
    }

    /// The least level that `act` takes.
    #[must_use]
    pub fn needed(&self, act: RoomAct<'_>) -> i64 {
        let of = |event: &str, default: i64| self.events.get(event).copied().unwrap_or(default);
        match act {
            RoomAct::Send(event) => of(event, self.message),
            RoomAct::Set(event) => of(event, self.state),
            RoomAct::Invite => self.invite,
            RoomAct::Kick => self.kick,
            RoomAct::Ban => self.ban,
            // Another's event is redacted by an event, which has a level
            // of its own.
            RoomAct::Redact => self.redact.max(of(REDACTION, self.message)),
            RoomAct::PingRoom => self.ping,
        }
    }

    /// Whether the member `user` has the power `act` takes.
    #[must_use]
    pub fn may(&self, user: &str, act: RoomAct<'_>) -> bool {
        self.power(user) >= Power::Level(self.needed(act))
    }

    /// The levels of a room made by `made` that names none: 100 for the
    /// creator of a room before version 12.
    fn unset(made: &Made) -> Option<Self> {
        let mut users = BTreeMap::new();
        if !made.unending {
            users.insert(made.sender.clone()?, CREATOR);
        }
        Some(Self {
            creators: made.creators()?,
            users,
            user: 0,
            events: BTreeMap::new(),
            message: 0,
            state: MODERATOR,
            invite: 0,
            kick: MODERATOR,
            ban: MODERATOR,
            redact: MODERATOR,
            ping: MODERATOR,
        })
    }

    /// The levels `root`, the content of a room's power levels, names, of
    /// a room made by `made`, each the specification's where it names none.
    fn read(root: &Node<'_>, made: &Made) -> Option<Self> {
        let of = |name: &str, default: i64| match at(root, name) {
            Some(written) => level(&written),
            None => Some(default),
        };
        let ping = match at(root, "notifications") {
            Some(held) => levels(&held)?.get("room").copied(),
            None => None,
        };
        Some(Self {
            creators: made.creators()?,
            users: at(root, "users").map_or_else(|| Some(BTreeMap::new()), |held| levels(&held))?,
            user: of("users_default", 0)?,
            events: at(root, "events")
                .map_or_else(|| Some(BTreeMap::new()), |held| levels(&held))?,
            message: of("events_default", 0)?,
            state: of("state_default", MODERATOR)?,
            invite: of("invite", 0)?,
            kick: of("kick", MODERATOR)?,
            ban: of("ban", MODERATOR)?,
            redact: of("redact", MODERATOR)?,
            ping: ping.unwrap_or(MODERATOR),
        })
    }
}

/// The level `node` writes: a whole number, or the text of one, which a
/// room before version 10 may hold
/// (<https://spec.matrix.org/latest/rooms/v10/>).
fn level(node: &Node<'_>) -> Option<i64> {
    match node.value() {
        Value::Number(written) => written.parse().ok(),
        _ => node.as_str()?.trim().parse().ok(),
    }
}

/// The levels the object `node` holds, by name.
fn levels(node: &Node<'_>) -> Option<BTreeMap<String, i64>> {
    if !matches!(node.value(), Value::Object(_)) {
        return None;
    }
    node.children()
        .map(|held| Some((held.name().to_owned(), level(&held)?)))
        .collect()
}

/// How a room was made, as its first event says.
struct Made {
    /// Whether its creators have power without end.
    unending: bool,
    /// Who made it, where the homeserver says.
    sender: Option<String>,
    /// Who else counts as its creator.
    more: Vec<String>,
}

impl Made {
    /// What `root`, the answer that asked for the whole of a room's first
    /// event, says. A homeserver that does not know to give an event whole
    /// gives its content alone, which names the creator of a room before
    /// version 11.
    fn read(root: &Node<'_>) -> Option<Self> {
        if !matches!(root.value(), Value::Object(_)) {
            return None;
        }
        let whole = (text_at(root, "type") == Some(CREATE))
            .then(|| at(root, "content"))
            .flatten();
        let content = whole.unwrap_or(*root);
        let version = match at(&content, "room_version") {
            Some(version) => version.as_str()?.parse::<u32>().ok(),
            None => Some(1),
        };
        let unending = version.is_some_and(|version| version >= CREATORS_FROM);
        let sender = whole
            .and_then(|_| text_at(root, "sender"))
            .or_else(|| text_at(&content, "creator").filter(|_| !unending))
            .filter(|sender| user_id(sender))
            .map(ToOwned::to_owned);
        let more = match at(&content, "additional_creators").filter(|_| unending) {
            Some(named) => {
                let Value::Array(list) = named.value() else {
                    return None;
                };
                list.items()
                    .map(|id| id.as_str().map(ToOwned::to_owned))
                    .collect::<Option<_>>()?
            }
            None => Vec::new(),
        };
        Some(Self {
            unending,
            sender,
            more,
        })
    }

    /// Who has power without end in the room: nobody before version 12, and
    /// nothing where the room has such creators and who made it is not
    /// said, as its maker would read as one who may do nothing.
    fn creators(&self) -> Option<Vec<String>> {
        if !self.unending {
            return Some(Vec::new());
        }
        let mut creators = vec![self.sender.clone()?];
        creators.extend(self.more.iter().cloned());
        Some(creators)
    }
}

/// How a user comes to join a Matrix room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum JoinRule {
    /// Anyone joins.
    Public,
    /// A user someone in the room invites joins.
    Invite,
    /// As [`Invite`](Self::Invite), and a user may ask to be invited.
    Knock,
    /// A member of one of the rooms it names joins, and whoever is invited
    /// does.
    Restricted,
    /// As [`Restricted`](Self::Restricted), and a user may ask to be
    /// invited.
    KnockRestricted,
    /// A rule the specification reserves and gives no meaning: a homeserver
    /// lets nobody join by it.
    Private,
    /// A rule the specification does not name: a homeserver that does not
    /// know it lets nobody join by it, and one that does may.
    Other,
}

impl JoinRule {
    /// Every rule, in the order they are declared.
    pub const ALL: [Self; 7] = [
        Self::Public,
        Self::Invite,
        Self::Knock,
        Self::Restricted,
        Self::KnockRestricted,
        Self::Private,
        Self::Other,
    ];

    /// The rule's name, as Matrix writes it, `other` for one it does not
    /// name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Invite => "invite",
            Self::Knock => "knock",
            Self::Restricted => "restricted",
            Self::KnockRestricted => "knock_restricted",
            Self::Private => "private",
            Self::Other => "other",
        }
    }
}

/// Who may join a Matrix room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinRules {
    rule: JoinRule,
    rooms: Vec<String>,
    unread: bool,
}

impl JoinRules {
    /// How a user comes to join it.
    #[must_use]
    pub const fn rule(&self) -> JoinRule {
        self.rule
    }

    /// The rooms whose members a restricted room lets in, by their ids, as
    /// it names them; none for a room of another rule. Who those members
    /// are is each such room's own to say, which a target
    /// [`in_room`](Target::in_room) asks.
    #[must_use]
    pub fn rooms(&self) -> &[String] {
        &self.rooms
    }

    /// Whether a restricted room lets members in by a condition that is not
    /// read here: of a kind the specification does not name, or one that
    /// names no room. A homeserver that knows the kind may let in whoever
    /// meets it.
    #[must_use]
    pub const fn other_conditions(&self) -> bool {
        self.unread
    }

    /// The rules `root`, the content of a room's join rules, writes.
    fn read(root: &Node<'_>) -> Option<Self> {
        let named = text_at(root, "join_rule")?;
        let rule = JoinRule::ALL
            .into_iter()
            .find(|rule| rule.name() == named)
            .unwrap_or(JoinRule::Other);
        let mut rules = Self {
            rule,
            rooms: Vec::new(),
            unread: false,
        };
        if !matches!(rule, JoinRule::Restricted | JoinRule::KnockRestricted) {
            return Some(rules);
        }
        if let Some(allowed) = at(root, "allow") {
            let Value::Array(allowed) = allowed.value() else {
                return None;
            };
            for condition in allowed.items() {
                let named = text_at(&condition, "room_id")
                    .filter(|_| text_at(&condition, "type") == Some(MEMBERSHIP))
                    .filter(|id| room_id(id));
                match named {
                    Some(id) => rules.rooms.push(id.to_owned()),
                    None => rules.unread = true,
                }
            }
        }
        Some(rules)
    }
}

/// Who may read what was said in a Matrix room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum HistoryVisibility {
    /// Anyone, whether they ever joined or not.
    WorldReadable,
    /// Every member, what was said before they joined too.
    Shared,
    /// Every member, from when they were invited.
    Invited,
    /// Every member, from when they joined.
    Joined,
}

impl HistoryVisibility {
    /// Every visibility, in the order they are declared.
    pub const ALL: [Self; 4] = [
        Self::WorldReadable,
        Self::Shared,
        Self::Invited,
        Self::Joined,
    ];

    /// The visibility's name, as Matrix writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::WorldReadable => "world_readable",
            Self::Shared => "shared",
            Self::Invited => "invited",
            Self::Joined => "joined",
        }
    }
}

impl Target {
    /// The requests that ask what each member may do in the target's Matrix
    /// room, in the order [`read_power_levels`](Self::read_power_levels)
    /// takes their answers: the room's first event, whole, as from room
    /// version 12 on whoever made a room has a power its levels do not
    /// name; and its power levels. Each reads at most [`MOST_PAGE_BYTES`]
    /// of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but a Matrix room's.
    pub fn power_levels(&self) -> Result<[Request; 2], Error> {
        let made = self.state_url(CREATE)?;
        Ok([
            self.reading(format!("{made}?format=event"), MOST_PAGE_BYTES),
            self.state(POWER_LEVELS)?,
        ])
    }

    /// The power levels of the target's room, from `answers`, those to the
    /// requests [`power_levels`](Self::power_levels) wrote, in their order.
    /// A room that has set none, which Matrix answers `404` with
    /// `M_NOT_FOUND`, has those the specification gives it.
    ///
    /// # Errors
    ///
    /// Those of [`power_levels`](Self::power_levels); a refusal where an
    /// answer is one, as [`read`](Self::read) says it, such as that of a
    /// room its user is not in; and [`Kind::Refused`] where an answer is
    /// longer than [`MOST_PAGE_BYTES`], names a level that is no whole
    /// number, or does not say who made a room whose maker's power hangs on
    /// it.
    pub fn read_power_levels(&self, answers: [&Response; 2]) -> Result<PowerLevels, Error> {
        self.matrix_room()?;
        let [made, levels] = answers;
        let made_in = self.listing(made, Made::read)?;
        if self.unset(levels) {
            return PowerLevels::unset(&made_in).ok_or_else(|| {
                Error::of(Kind::Refused, self.vendor).answered(made.status, None, None, None)
            });
        }
        self.listing(levels, |root| {
            matches!(root.value(), Value::Object(_)).then(|| PowerLevels::read(root, &made_in))?
        })
    }

    /// The request that asks who may join the target's Matrix room, read by
    /// [`read_join_rules`](Self::read_join_rules). It reads at most
    /// [`MOST_PAGE_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// As [`power_levels`](Self::power_levels).
    pub fn join_rules(&self) -> Result<Request, Error> {
        self.state(JOIN_RULES)
    }

    /// Who may join the target's room, as `response`, the answer to the
    /// request [`join_rules`](Self::join_rules) wrote, says. A room that
    /// has set no rule lets in whoever is invited alone.
    ///
    /// # Errors
    ///
    /// As [`power_levels`](Self::power_levels); a refusal where the answer
    /// is one; and [`Kind::Refused`] where it is longer than
    /// [`MOST_PAGE_BYTES`], names no rule, or names what it lets in as
    /// anything but a list.
    pub fn read_join_rules(&self, response: &Response) -> Result<JoinRules, Error> {
        self.matrix_room()?;
        if self.unset(response) {
            return Ok(JoinRules {
                rule: JoinRule::Invite,
                rooms: Vec::new(),
                unread: false,
            });
        }
        self.listing(response, JoinRules::read)
    }

    /// The request that asks who may read what was said in the target's
    /// Matrix room, read by
    /// [`read_history_visibility`](Self::read_history_visibility). It reads
    /// at most [`MOST_PAGE_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// As [`power_levels`](Self::power_levels).
    pub fn history_visibility(&self) -> Result<Request, Error> {
        self.state(HISTORY_VISIBILITY)
    }

    /// Who may read what was said in the target's room, as `response`, the
    /// answer to the request
    /// [`history_visibility`](Self::history_visibility) wrote, says:
    /// [`Shared`](HistoryVisibility::Shared) for a room that has set none,
    /// or one the specification does not name, as a homeserver takes it.
    ///
    /// # Errors
    ///
    /// As [`power_levels`](Self::power_levels); a refusal where the answer
    /// is one; and [`Kind::Refused`] where it is longer than
    /// [`MOST_PAGE_BYTES`] or is no object in JSON.
    pub fn read_history_visibility(&self, response: &Response) -> Result<HistoryVisibility, Error> {
        self.matrix_room()?;
        if self.unset(response) {
            return Ok(HistoryVisibility::Shared);
        }
        self.listing(response, |root| {
            let named = text_at(root, "history_visibility");
            matches!(root.value(), Value::Object(_)).then(|| {
                HistoryVisibility::ALL
                    .into_iter()
                    .find(|visibility| Some(visibility.name()) == named)
                    .unwrap_or(HistoryVisibility::Shared)
            })
        })
    }

    /// The base of a Matrix target's homeserver, and its room.
    fn matrix_room(&self) -> Result<(&str, &str), Error> {
        match (&self.way, self.vendor) {
            (Way::Api { base, place, .. }, Vendor::Matrix) => Ok((base, place)),
            _ => Err(Error::of(Kind::Unsupported, self.vendor)),
        }
    }

    /// The URL of the state `event` of the target's room, that of the empty
    /// key, whose `/` may be left out.
    fn state_url(&self, event: &str) -> Result<String, Error> {
        let (base, room) = self.matrix_room()?;
        Ok(format!("{}/state/{event}", room_url(base, room)))
    }

    /// The request for the content of the state `event` of the target's
    /// room.
    fn state(&self, event: &str) -> Result<Request, Error> {
        Ok(self.reading(self.state_url(event)?, MOST_PAGE_BYTES))
    }

    /// Whether `response` says the room has never set the state asked for.
    fn unset(&self, response: &Response) -> bool {
        !response.succeeded()
            && self
                .refusal(response)
                .is_some_and(|refused| matrix_absent(&refused))
    }
}

#[cfg(test)]
mod tests;
