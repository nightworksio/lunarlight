//! An application's tools for assistants, served for real on a listener of
//! this machine behind the access tokens of an authorization server: what a
//! client is told that has none, where it learns who issues them, and what a
//! token lets it call.

#[cfg(test)]
mod tools {
    use std::sync::Arc;

    use lunarlight_http::{Headers, Listening, Method, Response};
    use lunarlight_mcp::typed::About;
    use lunarlight_mcp::{Info, Limits};
    use lunarlight_moth::App;
    use lunarlight_moth_auth::{AccessToken, ApiAccess, AppAuth as _, Scopes};
    use lunarlight_moth_mcp::{AppMcp as _, Mcp};
    use lunarlight_moth_tokio::Server;
    use lunarlight_oauth::{Client, Introspector, ProtectedResource};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::{ScriptedHttp, StoppedClock};
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::sync::oneshot;

    const ENDPOINT: &str = "https://id.example/introspect";
    const METADATA: &str = "/.well-known/oauth-protected-resource/mcp";

    /// What calling any tool needs.
    struct Calls;

    impl Scopes for Calls {
        const SCOPES: &[&str] = &["tools"];
    }

    /// What the tool that changes something needs besides.
    struct Writes;

    impl Scopes for Writes {
        const SCOPES: &[&str] = &["tools", "notes:write"];
    }

    /// Whom the token is of, which every caller may ask.
    async fn whoami(token: AccessToken<Calls>) -> String {
        token.subject().unwrap_or_default().to_owned()
    }

    async fn write(_: AccessToken<Writes>) -> &'static str {
        "written"
    }

    /// The application, whose server is reached at `port`, and whose issuer
    /// is asked through `http`.
    fn application(port: u16, http: Arc<ScriptedHttp>) -> App<()> {
        let api = ProtectedResource::new("https://notes.example/mcp")
            .unwrap()
            .authorization_server("https://id.example");
        let client = Client::basic("notes", Secret::new("s3cr3t".to_owned()));
        let issuer = Introspector::new(ENDPOINT, client)
            .unwrap()
            .audience("https://notes.example/mcp");
        let access = ApiAccess::introspected(api, issuer, http, StoppedClock::default()).unwrap();
        let info = Info::new("notes", "1");
        let tools = Mcp::new(info, Limits::new(), Listening::here(port))
            .tool(About::reads("whoami", "Says who calls."), whoami)
            .unwrap()
            .tool(About::adds("write", "Writes a note."), write)
            .unwrap();
        App::new(())
            .access_tokens(access)
            .unwrap()
            .mcp::<AccessToken<Calls>>("/mcp", tools)
            .unwrap()
    }

    /// The issuer, which says a token is ada's and may call tools.
    fn issuer() -> Arc<ScriptedHttp> {
        let says =
            r#"{"active":true,"sub":"ada","aud":"https://notes.example/mcp","scope":"tools"}"#;
        let says = Response::new(200, Headers::new(), says);
        Arc::new(ScriptedHttp::default().answering(Method::Post, ENDPOINT, says))
    }

    /// The post that calls the tool `name` of the server at `port`, with the
    /// lines `authorization` beside its others.
    fn calling(port: u16, name: &str, authorization: &str) -> String {
        let body = format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{name}","arguments":{{}},"_meta":{{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{{}}}}}}}}"#
        );
        let length = body.len();
        format!(
            "POST /mcp HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\
             Accept: application/json, text/event-stream\r\nContent-Type: application/json\r\n\
             MCP-Protocol-Version: 2026-07-28\r\nMcp-Method: tools/call\r\nMcp-Name: {name}\r\n\
             {authorization}Content-Length: {length}\r\n\r\n{body}"
        )
    }

    /// What the server at `port` answers `request` with, whole.
    async fn asked(port: u16, request: &str) -> String {
        let mut client = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        client.write_all(request.as_bytes()).await.unwrap();
        let mut answered = String::new();
        client.read_to_string(&mut answered).await.unwrap();
        answered
    }

    #[tokio::test]
    async fn a_tool_is_called_with_a_token_of_the_sign_in_server_and_not_without() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let (stop, stopped) = oneshot::channel::<()>();
        let server = Server::new().notes(|_| {});
        let http = issuer();
        let app = application(port, Arc::clone(&http));
        let serving = server.serve_on(app, listener, async {
            stopped.await.ok();
        });
        let asking = async {
            let none = asked(port, &calling(port, "whoami", "")).await;
            let get = format!(
                "GET {METADATA} HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n"
            );
            let metadata = asked(port, &get).await;
            let token = "Authorization: Bearer opaque\r\n";
            let whoami = asked(port, &calling(port, "whoami", token)).await;
            let write = asked(port, &calling(port, "write", token)).await;
            stop.send(()).ok();
            [none, metadata, whoami, write]
        };
        let (ended, [none, metadata, whoami, write]) = tokio::join!(serving, asking);
        ended.unwrap();

        // Who has no token is told where the API says who issues them.
        assert!(none.starts_with("HTTP/1.1 401 "), "{none}");
        let named = format!(r#"resource_metadata="https://notes.example{METADATA}""#);
        let challenge = format!(r#"www-authenticate: Bearer scope="tools", {named}"#);
        assert!(none.contains(&challenge), "{none}");
        assert!(metadata.starts_with("HTTP/1.1 200 "), "{metadata}");
        let servers = r#""authorization_servers":["https://id.example"]"#;
        assert!(metadata.contains(servers), "{metadata}");

        assert!(whoami.starts_with("HTTP/1.1 200 "), "{whoami}");
        assert!(whoami.contains(r#""text":"ada""#), "{whoami}");

        // A tool asks for a scope of its own, past the one of the route.
        assert!(write.starts_with("HTTP/1.1 403 "), "{write}");
        let lacking =
            format!(r#"Bearer error="insufficient_scope", scope="tools notes:write", {named}"#);
        assert!(write.contains(&lacking), "{write}");
        assert!(!write.contains("written"), "{write}");
        http.finish().unwrap();
    }
}
