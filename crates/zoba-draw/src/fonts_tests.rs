//
//  Zoba
//  fonts_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding the right typeface.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use std::sync::Mutex;

use proptest::prelude::*;
use skia_safe::Font;

use super::*;

fn style(font: &str, weight: f32, italic: bool) -> TextStyle {
    TextStyle {
        font: font.into(),
        weight,
        italic,
        ..TextStyle::default()
    }
}

fn width(pick: &Pick, text: &str) -> f32 {
    Font::new(pick.typeface.clone(), 100.0)
        .measure_str(text, None)
        .0
}

/// A source that remembers what it was asked for.
struct Shop {
    has: &'static str,
    supply: Supply,
    asked: Arc<Mutex<Vec<String>>>,
}

impl FontSource for Shop {
    fn family(&self, name: &str) -> Supply {
        self.asked.lock().unwrap().push(name.to_owned());
        if name == self.has {
            self.supply.clone()
        } else {
            Supply::Unknown
        }
    }
}

fn shop(has: &'static str, supply: Supply) -> (Fonts, Arc<Mutex<Vec<String>>>) {
    let asked = Arc::default();
    let shop = Shop {
        has,
        supply,
        asked: Arc::clone(&asked),
    };
    (Fonts::new(shop), asked)
}

fn inter() -> Vec<Arc<[u8]>> {
    INTER.iter().map(|bytes| Arc::from(*bytes)).collect()
}

#[test]
fn inter_comes_with_zoba_in_every_weight_and_both_slants() {
    let fonts = Fonts::default();
    let pick = |weight, italic| fonts.pick(&style("Inter", weight, italic));
    assert_eq!(*pick(700.0, false).typeface.font_style().weight(), 700);
    assert_eq!(
        pick(400.0, true).typeface.font_style().slant(),
        Slant::Italic
    );
    assert!(width(&pick(900.0, false), "Zoba") > width(&pick(400.0, false), "Zoba"));
    let all = [
        pick(100.0, false),
        pick(900.0, true),
        pick(1000.0, false),
        pick(1.0, true),
    ];
    assert!(
        all.iter()
            .all(|pick| !pick.fake_bold && !pick.fake_italic && pick.alias.starts_with("Inter#"))
    );
}

#[test]
fn a_style_is_only_worked_out_once() {
    let fonts = Fonts::default();
    let one = fonts.pick(&style("Inter", 500.0, false));
    let two = fonts.pick(&style("Inter", 500.0, false));
    assert_eq!(one.alias, two.alias);
    assert_ne!(
        one.alias,
        fonts.pick(&style("Inter", 501.0, false)).alias,
        "another weight is another typeface"
    );
}

#[test]
fn a_family_nobody_has_is_set_in_inter_and_named() {
    let (fonts, asked) = shop("Somewhere", Supply::Unknown);
    let pick = fonts.pick(&style("Not A Real Font", 400.0, false));
    assert_eq!(pick.typeface.family_name(), "Inter");
    fonts.pick(&style("not a real FONT", 700.0, false));
    assert_eq!(fonts.missing(), ["Not A Real Font".into()]);
    assert!(!fonts.has("Not A Real Font"));
    assert!(fonts.has("Not A Real Font, Inter"));
    assert_eq!(
        *asked.lock().unwrap(),
        ["Not A Real Font"],
        "the source is asked once, whatever the case"
    );
}

#[test]
fn a_list_of_families_uses_the_first_that_exists() {
    let fonts = Fonts::default();
    let pick = fonts.pick(&style("'Not A Real Font', Menlo, Inter", 400.0, false));
    assert_eq!(pick.typeface.family_name(), own_name("Menlo"));
}

#[test]
fn a_family_from_the_source_is_used() {
    let (fonts, _) = shop("Made Up", Supply::Files(inter()));
    let pick = fonts.pick(&style("Made Up", 650.0, false));
    assert!(pick.alias.starts_with("Made Up#"));
    assert!(fonts.missing().is_empty());
}

#[test]
fn files_that_are_not_fonts_are_refused() {
    let junk: Vec<Arc<[u8]>> = vec![Arc::from(*b"not a font")];
    let (fonts, _) = shop("Broken", Supply::Files(junk.clone()));
    assert_eq!(
        fonts
            .pick(&style("Broken", 400.0, false))
            .typeface
            .family_name(),
        "Inter"
    );
    assert_eq!(fonts.missing(), ["Broken".into()]);
    let before = fonts.version();
    assert!(!fonts.add("Broken", &junk));
    assert_eq!(fonts.version(), before);
}

