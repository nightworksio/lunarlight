import CLunarlight
import Lunarlight
import LunarlightSecret

/// Every address a player might find in a text, whether or not it is a
/// playlist: each line that is no tag and no comment, and each `URI` of a tag,
/// known or not, in quotes or not. One that is the whole value of a tag names
/// the tag and no attribute.
///
/// It is for a proxy whose player takes what ``Playlist`` refuses. An address
/// may carry a token, so it is shown by how many there are.
public struct EveryAddress: Sendable, Redacting {
    /// The addresses, in order.
    public let addresses: [Playlist.Address]

    /// What they were found in, for a rewrite to read again.
    private let bytes: [UInt8]
    private let options: [UInt8]
    private let secrets: [Secret]

    /// Every address of the text `bytes` are, each resolved and its variables
    /// replaced as ``Playlist`` has them.
    ///
    /// - Throws: ``PlaylistError`` for what bounds the work, and for bytes that
    ///   are not UTF-8.
    public init(
        _ bytes: [UInt8], from address: SecretText? = nil, importing: [Playlist.Variable]? = nil,
        limits: PlaylistLimits = PlaylistLimits()
    ) throws {
        var secrets: [Secret] = []
        let given = LunarlightHLS.options(from: address, importing: importing, limits: limits, lending: &secrets)
        let credentials = secrets.credentials
        let read = try refusing {
            try engine.json { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_hls_every(
                    bytes, bytes.count, given, given.count, listed.start, listed.count, &frame.buffer,
                    &frame.failure)
            }
        }
        try self.init(read: read, from: bytes, with: given, secrets)
    }

    /// The addresses the engine answered as `read`, of `bytes` read with
    /// `options`, which names each of `secrets` by its place.
    init(read: JSON, from bytes: [UInt8], with options: [UInt8], _ secrets: [Secret]) throws {
        self.addresses = try read.needed(\.items).map { try Playlist.Address($0) }
        self.bytes = bytes
        self.options = options
        self.secrets = secrets
    }

    /// The text written again, with each address `replace` answers another for
    /// replaced by it, as ``Playlist/rewritten(_:)`` writes a playlist.
    ///
    /// - Throws: as ``Playlist/rewritten(_:)``.
    public func rewritten(_ replace: (Playlist.Address) throws -> SecretText?) throws -> String {
        var lent = secrets
        let given = try replacing(addresses, by: replace, lending: &lent)
        let credentials = lent.credentials
        return try refusing {
            try engine.text { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_hls_rewrite_every(
                    bytes, bytes.count, options, options.count, given, given.count, listed.start, listed.count,
                    &frame.buffer, &frame.failure)
            }
        }
    }

    public var description: String { "EveryAddress(\(addresses.count) addresses)" }
}
