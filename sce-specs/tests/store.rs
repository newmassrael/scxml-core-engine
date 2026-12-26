// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The specs folder, through its public interface.
//!
//! The cases are the ways a save can go wrong that nothing about the happy path
//! shows: a stale base, a save that never read, two saves from one base, a file
//! changed by hand, a log cut short by a crash, an id that climbs out of the
//! folder.

mod common;

use std::fs;
use std::sync::{Arc, Barrier};
use std::thread;

use sce_specs::clock::utc_timestamp;
use sce_specs::{FixedClock, Revision, Saved, SpecId, SpecStore, StoreError, MAX_SOURCE_BYTES};

fn store(label: &str) -> SpecStore<FixedClock> {
    SpecStore::with_clock(
        common::scratch(label),
        FixedClock("2026-10-03T09:00:00Z".to_string()),
    )
}

fn saved_revision(outcome: Saved) -> Revision {
    match outcome {
        Saved::Saved { revision, .. } => revision,
        other => panic!("expected a new revision, got {other:?}"),
    }
}

// -- what a revision is ------------------------------------------------------

#[test]
fn a_revision_is_the_sha256_of_the_exact_bytes() {
    // The FIPS 180 test vector for "abc".
    assert_eq!(
        Revision::of(b"abc").as_str(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_ne!(Revision::of(b"a\n"), Revision::of(b"a\r\n"));
}

#[test]
fn only_sixty_four_lowercase_hex_characters_are_a_revision() {
    let good = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert!(Revision::parse(good).is_ok());
    for bad in [
        "",
        "abc",
        &good.to_uppercase(),
        &good[..63],
        &format!("{good}0"),
        &good.replace('b', "g"),
    ] {
        assert!(Revision::parse(bad).is_err(), "{bad:?} was accepted");
    }
    assert_eq!(Revision::parse(good).unwrap().short(), "ba7816bf8f01");
}

#[test]
fn the_clock_writes_utc_timestamps_across_the_calendar() {
    for (seconds, text) in [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (1_000_000_000, "2001-09-09T01:46:40Z"),
        (1_782_982_800, "2026-07-02T09:00:00Z"),
        (4_102_444_800, "2100-01-01T00:00:00Z"),
        (4_107_542_399, "2100-02-28T23:59:59Z"),
    ] {
        assert_eq!(utc_timestamp(seconds), text, "{seconds}");
    }
}

// -- specs -------------------------------------------------------------------

#[test]
fn a_spec_is_created_listed_and_read_back() {
    let store = store("create");
    let spec = store.create_spec("  Door controller  ").unwrap();
    assert_eq!(spec.title, "Door controller");
    assert!(spec.id.as_str().starts_with("door-controller-"));
    assert_eq!(spec.created_at, "2026-10-03T09:00:00Z");

    let listing = store.list_specs().unwrap();
    assert_eq!(listing.specs, vec![spec.clone()]);
    assert!(listing.unreadable.is_empty());
    assert_eq!(store.read_spec(&spec.id).unwrap(), spec);
}

#[test]
fn a_title_in_another_script_keeps_its_title_and_gets_a_plain_folder() {
    let store = store("script");
    // Hangul syllables, written as escapes so the source stays ASCII; what is
    // measured is that the title survives and the folder name does not follow it.
    let title = "\u{C790}\u{B3D9}\u{BB38} \u{C81C}\u{C5B4}\u{AE30}";
    assert!(
        title.chars().any(|c| c.len_utf8() == 3),
        "the fixture must hold a multi-byte scalar, or this test passes on ASCII"
    );
    let spec = store.create_spec(title).unwrap();
    assert_eq!(spec.title, title);
    assert!(
        spec.id.as_str().starts_with("spec-"),
        "the folder name is {}",
        spec.id
    );
    assert!(spec.id.as_str().is_ascii());
    assert!(store.root().join(spec.id.as_str()).is_dir());
}

#[test]
fn two_specs_with_one_title_get_two_folders() {
    let store = store("same-title");
    let a = store.create_spec("Retry client").unwrap();
    let b = store.create_spec("Retry client").unwrap();
    assert_ne!(a.id, b.id);
    assert_eq!(store.list_specs().unwrap().specs.len(), 2);
}

#[test]
fn an_empty_root_lists_nothing_and_does_not_create_the_folder() {
    let root = common::scratch("absent").join("never-made");
    let listing = SpecStore::at(&root).list_specs().unwrap();
    assert!(listing.specs.is_empty() && listing.unreadable.is_empty());
    assert!(!root.exists());
}

#[test]
fn a_title_that_cannot_name_a_spec_is_refused() {
    let store = store("titles");
    for title in ["", "   ", "line\nbreak", &"x".repeat(201)] {
        let error = store.create_spec(title).unwrap_err();
        assert_eq!(error.kind(), "invalid-title", "{title:?}");
    }
    assert!(store.list_specs().unwrap().specs.is_empty());
}

#[test]
fn an_id_that_could_leave_the_root_names_no_spec() {
    for id in [
        "",
        "..",
        "../escape",
        "a/b",
        "a\\b",
        ".hidden",
        "UPPER",
        "with space",
        "-leading",
        &"a".repeat(81),
    ] {
        let error = SpecId::parse(id).unwrap_err();
        assert_eq!(error.kind(), "invalid-id", "{id:?}");
    }
    assert!(SpecId::parse("door-1a2b3c4d").is_ok());
}

#[test]
fn a_damaged_spec_is_listed_as_unreadable_and_not_dropped() {
    let store = store("damaged");
    let good = store.create_spec("Good").unwrap();
    let bad = store.create_spec("Bad").unwrap();
    fs::write(
        store.root().join(bad.id.as_str()).join("spec.json"),
        "{ not json",
    )
    .unwrap();
    fs::create_dir(store.root().join("empty-folder")).unwrap();
    fs::write(store.root().join("README.txt"), "not a spec").unwrap();
    fs::create_dir(store.root().join("Not A Spec")).unwrap();

    let listing = store.list_specs().unwrap();
    assert_eq!(listing.specs, vec![good]);
    let unreadable: Vec<&str> = listing.unreadable.iter().map(|u| u.id.as_str()).collect();
    assert_eq!(unreadable.len(), 2, "{unreadable:?}");
    assert!(unreadable.contains(&bad.id.as_str()));
    assert!(unreadable.contains(&"empty-folder"));
}

#[test]
fn a_spec_file_that_names_another_folder_is_refused() {
    let store = store("moved");
    let a = store.create_spec("A").unwrap();
    let b = store.create_spec("B").unwrap();
    fs::copy(
        store.root().join(a.id.as_str()).join("spec.json"),
        store.root().join(b.id.as_str()).join("spec.json"),
    )
    .unwrap();
    let error = store.read_spec(&b.id).unwrap_err();
    assert_eq!(error.kind(), "corrupt");
}

#[test]
fn an_unknown_spec_is_not_found() {
    let store = store("unknown");
    let id = SpecId::parse("nothing-here").unwrap();
    for error in [
        store.read_spec(&id).unwrap_err(),
        store.head(&id).unwrap_err(),
        store.read_source(&id, None).unwrap_err(),
        store.save_source(&id, "x", None).unwrap_err(),
        store.history(&id).unwrap_err(),
    ] {
        assert_eq!(error.kind(), "not-found");
    }
}

// -- saves -------------------------------------------------------------------

#[test]
fn a_new_spec_has_no_text_and_the_first_save_makes_the_first_revision() {
    let store = store("first");
    let spec = store.create_spec("Door").unwrap();
    assert_eq!(store.head(&spec.id).unwrap(), None);
    assert_eq!(store.read_source(&spec.id, None).unwrap(), None);
    assert!(store.history(&spec.id).unwrap().is_empty());

    let first = saved_revision(
        store
            .save_source(&spec.id, "The door opens.", None)
            .unwrap(),
    );
    assert_eq!(first, Revision::of(b"The door opens."));
    let read = store.read_source(&spec.id, None).unwrap().unwrap();
    assert_eq!(
        (read.revision, read.text),
        (first.clone(), "The door opens.".to_string())
    );
    assert_eq!(store.head(&spec.id).unwrap(), Some(first));
}

#[test]
fn each_save_names_its_parent_and_every_revision_stays_readable() {
    let store = store("chain");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    let two = saved_revision(store.save_source(&spec.id, "two", Some(&one)).unwrap());
    let three = saved_revision(store.save_source(&spec.id, "three", Some(&two)).unwrap());

    let history = store.history(&spec.id).unwrap();
    let chain: Vec<(Revision, Option<Revision>)> = history
        .iter()
        .map(|e| (e.revision.clone(), e.parent.clone()))
        .collect();
    assert_eq!(
        chain,
        vec![
            (one.clone(), None),
            (two.clone(), Some(one.clone())),
            (three.clone(), Some(two.clone())),
        ]
    );
    assert!(history.iter().all(|e| e.saved_at == "2026-10-03T09:00:00Z"));
    for (revision, text) in [(&one, "one"), (&two, "two"), (&three, "three")] {
        let read = store
            .read_source(&spec.id, Some(revision))
            .unwrap()
            .unwrap();
        assert_eq!(read.text, text);
    }
}

#[test]
fn saving_the_current_text_again_writes_nothing() {
    let store = store("unchanged");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "same", None).unwrap());
    let again = store.save_source(&spec.id, "same", Some(&one)).unwrap();
    assert_eq!(again, Saved::Unchanged { revision: one });
    assert_eq!(store.history(&spec.id).unwrap().len(), 1);
}

