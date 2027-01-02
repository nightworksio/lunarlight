import CLunarlight
import Foundation
import Lunarlight
import LunarlightSecret

/// What a token is held to. The rules name no time: a check reads it from its
/// clock, so one set of rules holds every token. What is left `nil` is the
/// engine's own.
///
/// What narrows the tokens that are accepted is stated by a `held(to…:)`,
/// which takes a value: a property set to a nonce that is `nil`, as one a
/// session has lost, would leave the rule out, and nobody would hear of it.
public struct IDTokenRules: Sendable, Redacting {
    /// What a token is.
    public enum Profile: String, Sendable, CaseIterable {
        case idToken = "id_token"
        /// A bearer token, which need not name `sub` or `iat`.
        case jwt
    }

    /// Those of whom one issued it.
    public var issuers: [String]
    /// Those of whom it was issued for one.
    public var audiences: [String]
    public var profile: Profile?
    /// The party it is to be authorised for.
    public private(set) var party: String?
    /// The nonce the sign-in was asked with.
    public private(set) var nonce: Secret?
    /// What was issued with it, which its hashes are held to.
    public private(set) var accessToken: Secret?
    public private(set) var code: Secret?
    /// Whether it must hold a hash of what was issued with it.
    public var requiresHashes = false
    /// The algorithms it may be signed with, as JWS names them.
    public var algorithms: [String]?
    /// How far its times are accepted past this clock, in whole seconds.
    public var leeway: Duration?
    /// How long ago the user may have signed in, in whole seconds.
    public private(set) var maxAge: Duration?
    /// How long it may be valid for, in whole seconds.
    public private(set) var lifetime: Duration?
    /// The fewest bits of an RSA key.
    public var fewestRSABits: UInt64?
    /// The pattern each claim named is held to.
    public private(set) var claims: [String: String] = [:]

    public init(issuers: [String], audiences: [String]) {
        self.issuers = issuers
        self.audiences = audiences
    }

    /// The rules, and that the token is authorised for `party`.
    public func held(toParty party: String) -> IDTokenRules { with { $0.party = party } }

    /// The rules, and that the token answers the sign-in asked with `nonce`.
    public func held(toNonce nonce: Secret) -> IDTokenRules { with { $0.nonce = nonce } }

    /// The rules, and that the token's hash is of the access token issued with
    /// it.
    public func held(toAccessToken token: Secret) -> IDTokenRules { with { $0.accessToken = token } }

    /// The rules, and that the token's hash is of the code issued with it.
    public func held(toCode code: Secret) -> IDTokenRules { with { $0.code = code } }

    /// The rules, and that the user signed in no longer than `age` ago.
    public func held(toMaxAge age: Duration) -> IDTokenRules { with { $0.maxAge = age } }

    /// The rules, and that the token is valid for no longer than `lifetime`.
    public func held(toLifetime lifetime: Duration) -> IDTokenRules { with { $0.lifetime = lifetime } }

    /// The rules, and that the claim `name` is as `pattern` says.
    public func held(toClaim name: String, _ pattern: String) -> IDTokenRules { with { $0.claims[name] = pattern } }

    private func with(_ change: (inout IDTokenRules) -> Void) -> IDTokenRules {
        var made = self
        change(&made)
        return made
    }

    public var description: String { "IDTokenRules(\(issuers.joined(separator: ", ")))" }

    /// Whether `name` names an algorithm a token is checked with, as JWS
    /// names it.
    public static func isAlgorithm(_ name: String) throws -> Bool {
        let given = Array(name.utf8)
        return try engine.flag { frame in
            lunarlight_openid_is_algorithm(given, given.count, &frame.flag, &frame.failure)
        }
    }

    /// `token` held to the rules at the instant `clock` tells, as the engine
    /// is handed it.
    private func presenting(_ token: Secret, _ clock: Clock, into secrets: inout [Secret]) throws -> [JSON.Member] {
        var members: [JSON.Member] = [
            JSON.Member("token", secrets.place(token)), JSON.Member("issuers", .texts(issuers)),
            JSON.Member("audiences", .texts(audiences)), JSON.Member("now", try Instant.written(at: clock())),
        ]
        for (name, text) in [("profile", profile?.rawValue), ("party", party)] {
            if let text { members.append(JSON.Member(name, .text(text))) }
        }
        for (name, secret) in [("nonce", nonce), ("access_token", accessToken), ("code", code)] {
            if let secret { members.append(JSON.Member(name, secrets.place(secret))) }
        }
        for (name, length) in [("leeway", leeway), ("max_age", maxAge), ("lifetime", lifetime)] {
            if let length { members.append(JSON.Member(name, .whole(length.wholeSeconds))) }
        }
        if requiresHashes { members.append(JSON.Member("require_hashes", true)) }
        if let algorithms { members.append(JSON.Member("algorithms", .texts(algorithms))) }
        if let fewestRSABits { members.append(JSON.Member("fewest_rsa_bits", .whole(fewestRSABits))) }
        if !claims.isEmpty {
            let held = claims.sorted { $0.key < $1.key }.map { JSON.Member($0.key, .text($0.value)) }
            members.append(JSON.Member("claims", .object(held)))
        }
        return members
    }

