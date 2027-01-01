import CLunarlight
import Foundation
import Lunarlight
import LunarlightOpenID
import LunarlightSecret

/// A delivery as it arrived.
///
/// It is shown by the names of its headers and the length of its body.
public struct Delivery: Sendable, Redacting {
    /// The most signatures of one delivery that are tried, and the most a
    /// caller may let one carry.
    public static let mostSignatures = 16

    /// The most a caller may let a signed time differ from now, to either
    /// side.
    public static let mostTolerance: Duration = .seconds(1200)

    public var body: [UInt8]
    /// The headers, in the order they came: one may be there more than once.
    public var headers: [HeaderField]
    /// What the delivery was sent to, for a vendor that signs it too.
    public var method: String?
    public var url: String?

    public init(body: [UInt8], headers: [HeaderField], method: String? = nil, url: String? = nil) {
        self.body = body
        self.headers = headers
        self.method = method
        self.url = url
    }

    public var description: String {
        "Delivery(\(headers.map(\.name).joined(separator: " ")), \(body.count) bytes)"
    }

    /// What a check of a delivery is narrowed to.
    public struct Limits: Sendable, Hashable {
        /// How far a signed time is accepted from now, in whole seconds, in
        /// place of the scheme's own: from none to ``Delivery/mostTolerance``,
        /// and one past either is that one.
        public var tolerance: Duration?

        /// The most signatures a delivery may carry: one with more is refused
        /// as malformed before any is checked, from one to
        /// ``Delivery/mostSignatures``. Where it is `nil`, the first of so
        /// many are tried and the rest passed over.
        public var signatures: Int?

        public init(tolerance: Duration? = nil, signatures: Int? = nil) {
            self.tolerance = tolerance
            self.signatures = signatures
        }
    }

    /// The delivery, held to `scheme` with one of `keys` at the instant
    /// `clock` tells.
    ///
    /// - Throws: ``WebhookRefusal`` where it is not its sender's.
    public func verified(
        by scheme: Scheme, keys: [Key], limits: Limits = Limits(), clock: Clock = { Date() }
    ) throws -> Verified {
        var secrets: [Secret] = []
        let listed = keys.map { $0.written(into: &secrets) }
        var members: [JSON.Member] = [
            JSON.Member("headers", written(headers, into: &secrets)), JSON.Member("keys", .list(listed)),
            JSON.Member("now", .text(Instant.written(clock()))), scheme.member,
        ]
        if let method { members.append(JSON.Member("method", .text(method))) }
        if let url { members.append(JSON.Member("url", .text(url))) }
        if let tolerance = limits.tolerance {
            members.append(JSON.Member("tolerance", .whole(tolerance.wholeSeconds)))
        }
        if let most = limits.signatures { members.append(JSON.Member("most_signatures", .whole(most))) }
        let given = JSON.object(members).bytes
        let credentials = secrets.credentials
        return try refusing {
            try Verified { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_webhook_verify(
                    given, given.count, body, body.count, listed.start, listed.count, &frame.handle,
                    &frame.failure)
            }
        }
    }
}

/// The caller's store of the deliveries it accepted.
public protocol Seen: Sendable {
    /// Remembers `id` until `moment`, and answers whether it is new.
    ///
    /// Looking and remembering are one step, such as an insert that a unique
    /// key refuses: with two, two copies that arrive together are both new.
    func insert(_ id: String, until moment: Date) async throws -> Bool

    /// Forgets `id`, so that the next delivery that carries it is new: one
    /// whose handling failed, which its sender sends again. An id it does not
    /// hold is forgotten already.
    func release(_ id: String) async throws
}

/// A delivery that is its sender's.
public struct Verified: Sendable, CustomStringConvertible {
    /// What proved a delivery.
    public enum Proof: String, Sendable, CaseIterable {
        case signed
        case presented
    }

    private let handle: Handle

    /// The name of the scheme it was checked under: a vendor's, the header of
    /// a scheme of the caller's own, or `openid` for a token.
    ///
    /// A reader that takes one service's deliveries alone asks it: a delivery
    /// whose proof was presented names no id, and nothing else tells one
    /// service's credential from another's.
    public let scheme: String
    public let proof: Proof
    /// Which delivery it is, where something signed says so.
    public let id: String?
    /// Until when its signed time is accepted, where something signed a time.
    public let until: Date?
    /// The id of the key that held, where it has one. An application that
    /// takes one service's deliveries for several of its accounts tells them
    /// apart by it.
    public let key: String?
    /// The SHA-256 of the body it was checked with, in lower-case hex, and
    /// none for a token, which covers no body. A reader holds the bytes it
    /// reads to it, so that what it reads is what was checked.
    public let digest: String?

    /// What `token` proved, which ``once(_:until:)`` accepts once: a delivery
    /// under the scheme `openid`, presented rather than signed, whose id is the
    /// token's and whose signed time is accepted until the token is. It names
    /// no key and no digest, as a token covers no body. A token is presented
    /// again and again until it expires, so a caller that takes each once
    /// refuses it a second time.
    public init(_ token: IDToken) throws {
        try self.init { frame in
            lunarlight_id_token_verified(frame.lend(token.handle), &frame.handle, &frame.failure)
        }
    }