#[test]
fn a_stale_base_is_refused_and_nothing_is_written() {
    let store = store("stale");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    let two = saved_revision(store.save_source(&spec.id, "two", Some(&one)).unwrap());

    let error = store
        .save_source(&spec.id, "three", Some(&one))
        .unwrap_err();
    match error {
        StoreError::Conflict { base, current } => {
            assert_eq!(base, Some(one));
            assert_eq!(current, Some(two.clone()));
        }
        other => panic!("expected a conflict, got {other:?}"),
    }
    assert_eq!(store.head(&spec.id).unwrap(), Some(two));
    assert_eq!(store.history(&spec.id).unwrap().len(), 2);
    assert!(!store
        .root()
        .join(spec.id.as_str())
        .join("source")
        .join(format!("{}.txt", Revision::of(b"three")))
        .exists());
}

#[test]
fn a_save_that_never_read_the_spec_is_refused() {
    let store = store("unread");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    // No base, but the spec has text: the caller has not seen what it would replace.
    let error = store.save_source(&spec.id, "other", None).unwrap_err();
    assert_eq!(error.kind(), "conflict");
    // And a base for a spec with no text names a revision that does not exist.
    let empty = store.create_spec("Empty").unwrap();
    let error = store.save_source(&empty.id, "x", Some(&one)).unwrap_err();
    assert_eq!(error.kind(), "conflict");
}

