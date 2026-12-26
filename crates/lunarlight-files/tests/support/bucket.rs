//! Files in a bucket, as the tests of what is read a piece at a time and of
//! what is staged both take them: one file, which each reaches by its path.

use std::sync::Arc;

use lunarlight_files::ObjectFiles;
use lunarlight_testkit::FakeObjects;

/// Files in a bucket.
pub type Files = ObjectFiles<Arc<FakeObjects>>;

/// Files in a bucket that is asked for, and given, four bytes at once.
pub fn bucket() -> Files {
    ObjectFiles::new(Arc::new(FakeObjects::new().parting(4)))
}
