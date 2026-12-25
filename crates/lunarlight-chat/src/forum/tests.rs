use lunarlight_testkit::exchange::response as answer;
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{discord, secret, sent, slack};
use crate::{ArchiveAfter, Post};

const MESSAGE: &str = "1566200000000000020";
const THREAD: &str = "1566200000000000030";

fn posted(id: &str) -> Posted {
    Posted::kept(Vendor::Discord, id).unwrap()
}

fn in_thread(id: &str, thread: &str) -> Posted {
    Posted::kept_in_thread(Vendor::Discord, id, thread).unwrap()
}

fn forum() -> Target {
    Target::discord_forum(secret("hidden"), "222").unwrap()
}

fn hook(url: &str) -> Target {
    Target::discord_webhook(secret(url)).unwrap()
}

#[test]
fn a_bot_crossposts_its_message_in_its_channel() {
    assert_eq!(
        sent(&discord().crosspost(&posted(MESSAGE)).unwrap()),
        (
            Method::Post,
            format!("https://discord.com/api/v10/channels/222/messages/{MESSAGE}/crosspost"),
            Json::Null
        )
    );
    let error = hook("https://discord.com/api/webhooks/1/x")
        .crosspost(&posted(MESSAGE))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
    let other = Posted::kept(Vendor::Slack, "1503435956.000247").unwrap();
    assert_eq!(
        discord().crosspost(&other).unwrap_err().reason(),
        Kind::BadId
    );
}

#[test]
fn a_thread_is_opened_under_a_message_named_and_archived_as_asked() {
    let opened = discord()
        .open_thread(&posted(MESSAGE), "Release 2")
        .unwrap();
    assert_eq!(
        sent(&opened),
        (
            Method::Post,
            format!("https://discord.com/api/v10/channels/222/messages/{MESSAGE}/threads"),
            json!({ "name": "Release 2" })
        )
    );
    let archived = discord()
        .archive_after(ArchiveAfter::Day)
        .unwrap()
        .open_thread(&posted(MESSAGE), "Release 2")
        .unwrap();
    assert_eq!(
        sent(&archived).2,
        json!({ "name": "Release 2", "auto_archive_duration": 1440 })
    );
}

#[test]
fn a_thread_s_name_is_one_discord_takes() {
    let long = "x".repeat(MOST_DISCORD_THREAD_NAME_CHARS);
    assert!(discord().open_thread(&posted(MESSAGE), &long).is_ok());
    for name in [
        String::new(),
        "  ".to_owned(),
        format!("{long}x"),
        "a\nb".to_owned(),
    ] {
        assert_eq!(
            discord()
                .open_thread(&posted(MESSAGE), &name)
                .unwrap_err()
                .reason(),
            Kind::BadName
        );
        assert_eq!(
            discord()
                .rename_thread(&in_thread(MESSAGE, MESSAGE), &name)
                .unwrap_err()
                .reason(),
            Kind::BadName
        );
    }
}