#[test]
fn a_text_larger_than_a_source_may_be_is_refused() {
    let store = store("large");
    let spec = store.create_spec("Door").unwrap();
    let error = store
        .save_source(&spec.id, &"x".repeat(MAX_SOURCE_BYTES + 1), None)
        .unwrap_err();
    assert_eq!(error.kind(), "too-large");
    assert_eq!(store.head(&spec.id).unwrap(), None);
}

#[test]
fn line_endings_are_kept_as_saved() {
    let store = store("endings");
    let spec = store.create_spec("Door").unwrap();
    let lf = saved_revision(store.save_source(&spec.id, "a\nb\n", None).unwrap());
    let crlf = saved_revision(
        store
            .save_source(&spec.id, "a\r\nb\r\n", Some(&lf))
            .unwrap(),
    );
    assert_ne!(lf, crlf);
    let read = store.read_source(&spec.id, Some(&crlf)).unwrap().unwrap();
    assert_eq!(read.text, "a\r\nb\r\n");
}

// -- damage ------------------------------------------------------------------

#[test]
fn a_stored_text_edited_by_hand_is_refused_not_handed_over() {
    let store = store("edited");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    fs::write(
        store
            .root()
            .join(spec.id.as_str())
            .join("source")
            .join(format!("{one}.txt")),
        "one, changed",
    )
    .unwrap();
    let error = store.read_source(&spec.id, None).unwrap_err();
    assert_eq!(error.kind(), "corrupt");
    let error = store.read_source(&spec.id, Some(&one)).unwrap_err();
    assert_eq!(error.kind(), "corrupt");
}

#[test]
fn a_damaged_text_is_replaced_when_the_same_text_is_saved_again() {
    let store = store("heal");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    let two = saved_revision(store.save_source(&spec.id, "two", Some(&one)).unwrap());
    let path = store
        .root()
        .join(spec.id.as_str())
        .join("source")
        .join(format!("{one}.txt"));
    fs::write(&path, "damaged").unwrap();
    // "one" is saved again, from the current revision: the file under its name is
    // rewritten, because the pointer is about to name it.
    let again = saved_revision(store.save_source(&spec.id, "one", Some(&two)).unwrap());
    assert_eq!(again, one);
    assert_eq!(fs::read_to_string(&path).unwrap(), "one");
    assert_eq!(
        store.read_source(&spec.id, None).unwrap().unwrap().text,
        "one"
    );
}

