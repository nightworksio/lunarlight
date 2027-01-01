import CLunarlight
import Lunarlight
import LunarlightSecret

/// How what is sent is written.
public enum Encoding: String, Sendable, CaseIterable {
    case json
    case protobuf
    case grpc
}

/// What a service says of its work, each sent apart.
public enum Signal: String, Sendable, CaseIterable {
    case traces
    case metrics
    case logs
}

/// A collector's address for one signal, how what is sent to it is written,
/// and the headers each request to it carries.
///
/// The whole address and every header's value are secrets, which the engine
/// holds: it is shown by its encoding and its host alone.
///
/// One whose address or header is bound to other hosts than the collector's
/// is refused as it is made, with ``Misdirected``: an export goes to whoever
/// sends it with all it carries.
public struct Endpoint: Sendable, Redacting {
    /// A header each request to a collector carries, its value a secret.
    public struct Header: Sendable, Equatable, Redacting {
        public var name: String
        public var value: Secret

        public init(_ name: String, _ value: Secret) {
            self.name = name
            self.value = value
        }

        /// The name, and the value redacted.
        public var description: String { "\(name): \(value)" }
    }

    let handle: Handle
    public let encoding: Encoding
    /// The host its address names, without its port.
    public let host: String

    private init(_ encoding: Encoding, _ url: Secret, _ signal: Signal?, _ headers: [Header]) throws {
        var secrets: [Secret] = []
        let address: JSON = [["secret": secrets.place(url)]]
        var carried: [JSON] = []
        for header in headers { carried.append([.text(header.name), secrets.place(header.value)]) }
        var members: [JSON.Member] = [
            JSON.Member("encoding", .text(encoding.rawValue)), JSON.Member("url", address),
            JSON.Member("headers", .list(carried)),
        ]
        if let signal { members.append(JSON.Member("signal", .text(signal.rawValue))) }
        let given = JSON.object(members).bytes
        let credentials = secrets.credentials
        let made: Handle
        do {
            made = try engine.made(freedBy: lunarlight_trace_endpoint_free) { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_trace_endpoint_new(
                    given, given.count, listed.start, listed.count, &frame.handle, &frame.failure)
            }
        } catch let said as EngineError {
            throw try Misdirected(said) ?? said
        }
        self.handle = made
        self.encoding = encoding
        self.host = try engine.text(of: made, lunarlight_trace_endpoint_host)
    }

    /// The collector at `url`, the whole address what is held is posted to as
    /// OTLP in JSON.
    public static func json(_ url: Secret, headers: [Header] = []) throws -> Endpoint {
        try Endpoint(.json, url, nil, headers)
    }

    /// The collector at `url`, posted to as OTLP in binary protobuf.
    public static func protobuf(_ url: Secret, headers: [Header] = []) throws -> Endpoint {
        try Endpoint(.protobuf, url, nil, headers)
    }

    /// The collector at `origin`, sent `signal` over gRPC to the path of its
    /// service.
    public static func grpc(_ origin: Secret, _ signal: Signal, headers: [Header] = []) throws -> Endpoint {
        try Endpoint(.grpc, origin, signal, headers)
    }

    public var description: String { "Endpoint(\(encoding.rawValue), \(host))" }
}

/// Records taken from a tracer, a meter or a logger, written as the request
/// that sends them.
///
/// It is shown by what and how many it sends, and its host. Each secret has
/// its name and the hosts it was bound to, so a client that is led elsewhere
/// can refuse to take it there.
public struct Export: Sendable, Redacting {
    public let signal: Signal
    /// How many records it sends: spans, data points or log records.
    public let records: Int
    /// The host it is sent to.
    public let host: String
    public let method: String
    /// The whole address the request is sent to.
    public let url: Secret
    /// Each header the request carries, in order.
    public let headers: [SecretHeader]
    /// What the request sends.
    public let body: [UInt8]
    /// The most bytes of the collector's answer that are read, `nil` where
    /// there is no such limit.
    public let mostAnswerBytes: Int?

    /// The export the engine made as `held`, its secrets taken out of it.
    init(_ held: Handle) throws {
        guard let signal = Signal(rawValue: try engine.said(of: held, lunarlight_trace_export_signal)) else {
            throw EngineError.broken("the engine exports a signal there is not")
        }
        var secrets: [Secret] = []
        for place in 0..<(try engine.count(of: held, lunarlight_trace_export_secrets)) {
            let secret = try engine.made(held, freedBy: lunarlight_secret_free) { frame in
                lunarlight_trace_export_secret(frame.lend(held), place, &frame.handle, &frame.failure)
            }
            secrets.append(try Secret(handedOver: secret))
        }
        let head = try Head(try engine.json(of: held, lunarlight_trace_export_request), secrets)
        self.signal = signal
        self.records = try engine.count(of: held, lunarlight_trace_export_records)
        self.host = try engine.text(of: held, lunarlight_trace_export_host)
        self.method = head.method
        self.url = head.url
        self.headers = head.headers
        self.mostAnswerBytes = head.mostAnswerBytes
        self.body = try engine.run(held) { frame -> [UInt8] in
            try frame.done(lunarlight_trace_export_body(frame.lend(held), &frame.buffer, &frame.failure))
            return try frame.takeWhole()
        }
    }

