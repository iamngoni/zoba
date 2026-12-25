//
//  Zoba
//  wish_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{option, prelude::*, sample::select};
use zoba_file::testing::config;

use super::*;
use crate::testing::{map, png};

/// A design with one picture and two colours.
struct Here;

fn mug() -> Arc<Asset> {
    Asset::from_picture("mug.png", png(300, 200))
        .unwrap()
        .into()
}

fn tint(name: &str, color: &str) -> Tint {
    Tint {
        color: color.parse().unwrap(),
        name: (!name.is_empty()).then(|| name.into()),
    }
}

impl Place for Here {
    fn picture(&self, name: Option<&str>) -> Answer<Source> {
        let mug = mug();
        match name {
            Some(name) if is_address(name) => Ok(Source::At(name.into())),
            Some(name) if name != "mug.png" && name != mug.id.as_str() => {
                Err(format!("there is no `{name}`"))
            }
            _ => Ok(Source::Is(mug)),
        }
    }

    fn color(&self, text: &str) -> Answer<Tint> {
        match text {
            "$ink" => Ok(tint("ink", "#17231F")),
            "$accent" => Ok(tint("accent", "#C8562F")),
            _ => text
                .parse()
                .map(|color| Tint { color, name: None })
                .map_err(|_| format!("`{text}` isn't a colour")),
        }
    }

    fn palette(&self) -> Vec<Tint> {
        vec![tint("ink", "#17231F"), tint("accent", "#C8562F")]
    }
}

fn read(json: &Json) -> Answer<Wish> {
    let mut args = Args::new(map(json));
    let wish = Wish::read(&mut args, &Here)?;
    assert_eq!(args.left(), Vec::<&str>::new(), "{json}");
    Ok(wish)
}

fn wish(json: &Json) -> Wish {
    read(json).unwrap()
}

/// The same without anything but what it is.
fn only(kind: Kind) -> Wish {
    Wish {
        kind,
        is_cut: false,
        holes: None,
        pick: None,
        painter: None,
        colors: Vec::new(),
    }
}

#[test]
fn a_wish_is_read_the_ways_people_write_it() {
    let (is, at) = (Source::Is(mug()), Source::At("https://a.org/b.png".into()));
    let bread = || "bread".to_owned();
    for (json, kind) in [
        (json!({"photo": " bread "}), Kind::Photo(bread())),
        (json!({"stock": "bread"}), Kind::Photo(bread())),
        (json!({"painting": "bread"}), Kind::Art(bread())),
        (json!({"ai": "bread"}), Kind::New(bread())),
        (
            json!({"new": "bread", "style": " soft light"}),
            Kind::New("bread. Style: soft light".to_owned()),
        ),
        (json!({"of": "https://a.org/b.png"}), Kind::Is(at.clone())),
        (json!({"trace": true}), Kind::Trace(is.clone())),
        (json!({"trace": "mug.png"}), Kind::Trace(is.clone())),
        (json!({"vectorize": "https://a.org/b.png"}), Kind::Trace(at)),
        (
            json!({"background": "a beach", "of": "mug.png"}),
            Kind::Background {
                of: is.clone(),
                shows: "a beach".to_owned(),
            },
        ),
        (
            json!({"change": "at night"}),
            Kind::Change {
                of: is.clone(),
                how: "at night".to_owned(),
            },
        ),
    ] {
        assert_eq!(wish(&json), only(kind), "{json}");
    }
    let cut = |kind| Wish {
        is_cut: true,
        ..only(kind)
    };
    for json in [
        json!({"cut": true}),
        json!({"cut": "mug.png"}),
        json!({"removeBackground": true, "of": "mug.png"}),
    ] {
        assert_eq!(wish(&json), cut(Kind::Is(is.clone())), "{json}");
    }
    for json in [
        json!({"photo": "bread", "cut": true}),
        json!({"photo": "bread", "clear": true}),
        json!({"photo": "bread", "transparent": "true", "cut": false}),
    ] {
        assert_eq!(wish(&json), cut(Kind::Photo(bread())), "{json}");
    }
    let more = wish(&json!({"art": "sea", "pick": 3, "painter": "agy", "holes": false}));
    assert_eq!((more.pick, more.holes), (Some(3), Some(false)));
    assert_eq!(more.painter, Some(Painter::Antigravity));
}

