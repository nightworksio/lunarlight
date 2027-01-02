import CLunarlight
import Foundation

// Every raw pointer of the package is in this file: what the library hands
// over is a pointer it is given back exactly once, and what it is lent is
// good until the call that is lent it ends. The rest of the package calls
// the C functions with what a `Frame` hands it, and never reads through a
// pointer, keeps one or frees one. `.github/scripts/swift.sh pointers`
// holds it to that.

/// A function of the library that frees a handle.
package typealias Free = (OpaquePointer?) -> Void

/// A function of the library that writes a buffer of what a handle holds.
package typealias WritesBuffer = (
    OpaquePointer?, UnsafeMutablePointer<LunarlightBuffer>?, UnsafeMutablePointer<LunarlightFailure>?
) -> LunarlightStatus

/// A function of the library that makes a handle of another.
package typealias MakesHandle = (
    OpaquePointer?, UnsafeMutablePointer<OpaquePointer?>?, UnsafeMutablePointer<LunarlightFailure>?
) -> LunarlightStatus

/// A function of the library that answers a text it keeps of a handle.
package typealias WritesSaid = (
    OpaquePointer?, UnsafeMutablePointer<LunarlightStr>?, UnsafeMutablePointer<LunarlightFailure>?
) -> LunarlightStatus

/// A function of the library that answers a count of a handle.
package typealias WritesCount = (
    OpaquePointer?, UnsafeMutablePointer<Int>?, UnsafeMutablePointer<LunarlightFailure>?
) -> LunarlightStatus

/// A function of the library that tells a handle something, or holds it to
/// something.
package typealias Tells = (OpaquePointer?, UnsafeMutablePointer<LunarlightFailure>?) -> LunarlightStatus

/// The function of the library that binds a secret's handle to the hosts of a
/// JSON list, over plain `http` too where the flag says so.
package typealias Binds =
    @Sendable (
        OpaquePointer?, UnsafePointer<UInt8>?, Int, Bool, UnsafeMutablePointer<OpaquePointer?>?,
        UnsafeMutablePointer<LunarlightFailure>?
    ) -> LunarlightStatus

/// What the library handed over and the package gives back: a redactor, a
/// tag, a message. It is freed when the last reference to it goes, once.
///
/// The library takes a handle from any thread and from one at a time, so a
/// handle holds a lock, which each call that is lent it takes. That is what
/// makes it `Sendable`, which the compiler cannot see.
package final class Handle: @unchecked Sendable {
    fileprivate let pointer: OpaquePointer
    private let free: Free
    private let lock = NSRecursiveLock()

    fileprivate init(_ pointer: OpaquePointer, _ free: @escaping Free) {
        self.pointer = pointer
        self.free = free
    }

    deinit { free(pointer) }

    fileprivate func take() { lock.lock() }
    fileprivate func letGo() { lock.unlock() }
}

/// Writes 0 over `count` bytes from `start`, which no optimiser leaves out as
/// it may a plain write to memory that is let go of next.
private func wipe(_ start: UnsafeMutableRawPointer, _ count: Int) {
    #if canImport(Darwin)
        _ = memset_s(start, count, 0, count)
    #else
        explicit_bzero(start, count)
    #endif
}

/// Writes 0 over `bytes`, which held a secret on its way to or from the
/// library. Of an array something else holds too, that other copy is left.
package func wipe(_ bytes: inout [UInt8]) {
    bytes.withUnsafeMutableBytes { held in
        if let start = held.baseAddress { wipe(start, held.count) }
    }
}

