import CLunarlight
import Lunarlight
import LunarlightSecret

/// How much of a playlist is read, each the reader's own where it is `nil`:
/// 16 MiB, 262,144 lines, and 16 MiB added by its variables.
public struct PlaylistLimits: Sendable, Hashable {
    /// The most bytes of the playlist, and of what it is written again as.
    public var bytes: Int?
    /// The most lines.
    public var lines: Int?
    /// The most bytes its variables add where they stand.
    public var expanded: Int?

    public init(bytes: Int? = nil, lines: Int? = nil, expanded: Int? = nil) {
        self.bytes = bytes
        self.lines = lines
        self.expanded = expanded
    }

    var written: JSON {
        let named = [("bytes", bytes), ("lines", lines), ("expanded", expanded)]
        return .object(named.compactMap { name, limit in limit.map { JSON.Member(name, .whole(max($0, 0))) } })
    }
}

/// An HLS playlist: its tags, its addresses, what was skipped of it and its
/// variables.
///
/// Its addresses may carry tokens, so it is shown by its kind and by how many
/// there are of each.
public struct Playlist: Sendable, Redacting {
    /// Which of the two kinds of playlist it is, or that no line says which.
    public enum Kind: String, Sendable, CaseIterable {
        /// Segments, and the tags that describe them.
        case media
        /// The variants and renditions a player chooses among.
        case multivariant
        /// No line only one kind may have, such as `#EXTM3U` alone: an empty
        /// playlist of either kind, whose kind the caller decides.
        case either
    }

    /// One attribute of a tag, its value with its variables replaced.
    public struct Attribute: Sendable, Hashable {
        public let name: String
        public let value: AttributeValue
    }

    /// One tag, as it was read. It is shown by its name and its line.
    public struct Tag: Sendable, Hashable, Redacting {
        /// The line it is on, from 1.
        public let line: Int
        /// Its name, without the `#`: `EXT-X-KEY`.
        public let name: String
        /// All that follows its first `:`, as it is written.
        public let value: String?
        /// Its attributes, where its value is a list of them.
        public let attributes: [Attribute]

        /// The value of its attribute `name`, matched exactly.
        public func attribute(_ name: String) -> AttributeValue? {
            attributes.first { $0.name.utf8.elementsEqual(name.utf8) }?.value
        }

        public var description: String { "Tag(\(name), line \(line))" }
    }

    /// One address: where it is, what it is, how it is written and where it
    /// leads. It is shown by where and what it is.
    public struct Address: Sendable, Hashable, Redacting {
        /// What an address is in its playlist.
        public enum Role: String, Sendable, CaseIterable {
            /// A line of a media playlist: a media segment.
            case segment
            /// The line after an `EXT-X-STREAM-INF`: a variant's playlist.
            case variant
            /// An attribute of a tag.
            case attribute
        }

        /// The line it is on, from 1.
        public let line: Int
        public let role: Role
        /// The tag it is an attribute of, and the attribute.
        public let tag: String?
        public let attribute: String?
        /// The address as it is written, which a rewrite replaces.
        public let written: String
        /// The same with its variables replaced.
        public let reference: String
        /// Where it leads, resolved against the playlist's own address; `nil`
        /// for a relative one of a playlist read without its address. It is
        /// not checked: it may be of a scheme no client fetches.
        public let resolved: String?

        public var description: String { "Address(\(role.rawValue), line \(line))" }
    }

    /// A line that was read as no tag and no address.
    public struct Skipped: Sendable, Hashable {
        /// Why a line is skipped.
        public enum Reason: String, Sendable, CaseIterable {
            case blank
            case comment
            /// It would be a tag in another case, which a lenient player may
            /// read as one.
            case tagCase = "tag_case"
            case unknownTag = "unknown_tag"
            /// Its tag has an attribute that starts with `REQ-` and is not
            /// known, which has a client ignore the tag.
            case requiredAttribute = "required_attribute"
            /// It is the address of a variant whose tag was skipped.
            case skippedVariant = "skipped_variant"
            /// It has spaces before its `#`, which a player that trims its
            /// lines reads as a tag.
            case indented
        }

        public let line: Int
        public let reason: Reason
    }

    /// A variable an `EXT-X-DEFINE` defines. It is shown by its name.
    public struct Variable: Sendable, Hashable, Redacting {
        public let name: String
        public let value: String

        public init(_ name: String, _ value: String) {
            self.name = name
            self.value = value
        }

        public var description: String { "Variable(\(name))" }
    }

    public let kind: Kind
    /// The version its `EXT-X-VERSION` names.
    public let version: UInt64?
    /// Every tag that was read, in order.
    public let tags: [Tag]
    /// Every address, in order.
    public let addresses: [Address]
    public let skipped: [Skipped]
    /// The variables it defines. A media playlist reached from this one
    /// imports from them.
    public let variables: [Variable]

