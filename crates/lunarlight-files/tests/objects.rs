//! Files kept in a store of objects pass the suite every implementation of
//! the files port passes, over a store held in memory, and keep each
//! directory as a marker the store holds.

#[cfg(test)]
mod objects {
    use std::collections::BTreeMap;
    use std::future::{Future, ready};
    use std::sync::Mutex;

    use lunarlight_files::{
        Below, DynObjects, Files, FilesErrorKind, Kept, ObjectFiles, Objects, ObjectsError,
    };
    use lunarlight_testkit::answered;
    use lunarlight_testkit::conformance::files_conformance;

    /// A bucket in memory: what each key holds, and the keys asked after,
    /// in order.
    #[derive(Default)]
    struct Bucket {
        held: Mutex<BTreeMap<String, Vec<u8>>>,
        asked: Mutex<Vec<String>>,
        refusing: Mutex<bool>,
    }

    impl Bucket {
        fn keys(&self) -> Vec<String> {
            self.held.lock().unwrap().keys().cloned().collect()
        }

        fn asked(&self) -> Vec<String> {
            std::mem::take(&mut *self.asked.lock().unwrap())
        }

        /// What the store answers for `key`, or its refusal.
        fn answered<T>(
            &self,
            key: &str,
            answer: impl FnOnce(&mut BTreeMap<String, Vec<u8>>) -> T,
        ) -> Result<T, ObjectsError> {
            self.asked.lock().unwrap().push(key.to_owned());
            if *self.refusing.lock().unwrap() {
                return Err(ObjectsError::refused("the bucket is not there"));
            }
            Ok(answer(&mut self.held.lock().unwrap()))
        }
    }

    impl Objects for Bucket {
        fn get(
            &self,
            key: &str,
            most: u64,
        ) -> impl Future<Output = Result<Option<Vec<u8>>, ObjectsError>> + Send {
            let held = self.answered(key, |held| held.get(key).cloned());
            ready(held.and_then(|held| match held {
                Some(bytes) if bytes.len() as u64 > most => Err(ObjectsError::too_large(most)),
                held => Ok(held),
            }))
        }

        fn exists(&self, key: &str) -> impl Future<Output = Result<bool, ObjectsError>> + Send {
            ready(self.answered(key, |held| held.contains_key(key)))
        }

        fn put(
            &self,
            key: &str,
            contents: Vec<u8>,
        ) -> impl Future<Output = Result<(), ObjectsError>> + Send {
            ready(self.answered(key, |held| {
                held.insert(key.to_owned(), contents);
            }))
        }

        fn delete(&self, key: &str) -> impl Future<Output = Result<(), ObjectsError>> + Send {
            ready(self.answered(key, |held| {
                held.remove(key);
            }))
        }
    }

    fn path(text: &str) -> Below {
        Below::new(text).unwrap()
    }

    #[test]
    fn files_in_a_bucket_pass_again_and_again() {
        let files = ObjectFiles::new(Bucket::default());
        for _ in 0..2 {
            assert_eq!(answered(files_conformance().run(&files)).unwrap(), Ok(()));
        }
    }

    #[test]
    fn a_store_reached_through_its_twin_passes_too() {
        let chosen: Box<dyn DynObjects> = Box::new(Bucket::default());
        let files = ObjectFiles::new(chosen);
        assert_eq!(answered(files_conformance().run(&files)).unwrap(), Ok(()));
    }

    #[test]
    fn each_directory_is_a_marker_that_outlives_its_files() {
        let files = ObjectFiles::new(Bucket::default());
        let kept = path("state/deep/kept.json");
        answered(files.write(&kept, b"kept".to_vec(), Kept::OWNER))
            .unwrap()
            .unwrap();
        assert_eq!(
            files.objects().keys(),
            ["state/", "state/deep/", "state/deep/kept.json"]
        );
        assert!(answered(files.remove(&kept)).unwrap().unwrap());
        assert_eq!(files.objects().keys(), ["state/", "state/deep/"]);
    }

    #[test]
    fn a_write_into_a_directory_there_looks_at_its_marker_and_its_name_s() {
        let files = ObjectFiles::new(Bucket::default());
        let kept = path("state/kept.json");
        answered(files.write(&kept, b"1".to_vec(), Kept::OWNER))
            .unwrap()
            .unwrap();
        files.objects().asked();
        answered(files.write(&kept, b"2".to_vec(), Kept::OWNER))
            .unwrap()
            .unwrap();
        assert_eq!(
            files.objects().asked(),
            ["state/", "state/kept.json/", "state/kept.json"]
        );
        answered(files.read(&kept, 1)).unwrap().unwrap();
        assert_eq!(files.objects().asked(), ["state/kept.json"]);
    }

    #[test]
    fn a_removal_of_a_file_that_is_not_there_looks_at_each_key_once() {
        let files = ObjectFiles::new(Bucket::default());
        let gone = path("state/deep/gone.json");
        assert!(!answered(files.remove(&gone)).unwrap().unwrap());
        assert_eq!(
            files.objects().asked(),
            [
                "state/deep/gone.json",
                "state/deep/gone.json/",
                "state",
                "state/deep"
            ]
        );
    }

    #[test]
    fn a_file_another_tool_wrote_with_no_marker_is_read_and_written_beside() {
        let bucket = Bucket::default();
        bucket
            .held
            .lock()
            .unwrap()
            .insert("in/kept".to_owned(), b"theirs".to_vec());
        let files = ObjectFiles::new(bucket);
        assert_eq!(
            answered(files.read(&path("in/kept"), 6)).unwrap(),
            Ok(Some(b"theirs".to_vec()))
        );
        let beside = path("in/beside");
        let unmade = answered(files.write(&beside, b"x".to_vec(), Kept::OWNER.making(false)))
            .unwrap()
            .unwrap_err();
        assert_eq!(unmade.reason(), FilesErrorKind::Absent);
        assert_eq!(unmade.detail(), "the directory `in` is not there");
        answered(files.write(&beside, b"x".to_vec(), Kept::OWNER))
            .unwrap()
            .unwrap();
        assert!(files.objects().keys().contains(&"in/".to_owned()));
    }

    #[test]
    fn a_refusal_of_the_store_is_said_of_the_path() {
        let bucket = Bucket::default();
        *bucket.refusing.lock().unwrap() = true;
        let files = ObjectFiles::new(bucket);
        let kept = path("kept");
        let refused = answered(files.read(&kept, 1)).unwrap().unwrap_err();
        assert_eq!(
            (refused.reason(), refused.path(), refused.detail()),
            (FilesErrorKind::Refused, "kept", "the bucket is not there")
        );
        let write = answered(files.write(&kept, vec![], Kept::OWNER)).unwrap();
        assert_eq!(write.unwrap_err().reason(), FilesErrorKind::Refused);
        let remove = answered(files.remove(&kept)).unwrap();
        assert_eq!(remove.unwrap_err().reason(), FilesErrorKind::Refused);
    }

    #[test]
    fn a_file_on_the_way_and_a_directory_at_the_name_are_said() {
        let files = ObjectFiles::new(Bucket::default());
        answered(files.write(&path("a/b"), vec![], Kept::OWNER))
            .unwrap()
            .unwrap();
        let through = answered(files.read(&path("a/b/c"), 1))
            .unwrap()
            .unwrap_err();
        assert_eq!(through.detail(), "`a/b` is a file, not a directory");
        let directory = answered(files.read(&path("a"), 1)).unwrap().unwrap_err();
        assert_eq!(directory.detail(), "a directory stands at its name");
        assert_eq!(files.into_objects().keys(), ["a/", "a/b"]);
    }
}
