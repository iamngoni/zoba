//
//  Zoba
//  settings_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::TestAppContext;
use tempfile::tempdir;
use zoba_export::Kind;
use zoba_panel::export::Of;

use super::{Choice, Painter, PathBuf, SOON, Settings, change, flush, fs, of, open};
use crate::{
    importer::{self, On},
    look::Wanted,
    ui::split::Panels,
    updates,
};

fn exported() -> Choice {
    let mut own = Choice::default();
    own.take(Of::Variables, Kind::Dart);
    own.take_scale(3, true);
    own
}

#[test]
fn what_is_written_is_read_again() {
    let folder = tempdir().unwrap();
    let path = folder.path().join("Zoba/settings.json");
    assert_eq!(Settings::read(&path), Settings::default());
    let own = Settings {
        look: Wanted::Dark,
        painter: Painter::Antigravity,
        window: Some([10.0, 20.0, 1200.0, 800.0]),
        open: vec![PathBuf::from("/Users/rudo/dueo.zob")],
        front: 0,
        is_home: true,
        done: vec!["ZoomIn".to_owned()],
        export: exported(),
        exports: Some("/Users/rudo/Downloads".into()),
        pages: importer::Choice {
            on: vec![On::Desktop, On::Phone],
            is_dark: true,
        },
        updates: updates::Kept {
            when: updates::When::Asked,
            looked: Some(1_800_000_000_000),
            ran: Some("0.2.0".to_owned()),
            told: Some("0.3.0".to_owned()),
        },
        panels: Panels {
            left: Some(300.0),
            right: Some(320.0),
            pages: Some(180.0),
            agents: Some(140.0),
            history: Some(380.0),
        },
    };
    own.write(&path).unwrap();
    assert_eq!(Settings::read(&path), own);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"look\": \"dark\""), "{text}");
    assert!(text.contains("\"painter\": \"antigravity\""), "{text}");
    assert!(text.contains("\"phone\""), "{text}");
}

#[test]
fn what_is_not_understood_does_not_spoil_the_rest() {
    let folder = tempdir().unwrap();
    let path = folder.path().join("settings.json");
    let text = r#"{"look": "sepia", "painter": "antigravity", "front": -3, "more": []}"#;
    fs::write(&path, text).unwrap();
    let own = Settings::read(&path);
    assert_eq!((own.look, own.front), (Wanted::System, 0));
    assert_eq!(own.painter, Painter::Antigravity);
    fs::write(&path, "nothing like it").unwrap();
    assert_eq!(Settings::read(&path), Settings::default());
}

#[gpui_kit::test]
fn a_change_is_kept(cx: &mut TestAppContext) {
    let folder = tempdir().unwrap();
    let path = folder.path().join("settings.json");
    cx.update(|cx| {
        // Nowhere to keep it yet.
        change(cx, |own| own.look = Wanted::Dark);
        assert_eq!(of(cx), Settings::default());
        open(path.clone(), cx);
        change(cx, |own| own.look = Wanted::Dark);
        assert_eq!(of(cx).look, Wanted::Dark);
    });
    assert_eq!(Settings::read(&path).look, Wanted::System, "not yet");
    cx.executor().advance_clock(SOON);
    cx.run_until_parked();
    assert_eq!(Settings::read(&path).look, Wanted::Dark);
    // When Zoba goes, it can't wait.
    cx.update(|cx| {
        change(cx, |own| own.look = Wanted::Light);
        flush(cx);
    });
    assert_eq!(Settings::read(&path).look, Wanted::Light);
}