#[test]
fn a_pointer_to_a_missing_text_is_corrupt_and_a_named_missing_revision_is_not_found() {
    let store = store("missing");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    let path = store
        .root()
        .join(spec.id.as_str())
        .join("source")
        .join(format!("{one}.txt"));
    fs::remove_file(&path).unwrap();
    assert_eq!(
        store.read_source(&spec.id, None).unwrap_err().kind(),
        "corrupt"
    );
    assert_eq!(
        store
            .read_source(&spec.id, Some(&Revision::of(b"never saved")))
            .unwrap_err()
            .kind(),
        "not-found"
    );
}

#[test]
fn a_pointer_that_is_not_a_revision_is_corrupt() {
    let store = store("bad-head");
    let spec = store.create_spec("Door").unwrap();
    fs::write(
        store.root().join(spec.id.as_str()).join("source.head"),
        "not a digest\n",
    )
    .unwrap();
    assert_eq!(store.head(&spec.id).unwrap_err().kind(), "corrupt");
    assert_eq!(
        store.save_source(&spec.id, "x", None).unwrap_err().kind(),
        "corrupt"
    );
}

#[test]
fn a_log_cut_short_by_a_crash_does_not_lose_the_next_save() {
    let store = store("torn");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    let log = store.root().join(spec.id.as_str()).join("source.log");

    // A save that died while logging: the line is partial and has no newline,
    // and the pointer never moved.
    let mut text = fs::read_to_string(&log).unwrap();
    text.push_str("{\"revision\":\"deadbeef");
    fs::write(&log, text).unwrap();
    assert_eq!(
        store.history(&spec.id).unwrap().len(),
        1,
        "the fragment was read as a save"
    );
    assert_eq!(store.head(&spec.id).unwrap(), Some(one.clone()));

    // The next save must not be glued onto the fragment.
    let two = saved_revision(store.save_source(&spec.id, "two", Some(&one)).unwrap());
    let history = store.history(&spec.id).unwrap();
    assert_eq!(
        history
            .iter()
            .map(|e| e.revision.clone())
            .collect::<Vec<_>>(),
        vec![one, two]
    );
}

#[test]
fn a_bad_line_in_the_middle_of_the_log_is_damage_and_says_so() {
    let store = store("bad-log");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    saved_revision(store.save_source(&spec.id, "two", Some(&one)).unwrap());
    let log = store.root().join(spec.id.as_str()).join("source.log");
    let mut lines: Vec<String> = fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    lines[0] = "garbage".to_string();
    fs::write(&log, lines.join("\n") + "\n").unwrap();
    assert_eq!(store.history(&spec.id).unwrap_err().kind(), "corrupt");
}

// -- a save that did not take effect ----------------------------------------
//
// A save logs and then moves the pointer, and the pointer is what makes it take
// effect. A save that stops between the two (the pointer's write failing, or the
// process dying) must not be in the history: its caller was told it failed.

/// The log line a save writes before it moves the pointer.
fn logged_line(text: &str, parent: Option<&Revision>, saved_at: &str) -> String {
    format!(
        "{}\n",
        serde_json::json!({
            "revision": Revision::of(text.as_bytes()),
            "parent": parent,
            "saved_at": saved_at,
        })
    )
}

fn append_to_log(store: &SpecStore<FixedClock>, id: &SpecId, line: &str) {
    let log = store.root().join(id.as_str()).join("source.log");
    let mut text = fs::read_to_string(&log).unwrap_or_default();
    text.push_str(line);
    fs::write(&log, text).unwrap();
}

fn revisions(store: &SpecStore<FixedClock>, id: &SpecId) -> Vec<Revision> {
    store
        .history(id)
        .unwrap()
        .into_iter()
        .map(|e| e.revision)
        .collect()
}

#[test]
fn a_save_that_logged_but_never_moved_the_pointer_is_not_in_the_history() {
    let store = store("orphan");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    append_to_log(
        &store,
        &spec.id,
        &logged_line("two", Some(&one), "2026-10-03T09:00:01Z"),
    );
    assert_eq!(store.head(&spec.id).unwrap(), Some(one.clone()));
    assert_eq!(revisions(&store, &spec.id), vec![one.clone()]);

    // The same text saved again, this time to the end, is listed once, as the
    // later of its two lines: the one that took effect.
    let later = SpecStore::with_clock(store.root(), FixedClock("2026-10-03T09:00:02Z".to_string()));
    let two = saved_revision(later.save_source(&spec.id, "two", Some(&one)).unwrap());
    let history = store.history(&spec.id).unwrap();
    assert_eq!(
        history
            .iter()
            .map(|e| e.revision.clone())
            .collect::<Vec<_>>(),
        vec![one, two]
    );
    assert_eq!(history[1].saved_at, "2026-10-03T09:00:02Z");
}