    /// The delivery `call` answers, with what proved it.
    init(_ call: (Frame) throws -> LunarlightStatus) throws {
        let made = try engine.made(freedBy: lunarlight_verified_free, call: call)
        try self.init(made, try engine.json(of: made, lunarlight_verified_proven))
    }

    private init(_ handle: Handle, _ read: JSON) throws {
        let proven = try Proven(read)
        self.handle = handle
        self.scheme = proven.scheme
        self.proof = proven.proof
        self.id = proven.id
        self.until = proven.until
        self.key = proven.key
        self.digest = proven.digest
    }

    /// What the engine says was proven. Its id and its time are null where
    /// nothing signed says them, its key where the key has no id, and its
    /// digest for a token.
    struct Proven {
        let scheme: String
        let proof: Proof
        let id: String?
        let until: Date?
        let key: String?
        let digest: String?

        init(_ read: JSON) throws {
            self.scheme = try read.needed("scheme", \.asText)
            self.proof = try read.needed("proof") { $0.asOne(of: Proof.self) }
            self.id = try read.nullable("id", \.asText)
            self.until = try read.nullable("until", \.asInstant)
            self.key = try read.nullable("key", \.asText)
            self.digest = try read.nullable("digest", \.asText)
        }
    }

    /// The delivery, unless `seen` was told of it before. It is remembered
    /// until `moment`, and never for less long than its signed time is
    /// accepted.
    ///
    /// - Throws: ``WebhookRefusal``: replayed for one the store held,
    ///   unidentified for one nothing says which delivery it is of, and
    ///   unkept, with its cause, for one the store failed to keep.
    public func once(_ seen: some Seen, until moment: Date) async throws -> Verified {
        let written = Array(Instant.written(moment).utf8)
        let read = try await kept { frame in
            lunarlight_verified_once(
                frame.lend(handle), written, written.count, &frame.buffer, &frame.task, &frame.failure)
        } by: { question in
            let id = try question.needed("id", \.asText)
            return .bool(try await seen.insert(id, until: try question.needed("until", \.asInstant)))
        }
        return try Verified(handle, read)
    }

    /// Forgets the delivery in `seen`, which ``once(_:until:)`` remembered,
    /// so that its sender's next attempt is accepted. One that names no id
    /// was never remembered, and the store is asked nothing.
    ///
    /// - Throws: ``WebhookRefusal``, unkept with its cause, where the store
    ///   failed; the delivery may still be remembered.
    public func release(from seen: some Seen) async throws {
        _ = try await kept { frame in
            lunarlight_verified_release(frame.lend(handle), &frame.buffer, &frame.task, &frame.failure)
        } by: { question in
            try await seen.release(try question.needed("id", \.asText))
            return .null
        }
    }

    /// What `call` comes to, with what it asks of the store answered by `ask`.
    /// What the store throws is never quoted: the refusal holds it.
    private func kept(
        _ call: (Frame) throws -> LunarlightStatus, by ask: (JSON) async throws -> JSON
    ) async throws -> JSON {
        var failed: (any Error)?
        do {
            return try await engine.step(handle, call: call).answered { question in
                do {
                    return ["ok": try await ask(question)]
                } catch let broken as EngineError {
                    throw broken
                } catch is CancellationError {
                    throw CancellationError()
                } catch {
                    failed = error
                    return ["error": .text(WebhookRefusal.Reason.unkept.rawValue)]
                }
            }
        } catch {
            if let refusal = try WebhookRefusal(error, cause: failed) { throw refusal }
            throw error
        }
    }

    public var description: String { "Verified(\(scheme), \(proof.rawValue))" }
}

/// A delivery that is not signed.
public struct SigningRefusal: Refusal, Equatable {
    /// `presented` for a scheme that is a token presented rather than a
    /// signature, `wrong_key` or `unusable_key` for a key the scheme does not
    /// sign with, and `unaddressed` where it signs an address that was not
    /// given.
    public let kind: String
    public let message: String
    public let said: JSON?
}

extension Delivery {
    /// The headers that sign the delivery of `body` as `scheme` signs one,
    /// with `key` at `moment`: its `id`, for a scheme that signs one, and the
    /// `method` and the `url` it is sent to, for one that signs them.
    ///
    /// - Throws: ``SigningRefusal`` where the scheme does not sign with the
    ///   key, or signs nothing.
    public static func signature(
        of body: [UInt8], by scheme: Scheme, key: Key, at moment: Date, id: String? = nil, method: String? = nil,
        url: String? = nil
    ) throws -> [HeaderField] {
        var secrets: [Secret] = []
        var members: [JSON.Member] = [
            JSON.Member("key", key.written(into: &secrets)), JSON.Member("at", .text(Instant.written(moment))),
            scheme.member,
        ]
        for (name, text) in [("id", id), ("method", method), ("url", url)] {
            if let text { members.append(JSON.Member(name, .text(text))) }
        }
        let given = JSON.object(members).bytes
        let credentials = secrets.credentials
        let read: JSON
        do {
            read = try engine.json { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_webhook_sign(
                    given, given.count, body, body.count, listed.start, listed.count, &frame.buffer,
                    &frame.failure)
            }
        } catch let said as EngineError where !said.isEveryones {
            throw SigningRefusal(kind: said.kind, message: said.message, said: said.said)
        }
        return try read.needed(\.asHeaders)
    }
}
