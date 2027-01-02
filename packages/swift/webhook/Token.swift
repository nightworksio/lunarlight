import CLunarlight
import Foundation
import Lunarlight
import LunarlightOpenID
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
            JSON.Member("email", .text(email)), JSON.Member("now", try Instant.written(at: clock())),
        ]
        if let issuers { members.append(JSON.Member("issuers", .texts(issuers))) }
        let given = try request(members, jwks)
        let credentials = secrets.credentials
        return try refusing {
            try Verified { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_webhook_verify_token(
                    given, given.count, listed.start, listed.count, &frame.handle, &frame.failure)
            }
        }
    }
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
    /// activity this is: a replay is told by the activity's own `id`. It is
    /// held to the rules of `LunarlightOpenID` and the framework's own, and
    /// ``Verified/init(_:)`` makes what it proved a delivery.
    ///
    /// - Throws: ``WebhookRefusal`` for one that is not accepted.
    public func check(
        _ headers: [HeaderField], channel: String, jwks: [UInt8]?, clock: Clock = { Date() }
    ) throws -> IDToken {
        var secrets: [Secret] = []
        let members: [JSON.Member] = [
            JSON.Member("headers", written(headers, into: &secrets)), JSON.Member("app_id", .text(appID)),
            JSON.Member("channel", .text(channel)), JSON.Member("now", try Instant.written(at: clock())),
            JSON.Member("cloud", .text(cloud.rawValue)),
        ]
        let given = try request(members, jwks ?? Array("null".utf8))
        let credentials = secrets.credentials
        let made = try refusing {
            try engine.made(freedBy: lunarlight_id_token_free) { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_webhook_check_bot_framework(
                    given, given.count, listed.start, listed.count, &frame.handle, &frame.failure)
            }
        }
        return try IDToken(made: made)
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

extension Bot.Endorsement {
    /// The keys the engine sorted, each null where it names no id.
    init(read: JSON) throws {
        self.init(
            endorsed: try read.needed("endorsed", \.items).map { try $0.unlessNull?.needed(\.asText) },
            passedOver: try read.needed("passed_over", \.asTexts))
    }
}
