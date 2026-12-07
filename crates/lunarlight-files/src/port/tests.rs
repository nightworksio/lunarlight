use std::collections::BTreeMap;
use std::future::ready;
use std::sync::{Arc, Mutex};

use lunarlight_testkit::answered;

use super::*;
use crate::FilesErrorKind;

/// Files in memory, keyed by path, each with the mode it was written as, so
/// a test can see that every wrapper hands each argument on unchanged.
#[derive(Default)]
struct Memory(Mutex<BTreeMap<String, (Vec<u8>, u32)>>);

impl Memory {
    fn mode(&self, path: &str) -> Option<u32> {
        self.0.lock().unwrap().get(path).map(|(_, mode)| *mode)
    }
}

impl Files for Memory {
    fn read(
        &self,
        path: &Below,
        most: u64,
    ) -> impl Future<Output = Result<Option<Vec<u8>>, FilesError>> + Send {
        let held = self.0.lock().unwrap().get(path.as_str()).cloned();
        ready(match held {
            Some((bytes, _)) if bytes.len() as u64 > most => Err(FilesError::too_large(path, most)),
            held => Ok(held.map(|(bytes, _)| bytes)),
        })
    }

    fn write(
        &self,
        path: &Below,
        contents: Vec<u8>,
        kept: Kept,
    ) -> impl Future<Output = Result<(), FilesError>> + Send {
        self.0
            .lock()
            .unwrap()
            .insert(path.as_str().to_owned(), (contents, kept.file_mode()));
        ready(Ok(()))
    }

    fn remove(&self, path: &Below) -> impl Future<Output = Result<bool, FilesError>> + Send {
        ready(Ok(self.0.lock().unwrap().remove(path.as_str()).is_some()))
    }
}

/// Writes, reads back and removes through `files`.
fn round_trip(files: &(impl Files + ?Sized)) {
    let path = Below::new("state/kept.json").unwrap();
    answered(files.write(&path, b"kept".to_vec(), Kept::SHARED))
        .unwrap()
        .unwrap();
    assert_eq!(
        answered(files.read(&path, 4)).unwrap(),
        Ok(Some(b"kept".to_vec()))
    );
    assert_eq!(
        answered(files.read(&path, 3))
            .unwrap()
            .map_err(|e| e.reason()),
        Err(FilesErrorKind::TooLarge)
    );
    assert_eq!(answered(files.remove(&path)).unwrap(), Ok(true));
    assert_eq!(answered(files.remove(&path)).unwrap(), Ok(false));
    assert_eq!(answered(files.read(&path, 4)).unwrap(), Ok(None));
}

#[test]
fn an_implementation_is_reached_as_itself_and_through_every_wrapper() {
    let memory = Arc::new(Memory::default());
    round_trip(&*memory);
    round_trip(&&*memory);
    round_trip(&Arc::clone(&memory));
    round_trip(&Box::new(Memory::default()));
    let chosen: Box<dyn DynFiles> = Box::new(Memory::default());
    round_trip(&chosen);
    round_trip(&*chosen);
}

#[test]
fn the_twin_hands_every_argument_on_unchanged() {
    let memory = Memory::default();
    let twin: &dyn DynFiles = &memory;
    let path = Below::new("kept").unwrap();
    answered(twin.write_boxed(&path, b"x".to_vec(), Kept::OWNER.with_file_mode(0o640)))
        .unwrap()
        .unwrap();
    assert_eq!(memory.mode("kept"), Some(0o640));
    assert_eq!(
        answered(twin.read_boxed(&path, 1)).unwrap(),
        Ok(Some(b"x".to_vec()))
    );
    assert_eq!(answered(twin.remove_boxed(&path)).unwrap(), Ok(true));
}
