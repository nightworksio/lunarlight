import Lunarlight
import LunarlightSecret

/// How a sender proves that a delivery is its own.
public struct Scheme: Sendable, Hashable {
    /// How the bytes of a signature are written.
    public enum Encoding: String, Sendable, CaseIterable {
        case hex
        case base64
    }

    /// The hash of an HMAC.
    public enum Hash: String, Sendable, CaseIterable {
        case sha1
        case sha256
    }

    /// The member of a request that names the scheme.
    let member: JSON.Member

    /// The scheme of `vendor`, one of ``vendors``.
    public static func vendor(_ vendor: String) -> Scheme { Scheme(member: JSON.Member("vendor", .text(vendor))) }

    /// An HMAC of the body in `header`, after `prefix`.
    public static func body(header: String, prefix: String = "", hash: Hash, encoding: Encoding) -> Scheme {
        own([
            "kind": "body", "header": .text(header), "prefix": .text(prefix), "hash": .text(hash.rawValue),
            "encoding": .text(encoding.rawValue),
        ])
    }

    /// A signed time and signatures in `header`, as `t=…,v1=…`, its
    /// signatures named `label`.
    public static func stamped(header: String, label: String = "v1") -> Scheme {
        own(["kind": "stamped", "header": .text(header), "label": .text(label)])
    }

    /// A token presented in `header`, compared with the key.
    public static func token(header: String) -> Scheme { own(["kind": "token", "header": .text(header)]) }

    private static func own(_ described: JSON) -> Scheme { Scheme(member: JSON.Member("scheme", described)) }

    /// The vendors whose schemes the engine knows, by name.
    public static let vendors = [
        "booking_experts", "calendly", "discord", "forgejo_gitea", "github", "gitlab", "gitlab_token", "google_ads",
        "hubspot", "leat", "linkedin", "mailchimp", "matrix_appservice", "meta", "mollie", "pipedrive", "plug_and_pay",
        "resos", "shopify", "slack", "standard_webhooks", "standard_webhooks_asymmetric", "stripe", "tally", "trengo",
        "twilio", "typeform", "webinargeek", "weeztix", "woocommerce", "zapier",
    ]
}

/// A key a delivery is signed with, as its vendor writes its keys. It is
/// shown as the secret it was made from.
public struct Key: Sendable, Equatable, Redacting {
    private let secret: Secret
    private let isPrivate: Bool

    /// What a scheme that names its keys names this one by.
    public let id: String?

    /// The shared key `secret`.
    public init(_ secret: Secret, id: String? = nil) {
        self.secret = secret
        self.isPrivate = false
        self.id = id
    }

    /// The private key whose PEM is `pem`, for a scheme that signs with one.
    public init(privatePEM pem: Secret, id: String? = nil) {
        self.secret = pem
        self.isPrivate = true
        self.id = id
    }

    public var description: String { "Key(\(secret))" }

    /// The key as the engine is handed one, its secret by its place among
    /// `secrets`.
    func written(into secrets: inout [Secret]) -> JSON {
        var members: [JSON.Member] = [JSON.Member(isPrivate ? "pem" : "secret", secrets.place(secret))]
        if let id { members.append(JSON.Member("id", .text(id))) }
        return .object(members)
    }
}
