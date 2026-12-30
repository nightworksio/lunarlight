// `LunarlightOpenID`: an OpenID Connect ID token, or another signed token
// that says who presented it, checked against the rules a caller states, over
// the engine of the Rust crate lunarlight-openid.
//
// Every check reads the time through the clock it is handed, which it asks
// once, before the engine is asked: a test or a queue judges a token at the
// time it chooses, and one check judges every time it holds by one instant.

import Foundation
import Lunarlight

/// The part of the engine this module calls.
let engine = Component("openid")

/// Tells the instant a check judges by.
public typealias Clock = @Sendable () -> Date

/// A token that is not accepted. The message is the engine's, and quotes no
/// token and no key.
public struct OpenIDRefusal: Refusal, Equatable {
    /// Why, by the name every language shares.
    public enum Reason: String, Sendable, CaseIterable {
        /// The ``OpenIDRefusal/what`` is not in its form.
        case malformed
        /// No key verifies the token.
        case wrongSignature = "wrong_signature"
        /// The token's time is not accepted: it ``OpenIDRefusal/timing``.
        case outsideTolerance = "outside_tolerance"
        /// A key is not written the way the issuer's keys are written.
        case unusableKey = "unusable_key"
        /// The token names a key that is not known here.
        case unknownKey = "unknown_key"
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
        /// The token was issued for another sign-in.
        case wrongNonce = "wrong_nonce"
        /// The token says the user signed in longer ago than is accepted.
        case staleSignIn = "stale_sign_in"
        /// The token carries no accepted value of the claim
        /// ``OpenIDRefusal/what``.
        case wrongClaim = "wrong_claim"
    }

    /// Which time of a token is not accepted.
    public enum Timing: String, Sendable, CaseIterable {
        /// It has expired.
        case expired
        /// It is not valid yet.
        case notYet = "not_yet"
        /// It was issued ahead of this clock.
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
    /// The part or the claim it is about, where it is about one.
    public let what: String?
    /// Which time is not accepted, where one is not.
    public let timing: Timing?
    public let said: JSON?

    public var kind: String { reason.rawValue }

    /// The refusal `error` is, `nil` where it is another failure.
    init?(_ error: any Error) throws {
        guard let said = error as? EngineError, let reason = Reason(rawValue: said.kind) else { return nil }
        self.reason = reason
        self.message = said.message
        self.what = try said.detail.omissible("what", \.asText)
        self.timing = try said.detail.omissible("timing") { $0.asOne(of: Timing.self) }
        self.said = said.said
    }
}

/// What `work` answers, a refusal of the engine's as an ``OpenIDRefusal``.
func refusing<Answer>(_ work: () throws -> Answer) throws -> Answer {
    do {
        return try work()
    } catch {
        if let refusal = try OpenIDRefusal(error) { throw refusal }
        throw error
    }
}