#[test]
fn a_family_on_its_way_is_used_once_it_arrives() {
    let (fonts, _) = shop("Slow", Supply::Coming);
    let ask = style("Slow", 400.0, false);
    assert!(fonts.pick(&ask).alias.starts_with("Inter#"));
    assert_eq!(fonts.coming(), ["Slow".into()]);
    assert!(fonts.has("Slow"));
    let before = fonts.version();
    assert!(fonts.add("slow", &inter()));
    assert!(fonts.version() > before);
    assert!(fonts.pick(&ask).alias.starts_with("slow#"));
    assert!(fonts.coming().is_empty());
}

#[test]
fn a_family_that_never_arrives_is_missing() {
    let (fonts, _) = shop("Slow", Supply::Coming);
    assert!(fonts.has("Slow"));
    fonts.give_up("Slow");
    assert_eq!(fonts.missing(), ["Slow".into()]);
    let version = fonts.version();
    fonts.give_up("Slow");
    fonts.give_up("Inter");
    assert_eq!(fonts.version(), version, "nothing was coming");
}

#[test]
fn the_mac_fills_in_until_the_real_family_arrives() {
    let (fonts, _) = shop("Menlo", Supply::Coming);
    let ask = style("Menlo", 400.0, false);
    let own = own_name("Menlo");
    assert_eq!(fonts.pick(&ask).typeface.family_name(), own);
    assert_eq!(fonts.coming(), ["Menlo".into()]);
    fonts.give_up("Menlo");
    assert_eq!(fonts.pick(&ask).typeface.family_name(), own);
    assert!(fonts.missing().is_empty() && fonts.coming().is_empty());
}

#[test]
fn the_macs_own_fonts_go_by_the_names_designers_use() {
    let fonts = Fonts::default();
    for name in [
        "SF Pro",
        "SF Pro Display",
        "SF Mono",
        "SF Pro Rounded",
        "New York",
        "system-ui",
        "monospace",
        "serif",
        "sans-serif",
    ] {
        let pick = fonts.pick(&style(name, 600.0, false));
        assert!(pick.alias.starts_with(name), "{name}: {}", pick.alias);
        assert!(!pick.fake_bold, "{name} has a bold of its own");
    }
    let only_apples: &[Arc<str>] = if cfg!(target_os = "macos") {
        &[]
    } else {
        &[
            "New York",
            "SF Mono",
            "SF Pro",
            "SF Pro Display",
            "SF Pro Rounded",
        ]
        .map(Into::into)
    };
    assert_eq!(fonts.missing(), only_apples);
}

#[test]
fn what_a_family_lacks_is_faked() {
    let fonts = Fonts::default();
    let mut only = Face::read(Data::new_with_owner(INTER[0])).unwrap();
    only.axes.clear();
    only.weight = (400.0, 400.0);
    fonts.keep(Family::new("Chalk", vec![only], State::Here));
    let plain = fonts.pick(&style("Chalk", 500.0, false));
    assert!(!plain.fake_bold && !plain.fake_italic);
    let bold = fonts.pick(&style("Chalk", 700.0, true));
    assert!(bold.fake_bold && bold.fake_italic);
}

#[test]
fn axes_reach_the_typeface_and_stay_in_range() {
    let fonts = Fonts::default();
    let with = |value: f64| TextStyle {
        axes: Arc::new(BTreeMap::from([("opsz".into(), Real::new(value).unwrap())])),
        ..style("Inter", 400.0, false)
    };
    let small = width(&fonts.pick(&with(14.0)), "Hamburg");
    let large = width(&fonts.pick(&with(32.0)), "Hamburg");
    assert!(large < small, "Inter is tighter at large sizes");
    let beyond = width(&fonts.pick(&with(900.0)), "Hamburg");
    assert!((beyond - large).abs() < 0.01);
}

