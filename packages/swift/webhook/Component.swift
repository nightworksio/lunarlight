// `LunarlightWebhook`: a webhook's delivery verified and accepted once, the
// tokens of a push and of the Bot Framework checked, and a delivery signed as
// its vendor would, over the engine of the Rust crate lunarlight-webhook.
//
// Every check reads the time through the clock it is handed, which it asks
// once, before the engine is asked: a test or a queue judges a delivery at
// the time it chooses, and one check judges every time it holds by one
// instant.

import Foundation
import Lunarlight
import LunarlightSecret

/// The part of the engine this module calls.
let engine = Component("webhook")

/// Tells the instant a check judges by.
public typealias Clock = @Sendable () -> Date

/// A delivery or a token that is not accepted. The message is the engine's,
/// and quotes no key and no signature.
///
/// It is shown by its message, as what a store threw may quote more than is to
/// be logged.
public struct WebhookRefusal: Refusal, Redacting {
    /// Why, by the name every language shares.
    public enum Reason: String, Sendable, CaseIterable {
        /// The delivery carries no ``WebhookRefusal/what``.
        case missing
        /// The delivery carries ``WebhookRefusal/what`` more than once.
        case repeated
        /// The delivery's ``WebhookRefusal/what`` is not in its form.
        case malformed
        /// No key verifies the delivery.
        case wrongSignature = "wrong_signature"
        /// The delivery's time is not accepted: it ``WebhookRefusal/timing``.
        case outsideTolerance = "outside_tolerance"
        /// The delivery was accepted before.
        case replayed
        /// Nothing signed in the delivery says which delivery it is.
        case unidentified
        /// Whether the delivery was accepted before could not be kept:
        /// ``WebhookRefusal/cause``.
        case unkept
        /// There is no key to verify the delivery with.
        case noKey = "no_key"
        /// A key is not written the way this vendor writes its keys.
        case unusableKey = "unusable_key"
        /// The delivery names a key that is not known here.
        case unknownKey = "unknown_key"
        /// The vendor signs the address it sends to, which was not given.
        case unaddressed
        /// The token is signed with an algorithm that is not accepted.
        case algorithm
        /// The token marks a member of its header as critical, an extension
        /// that is not understood.
        case critical
        /// The key the token names is not one for its algorithm, or is shorter
        /// than the RSA keys the rules take.
        case unfitKey = "unfit_key"
        /// The token was issued by someone else.
        case wrongIssuer = "wrong_issuer"
        /// The token was issued for someone else.
        case wrongAudience = "wrong_audience"
        /// The token was issued to another account.
        case wrongAccount = "wrong_account"
        /// The token was issued for another sign-in.
        case wrongNonce = "wrong_nonce"
        /// The token says the user signed in longer ago than is accepted.
        case staleSignIn = "stale_sign_in"
        /// The token carries no accepted value of the claim
        /// ``WebhookRefusal/what``.
        case wrongClaim = "wrong_claim"
    }

    /// Which time of a delivery or a token is not accepted.
    public enum Timing: String, Sendable, CaseIterable {
        /// It was signed too long ago, or has expired.
        case expired
        /// It is not valid yet.
        case notYet = "not_yet"
        /// It was signed or issued ahead of this clock.
        case issuedAhead = "issued_ahead"
        /// It expires before it was issued.
        case backward
        /// It is valid for longer than is accepted.
        case tooLong = "too_long"
        /// It says no time it expires.
        case noExpiry = "no_expiry"
        /// It says no time it was issued.
        case noIssue = "no_issue"
        /// It says a time that is not a whole number of seconds from 1970.
        case notWhole = "not_whole"
    }

    public let reason: Reason
    public let message: String
    /// The header or the claim it is about, where it is about one.
    public let what: String?
    /// Which time is not accepted, where one is not.
    public let timing: Timing?
    /// What a store threw, where a delivery could not be kept.
    public let cause: (any Error)?
    public let said: JSON?

    public var kind: String { reason.rawValue }

    /// The refusal `error` is, `nil` where it is another failure.
    init?(_ error: any Error, cause: (any Error)? = nil) throws {
        guard let said = error as? EngineError, let reason = Reason(rawValue: said.kind) else { return nil }
        self.reason = reason
        self.message = said.message
        self.what = try said.detail.omissible("what", \.asText)
        self.timing = try said.detail.omissible("timing") { $0.asOne(of: Timing.self) }
        self.cause = cause
        self.said = said.said
    }
}

/// What `work` answers, a refusal of the engine's as a ``WebhookRefusal``.
func refusing<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch {
        if let refusal = try WebhookRefusal(error) { throw refusal }
        throw error
    }
}

/// `headers` as the engine reads them, but the value of an `Authorization`
/// header, a credential, which crosses as a secret of `secrets`.
func written(_ headers: [HeaderField], into secrets: inout [Secret]) -> JSON {
    var pairs: [JSON] = []
    for header in headers {
        if header.name.lowercased() == "authorization" {
            pairs.append([.text(header.name), [["secret": secrets.place(Secret(header.value))]]])
        } else {
            pairs.append([.text(header.name), .text(header.value)])
        }
    }
    return .list(pairs)
}