/// A secret as it crosses: its value and its name in UTF-8, and when it
/// expires in whole milliseconds since the Unix epoch, as the library's own
/// handle made for the call and never as text in a request.
///
/// Its value lies in memory of its own, which 0 is written over as it is let
/// go of.
package final class Credential: Redacting {
    /// The hosts a secret is bound to, as the JSON list the library reads, and
    /// whether it goes to them over plain `http` too.
    ///
    /// It brings the function that binds with it. That function reads hosts,
    /// with IDNA's tables, and named here it would be linked into every
    /// application: so the module of secrets names it, and an application
    /// that takes no module over that one carries no tables.
    package struct Binding: Sendable {
        let hosts: [UInt8]
        let takesPlain: Bool
        let binds: Binds

        package init(hosts: [String], takesPlain: Bool, by binds: @escaping Binds) {
            self.hosts = JSON.texts(hosts).bytes
            self.takesPlain = takesPlain
            self.binds = binds
        }
    }

    fileprivate let value: UnsafeMutableBufferPointer<UInt8>
    fileprivate let name: [UInt8]?
    fileprivate let expires: Int64?
    fileprivate let binding: Binding?

    package init(value: String.UTF8View, name: [UInt8]?, expires: Int64?, binding: Binding?) {
        // One byte more than there are, so an empty value has an address too.
        let held = UnsafeMutableBufferPointer<UInt8>.allocate(capacity: value.count + 1)
        held.initialize(repeating: 0)
        for (place, byte) in value.enumerated() { held[place] = byte }
        self.value = held
        self.name = name
        self.expires = expires
        self.binding = binding
    }

    deinit {
        if let start = value.baseAddress { wipe(start, value.count) }
        value.deallocate()
    }

    package var description: String { "Credential" }
}

/// A text or a list, lent as a pointer and a count: the pointer is null
/// where a text is left out, and where a list is empty.
package struct Lent<Element> {
    package let start: UnsafePointer<Element>?
    package let count: Int
}

