//! What a group reads where an admission gives it.

use super::*;

#[test]
fn an_admission_a_group_reads_where_it_is_given_is_asked_of_each_route_in_it() {
    let admitted = Arc::new(AtomicUsize::new(0));
    let read = || Wiring::where_given(Need::admission::<Named>("a sender", "`Named`"));
    let ada = Named {
        name: "ada",
        admitted: Arc::clone(&admitted),
    };
    let open = || std::future::ready("open");
    let app = App::new(())
        .admitting(ada)
        .group(Group::new("/in").wired(read()), |app| app.get("/a", open))
        .unwrap()
        .get("/out", open)
        .unwrap();
    assert_eq!(answered(&app, "/in/a").body(), b"open");
    assert_eq!(admitted.load(Ordering::SeqCst), 1);
    assert_eq!(answered(&app, "/out").body(), b"open");
    assert_eq!(admitted.load(Ordering::SeqCst), 1, "no route outside it is");
}
