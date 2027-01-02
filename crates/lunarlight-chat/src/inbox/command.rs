//! What a command given to a bot says: its words, where it was given and by whom.

use jiff::Timestamp;

use super::{Command, Reply};

impl Command {
    /// The command, as the service names it: Slack's slash command with
    /// its `/`, Discord's command with its subcommands after it, each
    /// after a space, a Matrix command's prefix. A message to a Teams bot
    /// is a command of its own, and names none.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// What was written after it: Slack's text, the rest of a Matrix
    /// message, a Teams message with every mention of the bot left out,
    /// each with the white space at its ends trimmed. Discord gives
    /// [`options`](Self::options) in its place.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The options a Discord command was given, each by its name, a value
    /// that is not text written as JSON writes it.
    #[must_use]
    pub fn options(&self) -> &[(String, String)] {
        &self.options
    }

    /// The option `name` of a Discord command, where it was given.
    #[must_use]
    pub fn option(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(given, _)| given == name)
            .map(|(_, value)| value.as_str())
    }

    /// The channel, the room or the conversation it was given in.
    #[must_use]
    pub fn place(&self) -> &str {
        &self.place
    }

    /// The member who gave it, by the service's id for them.
    #[must_use]
    pub fn user(&self) -> &str {
        &self.user
    }

    /// Where its answer goes.
    #[must_use]
    pub const fn reply(&self) -> &Reply {
        &self.reply
    }

    /// The workspace it was given in: Slack's team, Discord's server,
    /// where it was given in one, or the Microsoft Entra tenant Teams
    /// names. An application that answers several tells their members
    /// apart by it, as a member's id is unique within one alone.
    #[must_use]
    pub fn workspace(&self) -> Option<&str> {
        self.context.workspace.as_deref()
    }

    /// The Enterprise Grid organization a Slack workspace is of, where it
    /// is of one.
    #[must_use]
    pub fn enterprise(&self) -> Option<&str> {
        self.context.enterprise.as_deref()
    }

    /// The channel the thread it was given in lies in: a Discord thread's
    /// parent channel, or the Teams channel a conversation's thread is of,
    /// so that a permission granted for the channel holds in its threads.
    #[must_use]
    pub fn parent(&self) -> Option<&str> {
        self.context.parent.as_deref()
    }

    /// The roles the Discord member who gave it holds in the server, by
    /// their ids, where it was given in one.
    #[must_use]
    pub fn roles(&self) -> Option<&[String]> {
        self.context.roles.as_deref()
    }

    /// The Microsoft Entra object id of the Teams member who gave it, as
    /// Teams gives it: the one id of theirs that holds across the bot's
    /// conversations and the tenant's directory.
    #[must_use]
    pub fn member(&self) -> Option<&str> {
        self.context.member.as_deref()
    }

    /// Discord's id of the interaction, which a callback through
    /// [`Target::callback`](crate::Target::callback) names.
    #[must_use]
    pub fn interaction(&self) -> Option<&str> {
        self.context.interaction.as_deref()
    }

    /// Teams' own id of the activity, on a press too, whose reply goes to
    /// the message its card is on. The Bot Connector sends an activity
    /// again under the id it had, so a caller that keeps the ids it has
    /// read tells one sent again from a new one. It tells no replay: the
    /// token vouches for no body, so whoever has one writes any id.
    #[must_use]
    pub fn activity(&self) -> Option<&str> {
        self.context.activity.as_deref()
    }

    /// The Matrix message the command replies to, where it truly replies
    /// to one: a message in a thread that falls back to a reply to the
    /// thread's latest, for a client that shows no threads, replies to
    /// none.
    #[must_use]
    pub fn replies_to(&self) -> Option<&str> {
        self.replies_to.as_deref()
    }

    /// The Matrix thread the command was given in, by the message it
    /// started under.
    #[must_use]
    pub fn thread(&self) -> Option<&str> {
        self.thread.as_deref()
    }

    /// When the homeserver received a Matrix command, as its
    /// `origin_server_ts` says: a command given while nothing listened is
    /// told apart by it.
    #[must_use]
    pub const fn at(&self) -> Option<Timestamp> {
        self.at
    }
}
