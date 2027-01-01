import CLunarlight
import Lunarlight
import LunarlightSecret

/// A text a ``Gate`` checked and found no secret in. Only a gate makes one,
/// so a function that takes one takes only a text that was checked.
public struct CheckedText: Sendable, Hashable, CustomStringConvertible {
    public let text: String

    fileprivate init(_ text: String) { self.text = text }

    /// The text.
    public var description: String { text }
}

/// What looks for known secrets in a text before it is written, however the
/// text writes them: as it is, and as JSON, URLs, forms, XML, Base64,
/// hexadecimal, quoted-printable and UTF-16 write one, broken over lines or
/// not. It reads no other encoding, such as Base32.
///
/// It shares no code with the redactor, so a fault in one is not hidden by
/// the other. A blank secret is left out: it is in every text.
public struct Gate: Sendable, CustomStringConvertible {
    private let handle: Handle

    init(_ handle: Handle) { self.handle = handle }

    /// The gate of `secrets`.
    ///
    /// - Throws: ``RedactError`` of kind `known` for secrets too many, or too
    ///   long, to be looked for at once.
    public init(_ secrets: [Secret]) throws {
        let credentials = secrets.credentials
        self.handle = try refusing {
            try engine.made(freedBy: lunarlight_gate_free) { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_gate_new(listed.start, listed.count, &frame.handle, &frame.failure)
            }
        }
    }

    /// Whether `text` holds a secret, however it is written in it.
    public func finds(in text: [UInt8]) throws -> Bool {
        try engine.flag(handle) { frame in
            lunarlight_gate_finds(frame.lend(handle), text, text.count, &frame.flag, &frame.failure)
        }
    }

    /// `text`, where it holds no secret.
    ///
    /// - Throws: ``RedactError`` of kind `leak` where it holds one.
    public func check(_ text: String) throws -> CheckedText {
        let given = Array(text.utf8)
        return CheckedText(
            try refusing {
                try engine.text(handle) { frame in
                    lunarlight_gate_check(
                        frame.lend(handle), given, given.count, &frame.buffer, &frame.failure)
                }
            })
    }

    /// `text` redacted by `redactor`, where what is left holds no secret.
    ///
    /// - Throws: ``RedactError`` of kind `leak` where it holds one all the
    ///   same.
    public func check(_ text: String, redactedBy redactor: Redactor) throws -> CheckedText {
        let given = Array(text.utf8)
        return CheckedText(
            try refusing {
                try engine.text(handle, redactor.handle) { frame in
                    lunarlight_gate_redacted(
                        frame.lend(handle), frame.lend(redactor.handle), given, given.count, &frame.buffer,
                        &frame.failure)
                }
            })
    }

    public var description: String { "Gate" }
}

/// Whether a recorded value holds what is taken again, where a service makes
/// some values afresh on every run. Every value but those named is held to
/// itself.
public struct Alike: Sendable, CustomStringConvertible {
    private let handle: Handle

    /// The comparison that holds to their shape alone a UUID where `uuids`, a
    /// text of each number of hexadecimal digits in `hex`, and an RFC 3339
    /// moment where `moments`.
    public init(uuids: Bool = true, hex: [UInt32] = [32], moments: Bool = true) throws {
        self.handle = try engine.made(freedBy: lunarlight_alike_free) { frame in
            lunarlight_alike_new(uuids, hex, hex.count, moments, &frame.handle, &frame.failure)
        }
    }

    /// The JSON Pointers of the first difference of `taken` from `held`,
    /// `nil` where they are alike.
    public func difference(of taken: JSON, from held: JSON) throws -> [String]? {
        let recorded = held.bytes
        let again = taken.bytes
        let read = try engine.json(handle) { frame in
            lunarlight_alike_difference(
                frame.lend(handle), recorded, recorded.count, again, again.count, &frame.buffer,
                &frame.failure)
        }
        return try read.unlessNull.map(texts)
    }

    public var description: String { "Alike" }
}

extension Secret {
    /// The secret in every spelling, as written and as Base64 writes it,
    /// each text once and each a secret made from this one to hand a
    /// redactor: of the same name, bound to the same hosts and expiring when
    /// it does; each also in lower case and in upper case where
    /// `inEitherCase`. A blank value has none. A redactor reads a URL's, a
    /// form's and JSON's escapes itself.
    public func spellings(inEitherCase: Bool = false) throws -> [Secret] {
        let list = try engine.made(freedBy: lunarlight_secret_list_free) { frame in
            lunarlight_redact_spellings(try frame.lend(credential), inEitherCase, &frame.handle, &frame.failure)
        }
        return try Secret.values(handedOver: list).map(madeFrom)
    }

    /// The secret in the spelling `spelling`: `written`, `base64` and the
    /// other Base64 alphabets the engine knows, made from this one as each of
    /// ``spellings(inEitherCase:)`` is.
    ///
    /// - Throws: ``EngineError`` for a spelling there is not, naming the one
    ///   it most likely meant.
    public func spelled(_ spelling: String) throws -> Secret {
        let wanted = Array(spelling.utf8)
        let one = try engine.made(freedBy: lunarlight_secret_free) { frame in
            lunarlight_redact_spelled(
                wanted, wanted.count, try frame.lend(credential), &frame.handle, &frame.failure)
        }
        return madeFrom(try engine.text(of: one, lunarlight_secret_expose))
    }

    /// A secret of `value` made from this one: its name, its hosts and when
    /// it expires.
    private func madeFrom(_ value: String) -> Secret {
        let made = derived(value)
        return expires.map(made.expiring(at:)) ?? made
    }
}