#[test]
fn before_the_first_pointer_nothing_is_history() {
    let store = store("ghost");
    let spec = store.create_spec("Door").unwrap();
    append_to_log(
        &store,
        &spec.id,
        &logged_line("ghost", None, "2026-10-03T09:00:01Z"),
    );
    assert_eq!(store.head(&spec.id).unwrap(), None);
    assert!(store.history(&spec.id).unwrap().is_empty());

    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    assert_eq!(revisions(&store, &spec.id), vec![one]);
}

#[test]
fn a_text_saved_again_after_another_keeps_the_order_it_was_saved_in() {
    let store = store("recurring");
    let spec = store.create_spec("Door").unwrap();
    let a = saved_revision(store.save_source(&spec.id, "a", None).unwrap());
    let b = saved_revision(store.save_source(&spec.id, "b", Some(&a)).unwrap());
    let again = saved_revision(store.save_source(&spec.id, "a", Some(&b)).unwrap());
    assert_eq!(a, again, "the same text is the same revision");

    let history = store.history(&spec.id).unwrap();
    assert_eq!(
        history
            .iter()
            .map(|e| e.revision.clone())
            .collect::<Vec<_>>(),
        vec![a.clone(), b.clone(), a.clone()]
    );
    assert_eq!(
        history.iter().map(|e| e.parent.clone()).collect::<Vec<_>>(),
        vec![None, Some(a.clone()), Some(b)]
    );
}

#[test]
fn a_current_revision_the_log_never_recorded_is_damage_and_says_so() {
    let store = store("unrecorded");
    let spec = store.create_spec("Door").unwrap();
    saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    let log = store.root().join(spec.id.as_str()).join("source.log");
    fs::write(&log, "").unwrap();
    assert_eq!(store.history(&spec.id).unwrap_err().kind(), "corrupt");
}

/// The failure itself, not a log written to look like it: a folder nobody can
/// add files to lets the revision's file and the log line be written and stops
/// the pointer's temporary file from being created.
#[cfg(unix)]
#[test]
fn a_save_whose_pointer_cannot_be_written_is_neither_current_nor_in_the_history() {
    let store = store("pointer");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    let dir = store.root().join(spec.id.as_str());

    let Some(failed) = common::while_the_pointer_cannot_move(&dir, || {
        store.save_source(&spec.id, "two", Some(&one))
    }) else {
        return;
    };
    assert_eq!(failed.unwrap_err().kind(), "io");
    assert_eq!(store.head(&spec.id).unwrap(), Some(one.clone()));
    assert_eq!(
        revisions(&store, &spec.id),
        vec![one.clone()],
        "a save that failed was listed as a save"
    );

    // Once it can be written, the same save takes effect and is listed once.
    let two = saved_revision(store.save_source(&spec.id, "two", Some(&one)).unwrap());
    assert_eq!(revisions(&store, &spec.id), vec![one, two]);
}

/// The case above in a form no permission decides, so that a run as root meets it too: where the
/// folder of the texts should be there is a regular file, and the save's own file lies below it.
/// That save stops before its log line, and it leaves what was current as it was.
#[test]
fn a_save_whose_text_has_no_folder_to_lie_in_leaves_what_was_current() {
    let store = store("text-below-a-file");
    let spec = store.create_spec("Door").unwrap();
    let one = saved_revision(store.save_source(&spec.id, "one", None).unwrap());
    let texts = store.root().join(spec.id.as_str()).join("source");
    let aside = store.root().join(spec.id.as_str()).join("source-aside");
    fs::rename(&texts, &aside).unwrap();
    fs::write(&texts, "a file where the folder was").unwrap();

    let failed = store.save_source(&spec.id, "two", Some(&one));

    fs::remove_file(&texts).unwrap();
    fs::rename(&aside, &texts).unwrap();
    assert_eq!(failed.unwrap_err().kind(), "io");
    assert_eq!(store.head(&spec.id).unwrap(), Some(one.clone()));
    assert_eq!(
        revisions(&store, &spec.id),
        vec![one.clone()],
        "a save that failed was listed as a save"
    );

    let two = saved_revision(store.save_source(&spec.id, "two", Some(&one)).unwrap());
    assert_eq!(revisions(&store, &spec.id), vec![one, two]);
}