#[test]
fn a_forum_or_a_webhook_or_another_vendor_opens_no_thread() {
    for target in [
        forum(),
        hook("https://discord.com/api/webhooks/1/x"),
        slack(),
    ] {
        let message = Posted::kept(target.vendor(), "1503435956.000247")
            .or_else(|_| Posted::kept(target.vendor(), MESSAGE))
            .unwrap();
        assert_eq!(
            target.open_thread(&message, "x").unwrap_err().reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn the_thread_opened_is_read_from_its_answer_or_named_by_its_message() {
    let target = discord();
    let read = target
        .read_opened(
            &posted(MESSAGE),
            &answer(201, &[], format!(r#"{{"id":"{THREAD}","type":11}}"#)),
        )
        .unwrap();
    assert_eq!((read.id(), read.thread()), (Some(MESSAGE), Some(THREAD)));
    let unnamed = target
        .read_opened(&posted(MESSAGE), &answer(201, &[], ""))
        .unwrap();
    assert_eq!(unnamed.thread(), Some(MESSAGE));
    let again = target
        .read_opened(
            &posted(MESSAGE),
            &answer(
                400,
                &[],
                r#"{"code":160004,"message":"A thread has already been created for this message"}"#,
            ),
        )
        .unwrap();
    assert_eq!(again.thread(), Some(MESSAGE));
    let refused = target
        .read_opened(
            &posted(MESSAGE),
            &answer(
                403,
                &[],
                r#"{"code":50013,"message":"Missing Permissions"}"#,
            ),
        )
        .unwrap_err();
    assert_eq!(refused.reason(), Kind::AuthFailed);
    assert_eq!(
        slack()
            .read_opened(
                &Posted::kept(Vendor::Slack, "1503435956.000247").unwrap(),
                &answer(200, &[], "{}")
            )
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}

#[test]
fn a_thread_is_renamed_archived_and_locked_by_its_own_id() {
    let target = discord();
    let message = in_thread(MESSAGE, THREAD);
    let url = format!("https://discord.com/api/v10/channels/{THREAD}");
    assert_eq!(
        sent(&target.rename_thread(&message, "Release 3").unwrap()),
        (Method::Patch, url.clone(), json!({ "name": "Release 3" }))
    );
    assert_eq!(
        sent(&target.archive_thread(&message).unwrap()),
        (Method::Patch, url.clone(), json!({ "archived": true }))
    );
    let locked: Vec<_> = target
        .lock_thread(&message)
        .unwrap()
        .iter()
        .map(sent)
        .collect();
    assert_eq!(
        locked,
        [
            (
                Method::Patch,
                url.clone(),
                json!({ "archived": false, "locked": true })
            ),
            (Method::Patch, url, json!({ "archived": true })),
        ]
    );
}

#[test]
fn a_forum_post_s_thread_is_its_first_message_s_id_where_none_is_named() {
    assert_eq!(
        sent(&forum().archive_thread(&posted(MESSAGE)).unwrap()).1,
        format!("https://discord.com/api/v10/channels/{MESSAGE}")
    );
    let error = discord().archive_thread(&posted(MESSAGE)).unwrap_err();
    assert_eq!(error.reason(), Kind::Unthreaded);
    let error = hook("https://discord.com/api/webhooks/1/x")
        .lock_thread(&in_thread(MESSAGE, THREAD))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
}

#[test]
fn a_forum_post_is_pinned_and_unpinned_by_its_thread_s_flags() {
    let target = forum();
    let url = format!("https://discord.com/api/v10/channels/{MESSAGE}");
    assert_eq!(
        sent(&target.pin(&posted(MESSAGE)).unwrap()),
        (Method::Patch, url.clone(), json!({ "flags": 2 }))
    );
    assert_eq!(
        sent(&target.unpin(&in_thread(MESSAGE, MESSAGE)).unwrap()),
        (Method::Patch, url, json!({ "flags": 0 }))
    );
}

#[test]
fn a_message_in_a_thread_is_edited_and_deleted_there() {
    let bot = discord();
    let thread = bot
        .cut(&Post::new("Release 2", "Now ready").unwrap())
        .unwrap();
    let later = in_thread(MESSAGE, THREAD);
    let in_it = format!("https://discord.com/api/v10/channels/{THREAD}/messages/{MESSAGE}");
    assert_eq!(sent(&bot.edit(&thread, 0, &later).unwrap()).1, in_it);
    assert_eq!(sent(&bot.delete(&later).unwrap()).1, in_it);
    // A message a thread was opened under is in the channel.
    let opener = in_thread(MESSAGE, MESSAGE);
    assert_eq!(
        sent(&bot.delete(&opener).unwrap()).1,
        format!("https://discord.com/api/v10/channels/222/messages/{MESSAGE}")
    );
    // A forum post's first message is in the thread it opened.
    assert_eq!(
        sent(&forum().delete(&posted(MESSAGE)).unwrap()).1,
        format!("https://discord.com/api/v10/channels/{MESSAGE}/messages/{MESSAGE}")
    );
}

#[test]
fn a_webhook_s_message_in_a_thread_names_it_where_its_url_names_none() {
    let plain = hook("https://discord.com/api/webhooks/1/x");
    assert_eq!(
        sent(&plain.delete(&in_thread(MESSAGE, THREAD)).unwrap()).1,
        format!("https://discord.com/api/webhooks/1/x/messages/{MESSAGE}?thread_id={THREAD}")
    );
    assert_eq!(
        sent(&plain.delete(&posted(MESSAGE)).unwrap()).1,
        format!("https://discord.com/api/webhooks/1/x/messages/{MESSAGE}")
    );
    let named = hook("https://discord.com/api/webhooks/1/x?thread_id=9");
    assert_eq!(
        sent(&named.delete(&in_thread(MESSAGE, THREAD)).unwrap()).1,
        format!("https://discord.com/api/webhooks/1/x/messages/{MESSAGE}?thread_id=9")
    );
    let forum_hook = hook("https://discord.com/api/webhooks/1/x")
        .forum()
        .unwrap();
    assert_eq!(
        sent(&forum_hook.delete(&posted(MESSAGE)).unwrap()).1,
        format!("https://discord.com/api/webhooks/1/x/messages/{MESSAGE}?thread_id={MESSAGE}")
    );
}

#[test]
fn crossposted_and_opened_already_are_done() {
    let target = discord();
    let crossposted = answer(
        400,
        &[],
        r#"{"code":40033,"message":"This message has already been crossposted."}"#,
    );
    assert!(target.read_act(Act::Crosspost, &crossposted).is_ok());
    assert!(target.read_act(Act::Delete, &crossposted).is_err());
    let opened = answer(400, &[], r#"{"code":160004,"message":"x"}"#);
    assert!(target.read_act(Act::OpenThread, &opened).is_ok());
    assert!(target.read_act(Act::Rename, &opened).is_err());
}

#[test]
fn a_forum_post_s_thread_is_named_apart_from_its_title() {
    let post = Post::new("Release 2.0 is out", "Read on.").unwrap();
    let name = "Releases";
    let bot = forum();
    let thread = bot.cut(&post).unwrap();
    assert_eq!(thread.thread_name(), Some("Release 2.0 is out"));
    let thread = thread.named(name).unwrap();
    assert_eq!(thread.thread_name(), Some(name));
    assert_eq!(thread.title(), "Release 2.0 is out");
    let (_, _, body) = sent(&bot.request(&thread, 0, &[]).unwrap());
    assert_eq!(body["name"], name);
    assert_eq!(body["message"]["embeds"][0]["title"], "Release 2.0 is out");
    // An edit names no thread, whatever the post's is named.
    let (_, _, edit) = sent(&bot.edit(&thread, 0, &posted(MESSAGE)).unwrap());
    assert_eq!(edit.get("name"), None);
    assert_eq!(edit["embeds"][0]["title"], "Release 2.0 is out");
    let webhook = hook("https://discord.com/api/webhooks/1/x")
        .forum()
        .unwrap();
    let thread = webhook.cut(&post).unwrap().named(name).unwrap();
    let (_, _, body) = sent(&webhook.request(&thread, 0, &[]).unwrap());
    assert_eq!(body["thread_name"], name);
    assert_eq!(body["embeds"][0]["title"], "Release 2.0 is out");
}

#[test]
fn a_thread_that_opens_none_or_a_name_discord_refuses_is_not_named() {
    let post = Post::new("t", "x").unwrap();
    for target in [discord(), hook("https://discord.com/api/webhooks/1/x")] {
        let error = target.cut(&post).unwrap().named("Releases").unwrap_err();
        assert_eq!(error.reason(), Kind::Unsupported);
        assert_eq!(error.vendor(), Some(Vendor::Discord));
    }
    let error = slack().cut(&post).unwrap().named("Releases").unwrap_err();
    assert_eq!(error.reason(), Kind::Unsupported);
    assert_eq!(error.vendor(), Some(Vendor::Slack));
    let cut = forum().cut(&post).unwrap();
    let most = "\u{e9}".repeat(MOST_DISCORD_THREAD_NAME_CHARS);
    let named = cut.clone().named(&most).unwrap();
    assert_eq!(named.thread_name(), Some(most.as_str()));
    let longer = format!("{most}x");
    for refused in ["", " \t ", "a\nb", "a\u{7f}", longer.as_str()] {
        let error = cut.clone().named(refused).unwrap_err();
        assert_eq!(error.reason(), Kind::BadName, "{refused:?}");
        assert_eq!(error.vendor(), Some(Vendor::Discord));
    }
}