/// One operation of the library: where its calls write what they answer,
/// and what is lent to them until it ends.
///
/// Each `take…` empties what it takes, so an answer is freed by whoever took
/// it, and one nobody took, because something was thrown first, by `end`.
package final class Frame {
    /// Where a call writes a buffer. The library writes over it without
    /// reading it, so it holds nothing when a call is made.
    package var buffer = LunarlightBuffer()
    /// Where a call writes why it failed.
    package var failure = LunarlightFailure()
    /// Where a call writes a handle, or nothing.
    package var handle: OpaquePointer?
    /// Where a call writes a task that asks the host.
    package var task: OpaquePointer?
    /// Where a call writes a text the library keeps.
    package var said = LunarlightStr()
    /// Where a call writes a flag.
    package var flag = false
    /// Where a call writes a number of eight bits.
    package var byte: UInt8 = 0
    /// Where a call writes a count.
    package var count = 0
    /// Where a call writes an instant, in milliseconds since the Unix epoch.
    package var milliseconds: Int64 = 0

    private var lent: [Handle] = []
    private var secrets: [OpaquePointer?] = []
    private var lists: [UnsafeMutablePointer<OpaquePointer?>] = []
    private var texts: [UnsafeMutablePointer<UInt8>] = []

    /// An operation lent `handles`, whose locks it takes in one order
    /// whatever order they are named in, so that two operations lent the
    /// same two never wait for each other.
    package init(_ handles: [Handle] = []) {
        for handle in handles.sorted(by: { ObjectIdentifier($0) < ObjectIdentifier($1) }) {
            hold(handle)
        }
    }

    /// Frees what was made for the operation and was not taken, and lets go
    /// of what it was lent.
    package func end() {
        for secret in secrets { lunarlight_secret_free(secret) }
        for list in lists { list.deallocate() }
        for text in texts { text.deallocate() }
        _ = takeBytes()
        if let left = task { lunarlight_task_free(left) }
        for handle in lent.reversed() { handle.letGo() }
        secrets = []
        lists = []
        texts = []
        task = nil
        lent = []
    }

    private func hold(_ handle: Handle) {
        if lent.contains(where: { $0 === handle }) { return }
        handle.take()
        lent.append(handle)
    }

    // MARK: What a call is lent

    /// `handle`, for the calls of this operation. An operation lent two
    /// names both when it is made.
    package func lend(_ handle: Handle) -> OpaquePointer {
        hold(handle)
        return handle.pointer
    }

    /// `bytes`, where there are any to lend: one that is empty is a text all
    /// the same, and its pointer is not null.
    package func lend(optional bytes: [UInt8]?) -> Lent<UInt8> {
        guard let bytes else { return Lent(start: nil, count: 0) }
        let start = UnsafeMutablePointer<UInt8>.allocate(capacity: bytes.count + 1)
        start.initialize(repeating: 0, count: bytes.count + 1)
        start.update(from: bytes, count: bytes.count)
        texts.append(start)
        return Lent(start: start, count: bytes.count)
    }

    /// The same, of a text.
    package func lend(optional text: String?) -> Lent<UInt8> { lend(optional: text.map { Array($0.utf8) }) }

    /// `credential` as a handle of the library's, freed when the operation
    /// ends.
    package func lend(_ credential: Credential) throws -> OpaquePointer? {
        let name = lend(optional: credential.name)
        var made: OpaquePointer?
        // The value is lent by its address, so what holds it is kept until
        // the library has its own copy.
        try withExtendedLifetime(credential) {
            try done(
                lunarlight_secret_new(
                    credential.value.baseAddress, credential.value.count - 1, name.start, name.count, &made,
                    &failure))
        }
        secrets.append(made)
        // The engine says where a connection may lead, so it is told where
        // the secret may go: one bound to no host is bound all the same.
        if let binding = credential.binding {
            var bound: OpaquePointer?
            try done(
                binding.binds(made, binding.hosts, binding.hosts.count, binding.takesPlain, &bound, &failure))
            secrets.append(bound)
            made = bound
        }
        guard let expires = credential.expires else { return made }
        var timed: OpaquePointer?
        try done(lunarlight_secret_with_expires_ms(made, expires, &timed, &failure))
        secrets.append(timed)
        return timed
    }

    /// `credentials` as the list a request names each by its place in.
    package func lend(_ credentials: [Credential]) throws -> Lent<OpaquePointer?> {
        guard !credentials.isEmpty else { return Lent(start: nil, count: 0) }
        let list = UnsafeMutablePointer<OpaquePointer?>.allocate(capacity: credentials.count)
        list.initialize(repeating: nil, count: credentials.count)
        lists.append(list)
        for (place, credential) in credentials.enumerated() {
            list[place] = try lend(credential)
        }
        return Lent(start: list, count: credentials.count)
    }

    // MARK: What a call came to

    /// Whether a call answered.
    ///
    /// - Throws: What it failed with, as an ``EngineError``.
    package func done(_ status: LunarlightStatus) throws {
        if status == LUNARLIGHT_STATUS_DONE { return }
        guard status == LUNARLIGHT_STATUS_FAILED else {
            throw EngineError.broken("the engine asked a question where it asks none")
        }
        throw failed()
    }

    /// What an operation that may ask the host came to.
    package func step(_ status: LunarlightStatus) throws -> Step {
        guard status == LUNARLIGHT_STATUS_ASKS else {
            try done(status)
            return .done(try takeJSON())
        }
        guard let asking = task else { throw EngineError.broken("the engine asks, and hands over no task") }
        task = nil
        return .asks(Asked(asking, lent))
    }

    /// The failure a call wrote, whose buffers are freed once it is read.
    private func failed() -> EngineError {
        let kind = Frame.text(failure.kind)
        let message = String(decoding: Frame.bytes(failure.message) ?? [], as: UTF8.self)
        let written = Frame.bytes(failure.detail) ?? []
        let told = Frame.bytes(failure.said)
        lunarlight_failure_free(&failure)
        failure = LunarlightFailure()
        var said: JSON?
        if let told, !told.isEmpty {
            guard let read = try? JSON(reading: told) else {
                return .broken("the engine wrote what a failure said that is not JSON")
            }
            said = read
        }
        guard !written.isEmpty else { return EngineError(kind: kind, message: message, said: said) }
        guard let detail = try? JSON(reading: written) else {
            return .broken("the engine wrote the detail of a failure that is not JSON")
        }
        return EngineError(kind: kind, message: message, detail: detail, said: said)
    }

    // MARK: What a call answered

    /// A copy of what `buffer` holds, `nil` where it holds nothing.
    private static func bytes(_ buffer: LunarlightBuffer) -> [UInt8]? {
        guard let start = buffer.ptr else { return nil }
        return Array(UnsafeBufferPointer(start: start, count: buffer.len))
    }

    /// Frees the buffer that was read, which the library writes 0 over first.
    private func freeBuffer() {
        lunarlight_buffer_free(buffer.ptr, buffer.len)
        buffer = LunarlightBuffer()
    }

    private static func text(_ said: LunarlightStr) -> String {
        String(decoding: UnsafeBufferPointer(start: said.ptr, count: said.len), as: UTF8.self)
    }

    /// The bytes a call answered, `nil` where the answer is absent.
    package func takeBytes() -> [UInt8]? {
        guard let held = Frame.bytes(buffer) else { return nil }
        freeBuffer()
        return held
    }

    /// The text a call answered, `nil` where the answer is absent. It is read
    /// where it lies, as it may be a secret, so no other copy is left behind.
    package func takeOptional() -> String? {
        guard let start = buffer.ptr else { return nil }
        let held = String(decoding: UnsafeBufferPointer(start: start, count: buffer.len), as: UTF8.self)
        freeBuffer()
        return held
    }

    /// The text a call wrote that the library keeps.
    package func takeSaid() -> String { Frame.text(said) }

    /// The handle a call answered, which `free` frees, `nil` where it
    /// answered none.
    package func takeHandle(_ free: @escaping Free) -> Handle? {
        guard let made = handle else { return nil }
        handle = nil
        return Handle(made, free)
    }
}