/// A history read takes the pointer and then the log, and a save can land between the
/// two. What the reader names is the save the pointer named, however much the log
/// has since gained: a failed save of the same text, logged after, is not it.
#[cfg(unix)]
#[test]
fn a_history_read_with_an_older_pointer_stops_at_that_pointer() {
    let store = store("stale-pointer");
    let spec = store.create_spec("Door").unwrap();
    let head_file = store.root().join(spec.id.as_str()).join("source.head");
    let a = saved_revision(store.save_source(&spec.id, "a", None).unwrap());
    // What a reader that took the pointer now holds.
    let pointer_then = fs::read(&head_file).unwrap();
    let b = saved_revision(store.save_source(&spec.id, "b", Some(&a)).unwrap());

    // The later save of the first text, whose pointer move fails: a line in the log
    // that never took effect.
    let dir = store.root().join(spec.id.as_str());
    let Some(failed) =
        common::while_the_pointer_cannot_move(&dir, || store.save_source(&spec.id, "a", Some(&b)))
    else {
        return;
    };
    assert_eq!(failed.unwrap_err().kind(), "io");
    assert_eq!(revisions(&store, &spec.id), vec![a.clone(), b]);

    fs::write(&head_file, pointer_then).unwrap();
    assert_eq!(
        revisions(&store, &spec.id),
        vec![a],
        "the failed save was listed under a pointer that was taken before it"
    );
}

// -- two saves from one base -------------------------------------------------

#[test]
fn of_many_saves_from_one_base_exactly_one_wins() {
    const WRITERS: usize = 12;
    let store = Arc::new(store("race"));
    let spec = store.create_spec("Door").unwrap();
    let base = saved_revision(store.save_source(&spec.id, "base", None).unwrap());

    let barrier = Arc::new(Barrier::new(WRITERS));
    let handles: Vec<_> = (0..WRITERS)
        .map(|n| {
            let (store, barrier, id, base) = (
                store.clone(),
                barrier.clone(),
                spec.id.clone(),
                base.clone(),
            );
            thread::spawn(move || {
                barrier.wait();
                store.save_source(&id, &format!("writer {n}"), Some(&base))
            })
        })
        .collect();
    let outcomes: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();

    let winners: Vec<&Saved> = outcomes.iter().filter_map(|o| o.as_ref().ok()).collect();
    assert_eq!(winners.len(), 1, "{outcomes:?}");
    for outcome in &outcomes {
        if let Err(error) = outcome {
            assert_eq!(error.kind(), "conflict", "{error}");
        }
    }
    let history = store.history(&spec.id).unwrap();
    assert_eq!(history.len(), 2, "the base and the one winner");
    let head = store.head(&spec.id).unwrap().unwrap();
    assert_eq!(head, history[1].revision);
    assert_eq!(history[1].parent, Some(base));
}

#[test]
fn writers_that_each_read_first_all_land_in_one_chain() {
    const WRITERS: usize = 6;
    let store = Arc::new(store("chain-race"));
    let spec = store.create_spec("Door").unwrap();
    store.save_source(&spec.id, "start", None).unwrap();

    let handles: Vec<_> = (0..WRITERS)
        .map(|n| {
            let (store, id) = (store.clone(), spec.id.clone());
            thread::spawn(move || loop {
                // The loop a caller runs on a conflict: read what is there, save from it.
                let read = store.read_source(&id, None).unwrap().unwrap();
                let text = format!("{}\nwriter {n}", read.text);
                match store.save_source(&id, &text, Some(&read.revision)) {
                    Ok(_) => return,
                    Err(StoreError::Conflict { .. }) => continue,
                    Err(other) => panic!("{other}"),
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }

    let history = store.history(&spec.id).unwrap();
    assert_eq!(history.len(), WRITERS + 1);
    for pair in history.windows(2) {
        assert_eq!(
            pair[1].parent.as_ref(),
            Some(&pair[0].revision),
            "the chain forked"
        );
    }
    let last = store.read_source(&spec.id, None).unwrap().unwrap();
    for n in 0..WRITERS {
        assert!(
            last.text.contains(&format!("writer {n}")),
            "writer {n} was lost"
        );
    }
}