#[test]
fn fonts_from_files_are_drawn_for_the_size_google_serves() {
    let mut face = Face::read(Data::new_with_owner(INTER[0])).unwrap();
    let optical = |face: &Face| {
        let axis = face
            .axes
            .iter()
            .position(|axis| axis.tag == Coordinate::opsz);
        axis.unwrap()
    };
    let at = optical(&face);
    assert_eq!(face.axes[at].usual, Usual::Is(14.0));
    let small = style("Inter", 400.0, false);
    let large = TextStyle {
        size: 90.0,
        ..small.clone()
    };
    assert!(!face.follows_size(&small));
    let wide = |typeface: Typeface| Font::new(typeface, 100.0).measure_str("Hamburg", None).0;
    let usual = wide(face.cut(&small));
    assert!((usual - wide(face.cut(&large))).abs() < 0.001);
    // Another usual size is used just as faithfully.
    face.axes[at].usual = Usual::Is(32.0);
    assert!(wide(face.cut(&small)) < usual - 1.0);
}

#[test]
fn the_macs_own_fonts_follow_the_size_of_the_letters() {
    let fonts = Fonts::default();
    let at = |size: f32, axes: &[(&str, f64)]| {
        let axes = axes
            .iter()
            .map(|(axis, value)| ((*axis).into(), Real::new(*value).unwrap()));
        fonts.pick(&TextStyle {
            size,
            axes: Arc::new(axes.collect()),
            ..style("system-ui", 400.0, false)
        })
    };
    let (small, large) = (at(12.0, &[]), at(40.0, &[]));
    assert!(width(&large, "Hamburg") < width(&small, "Hamburg") - 1.0);
    // What a design asks for wins, and then every size is the same face.
    let (one, other) = (at(12.0, &[("opsz", 32.0)]), at(40.0, &[("opsz", 32.0)]));
    assert_eq!(one.alias, other.alias);
    assert!((width(&one, "Hamburg") - width(&large, "Hamburg")).abs() < 0.01);
    // Every size is only made once.
    assert_eq!(at(12.0, &[]).alias, small.alias);
    assert_ne!(small.alias, large.alias);
}

#[test]
fn a_font_says_what_can_be_set_about_it() {
    let fonts = Fonts::default();
    let size = |usual| FontAxis {
        tag: "opsz".to_owned(),
        min: 14.0,
        max: 32.0,
        usual,
    };
    // The first one that somebody has.
    assert_eq!(fonts.axes("Nobody Has This, Inter"), [size(Some(14.0))]);
    assert_eq!(fonts.axes("Nobody Has This"), []);
    let mac = fonts.axes("system-ui");
    let own = mac.iter().find(|axis| axis.tag == "opsz").unwrap();
    assert_eq!(own.usual, None);
    assert!(mac.iter().all(|axis| axis.tag != "wght"));
}

fn face(min: f32, max: f32) -> Face {
    Face {
        weight: (min, max),
        ..Face::read(Data::new_with_owner(INTER[0])).unwrap()
    }
}

#[test]
fn the_nearest_weight_is_chosen_as_in_css() {
    let choose = |has: &[f32], want: f32| {
        let faces: Vec<_> = has.iter().map(|weight| face(*weight, *weight)).collect();
        let family = Family {
            name: "Any".into(),
            faces,
            state: State::Here,
        };
        let best = family.best(&style("Any", want, false)).unwrap();
        best.weight.0
    };
    for (has, want, chosen) in [
        // 400 and 500 stand in for each other before anything else does.
        (&[300.0, 500.0, 700.0][..], 400.0, 500.0),
        (&[300.0, 400.0, 600.0], 500.0, 400.0),
        (&[300.0, 700.0], 450.0, 300.0),
        (&[600.0, 900.0], 450.0, 600.0),
        // Light text looks for lighter first, and bold text for bolder.
        (&[100.0, 400.0], 300.0, 100.0),
        (&[400.0, 900.0], 300.0, 400.0),
        (&[400.0, 900.0], 600.0, 900.0),
        (&[400.0, 500.0], 800.0, 500.0),
    ] {
        assert!(
            (choose(has, want) - chosen).abs() < 0.1,
            "{want} from {has:?}"
        );
    }
}

proptest! {
    #![proptest_config(zoba_file::testing::config(64))]

    #[test]
    fn a_face_that_covers_the_weight_always_wins(
        weights in proptest::collection::vec(100_u16..900, 1..5),
        want in 100_u16..900,
    ) {
        let mut faces: Vec<_> = weights
            .iter()
            .map(|weight| face(f32::from(*weight), f32::from(*weight)))
            .collect();
        faces.push(face(f32::from(want) - 1.0, f32::from(want) + 1.0));
        let family = Family { name: "Any".into(), faces, state: State::Here };
        let best = family.best(&style("Any", f32::from(want), false)).unwrap();
        prop_assert!(best.weight.0 <= f32::from(want) && best.weight.1 >= f32::from(want));
    }
}

