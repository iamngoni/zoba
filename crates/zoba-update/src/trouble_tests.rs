//
//  Zoba
//  trouble_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use super::*;

#[test]
fn only_what_may_go_away_by_itself_is_tried_again() {
    let away = CantUpdate::Unreachable("no route to host".to_owned());
    for passing in [away, CantUpdate::Refused(429), CantUpdate::Refused(503)] {
        assert!(passing.is_passing(), "{passing}");
    }
    let lasting = [
        CantUpdate::Refused(404),
        CantUpdate::NotSigned,
        CantUpdate::Damaged,
        CantUpdate::NoRoom,
        CantUpdate::Stopped,
        Stuck::OwnBuild.into(),
        io::Error::from(ErrorKind::PermissionDenied).into(),
    ];
    for lasting in lasting {
        assert!(!lasting.is_passing(), "{lasting}");
    }
}

#[test]
fn a_full_disk_is_called_that() {
    let full = CantUpdate::from(io::Error::from(ErrorKind::StorageFull));
    assert_eq!(full.to_string(), "there isn't enough room on the disk");
    let other = CantUpdate::from(io::Error::other("the cable is loose"));
    assert_eq!(other.to_string(), "the cable is loose");
}