    /// What a token the screen passed names.
    public struct Screened: Sendable, Hashable {
        public let issuer: String
        /// The key it names, `nil` where it names none.
        public let keyID: String?
    }

    /// `token` held to the rules with no key, for a caller that fetches the
    /// issuer's keys for each token: the issuer and the key it names. Nothing
    /// is proven: a token the screen passes is checked whole.
    ///
    /// - Throws: ``OpenIDRefusal`` for one that is not accepted.
    public func screen(_ token: Secret, clock: Clock = { Date() }) throws -> Screened {
        var secrets: [Secret] = []
        let given = JSON.object(try presenting(token, clock, into: &secrets)).bytes
        let credentials = secrets.credentials
        let read = try refusing {
            try engine.json { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_openid_screen(
                    given, given.count, listed.start, listed.count, &frame.buffer, &frame.failure)
            }
        }
        return try Screened(read: read)
    }

    /// `token`, checked with the issuer's keys `jwks`, as it publishes them,
    /// at the instant `clock` tells. Keys that are `nil` are none, and the
    /// token is refused as ``OpenIDRefusal/Reason/unusableKey``.
    ///
    /// - Throws: ``OpenIDRefusal`` for one that is not accepted.
    public func check(_ token: Secret, jwks: [UInt8]?, clock: Clock = { Date() }) throws -> IDToken {
        var secrets: [Secret] = []
        let request = JSON.object(try presenting(token, clock, into: &secrets))
        let given = try jwks.map { try request.bytes(adding: "jwks", raw: $0) } ?? request.bytes
        let credentials = secrets.credentials
        let made = try refusing {
            try engine.made(freedBy: lunarlight_id_token_free) { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_openid_check(
                    given, given.count, listed.start, listed.count, &frame.handle, &frame.failure)
            }
        }
        return try IDToken(made: made)
    }
}

/// A token that was checked. What it says is asked for, and is not shown: it
/// is shown by its issuer alone.
public struct IDToken: Sendable, Redacting {
    /// What the engine holds of it, which a module of the package that takes
    /// a token lends to its own calls.
    package let handle: Handle

    /// Who issued it.
    public let issuer: String
    /// Whom it is about, `nil` where a bearer token names none.
    public let subject: String?
    /// Which token it is: `openid:` and the SHA-256 of its first two parts and
    /// the dot between them, as they were presented, in lower-case hex. A
    /// caller that takes each token once keeps it by this.
    public let id: String
    /// Until when it is accepted: its expiry and the leeway it was checked
    /// with, and the last instant there is where that is past it. A caller
    /// that takes each token once keeps its ``id`` until then.
    public let until: Date

    /// The token `made`, which a check answered, with what it says: for this
    /// module, and for a module of the package whose own check answers one.
    package init(made: Handle) throws {
        let read = try engine.json(of: made, lunarlight_id_token_said)
        let id = try engine.text(of: made, lunarlight_id_token_id)
        let until = try engine.run(made) { frame -> Int64 in
            try frame.done(
                lunarlight_id_token_until(frame.lend(made), &frame.milliseconds, &frame.failure))
            return frame.milliseconds
        }
        self.handle = made
        self.issuer = try read.needed("issuer", \.asText)
        self.subject = try read.nullable("subject", \.asText)
        self.id = id
        self.until = Instant.date(until)
    }

    /// Its claim `name` as text, where it carries one a pattern reads.
    public func claim(_ name: String) throws -> String? {
        let given = Array(name.utf8)
        return try engine.optional(handle) { frame in
            lunarlight_id_token_claim(
                frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
        }
    }

    public var description: String { "IDToken(issuer: \(issuer))" }
}

extension IDTokenRules.Screened {
    /// What the engine read of a token, whose key is null where it names none.
    init(read: JSON) throws {
        self.init(issuer: try read.needed("issuer", \.asText), keyID: try read.nullable("key_id", \.asText))
    }
}