/// Hands a family over, or gives it up, before it answers whether it has it.
struct Hasty(std::sync::OnceLock<WeakFonts>, bool, Supply);

impl FontSource for &'static Hasty {
    fn family(&self, name: &str) -> Supply {
        let fonts = self.0.get().and_then(WeakFonts::upgrade);
        if let Some(fonts) = fonts {
            if self.1 {
                assert!(fonts.add(name, &[Arc::from(INTER[0])]));
            } else {
                fonts.give_up(name);
            }
        }
        self.2.clone()
    }
}

#[test]
fn an_answer_can_not_come_too_soon() {
    for (arrives, answer) in [
        (true, Supply::Coming),
        (true, Supply::Unknown),
        (false, Supply::Coming),
    ] {
        let source = Hasty(std::sync::OnceLock::new(), arrives, answer);
        let source: &'static Hasty = Box::leak(Box::new(source));
        let fonts = Fonts::new(source);
        assert!(source.0.set(fonts.downgrade()).is_ok());
        assert_eq!(fonts.has("Lora"), arrives);
        assert!(fonts.coming().is_empty() && fonts.wait(Duration::ZERO));
        assert_eq!(fonts.missing().is_empty(), arrives);
    }
}

#[test]
fn waiting_ends_when_a_family_arrives_or_takes_too_long() {
    struct Slow;
    impl FontSource for Slow {
        fn family(&self, _: &str) -> Supply {
            Supply::Coming
        }
    }
    let fonts = Fonts::new(Slow);
    assert!(fonts.wait(Duration::ZERO), "nothing is coming");
    assert!(fonts.has("Lora"));
    assert!(!fonts.wait(Duration::from_millis(5)));
    let other = fonts.clone();
    let late = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(20));
        other.add("Lora", &[Arc::from(INTER[0])])
    });
    assert!(fonts.wait(Duration::from_secs(20)));
    assert!(late.join().unwrap());
}

#[test]
fn a_weak_handle_does_not_keep_fonts() {
    let fonts = Fonts::default();
    let weak = fonts.downgrade();
    assert!(weak.upgrade().is_some());
    drop(fonts);
    assert!(weak.upgrade().is_none());
}

/// A source that takes its time to read a font it has.
struct SlowShelf;

/// A font where every letter is as wide as every other.
fn even() -> Vec<u8> {
    if cfg!(target_os = "macos") {
        return std::fs::read("/System/Library/Fonts/Monaco.ttf").unwrap();
    }
    if cfg!(windows) {
        return std::fs::read(r"C:\Windows\Fonts\consola.ttf").unwrap();
    }
    let asked = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", "monospace"])
        .output();
    std::fs::read(String::from_utf8(asked.unwrap().stdout).unwrap()).unwrap()
}

impl FontSource for SlowShelf {
    fn family(&self, _: &str) -> Supply {
        std::thread::sleep(Duration::from_millis(60));
        Supply::Files(vec![even().into()])
    }
}

#[test]
fn nobody_sets_text_before_a_font_is_read() {
    let fonts = Fonts::new(SlowShelf);
    let is_even = |pick: &Pick| (width(pick, "iii") - width(pick, "WWW")).abs() < 0.01;
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..6)
            .map(|number| {
                let fonts = &fonts;
                scope.spawn(move || {
                    // Not all at the same time.
                    std::thread::sleep(Duration::from_millis(number * 15));
                    fonts.pick(&style("Slow", 400.0, false))
                })
            })
            .collect();
        for thread in threads {
            assert!(is_even(&thread.join().unwrap()));
        }
    });
    assert!(is_even(&fonts.pick(&style("Slow", 400.0, false))));
    assert_eq!(fonts.version(), 0, "nothing was set without it");
    assert!(fonts.coming().is_empty());
}

#[test]
fn whoever_sees_a_font_arrive_sees_the_new_version() {
    let (fonts, _) = shop("Late", Supply::Coming);
    for round in 0..200_u64 {
        let name = format!("Late {round}");
        fonts.keep(Family::new(&name, Vec::new(), State::Coming));
        std::thread::scope(|scope| {
            let before = fonts.version();
            scope.spawn(|| assert!(fonts.add(&name, &inter())));
            while fonts.is_coming([&*name]) {
                std::hint::spin_loop();
            }
            assert_eq!(fonts.version(), before + 1);
        });
    }
}
