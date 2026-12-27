import CLunarlight
import Foundation
import Lunarlight
import LunarlightSecret

/// Checks an issuer's keys where they are read, before they are used: `jwks`
/// as the issuer publishes them.
///
/// - Throws: ``WebhookRefusal`` for keys that cannot be used.
public func checkKeys(_ jwks: [UInt8]) throws {
    try refusing {
        try engine.told { frame in
            lunarlight_webhook_check_jwks(jwks, jwks.count, &frame.failure)
        }
    }
}

/// The bytes of a request of `members`, with the keys `jwks` as they were
/// published, whose repeated names the engine judges.
private func request(_ members: [JSON.Member], _ jwks: [UInt8]?) throws -> [UInt8] {
    let request = JSON.object(members)
    guard let jwks else { return request.bytes }
    return try request.bytes(adding: "jwks", raw: jwks)
}

/// A token pushed to the caller with a delivery, in its `Authorization`
/// header, such as Google's.
public struct PushedToken: Sendable, Hashable {
    /// Whom it is to be issued for.
    public var audience: String
    /// The account it is to be issued to.
    public var email: String
    /// The names the issuer calls itself by, Google's where it is `nil`.
    public var issuers: [String]?

    public init(audience: String, email: String, issuers: [String]? = nil) {
        self.audience = audience
        self.email = email
        self.issuers = issuers
    }

    /// The token among `headers`, checked with the issuer's keys `jwks` at the
    /// instant `clock` tells.
    ///
    /// - Throws: ``WebhookRefusal`` for one that is not accepted.
    public func verified(
        _ headers: [HeaderField], jwks: [UInt8], clock: Clock = { Date() }
    ) throws -> Verified {
        var secrets: [Secret] = []
        var members: [JSON.Member] = [
            JSON.Member("headers", written(headers, into: &secrets)), JSON.Member("audience", .text(audience)),
            JSON.Member("email", .text(email)), JSON.Member("now", .text(Instant.written(clock()))),
        ]
        if let issuers { members.append(JSON.Member("issuers", .texts(issuers))) }
        let given = try request(members, jwks)
        let credentials = secrets.credentials
        return try refusing {
            try Verified { frame in
                lunarlight_webhook_verify_token(
                    given, given.count, try frame.lend(credentials), &frame.handle, &frame.failure)
            }
        }
    }
}