#[test]
fn drawings_have_the_colours_of_the_design() {
    let palette = Here.palette();
    assert_eq!(wish(&json!({"drawing": "a cat"})).colors, palette);
    assert_eq!(wish(&json!({"photo": "a cat"})).colors, []);
    let own = |colors: Json| wish(&json!({"drawing": "a cat", "colors": colors})).colors;
    assert_eq!(own(json!("any")), []);
    assert_eq!(own(json!("$ink")), palette[..1]);
    assert_eq!(
        own(json!(["#FF0000", "$ink"])),
        [tint("", "#FF0000"), palette[0].clone()]
    );
    let icons = wish(&json!({"icons": ["cart", {"nodeId": "a", "subject": "bell"}]}));
    assert!(icons.is_shapes());
    assert_eq!(icons.colors, palette);
    let Kind::Icons { show, style } = icons.kind else {
        panic!("{icons:?}")
    };
    assert_eq!(show, ["cart", "bell"]);
    assert!(style.contains("rounded corners"));
}

#[test]
fn it_says_what_is_wrong_with_a_wish() {
    for (json, why) in [
        (
            json!({}),
            "say what the picture is, such as {photo: \"bread on a table\"}",
        ),
        (json!({"cut": false}), "say what the picture is"),
        (
            json!({"photo": "a", "new": "b"}),
            "either by `photo` or by `new`, not by both",
        ),
        (
            json!({"photo": true}),
            "`photo` takes what the picture shows in words, not `true`",
        ),
        (
            json!({"photo": "  "}),
            "`photo` takes what the picture shows in words",
        ),
        (json!({"photo": "a", "pick": 0}), "`pick` counts from 1"),
        (
            json!({"new": "a", "painter": "Picasso"}),
            "`painter` is \"codex\" or \"antigravity\"",
        ),
        (
            json!({"drawing": "a", "colors": "inky"}),
            "`inky` isn't a colour",
        ),
        (json!({"icons": []}), "the list is empty"),
        (json!({"icons": [1]}), "expected words, not `1`"),
        (
            json!({"cut": 3}),
            "`cut` is true, or a picture to cut something out of",
        ),
        (json!({"cut": "cup.png"}), "there is no `cup.png`"),
    ] {
        let error = read(&json).unwrap_err();
        assert!(error.contains(why), "{json}: {error}");
    }
}

#[test]
fn a_paint_with_a_wish_is_told_from_others() {
    for json in [
        json!({"photo": "bread"}),
        json!({"type": "image", "cut": true, "fit": "contain"}),
        json!({"paint": "image", "asset": "mug-1", "background": "a beach"}),
        json!({"icons": ["a"]}),
    ] {
        assert!(is_wish(&map(&json)), "{json}");
    }
    for json in [
        json!({"paint": "image", "asset": "mug-1"}),
        json!({"paint": "solid", "color": "#FFF", "new": "x"}),
        json!({"cut": false}),
        json!({"photo": ""}),
        json!({"photo": ["a"]}),
    ] {
        assert!(!is_wish(&map(&json)), "{json}");
    }
    let mut paint = map(&json!({
        "paint": "image", "photo": "bread", "fit": "contain", "pick": 2, "opacity": 0.5,
    }));
    assert_eq!(lift(&mut paint), map(&json!({"photo": "bread", "pick": 2})));
    assert_eq!(
        paint,
        map(&json!({"paint": "image", "fit": "contain", "opacity": 0.5}))
    );
}