/// What an operation that may ask the host came to: its answer, or a
/// question.
package enum Step: Sendable {
    case done(JSON)
    case asks(Asked)
}

/// An operation that waits for the host to answer a question. One that is
/// given up on, because the host threw or its task was cancelled, is freed
/// when the last reference to it goes.
///
/// The library takes a task once, and two callers may hold the same question,
/// so the task is taken and read under a lock. That is what makes it
/// `Sendable`, which the compiler cannot see.
package final class Asked: @unchecked Sendable {
    private let lock = NSLock()
    private var task: OpaquePointer?
    /// What the operation was lent, which outlives it.
    private let lent: [Handle]

    fileprivate init(_ task: OpaquePointer, _ lent: [Handle]) {
        self.task = task
        self.lent = lent
    }

    deinit { if let task { lunarlight_task_free(task) } }

    /// What is asked, as the bridge writes it: the port, the call and what
    /// it is called with.
    package func question() throws -> JSON {
        let frame = Frame()
        defer { frame.end() }
        // The library keeps the text until the task is answered, so it is
        // read before another caller can answer it.
        let said = try lock.withLock { () throws -> String in
            guard let task else { throw Asked.over }
            try frame.done(lunarlight_task_question(task, &frame.said, &frame.failure))
            return frame.takeSaid()
        }
        do {
            return try JSON(reading: Array(said.utf8))
        } catch {
            throw EngineError.broken("the engine asked in words that are not the JSON it writes")
        }
    }

    private static let over = EngineError.broken("the question was answered already")

    /// Goes on with `answer`. The library takes the task whatever comes of
    /// it, so it is let go of first, and is never freed here after.
    package func answered(_ answer: JSON) throws -> Step {
        let written = answer.bytes
        let taken = try lock.withLock { () throws -> OpaquePointer in
            guard let held = task else { throw Asked.over }
            task = nil
            return held
        }
        let frame = Frame(lent)
        defer { frame.end() }
        return try frame.step(
            lunarlight_task_answer(
                taken, written, written.count, &frame.buffer, &frame.task, &frame.failure))
    }
}
