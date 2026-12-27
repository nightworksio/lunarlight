//! Which manager a machine has.

use crate::daemon::Scope;

/// What keeps programs running on a machine, and whose it is asked to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Manager {
    /// systemd, on Linux: the machine's own, or the one of whoever asks.
    Systemd(Scope),
    /// launchd, on macOS: the person's, by their number.
    Agent {
        /// The person's number, as `id -u` says it.
        user: u32,
    },
    /// launchd, on macOS: the machine's.
    Launchd,
    /// Task Scheduler, on Windows: a task of the person's.
    PersonTask {
        /// Who, as `DOMAIN\name` or `MACHINE\name`.
        person: String,
    },
    /// Task Scheduler, on Windows: a task of the machine's.
    MachineTask,
}