#[test]
fn a_wish_has_names_for_people() {
    for (json, title, deed, name) in [
        (
            json!({"photo": "bread on a wooden table by a window at dawn"}),
            "the photo for “bread on a wooden table by a window at dawn”",
            "Put in the photo for “bread on a wooden table by a window at dawn”",
            "bread on a wooden table by",
        ),
        (
            json!({"art": "sea"}),
            "the art for “sea”",
            "Put in the art for “sea”",
            "sea",
        ),
        (
            json!({"drawing": "a cat"}),
            "the drawing of “a cat”",
            "Drew the drawing of “a cat”",
            "a cat",
        ),
        (
            json!({"cut": true}),
            "`mug` without its background",
            "Removed a background",
            "mug",
        ),
        (
            json!({"trace": true}),
            "`mug` as shapes",
            "Turned a picture into shapes",
            "mug",
        ),
        (
            json!({"background": "a beach"}),
            "`mug` in front of “a beach”",
            "Put “a beach” behind a picture",
            "mug",
        ),
        (
            json!({"change": "at night"}),
            "`mug` changed by “at night”",
            "Changed a picture by “at night”",
            "mug",
        ),
        (
            json!({"of": "https://www.example.org/a/cup.of.tea.jpg?w=300#top"}),
            "the picture at www.example.org",
            "Put in the picture at www.example.org",
            "cup.of.tea",
        ),
        (
            json!({"of": "https://example.org"}),
            "the picture at example.org",
            "Put in the picture at example.org",
            "example",
        ),
    ] {
        let own = wish(&json);
        assert_eq!(
            (own.title(0), own.deed(), own.name(0)),
            (title.into(), deed.into(), name.into())
        );
    }
    let icons = wish(&json!({"icons": ["cart", "bell"]}));
    assert_eq!(icons.title(1), "the icon of “bell”");
    assert_eq!(icons.deed(), "Drew icons of “cart, bell”");
    assert_eq!(
        (icons.name(0), icons.name(5)),
        ("cart".into(), "icon".into())
    );
    assert_eq!(
        wish(&json!({"icons": "cart"})).deed(),
        "Drew the icon of “cart”"
    );
}

#[test]
fn a_stand_in_keeps_the_wish() {
    let own = wish(&json!({"photo": "Bread & butter", "pick": 2}));
    let [one, other] = [0, 0].map(|_| own.stand_in(0, Some((320.4, 90.0))));
    assert_ne!(one.id, other.id);
    let start = one.id.as_str().strip_prefix("wait-bread-butter-");
    assert_eq!(start.map(str::len), Some(8), "{}", one.id);
    assert_eq!(one.size, Some((320, 90)));
    assert_eq!(
        wished(&one),
        Some(&json!({"photo": "Bread & butter", "pick": 2}))
    );
    assert_eq!(&*one.mime, "image/svg+xml");
    // It can be drawn, whatever its size.
    for size in [
        None,
        Some((1.0, 1.0)),
        Some((39.0, 500.0)),
        Some((1e9, 0.0)),
    ] {
        let bytes = bytes(&own.stand_in(0, size), None).unwrap();
        assert!(zoba_draw::read_svg(&bytes).is_ok(), "{size:?}");
    }
    let icons = wish(&json!({"icons": ["cart", "bell"]}));
    let bell = icons.stand_in(1, None);
    assert!(bell.id.as_str().starts_with("wait-bell-"));
    assert_eq!(bell.extra.unwrap().get("which"), Some(&json!(2)));
}

#[test]
fn what_is_changed_stands_in_for_itself() {
    let cut = wish(&json!({"cut": true})).stand_in(0, Some((50.0, 50.0)));
    let mug = mug();
    assert_eq!(
        (&cut.data, &cut.mime, cut.size),
        (&mug.data, &mug.mime, mug.size)
    );
    assert_ne!(cut.id, mug.id);
    let kept = json!({"of": mug.id.as_str(), "cut": true});
    assert_eq!(wished(&cut), Some(&kept));
    assert_eq!(wished(&mug), None);
}

#[test]
fn a_picture_says_who_made_it() {
    let with = |own: Json| {
        let extra = JsonMap::from_iter([("credit".to_owned(), own)]);
        credit(&Asset {
            extra: Some(extra.into()),
            ..Asset::clone(&mug())
        })
    };
    assert_eq!(
        with(json!({"title": "Loaf", "by": "Ana", "licence": "CC BY 4.0", "needed": true})),
        Some(("\"Loaf\" by Ana, CC BY 4.0".to_owned(), true))
    );
    assert_eq!(
        with(json!({"title": "Loaf", "by": ""})),
        Some(("\"Loaf\"".to_owned(), false))
    );
    // One that only has an address has nobody to name.
    assert_eq!(with(json!({"page": "https://a.org"})), None);
    assert_eq!(credit(&mug()), None);
}

