//
//  Zoba
//  updates_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use tempfile::TempDir;

use super::*;
use crate::testing::{Mishap, Site, Stand, keys};

/// Zoba 0.2.0 on a computer, and where releases are.
struct Desk {
    home: TempDir,
    site: Site,
    updates: Updates,
}

impl Desk {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let site = Site::new();
        let own = home.path().join("Zoba");
        fs::write(&own, "the old one").unwrap();
        let updates = Updates::with(
            Version::read("0.2.0").unwrap(),
            site.releases(),
            keys(),
            &home.path().join("data"),
            Ok(Arc::new(Stand(own))),
        );
        Self {
            home,
            site,
            updates,
        }
    }

    fn publish(&self, version: &str, words: &str) {
        self.site.publish(version, &[("a.txt", words.as_bytes())]);
    }

    /// Looks, and gets what is newer ready.
    fn prepare(&self) -> Result<Ready, CantUpdate> {
        let newer = self.updates.look()?.expect("something newer");
        self.updates.prepare(&newer, &mut quietly)
    }

    fn installed(&self) -> String {
        fs::read_to_string(self.home.path().join("Zoba")).unwrap()
    }

    /// Puts something where updates arrive.
    fn leave(&self, name: &str) {
        fs::create_dir_all(&self.updates.folder).unwrap();
        fs::write(self.updates.folder.join(name), "left").unwrap();
    }

    fn arrived(&self) -> Vec<String> {
        let all = fs::read_dir(&self.updates.folder).unwrap();
        let names = all.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.filter(|name| name != "lock").collect();
        names.sort();
        names
    }
}

#[test]
fn a_newer_version_takes_the_place_of_this_one() {
    let desk = Desk::new();
    desk.publish("0.3.0", "the new one");
    let newer = desk.updates.look().unwrap().unwrap();
    assert_eq!(newer.version().to_string(), "0.3.0");
    assert_eq!(newer.stuck(), None);
    assert_eq!(newer.news(), [], "it says nothing about itself");
    let ready = desk.updates.prepare(&newer, &mut quietly).unwrap();
    assert_eq!(ready.version(), newer.version());
    assert_eq!(desk.installed(), "the old one");
    let app = ready.put().unwrap();
    assert_eq!(app, desk.home.path().join("Zoba"));
    assert_eq!(desk.installed(), "the new one");
    assert_eq!(desk.arrived(), ["room"]);
}

