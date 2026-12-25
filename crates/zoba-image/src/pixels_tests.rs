use skia_safe::{Color, Rect};

use super::*;
use crate::testing::{apart, drawn, paint};

/// The top left is red, the rest is blue, and the last row can be seen
/// through.
fn flag() -> Pixels {
    drawn((40, 20), Color::BLUE, |canvas| {
        canvas.draw_rect(Rect::from_wh(20.0, 10.0), &paint(Color::RED));
        let mut eraser = paint(Color::BLACK);
        eraser.set_blend_mode(skia_safe::BlendMode::Clear);
        canvas.draw_rect(Rect::from_xywh(0.0, 19.0, 40.0, 1.0), &eraser);
    })
}

#[test]
fn files_can_be_read_again() {
    let flag = flag();
    assert!(flag.is_see_through());
    let exact = Pixels::read(&flag.file(Format::Png).unwrap()).unwrap();
    assert_eq!(exact, flag);
    let small = Pixels::read(&flag.file(Format::Webp(90)).unwrap()).unwrap();
    assert_eq!((small.width, small.height), (40, 20));
    assert!(apart(small.at(5, 5), [255, 0, 0, 255]) < 30);
    assert_eq!(small.at(5, 19)[3], 0);
    // Without what the Mac would do for a kind of file Skia can't read.
    let photo = open(&flag.file(Format::Jpeg(90)).unwrap()).unwrap();
    assert!(!Pixels::of(&photo).unwrap().is_see_through());
    let solid = open(&flag.part(0, 0, 40, 10).file(Format::Png).unwrap()).unwrap();
    assert_eq!(Pixels::of(&solid).unwrap(), flag.part(0, 0, 40, 10));
}

#[test]
fn what_one_sees_through_keeps_its_colours() {
    let mut faint = Pixels::clear(16, 16);
    for (at, pixel) in (0..=u8::MAX).zip(faint.data.as_chunks_mut::<4>().0) {
        *pixel = [at, 255 - at, 40, at.max(1)];
    }
    let read = Pixels::read(&faint.file(Format::Png).unwrap()).unwrap();
    assert_eq!(read, faint);
}

#[cfg(target_os = "macos")]
#[test]
#[cfg(target_os = "macos")]
fn other_kinds_are_read_by_the_mac() {
    let kept = tempfile::tempdir().unwrap();
    let (png, tiff) = (kept.path().join("a.png"), kept.path().join("a.tiff"));
    std::fs::write(&png, flag().file(Format::Png).unwrap()).unwrap();
    let done = std::process::Command::new("/usr/bin/sips")
        .args(["-s", "format", "tiff"])
        .arg(&png)
        .arg("--out")
        .arg(&tiff)
        .output()
        .unwrap();
    assert!(done.status.success());
    let read = Pixels::read(&std::fs::read(&tiff).unwrap()).unwrap();
    assert_eq!((read.width, read.height), (40, 20));
    assert!(apart(read.at(30, 15), [0, 0, 255, 255]) < 30);
}

#[test]
fn what_is_no_picture_is_refused() {
    let said = Pixels::read(b"nothing like a picture").unwrap_err();
    assert_eq!(said.to_string(), "it isn't a picture Zoba can read");
    assert!(Pixels::clear(0, 4).file(Format::Png).is_err());
}

#[test]
fn a_picture_can_be_made_smaller() {
    let half = flag().within(20);
    assert_eq!((half.width, half.height), (20, 10));
    assert!(apart(half.at(3, 3), [255, 0, 0, 255]) < 4);
    assert!(apart(half.at(15, 7), [0, 0, 255, 255]) < 4);
    assert_eq!(flag().within(40), flag());
    let long = Pixels::clear(1_000, 3).within(100);
    assert_eq!((long.width, long.height), (100, 1));
    let large = flag().sized(80, 40);
    assert_eq!((large.width, large.height), (80, 40));
    assert!(apart(large.at(10, 10), [255, 0, 0, 255]) < 4);
}

#[test]
fn a_part_can_be_taken() {
    let part = flag().part(18, 8, 4, 4);
    assert_eq!((part.width, part.height), (4, 4));
    assert_eq!(part.at(0, 0), [255, 0, 0, 255]);
    assert_eq!(part.at(3, 3), [0, 0, 255, 255]);
    let edge = flag().part(38, 18, 10, 10);
    assert_eq!((edge.width, edge.height), (2, 2));
    assert_eq!(flag().part(90, 90, 5, 5), Pixels::clear(0, 0));
}