#[test]
fn files_that_are_gone_are_missed() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("a.png"), b"abc").unwrap();
    let linked = |data| Asset {
        data,
        ..Asset::clone(&mug())
    };
    let of = |data| bytes(&linked(data), Some(folder.path()));
    assert_eq!(of(AssetData::File("a.png".into())), Ok(b"abc".to_vec()));
    assert!(
        of(AssetData::File("b.png".into()))
            .unwrap_err()
            .contains("b.png: ")
    );
    assert!(
        of(AssetData::Stored("x".into()))
            .unwrap_err()
            .contains("isn't here")
    );
}

/// Any wish somebody can write.
fn wishes() -> impl Strategy<Value = Wish> {
    let words = "[a-zA-Z0-9 .,'\"$é–]{0,40}[a-z]";
    let source = prop_oneof![
        Just(Source::Is(mug())),
        "[a-z]{1,8}(/[a-z.]{0,8}){0,2}"
            .prop_map(|rest| Source::At(format!("https://{rest}").into())),
    ];
    let words = move || words.prop_map(|own| own.trim().to_owned());
    let kind = prop_oneof![
        words().prop_map(Kind::Photo),
        words().prop_map(Kind::Art),
        words().prop_map(Kind::New),
        words().prop_map(Kind::Drawing),
        (prop::collection::vec(words(), 1..5), words())
            .prop_map(|(show, style)| Kind::Icons { show, style }),
        source.clone().prop_map(Kind::Is),
        source.clone().prop_map(Kind::Trace),
        (source.clone(), words()).prop_map(|(of, shows)| Kind::Background { of, shows }),
        (source, words()).prop_map(|(of, how)| Kind::Change { of, how }),
    ];
    let colors = select(vec![
        tint("ink", "#17231F"),
        tint("accent", "#C8562F"),
        tint("", "#00FF0080"),
    ]);
    (
        kind,
        any::<bool>(),
        any::<Option<bool>>(),
        option::of(1..30usize),
        option::of(select(Painter::ALL.to_vec())),
        prop::collection::vec(colors, 0..3),
    )
        .prop_map(|(kind, is_cut, holes, pick, painter, colors)| Wish {
            kind,
            is_cut,
            holes,
            pick,
            painter,
            colors,
        })
}

proptest! {
    #![proptest_config(config(400))]

    #[test]
    fn a_wish_that_is_kept_can_be_read_again(own in wishes()) {
        prop_assert_eq!(read(&own.json()), Ok(own.clone()));
        // A stand-in's ID is always one that files can have.
        let count = match &own.kind {
            Kind::Icons { show, .. } => show.len(),
            _ => 1,
        };
        for it in 0..count {
            let id = own.stand_in(it, None).id;
            prop_assert!(id.as_str().starts_with("wait-"), "{}", id);
            prop_assert!(!own.title(it).is_empty() && !own.deed().is_empty());
        }
    }

    #[test]
    fn long_words_are_cut_between_two(words in ".{0,120}") {
        let own = quoted(&words);
        prop_assert!(own.starts_with('“') && own.ends_with('”'));
        prop_assert!(own.chars().count() <= TOLD + 3, "{}", own);
        let inside = own.trim_start_matches('“').trim_end_matches(['”', '…']);
        let whole = words.split_whitespace().collect::<Vec<_>>().join(" ");
        prop_assert!(whole.starts_with(inside.trim_end_matches('”')), "{}", own);
    }

    #[test]
    fn what_is_taken_out_and_what_stays_is_all_there_was(
        keys in prop::collection::btree_set(select(vec![
            "photo", "fit", "cut", "opacity", "of", "style", "paint", "holes", "name", "ai",
        ]), 0..8),
    ) {
        let all: JsonMap = keys.iter().map(|key| ((*key).to_owned(), json!(1))).collect();
        let mut left = all.clone();
        let taken = lift(&mut left);
        prop_assert!(taken.keys().all(|key| !left.contains_key(key)));
        prop_assert_eq!(taken.len() + left.len(), all.len());
        let is_ours = |key: &String| !["fit", "opacity", "paint", "name"].contains(&key.as_str());
        prop_assert!(taken.keys().all(is_ours) && !left.keys().any(is_ours));
    }
}