    /// The request without its body, as the engine wrote it.
    struct Head {
        let method: String
        let url: Secret
        let headers: [SecretHeader]
        let mostAnswerBytes: Int?

        init(_ read: JSON, _ secrets: [Secret]) throws {
            self.method = try read.needed("method", \.asText)
            switch try Export.piece(try read.member("url"), secrets) {
            case .plain(let text): self.url = Secret(text)
            case .secret(let secret): self.url = secret
            }
            self.headers = try read.needed("headers", \.items).map { pair in
                guard let parts = pair.items, parts.count == 2, let name = parts[0].asText else {
                    throw EngineError.broken("the engine wrote a header that is no name and value")
                }
                return SecretHeader(name, SecretText([try Export.piece(parts[1], secrets)]))
            }
            // Only null lets an answer be read without end.
            self.mostAnswerBytes = try read.nullable("most", \.asInt)
        }
    }

    /// The value the engine wrote: a text, or the secret at the place it
    /// names.
    private static func piece(_ read: JSON, _ secrets: [Secret]) throws -> SecretText.Segment {
        if let text = read.asText { return .plain(text) }
        guard let pieces = read.items, pieces.count == 1, let place = pieces[0]["secret"]?.asInt,
            secrets.indices.contains(place)
        else { throw EngineError.broken("the engine named a secret it did not hand over") }
        return .secret(secrets[place])
    }

    public var description: String { "Export(\(records) \(signal.rawValue) to \(host))" }
}

/// What a collector answered a request with. It is shown by its status and the
/// length of its body.
public struct Sent: Sendable, Hashable, Redacting {
    public var status: Int
    public var headers: [HeaderField]
    public var body: [UInt8]

    public init(status: Int, headers: [HeaderField] = [], body: [UInt8] = []) {
        self.status = status
        self.headers = headers
        self.body = body
    }

    public var description: String { "Sent(\(status), \(body.count) bytes)" }
}

/// Sends an export's request as the caller's own client does: what the
/// collector answered, or ``Unanswered`` thrown where it did not answer.
public typealias Sender = @Sendable (Export) async throws -> Sent

/// A function of the engine that counts what a collector answered.
typealias Settles = (_ frame: Frame, _ records: Int, _ answer: [UInt8], _ body: [UInt8]) -> LunarlightStatus

/// Counts, by `settles`, what came of sending `export`, and gives how many
/// records the collector took. An error that is not ``Unanswered`` is a
/// request that broke.
func settled(_ handle: Handle, _ export: Export, _ came: Result<Sent, any Error>, _ settles: Settles) throws -> Int {
    let answer: JSON
    var body: [UInt8] = []
    switch came {
    case .success(let sent):
        let headers: [JSON] = sent.headers.map { [.text($0.name), .text($0.value)] }
        answer = ["status": .whole(sent.status), "headers": .list(headers)]
        body = sent.body
    case .failure(let error):
        let way = (error as? Unanswered)?.way ?? Unanswered.Way.broken
        answer = ["unanswered": .text(way.rawValue)]
    }
    let given = answer.bytes
    let answered = body
    return try refusing {
        try engine.count(handle) { frame in settles(frame, export.records, given, answered) }
    }
}

/// Takes what `take` takes and sends it through `sender`, at most `rounds`
/// times, settling each, and gives how many records the collector took. What
/// the sender throws that is not ``Unanswered`` is thrown as it is, the
/// records it was sending counted as failed.
func flushed(
    _ rounds: Int, _ sender: Sender, take: () throws -> Export?,
    settle: (Export, Result<Sent, any Error>) throws -> Int
) async throws -> Int {
    var total = 0
    for _ in 0..<max(rounds, 0) {
        guard let export = try take() else { break }
        let came: Result<Sent, any Error>
        do {
            came = .success(try await sender(export))
        } catch let went as Unanswered {
            came = .failure(went)
        } catch {
            _ = try? settle(export, .failure(error))
            throw error
        }
        total += try settle(export, came)
    }
    return total
}

/// The export `call` takes of what `handle` keeps, `nil` where there is
/// nothing to send.
func taken(_ handle: Handle, _ call: (Frame) throws -> LunarlightStatus) throws -> Export? {
    let held = try engine.run(handle) { frame -> Handle? in
        try frame.done(try call(frame))
        return frame.takeHandle(lunarlight_trace_export_free)
    }
    return try held.map { try Export($0) }
}
