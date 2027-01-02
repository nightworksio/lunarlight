// `LunarlightCassette`: recorded HTTP exchanges read, scrubbed, replayed and
// recorded, over the engine of the Rust crate lunarlight-cassette.

import CLunarlight
import Lunarlight
import LunarlightSecret

/// The part of the engine this module calls.
let engine = Component("cassette")

/// A cassette that cannot be read, or that holds what no file can.
public struct CassetteError: Refusal, Equatable {
    /// `not_json`, `too_long`, `version` or `invalid`.
    public let kind: String
    public let message: String
    /// The name of the format it most likely meant, where one is misspelt.
    public let meant: String?
    public let said: JSON?
}

/// What `work` answers, a refusal of the reader's as a ``CassetteError``.
private func reading<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError where !said.isEveryones {
        throw CassetteError(
            kind: said.kind, message: said.message, meant: try said.detail.omissible("meant", \.asText),
            said: said.said)
    }
}

/// A cassette a credential is still in, by the places it is at, each named
/// without the credential.
public struct Leak: Refusal, Equatable {
    /// `leak`.
    public let kind: String
    public let message: String
    /// Where each credential is, such as `exchange 0, in the URL`.
    public let places: [String]
    public let said: JSON?
}

/// What `work` answers, a cassette the engine refuses for a credential
/// still in it as a ``Leak``.
func scrubbing<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch let said as EngineError where said.kind == "leak" {
        throw Leak(
            kind: said.kind, message: said.message, places: try said.detail.needed("places", \.asTexts),
            said: said.said)
    }
}

/// What `work` answers, a request the engine says went unanswered as
/// ``Unanswered``.
func sending<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch {
        throw unanswered(error)
    }
}

/// `error` as ``Unanswered``, where it is a request that went so.
func unanswered(_ error: any Error) -> any Error {
    guard let said = error as? EngineError, let way = Unanswered.Way(rawValue: said.kind) else { return error }
    return Unanswered(way, said.message, said: said.said)
}

/// Recorded HTTP exchanges, read from a file or handed over by a recorder.
///
/// It is shown by its type alone: one read from a file that was never
/// scrubbed holds whatever was recorded.
public struct Cassette: Sendable, CustomStringConvertible {
    let handle: Handle

    init(_ handle: Handle) { self.handle = handle }

    /// The cassette the text of a file holds, of at most `bytes` where they
    /// are given, and within the reader's own limits.
    ///
    /// - Throws: ``CassetteError``.
    public init(_ text: String, atMost bytes: UInt64? = nil) throws {
        let given = Array(text.utf8)
        let limits = JSON.object(bytes.map { [JSON.Member("bytes", .whole($0))] } ?? []).bytes
        self.handle = try reading {
            try engine.made(freedBy: lunarlight_cassette_free) { frame in
                lunarlight_cassette_read(
                    given, given.count, limits, limits.count, &frame.handle, &frame.failure)
            }
        }
    }

    /// What it holds: `{ "recorded_at", "exchanges": [{ "request",
    /// "response", "latency_ms" }] }`.
    ///
    /// An exchange that went unanswered has `failure` in place of its
    /// response, and beside an `unconnected` one `unconnected`, why no
    /// connection was made, where the file says. A body is `{ "text", "scrubbed" }`, `{ "base64", "scrubbed" }`
    /// where it is not UTF-8, or `{ "omitted": "too_long" | "secret" }`, and
    /// what the file does not hold is null.
    public func exchanges() throws -> JSON { try engine.json(of: handle, lunarlight_cassette_exchanges) }

    /// The text of its file, as every implementation writes it.
    ///
    /// - Throws: ``CassetteError`` for one that holds a request no client
    ///   sends.
    public func written() throws -> String {
        try reading { try engine.text(of: handle, lunarlight_cassette_written) }
    }

    /// The cassette, scrubbed by `scrub`: for one that was recorded
    /// elsewhere, or before these rules.
    ///
    /// - Throws: ``Leak`` where a credential is still in it, and
    ///   ``EngineError`` of their own kind for rules that make no redactor.
    public func scrubbed(_ scrub: Scrub) throws -> Cassette {
        var secrets: [Secret] = []
        let given = scrub.written(into: &secrets).bytes
        let credentials = secrets.credentials
        return Cassette(
            try scrubbing {
                try engine.made(handle, freedBy: lunarlight_cassette_free) { frame in
                    let listed = try frame.lend(credentials)
                    return lunarlight_cassette_scrubbed(
                        frame.lend(handle), given, given.count, listed.start, listed.count, &frame.handle,
                        &frame.failure)
                }
            })
    }

    public var description: String { "Cassette" }
}
