import Lunarlight

extension Problem {
    /// Where a problem stands with respect to being put right.
    public enum State: String, Sendable, CaseIterable {
        /// The reader can put it right where they read of it, which a problem
        /// is unless it says otherwise.
        case actionable
        /// The reader has to act on it somewhere else.
        case guided
        /// What raised it can put it right, once told to.
        case remediable
        /// Nobody knows how to put it right.
        case unknown
        /// The reader said that they know of it.
        case suppressed
    }

    /// One thing to do about a problem. It is shown without its texts, as
    /// they may say more than a log is to hold.
    public struct Remedy: Sendable, Hashable, Redacting {
        /// What to do.
        public var action: String
        /// Where it is done: a command, a page or a setting for the reader to
        /// see. Any credential in it is withheld from the document.
        public var place: String?

        public init(_ action: String, at place: String? = nil) {
            self.action = action
            self.place = place
        }

        public var description: String { "Remedy" }

        var written: JSON {
            var written = [JSON.Member("action", .text(action))]
            if let place { written.append(JSON.Member("place", .text(place))) }
            return .object(written)
        }
    }

    /// One step of the work a problem ended part-way. It is shown by what it
    /// came to alone.
    public struct Step: Sendable, Hashable, Redacting {
        /// What a step came to.
        public enum Came: String, Sendable, CaseIterable {
            case done
            case skipped
            case failed
            /// One before it kept it from being begun.
            case notReached = "not_reached"
        }

        public var name: String
        public var came: Came
        /// A word of the application's own that says why.
        public var because: String?
        /// Whether going back does not undo what it did.
        public var isLasting: Bool

        public init(_ name: String, _ came: Came, because: String? = nil, isLasting: Bool = false) {
            self.name = name
            self.came = came
            self.because = because
            self.isLasting = isLasting
        }

        public var description: String { "Step(\(came.rawValue))" }

        var written: JSON {
            var written = [JSON.Member("name", .text(name)), JSON.Member("came", .text(came.rawValue))]
            if let because { written.append(JSON.Member("because", .text(because))) }
            if isLasting { written.append(JSON.Member("lasting", .bool(true))) }
            return .object(written)
        }
    }
}
