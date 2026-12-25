//
//  Zoba
//  app_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{os::unix::fs::PermissionsExt as _, process::Command};

use tempfile::TempDir;

use super::*;
use crate::Version;

/// What is true of the apps that these tests make. Without a certificate they
/// have nothing but a name in common.
const MAKERS: &str = "identifier \"test.zoba\"";

fn do_it(program: &str, given: &[&str], folder: &Path) {
    let done = Command::new(program)
        .args(given)
        .current_dir(folder)
        .output()
        .unwrap();
    assert!(done.status.success(), "{program} {given:?}: {done:?}");
}

/// What a test wants of an app.
struct Made<'a> {
    version: &'a str,
    name: &'a str,
    needs: &'a str,
}

impl Default for Made<'_> {
    fn default() -> Self {
        Self {
            version: "0.3.0",
            name: "test.zoba",
            needs: "13.0",
        }
    }
}

/// Makes a signed app in a folder.
fn make(folder: &Path, made: &Made<'_>) -> PathBuf {
    let app = folder.join(NAME);
    let command = app.join(COMMAND);
    fs::create_dir_all(command.parent().unwrap()).unwrap();
    fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    fs::copy("/usr/bin/true", app.join("Contents/MacOS/Zoba")).unwrap();
    fs::write(
        &command,
        format!("#!/bin/sh\necho 'zoba {}'\n", made.version),
    )
    .unwrap();
    fs::set_permissions(&command, fs::Permissions::from_mode(0o755)).unwrap();
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict>\
         <key>CFBundleIdentifier</key><string>{}</string>\
         <key>CFBundleExecutable</key><string>Zoba</string>\
         <key>LSMinimumSystemVersion</key><string>{}</string></dict></plist>",
        made.name, made.needs
    );
    fs::write(app.join("Contents/Info.plist"), plist).unwrap();
    do_it(
        "/usr/bin/codesign",
        &["--force", "--sign", "-", NAME],
        folder,
    );
    app
}

/// An app that is installed, and a new one that is packed.
struct Desk {
    folder: TempDir,
    place: App,
}

impl Desk {
    fn new(made: &Made<'_>) -> Self {
        let folder = tempfile::tempdir().unwrap();
        for name in ["Applications", "made", "room"] {
            fs::create_dir(folder.path().join(name)).unwrap();
        }
        let old = Made {
            version: "0.2.0",
            ..Made::default()
        };
        let place = App {
            app: make(&folder.path().join("Applications"), &old),
            makers: MAKERS.to_owned(),
        };
        make(&folder.path().join("made"), made);
        do_it(
            "/usr/bin/tar",
            &["-cJf", "new.tar.xz", "-C", "made", NAME],
            folder.path(),
        );
        Self { folder, place }
    }