    /// What it was read from, for a rewrite to read again.
    private let bytes: [UInt8]
    private let options: [UInt8]
    private let secrets: [Secret]

    /// The playlist `bytes` are.
    ///
    /// `address` is where it was fetched from, after any redirect, which every
    /// relative address is resolved against. `importing` are the variables of
    /// the multivariant playlist it was reached from.
    ///
    /// - Throws: ``PlaylistError``.
    public init(
        _ bytes: [UInt8], from address: SecretText? = nil, importing: [Variable]? = nil,
        limits: PlaylistLimits = PlaylistLimits()
    ) throws {
        var secrets: [Secret] = []
        let given = LunarlightHLS.options(from: address, importing: importing, limits: limits, lending: &secrets)
        let credentials = secrets.credentials
        let read = try refusing {
            try engine.json { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_hls_read(
                    bytes, bytes.count, given, given.count, listed.start, listed.count, &frame.buffer,
                    &frame.failure)
            }
        }
        try self.init(read: read, from: bytes, with: given, secrets)
    }

    /// The playlist the engine read `bytes` into, with `options`, which names
    /// each of `secrets` by its place.
    init(read: JSON, from bytes: [UInt8], with options: [UInt8], _ secrets: [Secret]) throws {
        self.kind = try read.needed("kind") { $0.asOne(of: Kind.self) }
        self.version = try read.nullable("version", \.asDigits)
        self.tags = try read.needed("tags", \.items).map { try Tag($0) }
        self.addresses = try read.needed("addresses", \.items).map { try Address($0) }
        self.skipped = try read.needed("skipped", \.items).map { try Skipped($0) }
        self.variables = try read.needed("variables", \.asPairs).map { Variable($0.name, $0.value) }
        self.bytes = bytes
        self.options = options
        self.secrets = secrets
    }

    /// The playlist written again, with each address `replace` answers another
    /// for replaced by it, and every other byte as it was. An address it
    /// answers `nil` for is kept.
    ///
    /// - Throws: ``PlaylistError`` for a new address that would not read back
    ///   as itself, and for a text longer than the limits; and what `replace`
    ///   throws.
    public func rewritten(_ replace: (Address) throws -> SecretText?) throws -> String {
        var lent = secrets
        let given = try replacing(addresses, by: replace, lending: &lent)
        let credentials = lent.credentials
        return try refusing {
            try engine.text { frame in
                let listed = try frame.lend(credentials)
                return lunarlight_hls_rewrite(
                    bytes, bytes.count, options, options.count, given, given.count, listed.start, listed.count,
                    &frame.buffer, &frame.failure)
            }
        }
    }

    public var description: String {
        "Playlist(\(kind.rawValue), \(tags.count) tags, \(addresses.count) addresses)"
    }
}

/// What a text is read with, as the engine reads it, each secret of `address`
/// added to `secrets`.
func options(
    from address: SecretText?, importing: [Playlist.Variable]?, limits: PlaylistLimits,
    lending secrets: inout [Secret]
) -> [UInt8] {
    var members: [JSON.Member] = [JSON.Member("limits", limits.written)]
    if let address { members.append(JSON.Member("address", address.pieces(into: &secrets))) }
    if let importing {
        let named: [JSON] = importing.map { [.text($0.name), .text($0.value)] }
        members.append(JSON.Member("imported", .list(named)))
    }
    return JSON.object(members).bytes
}

/// What `replace` answers for each of `addresses`, as the engine reads it, each
/// secret of them added to `secrets`.
func replacing(
    _ addresses: [Playlist.Address], by replace: (Playlist.Address) throws -> SecretText?,
    lending secrets: inout [Secret]
) throws -> [UInt8] {
    var replaced: [JSON] = []
    for address in addresses {
        let new = try replace(address)
        replaced.append(new?.pieces(into: &secrets) ?? JSON.null)
    }
    return JSON.list(replaced).bytes
}

extension Playlist.Tag {
    fileprivate init(_ read: JSON) throws {
        self.line = try read.needed("line", \.asInt)
        self.name = try read.needed("name", \.asText)
        self.value = try read.nullable("value", \.asText)
        self.attributes = try read.needed("attributes", \.asPairs).map {
            Playlist.Attribute(name: $0.name, value: AttributeValue($0.value))
        }
    }
}

extension Playlist.Address {
    init(_ read: JSON) throws {
        self.line = try read.needed("line", \.asInt)
        self.role = try read.needed("role") { $0.asOne(of: Role.self) }
        self.tag = try read.nullable("tag", \.asText)
        self.attribute = try read.nullable("attribute", \.asText)
        self.written = try read.needed("written", \.asText)
        self.reference = try read.needed("reference", \.asText)
        self.resolved = try read.nullable("resolved", \.asText)
    }
}

extension Playlist.Skipped {
    fileprivate init(_ read: JSON) throws {
        self.line = try read.needed("line", \.asInt)
        self.reason = try read.needed("reason") { $0.asOne(of: Reason.self) }
    }
}
