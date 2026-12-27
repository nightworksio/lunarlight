import Foundation
import Lunarlight
import LunarlightSecret

/// A body as a cassette writes one: its text, or its bytes in base64 where
/// they are not UTF-8.
private func form(_ body: [UInt8]) -> JSON {
    let text = String(decoding: body, as: UTF8.self)
    // Bytes that are no UTF-8 are read with another character in place of
    // theirs, so they are not written back as they were.
    if text.utf8.elementsEqual(body) { return ["text": .text(text)] }
    return ["base64": .text(Data(body).base64EncodedString())]
}

/// A request as it is sent.
public struct Request: Sendable, Equatable, Redacting {
    public var method: String
    /// The URL, which may carry a credential.
    public var url: SecretText
    public var headers: [SecretHeader]
    public var body: [UInt8]?
    /// Whether the body carries a secret, so that it is not recorded.
    public var isSealed: Bool

    public init(
        _ method: String, _ url: SecretText, headers: [SecretHeader] = [], body: [UInt8]? = nil,
        isSealed: Bool = false
    ) {
        self.method = method
        self.url = url
        self.headers = headers
        self.body = body
        self.isSealed = isSealed
    }

    /// The method, and the URL without the places it can carry a credential in,
    /// its query among them.
    public var description: String { "Request(\(method) \(url.withoutCredentials()))" }

    /// The request as the engine reads it, each secret by its place among
    /// `secrets`.
    func written(into secrets: inout [Secret]) -> JSON {
        let carried = headers.map { $0.written(into: &secrets) }
        var written: [JSON.Member] = [
            JSON.Member("method", .text(method)), JSON.Member("url", url.pieces(into: &secrets)),
            JSON.Member("headers", .list(carried)), JSON.Member("sealed", .bool(isSealed)),
        ]
        if let body { written.append(JSON.Member("body", form(body))) }
        return .object(written)
    }
}

/// What a request was answered.
///
/// It is shown by its status and the length of its body.
public struct Response: Sendable, Hashable, Redacting {
    public var status: Int
    public var headers: [HeaderField]
    /// The body, `nil` where it was not kept.
    public var body: [UInt8]?

    public init(status: Int, headers: [HeaderField] = [], body: [UInt8]?) {
        self.status = status
        self.headers = headers
        self.body = body
    }

    public var description: String {
        "Response(\(status), \(body.map { "\($0.count) bytes" } ?? "a body that was not kept"))"
    }

    /// The response as the engine reads one from a client.
    var written: JSON {
        [
            "status": .whole(status), "headers": .list(headers.map { [.text($0.name), .text($0.value)] }),
            "body": body.map(form) ?? JSON.null,
        ]
    }

    /// The response the engine writes.
    init(read: JSON) throws {
        self.status = try read.needed("status", \.asInt)
        self.headers = try read.needed("headers", \.asHeaders)
        self.body = try read.nullable("body") { body in
            // Text, or base64 where the bytes are no UTF-8.
            body["text"]?.asText.map { Array($0.utf8) } ?? body["base64"]?.asBase64
        }
    }
}