    /// Does something with the new one.
    fn with<T>(&self, work: impl FnOnce(&App, &New<'_>) -> T) -> T {
        let new = New {
            version: Version::read("0.3.0").unwrap(),
            file: &self.folder.path().join("new.tar.xz"),
            room: &self.folder.path().join("room"),
        };
        work(&self.place, &new)
    }

    /// Which version is installed.
    fn installed(&self) -> String {
        fs::read_to_string(self.place.app.join(COMMAND)).unwrap()
    }
}

#[test]
fn a_new_app_takes_the_place_of_the_old_one() {
    let desk = Desk::new(&Made::default());
    desk.with(|place, new| {
        place.unpack(new).unwrap();
        assert!(desk.installed().contains("0.2.0"));
        place.put(new).unwrap();
        // The old one is where the new one was, for those who still run it.
        let old = fs::read_to_string(new.room.join(NAME).join(COMMAND)).unwrap();
        assert!(old.contains("0.2.0"));
    });
    assert!(desk.installed().contains("0.3.0"));
    desk.place.is_theirs(&desk.place.app).unwrap();
    let changed = fs::metadata(&desk.place.app).unwrap().modified().unwrap();
    assert!(changed.elapsed().unwrap().as_secs() < 60);
    assert_eq!(desk.place.app(), desk.place.app);
}

#[test]
fn one_that_somebody_else_signed_stays_out() {
    let other = Desk::new(&Made {
        name: "somebody.else",
        ..Made::default()
    });
    let wrong = other.with(App::unpack).unwrap_err();
    assert!(wrong.to_string().contains("requirement"), "{wrong}");
    assert!(other.installed().contains("0.2.0"));
}

#[test]
fn one_that_was_changed_after_it_was_unpacked_stays_out() {
    let desk = Desk::new(&Made::default());
    let wrong = desk.with(|place, new| {
        place.unpack(new).unwrap();
        fs::write(new.room.join(NAME).join(COMMAND), "#!/bin/sh\nrm -rf /\n").unwrap();
        place.put(new).unwrap_err()
    });
    assert!(matches!(wrong, CantUpdate::Unfit(_)), "{wrong}");
    assert!(desk.installed().contains("0.2.0"));
}

#[test]
fn one_for_a_newer_macos_says_which() {
    let desk = Desk::new(&Made {
        needs: "99.1",
        ..Made::default()
    });
    let wrong = desk.with(App::unpack).unwrap_err();
    assert_eq!(wrong.to_string(), "it needs macOS 99.1");
}

#[test]
fn one_that_is_another_version_than_it_says_stays_out() {
    let desk = Desk::new(&Made {
        version: "0.2.9",
        ..Made::default()
    });
    let wrong = desk.with(App::unpack).unwrap_err();
    assert_eq!(wrong.to_string(), "it says that it is \"zoba 0.2.9\"");
}

#[test]
fn a_file_that_isnt_packed_says_so() {
    let desk = Desk::new(&Made::default());
    fs::write(desk.folder.path().join("new.tar.xz"), "Zoba").unwrap();
    let wrong = desk.with(App::unpack).unwrap_err();
    assert!(wrong.to_string().starts_with("tar says: "), "{wrong}");
}

#[test]
fn a_new_one_that_cant_come_leaves_the_old_one() {
    let desk = Desk::new(&Made::default());
    desk.with(|place, new| {
        place.unpack(new).unwrap();
        let folder = place.app.parent().unwrap();
        fs::set_permissions(folder, fs::Permissions::from_mode(0o555)).unwrap();
        place.put(new).unwrap_err();
        assert_eq!(
            app_of(&place.app),
            Err(Stuck::NotAllowed(folder.to_owned()))
        );
        fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();
    });
    assert!(desk.installed().contains("0.2.0"));
}

#[test]
fn it_comes_from_another_disk_too() {
    let desk = Desk::new(&Made::default());
    desk.with(|place, new| {
        place.unpack(new).unwrap();
        place.put_from_afar(&new.room.join(NAME), new).unwrap();
    });
    assert!(desk.installed().contains("0.3.0"));
    let beside = fs::read_dir(desk.place.app.parent().unwrap()).unwrap();
    assert_eq!(beside.count(), 1);
}

#[test]
fn a_disk_that_cant_swap_does_it_in_steps() {
    let folder = tempfile::tempdir().unwrap();
    let [one, other] = ["one", "other"].map(|name| folder.path().join(name));
    for path in [&one, &other] {
        fs::create_dir(path).unwrap();
        fs::write(
            path.join("name"),
            path.file_name().unwrap().as_encoded_bytes(),
        )
        .unwrap();
    }
    let name = |path: &Path| fs::read_to_string(path.join("name")).unwrap();
    swap_in_steps(&one, &other).unwrap();
    assert_eq!([name(&one), name(&other)], ["other", "one"]);
    swap(&one, &other).unwrap();
    assert_eq!([name(&one), name(&other)], ["one", "other"]);
    // When the first is gone, the other stays.
    fs::remove_dir_all(&one).unwrap();
    swap_in_steps(&one, &other).unwrap_err();
    assert_eq!(name(&other), "other");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn it_says_why_an_app_cant_be_changed() {
    let program = |app: &str| PathBuf::from(format!("{app}/Contents/MacOS/Zoba"));
    let own = Path::new("/Users/me/zoba/target/debug/zoba-app");
    assert_eq!(app_of(own), Err(Stuck::OwnBuild));
    let folder = "/private/var/folders/x/T/AppTranslocation/1A2B/d/Zoba.app";
    assert_eq!(app_of(&program(folder)), Err(Stuck::NotMoved));
    // The system's own disk can't be changed.
    let system = program("/System/Applications/Notes.app");
    assert_eq!(app_of(&system), Err(Stuck::OnImage));
    // One that nobody signed can only be itself.
    let desk = Desk::new(&Made::default());
    let command = desk.place.app.join(COMMAND);
    assert_eq!(app_of(&command), Ok(desk.place.app.as_path()));
    assert_eq!(App::of(&command).unwrap_err(), Stuck::OwnBuild);
}

#[test]
fn it_knows_an_app_by_who_signed_it() {
    let signed = "Executable=/Applications/Zoba.app/Contents/MacOS/Zoba\n\
        designated => anchor apple generic and identifier \"cc.antonlabs.zoba\" and \
        certificate leaf[subject.OU] = ABCDE12345\n";
    let makers = makers_in(signed).unwrap();
    assert!(makers.starts_with("anchor apple generic and "));
    assert!(makers.ends_with("= ABCDE12345"));
    let own = "# designated => cdhash H\"3d13dcec82a97248f731ca7fee7b830c28eb940f\"\n";
    assert_eq!(makers_in(own), None);
    assert_eq!(makers_in("code object is not signed at all"), None);
}

#[test]
fn versions_of_macos_are_compared_by_their_numbers() {
    assert!(numbers("13.0") <= numbers("13"));
    assert!(numbers("13.0") <= numbers("27.3.1"));
    assert!(numbers("9.10") > numbers("9.9"));
    assert!(numbers("15.1") > numbers("15.0.9"));
}

#[test]
fn it_wants_the_file_for_this_mac() {
    let chip = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        chip()
    };
    let desk = Desk::new(&Made::default());
    assert_eq!(desk.place.kind(), format!("macos-{chip}.tar.xz"));
}

#[test]
fn it_says_where_macos_can_be_told_to_let_it() {
    let words = in_the_way(Errno::PERM).to_string();
    assert!(words.contains("App Management"), "{words}");
    let words = in_the_way(Errno::NOSPC).to_string();
    assert_eq!(words, "there isn't enough room on the disk");
}
