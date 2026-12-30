use std::io;

use super::*;

const WHY: &str = "the provider's metadata is unread";

#[test]
fn a_told_build_says_why_it_failed() {
    let failed = Told::new(WHY);
    assert_eq!(told(&failed), Some(WHY));
    assert_eq!(failed.why(), WHY);
    assert_eq!(failed.to_string(), WHY);
}

#[test]
fn a_told_build_says_why_through_each_box() {
    let alone: Box<dyn Error> = Told::new(WHY).into();
    let sent: Box<dyn Error + Send> = Box::new(Told::new(WHY));
    let shared: Box<dyn Error + Send + Sync> = Told::new(WHY).into();
    assert_eq!(told(&alone), Some(WHY));
    assert_eq!(told(&sent), Some(WHY));
    assert_eq!(told(&shared), Some(WHY));
}

#[test]
fn any_other_error_says_nothing_whatever_its_words() {
    let secret = "the key is 7f3a";
    assert_eq!(told(&String::from(secret)), None);
    assert_eq!(told(&io::Error::other(secret)), None);
    let alone: Box<dyn Error> = io::Error::other(secret).into();
    let sent: Box<dyn Error + Send> = Box::new(io::Error::other(secret));
    let shared: Box<dyn Error + Send + Sync> = secret.into();
    assert_eq!(told(&alone), None);
    assert_eq!(told(&sent), None);
    assert_eq!(told(&shared), None);
    // A box of a box is not opened twice.
    let twice: Box<Box<dyn Error>> = Box::new(Told::new(WHY).into());
    assert_eq!(told(&twice), None);
}