#[test]
fn a_newer_version_says_what_is_new() {
    let desk = Desk::new();
    let news = r#"[{"version": "0.3.0", "about": "All of it."}, {"version": "0.2.0"}]"#;
    let publish = |news: &str| {
        let files = [
            ("a.txt", &b"the new one"[..]),
            ("news.json", news.as_bytes()),
        ];
        desk.site.publish("0.3.0", &files);
        let newer = desk.updates.look().unwrap().unwrap();
        assert_eq!(newer.stuck(), None, "it can go in all the same");
        newer
    };
    let newer = publish(news);
    let versions = newer.news().iter().map(|own| own.version.to_string());
    assert_eq!(versions.collect::<Vec<_>>(), ["0.3.0", "0.2.0"]);
    assert_eq!(newer.news()[0].about, "All of it.");
    // What is about another version isn't about this one.
    assert_eq!(publish(r#"[{"version": "0.2.9"}]"#).news(), []);
    assert_eq!(publish("whatever").news(), []);
    // Nobody signed this.
    publish(news);
    desk.site.put(
        "0.3.0",
        "Zoba-0.3.0-news.json",
        b"[{\"version\": \"0.3.0\"}]",
    );
    assert_eq!(desk.updates.look().unwrap().unwrap().news(), []);
    desk.site.take_away("0.3.0", "Zoba-0.3.0-news.json");
    assert_eq!(desk.updates.look().unwrap().unwrap().news(), []);
}

#[test]
fn this_one_stays_when_nothing_is_newer() {
    let desk = Desk::new();
    for version in ["0.2.0", "0.1.9", "0.0.99"] {
        desk.publish(version, "not newer");
        assert_eq!(desk.updates.look().unwrap(), None, "{version}");
    }
}

#[test]
fn it_goes_by_nobody_elses_word() {
    let desk = Desk::new();
    desk.publish("0.3.0", "the new one");
    let other = crate::testing::signer(8).sign(b"whatever");
    let other = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, other);
    desk.site.put("0.3.0", "SHA256SUMS.sig", other.as_bytes());
    let wrong = desk.updates.look().unwrap_err();
    assert!(matches!(wrong, CantUpdate::NotSigned), "{wrong}");
    // It is signed, and says nothing.
    desk.site.publish("0.3.0", &[]);
    let wrong = desk.updates.look().unwrap_err();
    assert!(matches!(wrong, CantUpdate::BadList(_)), "{wrong}");
}

#[test]
fn a_release_can_come_out_while_it_looks() {
    let desk = Desk::new();
    desk.publish("0.3.0", "the new one");
    let mishaps = [
        Mishap::Nothing,
        Mishap::Instead("the signature of the next"),
    ];
    desk.site.go_wrong(&mishaps);
    assert!(desk.updates.look().unwrap().is_some());
    assert_eq!(desk.site.asked().len(), 4);
}

#[test]
fn it_says_so_when_it_cant_replace_itself() {
    let mut desk = Desk::new();
    desk.site.publish("0.3.0", &[("b.txt", b"for others")]);
    let newer = desk.updates.look().unwrap().unwrap();
    assert_eq!(newer.stuck(), Some(&Stuck::NothingHere(newer.version)));
    let wrong = desk.updates.prepare(&newer, &mut quietly).unwrap_err();
    assert_eq!(
        wrong.to_string(),
        "Zoba 0.3.0 isn't made for this kind of computer"
    );
    desk.publish("0.3.0", "the new one");
    desk.updates.place = Err(Stuck::OnImage);
    let newer = desk.updates.look().unwrap().unwrap();
    assert_eq!(newer.stuck(), Some(&Stuck::OnImage));
    let wrong = desk.updates.prepare(&newer, &mut quietly).unwrap_err();
    assert!(matches!(wrong, CantUpdate::Stuck(Stuck::OnImage)));
    desk.updates.tidy();
}

#[test]
fn one_that_doesnt_work_here_is_remembered() {
    let desk = Desk::new();
    desk.publish("0.3.0", "wrong: it needs a newer computer");
    let newer = desk.updates.look().unwrap().unwrap();
    assert_eq!(desk.updates.refused(&newer), None);
    let wrong = desk.updates.prepare(&newer, &mut quietly).unwrap_err();
    assert_eq!(wrong.to_string(), "it needs a newer computer");
    let why = desk.updates.refused(&newer).unwrap();
    assert_eq!(
        why.to_string(),
        "Zoba 0.3.0 doesn't work here: it needs a newer computer"
    );
    // Nothing of it stays, and another one is another matter.
    assert_eq!(desk.arrived(), [REFUSED]);
    desk.publish("0.3.1", "the new one");
    let newer = desk.updates.look().unwrap().unwrap();
    assert_eq!(desk.updates.refused(&newer), None);
    desk.updates.prepare(&newer, &mut quietly).unwrap();
    assert_eq!(desk.arrived(), ["Zoba-0.3.1-a.txt", "room"]);
}

#[test]
fn what_was_changed_while_it_waited_stays_out() {
    let desk = Desk::new();
    desk.publish("0.3.0", "the new one");
    for changed in ["room/Zoba", "room/more", "Zoba-0.3.0-a.txt"] {
        let ready = desk.prepare().unwrap();
        fs::write(desk.updates.folder.join(changed), "something else").unwrap();
        let wrong = ready.put().unwrap_err();
        assert!(matches!(wrong, CantUpdate::Damaged), "{changed}: {wrong}");
        assert_eq!(desk.installed(), "the old one");
    }
    let ready = desk.prepare().unwrap();
    fs::remove_dir_all(desk.updates.room()).unwrap();
    ready.put().unwrap_err();
    assert_eq!(desk.installed(), "the old one");
    // The next time all of it is right again.
    desk.prepare().unwrap().put().unwrap();
    assert_eq!(desk.installed(), "the new one");
}

#[test]
fn only_one_zoba_is_at_it() {
    let desk = Desk::new();
    desk.publish("0.3.0", "the new one");
    let ready = desk.prepare().unwrap();
    let wrong = desk.prepare().unwrap_err();
    assert!(matches!(wrong, CantUpdate::Busy), "{wrong}");
    // Nor does anybody tidy up around it.
    desk.updates.tidy();
    assert!(desk.updates.room().join("Zoba").is_file());
    drop(ready);
    desk.prepare().unwrap();
}

#[test]
fn somebody_who_is_only_there_for_an_instant_is_waited_for() {
    let desk = Desk::new();
    desk.publish("0.3.0", "the new one");
    let newer = desk.updates.look().unwrap().unwrap();
    let lock = desk.updates.lock().unwrap();
    let gone = thread::spawn(move || {
        thread::sleep(MOMENT / 5);
        drop(lock);
    });
    desk.updates.prepare(&newer, &mut quietly).unwrap();
    gone.join().unwrap();
}

#[test]
fn what_is_left_of_the_last_update_is_thrown_away() {
    let mut desk = Desk::new();
    desk.publish("0.3.0", "the new one");
    desk.prepare().unwrap().put().unwrap();
    let old = desk.home.path().join("Zoba.old");
    fs::write(&old, "still in use").unwrap();
    desk.leave("Zoba-0.4.0-a.txt.part");
    desk.leave("notes.txt");
    desk.updates.own = Version::read("0.3.0").unwrap();
    desk.updates.tidy();
    assert_eq!(desk.arrived(), ["Zoba-0.4.0-a.txt.part", "notes.txt"]);
    assert!(!old.exists());
    assert_eq!(desk.installed(), "the new one");
}

#[test]
fn it_knows_that_something_has_begun() {
    let desk = Desk::new();
    assert!(!desk.updates.has_begun());
    desk.leave("Zoba-0.2.0-a.txt");
    desk.leave("Zoba-0.1.0-a.txt.part");
    assert!(!desk.updates.has_begun());
    desk.leave("Zoba-0.3.0-a.txt.part");
    assert!(desk.updates.has_begun());
}

#[test]
fn a_version_that_was_withdrawn_is_forgotten() {
    let desk = Desk::new();
    for name in ["Zoba-0.4.0-a.txt", "Zoba-0.3.0-a.txt.part"] {
        desk.leave(name);
    }
    desk.publish("0.3.0", "the new one");
    desk.updates.look().unwrap().unwrap();
    assert_eq!(desk.arrived(), ["Zoba-0.3.0-a.txt.part"]);
    desk.publish("0.2.0", "this one");
    assert_eq!(desk.updates.look().unwrap(), None);
    assert!(desk.arrived().is_empty());
}

#[test]
fn it_goes_on_with_what_arrived_yesterday() {
    let desk = Desk::new();
    let words = "the new one ".repeat(1_000);
    desk.publish("0.3.0", &words);
    let newer = desk.updates.look().unwrap().unwrap();
    desk.site.go_wrong(&[Mishap::Cut(5_000)]);
    let mut enough = |now: Progress| match now.all {
        Some(_) => ControlFlow::Continue(()),
        // It would try again.
        None => ControlFlow::Break(()),
    };
    let wrong = desk.updates.prepare(&newer, &mut enough).unwrap_err();
    assert!(matches!(wrong, CantUpdate::Stopped), "{wrong}");
    assert!(desk.updates.has_begun());
    drop(desk.site.asked());
    desk.prepare().unwrap().put().unwrap();
    assert_eq!(desk.installed(), words);
    let asked = desk.site.asked();
    assert_eq!(asked.last().unwrap(), "/v0.3.0/Zoba-0.3.0-a.txt from 5000");
}

#[test]
fn a_real_one_asks_github_and_goes_by_zobas_keys() {
    let home = tempfile::tempdir().unwrap();
    let here = Updates::here(home.path());
    assert_eq!(here.own, Version::OWN);
    assert!(here.is_own_build());
    assert_eq!(here.place.unwrap_err(), Stuck::OwnBuild);
    assert_eq!(PUBLISHED, "https://github.com/iamngoni/zoba/releases");
    assert!(here.signers.count() > 0);
    assert_eq!(
        SIGNERS.matches("BEGIN PUBLIC KEY").count(),
        here.signers.count()
    );
}

#[test]
fn the_stage_for_tests_elsewhere_works() {
    let home = tempfile::tempdir().unwrap();
    let stage = crate::testing::Stage::new(home.path());
    let updates = stage.updates();
    assert!(!updates.is_own_build());
    stage.publish("99.0.0", "the new one");
    let newer = updates.look().unwrap().unwrap();
    let ready = updates.prepare(&newer, &mut quietly).unwrap();
    assert_eq!(stage.installed(), "the old one");
    assert_eq!(ready.put().unwrap(), stage.app());
    assert_eq!(stage.installed(), "the new one");
    stage.publish("99.0.1", "stuck: somebody sits on it");
    let newer = updates.look().unwrap().unwrap();
    let ready = updates.prepare(&newer, &mut quietly).unwrap();
    assert_eq!(ready.put().unwrap_err().to_string(), "somebody sits on it");
    assert_eq!(stage.installed(), "the new one");
    let newer = stage.stuck(Stuck::OnImage).look().unwrap().unwrap();
    assert_eq!(newer.stuck(), Some(&Stuck::OnImage));
}
