//! The platforms `lunarlight-gateway` holds sessions with, scripted: a
//! socket Discord greets and takes a session up on, and the request Slack
//! opens a connection with, which the gateway's tests and those of each
//! host that serves one run over.

/// Discord's side of a session, scripted.
pub mod discord {
    use crate::ScriptedWebSocket;
    use lunarlight_socket::Received;

    /// Discord's greeting, which asks for a heartbeat every forty seconds.
    pub const HELLO: &str = r#"{"op":10,"d":{"heartbeat_interval":40000}}"#;
    /// The identify a bot of the token `bot-token` sends, with the intents
    /// of messages alone.
    pub const IDENTIFY: &str = r#"{"op":2,"d":{"token":"bot-token","intents":512,"properties":{"os":"linux","browser":"my-bot","device":"my-bot"}}}"#;
    /// Discord's ready, the session `abc` at the place 1.
    pub const READY: &str = r#"{"op":0,"s":1,"t":"READY","d":{"session_id":"abc","resume_gateway_url":"wss://resume.discord.gg"}}"#;

    /// A socket Discord greets and takes the session up on.
    #[must_use]
    pub fn greeted() -> ScriptedWebSocket {
        ScriptedWebSocket::default()
            .receives(Received::Text(HELLO.to_owned()))
            .expects(IDENTIFY)
            .receives(Received::Text(READY.to_owned()))
    }
}

/// Slack's side of a session, scripted.
pub mod slack {
    use crate::ScriptedHttp;
    use lunarlight_http::{Headers, Method, Response};

    /// Where an app asks Slack for a connection.
    pub const OPEN: &str = "https://slack.com/api/apps.connections.open";
    /// The connection Slack hands out.
    pub const ADDRESS: &str = "wss://wss-primary.slack.com/link/?ticket=t-1&app_id=A1";

    /// Slack, answering the one request for a connection with
    /// [`ADDRESS`].
    #[must_use]
    pub fn opening() -> ScriptedHttp {
        let body = format!(r#"{{"ok": true, "url": "{ADDRESS}"}}"#);
        let answer = Response::new(200, Headers::new(), body);
        ScriptedHttp::default().answering(Method::Post, OPEN, answer)
    }
}