/// What an ID token is held to. The rules name no time: a check reads it from
/// its clock, so one set of rules holds every token. What is left `nil` is
/// the engine's own.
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

    /// Whether `name` names an algorithm an ID token is checked with, as JWS
    /// names it.
    public static func isAlgorithm(_ name: String) throws -> Bool {
        let given = Array(name.utf8)
        return try engine.flag { frame in
            lunarlight_webhook_is_token_algorithm(given, given.count, &frame.flag, &frame.failure)
        }
    }

    /// `token` held to the rules at the instant `clock` tells, as the engine
    /// is handed it.
    fileprivate func presenting(_ token: Secret, _ clock: Clock, into secrets: inout [Secret]) -> [JSON.Member] {
        var members: [JSON.Member] = [
            JSON.Member("token", secrets.place(token)), JSON.Member("issuers", .texts(issuers)),
            JSON.Member("audiences", .texts(audiences)), JSON.Member("now", .text(Instant.written(clock()))),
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
    /// - Throws: ``WebhookRefusal`` for one that is not accepted.
    public func screen(_ token: Secret, clock: Clock = { Date() }) throws -> Screened {
        var secrets: [Secret] = []
        let given = JSON.object(presenting(token, clock, into: &secrets)).bytes
        let credentials = secrets.credentials
        let read = try refusing {
            try engine.json { frame in
                lunarlight_webhook_screen_id_token(
                    given, given.count, try frame.lend(credentials), &frame.buffer, &frame.failure)
            }
        }
        return try Screened(read: read)
    }

    /// `token`, checked with the issuer's keys `jwks`, as it publishes them,
    /// at the instant `clock` tells.
    ///
    /// - Throws: ``WebhookRefusal`` for one that is not accepted.
    public func check(_ token: Secret, jwks: [UInt8]?, clock: Clock = { Date() }) throws -> IDToken {
        var secrets: [Secret] = []
        let given = try request(presenting(token, clock, into: &secrets), jwks)
        let credentials = secrets.credentials
        return try IDToken { frame in
            lunarlight_webhook_check_id_token(
                given, given.count, try frame.lend(credentials), &frame.handle, &frame.failure)
        }
    }
}

/// An ID token that was checked. What it says is asked for, and is not shown:
/// it is shown by its issuer alone.
public struct IDToken: Sendable, Redacting {
    private let handle: Handle

    /// Who issued it.
    public let issuer: String
    /// Whom it is about, `nil` where a bearer token names none.
    public let subject: String?

    fileprivate init(_ call: (Frame) throws -> LunarlightStatus) throws {
        let made = try refusing { try engine.made(freedBy: lunarlight_id_token_free, call: call) }
        let read = try engine.json(of: made, lunarlight_id_token_said)
        self.handle = made
        self.issuer = try read.needed("issuer", \.asText)
        self.subject = try read.nullable("subject", \.asText)
    }

    /// What was proven, which ``Verified/once(_:until:)`` accepts once.
    public func verified() throws -> Verified {
        try Verified { frame in
            lunarlight_id_token_verified(frame.lend(handle), &frame.handle, &frame.failure)
        }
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

/// A bot of Microsoft's Bot Framework, which a channel posts activities to.
public struct Bot: Sendable, Hashable {
    /// The cloud a bot is in, whose rules its tokens are held to.
    public enum Cloud: String, Sendable, CaseIterable {
        case publicCloud = "public"
        case usGovernment = "us_government"
    }

    public var appID: String
    public var cloud: Cloud

    public init(appID: String, cloud: Cloud = .publicCloud) {
        self.appID = appID
        self.cloud = cloud
    }

    /// The token the framework sent with an activity of `channel`, such as
    /// `msteams`, among the `headers` it arrived with, checked with the keys
    /// of the framework's set `jwks`.
    ///
    /// Its `serviceurl` claim, in lower case as the Bot Connector writes it,
    /// names the service the activity is answered through, which the activity
    /// names too, and the caller holds the one to the other. The token is sent
    /// with every activity while it lasts, so it says nothing of which
    /// activity this is: a replay is told by the activity's own `id`.
    ///
    /// - Throws: ``WebhookRefusal`` for one that is not accepted.
    public func check(
        _ headers: [HeaderField], channel: String, jwks: [UInt8]?, clock: Clock = { Date() }
    ) throws -> IDToken {
        var secrets: [Secret] = []
        let members: [JSON.Member] = [
            JSON.Member("headers", written(headers, into: &secrets)), JSON.Member("app_id", .text(appID)),
            JSON.Member("channel", .text(channel)), JSON.Member("now", .text(Instant.written(clock()))),
            JSON.Member("cloud", .text(cloud.rawValue)),
        ]
        let given = try request(members, jwks ?? Array("null".utf8))
        let credentials = secrets.credentials
        return try IDToken { frame in
            lunarlight_webhook_check_bot_framework(
                given, given.count, try frame.lend(credentials), &frame.handle, &frame.failure)
        }
    }

    /// The keys of the framework's set, by whether they are endorsed for a
    /// channel.
    public struct Endorsement: Sendable, Hashable {
        /// The ids of the keys endorsed for the channel, as they were read,
        /// `nil` for one that names none.
        public let endorsed: [String?]
        /// The ids of those published for other channels alone.
        public let passedOver: [String]

        /// Whether `keyID` names a key the set publishes for other channels
        /// alone: a token that names one is refused for the channel, and is
        /// not the sign to fetch the set again.
        public func passesOver(_ keyID: String) -> Bool { passedOver.contains(keyID) }
    }

    /// The keys of the framework's set `jwks`, as it publishes them, endorsed
    /// for `channel`.
    ///
    /// - Throws: ``WebhookRefusal`` for a set that is not one.
    public static func endorsement(of jwks: [UInt8], for channel: String) throws -> Endorsement {
        let named = Array(channel.utf8)
        let read = try refusing {
            try engine.json { frame in
                lunarlight_webhook_bot_framework_endorsement(
                    jwks, jwks.count, named, named.count, &frame.buffer, &frame.failure)
            }
        }
        return try Endorsement(read: read)
    }
}

extension IDTokenRules.Screened {
    /// What the engine read of a token, whose key is null where it names none.
    init(read: JSON) throws {
        self.init(issuer: try read.needed("issuer", \.asText), keyID: try read.nullable("key_id", \.asText))
    }
}

extension Bot.Endorsement {
    /// The keys the engine sorted, each null where it names no id.
    init(read: JSON) throws {
        self.init(
            endorsed: try read.needed("endorsed", \.items).map { try $0.unlessNull?.needed(\.asText) },
            passedOver: try read.needed("passed_over", \.asTexts))
    }
}
