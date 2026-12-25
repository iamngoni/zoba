//
//  Zoba
//  found_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use skia_safe::Color;
use zoba_draw::Format;
use zoba_file::testing::config;

use super::*;
use crate::testing::{Shelf, drawn, paint};

/// What Commons tells about a photo.
struct Photo {
    title: &'static str,
    by: &'static str,
    kinds: &'static str,
    size: (u32, u32),
    made: &'static str,
    more: Json,
}

const PHOTO: Photo = Photo {
    title: "Bread",
    by: "<a href=\"//commons.wikimedia.org/wiki/User:A\" title=\"User:A\">Ana &amp; Bo</a>",
    kinds: "Self-published work",
    size: (3_000, 2_000),
    made: "2018-03-04 10:11:12",
    more: Json::Null,
};

/// What Commons answers when it is asked for photos, and about them.
fn commons(all: &[Photo]) -> [String; 2] {
    let titles = all.iter().map(|own| format!("File:{}.jpg", own.title));
    let found: Vec<_> = titles
        .clone()
        .map(|title| json!({"title": title}))
        .collect();
    let about = titles.zip(all).enumerate().map(|(at, (title, own))| {
        let site = "https://thumb.wikimedia.org/thumb/6";
        let mut more = json!({
            "LicenseShortName": {"value": "CC BY 4.0"},
            "LicenseUrl": {"value": "https://creativecommons.org/licenses/by/4.0"},
            "Artist": {"value": own.by}, "Categories": {"value": own.kinds},
            "DateTimeOriginal": {"value": own.made},
        });
        if let (Json::Object(more), Json::Object(own)) = (&mut more, &own.more) {
            more.extend(own.clone());
        }
        let page = json!({"title": title, "imageinfo": [{
            "width": own.size.0, "height": own.size.1, "extmetadata": more,
            "url": format!("https://upload.wikimedia.org/6/{at}.jpg?utm_source=a"),
            "thumburl": format!("{site}/{at}.jpg/500px-{at}.jpg?utm_source=a&utm_content=b"),
            "descriptionurl": format!("https://commons.wikimedia.org/wiki/{at}"),
        }]});
        (at.to_string(), page)
    });
    // They come in any order.
    let about: serde_json::Map<_, _> = about.collect::<Vec<_>>().into_iter().rev().collect();
    let about = json!({"query": {"pages": about}});
    [json!({"pages": found}).to_string(), about.to_string()]
}

fn shelf(all: &[Photo]) -> Shelf {
    let [found, about] = commons(all);
    let shelf = Shelf::default().with("rest.php", found);
    let shelf = shelf.with("api.php", about);
    shelf.with("api.openverse.org", "{\"results\": []}")
}

fn titles(found: &[Found]) -> Vec<&str> {
    found.iter().map(|own| own.title.as_str()).collect()
}

fn looked_for(shelf: &Shelf, wanted: Wanted, words: &str) -> Vec<Found> {
    let words = Words::of(words).unwrap();
    let found = search(shelf, wanted, &words).unwrap().unwrap();
    found.into_iter().map(|(_, own)| own).collect()
}

fn photos(shelf: &Shelf, words: &str) -> Vec<Found> {
    looked_for(shelf, Wanted::Photo, words)
}

#[test]
fn a_photo_comes_with_who_made_it() {
    let found = photos(&shelf(&[PHOTO]), "bread");
    let [own] = &found[..] else {
        panic!("{found:?}")
    };
    assert_eq!(own.size, (3_000, 2_000));
    assert_eq!(
        own.credit(),
        "\"Bread\" by Ana & Bo, CC BY 4.0, Wikimedia Commons"
    );
    assert_eq!(
        own.json(),
        json!({
            "title": "Bread", "by": "Ana & Bo", "licence": "CC BY 4.0",
            "terms": "https://creativecommons.org/licenses/by/4.0", "needed": true,
            "page": "https://commons.wikimedia.org/wiki/0", "place": "Wikimedia Commons",
        })
    );
    let nobody = Found {
        by: String::new(),
        ..own.clone()
    };
    assert_eq!(nobody.credit(), "\"Bread\", CC BY 4.0, Wikimedia Commons");
}

#[test]
fn a_photo_is_as_large_as_its_place_needs() {
    let own = &photos(&shelf(&[PHOTO]), "bread")[0];
    let start = "https://thumb.wikimedia.org/thumb/6/0.jpg/";
    for (width, step) in [(300, 960), (1_100, 960), (1_200, 1_280), (2_200, 1_920)] {
        assert_eq!(own.address(width), format!("{start}{step}px-0.jpg"));
    }
    // There is nothing larger than the picture itself.
    assert_eq!(own.address(2_600), "https://upload.wikimedia.org/6/0.jpg");
    let huge = Found {
        size: (9_000, 6_000),
        ..own.clone()
    };
    assert_eq!(huge.address(6_000), format!("{start}3840px-0.jpg"));
    let shelf = Shelf::default()
        .with("500px", "small")
        .with("960px", "large");
    assert_eq!(own.small(&shelf).unwrap(), b"small");
    assert_eq!(own.picture(&shelf, 800).unwrap(), b"large");
}

#[test]
fn photos_show_the_world_and_nothing_else() {
    let kinds = |title, kinds| Photo {
        title,
        kinds,
        ..PHOTO
    };
    let all = [
        kinds("Bread by a master", "Artworks with Wikidata item"),
        kinds("Bread of 1890", "PD-Art (PD-old-100)"),
        kinds("Bread in oil", "1600s paintings of food"),
        kinds("Bread sellers", "Women of Slovenia in art"),
        kinds("Bread and a nude", "Self-published work"),
        kinds("Bread shop", "Nude women|Bakeries"),
        kinds("Bread (IA breadbook00smit)", "Bakeries"),
        kinds("Bread (14784565402)", "Bakeries"),
        kinds("Bread EFTA00000587", "Bakeries"),
        kinds("Good bread", "Drawing rooms|Bakeries"),
    ];
    assert_eq!(titles(&photos(&shelf(&all), "bread")), ["Good bread"]);
    // For art it is the other way round, and the museum comes first.
    let museum = shelf(&all).with("clevelandart", "{\"data\": []}");
    let art = looked_for(&museum, Wanted::Art, "bread");
    let mut art = titles(&art);
    art.sort_unstable();
    assert_eq!(
        art,
        [
            "Bread by a master",
            "Bread in oil",
            "Bread of 1890",
            "Bread sellers"
        ]
    );
}

#[test]
fn the_best_photo_comes_first() {
    let own = |title| Photo { title, ..PHOTO };
    let all = [
        own("Bread table plain"),
        Photo {
            size: (900, 600),
            ..own("Bread table small")
        },
        Photo {
            made: "circa 1955",
            ..own("Bread table long ago")
        },
        Photo {
            by: "The Government",
            ..own("President at a bread table")
        },
        Photo {
            more: json!({"Assessments": {"value": "featured"}}),
            ..own("Bread table featured")
        },
        Photo {
            by: "Rhett Noonan rhett_noonan",
            more: json!({"LicenseShortName": {"value": "CC0"}, "AttributionRequired": {"value": "false"}}),
            ..own("Bread table (Unsplash)")
        },
        own("Bread only"),
        own("Something else"),
    ];
    let found = photos(&shelf(&all), "bread table");
    assert_eq!(
        titles(&found),
        [
            "Bread table",
            "Bread table featured",
            "Bread table plain",
            "Bread table small",
            "Bread table long ago",
            "President at a bread table"
        ]
    );
    assert_eq!(found[0].by, "Rhett Noonan");
    assert!(!found[0].needs_credit);
    // Whoever wants the past or a president gets them.
    let first = |words| photos(&shelf(&all), words)[0].title.clone();
    assert_eq!(
        first("bread table long ago vintage"),
        "Bread table long ago"
    );
    assert_eq!(
        first("president at a bread table"),
        "President at a bread table"
    );
}

#[test]
fn a_picture_fills_some_places_better() {
    let own = &photos(&shelf(&[PHOTO]), "bread")[0];
    assert!(own.misfit((1_500.0, 1_000.0)) < 1e-9);
    assert!(own.misfit((390.0, 844.0)) > own.misfit((1_440.0, 700.0)));
    assert!(own.misfit((0.0, 10.0)) <= 1.0);
}

#[test]
fn a_series_doesnt_take_all_places() {
    let own = |title| Photo { title, ..PHOTO };
    let all = [
        own("Bread at the market in Harare 01"),
        own("Bread at the market in Harare 02"),
        own("Bread at the market in Harare 03"),
        own("Bread"),
    ];
    assert_eq!(
        titles(&photos(&shelf(&all), "bread")),
        [
            "Bread at the market in Harare 01",
            "Bread at the market in Harare 02",
            "Bread"
        ]
    );
}

#[test]
fn a_maker_is_named_and_nothing_else() {
    for (said, name) in [
        ("Ana & Bo", "Ana & Bo"),
        ("Ana ( talk )", "Ana"),
        ("Bo from Taichung, Taiwan", "Bo"),
        ("Maker from scratch", "Maker from scratch"),
        ("The original uploader was Bo at English Wikipedia .", "Bo"),
        ("Bo, attribution: Bo (source: Wikipedia).", "Bo"),
        (
            "Bo (Bo) I'd like a mail (bo@example.com) if you want to…",
            "Bo",
        ),
        ("Bo bo@example.com", "Bo"),
        ("(anonymous)", "(anonymous)"),
        ("", ""),
    ] {
        let all = [Photo { by: said, ..PHOTO }];
        assert_eq!(photos(&shelf(&all), "bread")[0].by, name, "{said}");
    }
}

#[test]
fn records_and_the_news_come_last() {
    let own = |title, by| Photo { title, by, ..PHOTO };
    let all = [
        own("Bread at a summit", "A"),
        own("Bread - geograph.org.uk - 7133865", "B"),
        own("Bread at the White House", "U.S. Government"),
        own("Bread", "C"),
    ];
    let found = photos(&shelf(&all), "bread");
    assert_eq!(found[0].title, "Bread");
    assert_eq!(found[1].title, "Bread - geograph.org.uk - 7133865");
    // Whoever wants a summit gets one.
    let found = photos(&shelf(&all), "bread summit");
    assert_eq!(found[0].title, "Bread at a summit");
}

#[test]
fn commons_is_asked_as_little_as_possible() {
    const NAMES: [&str; 20] = [
        "bread aa (Unsplash)",
        "bread bb (Unsplash)",
        "bread cc (Unsplash)",
        "bread dd (Unsplash)",
        "bread ee (Unsplash)",
        "bread ff (Unsplash)",
        "bread gg",
        "bread hh",
        "bread ii",
        "bread jj",
        "bread kk",
        "bread ll",
        "bread mm",
        "bread nn",
        "bread oo",
        "bread pp",
        "bread qq",
        "bread rr",
        "bread ss",
        "bread tt",
    ];
    let kinds = "Fresh food";
    // Everybody has one.
    let all = NAMES.map(|title| Photo {
        title,
        by: title.get(6..8).unwrap(),
        kinds,
        ..PHOTO
    });
    let full = shelf(&all);
    assert_eq!(photos(&full, "fresh bread").len(), 20);
    assert_eq!(
        (full.count("rest.php"), full.count("api.php")),
        (1, 1),
        "one search is enough"
    );
    assert_eq!(full.count("openverse"), 0);
    // With too few, it is asked in other words, and then somebody else is.
    let few = shelf(&all[..3]);
    assert_eq!(photos(&few, "warm bread on tables").len(), 3);
    assert_eq!((few.count("rest.php"), few.count("api.php")), (3, 1));
    assert_eq!(few.count("openverse"), 1);
    let asked = few.asked.lock().unwrap();
    assert!(asked[0].contains("q=warm%20bread%20tables%20boost-templates"));
    assert!(asked[1].contains("q=bread%20tables%20boost-templates"));
    assert!(asked[2].contains("q=warm%20bread%20boost-templates"));
}

#[test]
fn openverse_helps_out() {
    let answer = json!({"results": [
        {
            "title": "Bread", "creator": "Bo", "license": "by-sa", "license_version": "2.0",
            "license_url": "https://creativecommons.org/licenses/by-sa/2.0/", "mature": false,
            "foreign_landing_url": "https://flickr.com/1", "width": 1600, "height": 1200,
            "thumbnail": "https://api.openverse.org/v1/images/1/thumb/",
            "url": "https://live.staticflickr.com/1.jpg", "tags": [{"name": "table"}],
        },
        {"title": "Bread", "license": "cc0", "foreign_landing_url": "b", "mature": true},
        {"title": "Bread two", "license": "cc0", "license_version": "1.0", "foreign_landing_url": "c"},
        {"title": "Bread three", "license": "pdm", "foreign_landing_url": "d"},
    ]});
    let shelf = Shelf::default()
        .without("commons.wikimedia.org", 429)
        .with("openverse", answer.to_string())
        .with("staticflickr", "picture");
    assert_eq!(titles(&photos(&shelf, "bread table"))[0], "Bread");
    let found = photos(&shelf, "bread");
    assert_eq!(titles(&found), ["Bread", "Bread two", "Bread three"]);
    assert_eq!(
        found[0].credit(),
        "\"Bread\" by Bo, CC BY-SA 2.0, Openverse"
    );
    assert_eq!(found[0].picture(&shelf, 300).unwrap(), b"picture");
    assert_eq!(found[1].licence, "CC0");
    assert!(!found[2].needs_credit && found[0].needs_credit);
}

#[test]
fn the_museum_gives_its_art_away() {
    let work = |title: &str, kind: &str, print: Json| {
        json!({
            "title": title, "type": kind, "creation_date": "1889",
            "url": format!("https://clevelandart.org/art/{title}"),
            "images": {
                "web": {"url": "https://a/web.jpg", "width": "700", "height": "900"}, "print": print,
            },
            "creators": [{"description": "Paul Gauguin (French, 1848–1903)"}],
        })
    };
    let print = json!({"url": "https://a/print.jpg", "width": "2646", "height": "3400"});
    let answer = json!({"data": [
        work("Waves on a dish", "Ceramic", print.clone()),
        work("In the Waves", "Painting", print),
        work("Waves, small", "Print", Json::Null),
        {"title": "Without a picture", "images": {"web": null, "print": null}},
    ]});
    let shelf = Shelf::default().with("clevelandart", answer.to_string());
    let found = looked_for(&shelf, Wanted::Art, "blue waves");
    assert_eq!(
        titles(&found),
        ["In the Waves", "Waves, small", "Waves on a dish"]
    );
    assert_eq!(
        found[0].credit(),
        "\"In the Waves\" by Paul Gauguin (French, 1848–1903), 1889, CC0, The Cleveland Museum of Art"
    );
    assert_eq!(found[0].size, (2_646, 3_400));
    assert_eq!(found[1].address(4_000), "https://a/web.jpg");
    assert_eq!(shelf.count("clevelandart"), 2, "in both ways, once each");
}

#[test]
fn it_says_why_there_is_nothing() {
    let why = |shelf: &Shelf, words: &str| {
        let wrong = find(shelf, Wanted::Photo, words, 12).unwrap_err();
        wrong.to_string()
    };
    let empty = shelf(&[]);
    assert_eq!(
        why(&empty, "zorgle"),
        "nothing was found for \"zorgle\". Try fewer or plainer words, such as \"bread table\""
    );
    assert_eq!(empty.count("api.php"), 0);
    assert!(why(&empty, "of the").starts_with("nothing was found for \"of the\""));
    let gone = Shelf::default().without("https://", 503);
    assert_eq!(why(&gone, "bread"), "https:// answered with 503");
    let odd = Shelf::default().with("https://", "<html>");
    assert!(why(&odd, "bread").starts_with("nothing was found"));
    // Its small version isn't there.
    assert_eq!(
        why(&shelf(&[PHOTO]), "bread"),
        "what was found for \"bread\" can't be fetched just now"
    );
}

fn found(title: &str, by: &str, small: &str) -> Found {
    Found {
        title: title.to_owned(),
        by: by.to_owned(),
        licence: String::new(),
        terms: String::new(),
        needs_credit: false,
        page: String::new(),
        place: "Commons",
        size: (1, 1),
        small: small.to_owned(),
        large: Large::One(String::new()),
    }
}

fn seen(shelf: &Shelf, all: &[Found], wanted: Wanted) -> Vec<Seen> {
    let all = (0..).map(f64::from).zip(all.iter().cloned());
    see(shelf, all.collect(), wanted, &Words::of("zorgle").unwrap())
}

#[test]
fn nobody_takes_all_places() {
    let shelf = (0..6).fold(Shelf::default(), |shelf, at| {
        shelf.with(&format!("p{at}"), picture(at))
    });
    let names = |makers: [&str; 6]| {
        let all = (0..6).zip(makers);
        let all: Vec<_> = all
            .map(|(at, by)| found(&at.to_string(), by, &format!("p{at}")))
            .collect();
        let seen = seen(&shelf, &all, Wanted::Art);
        let names = seen.iter().map(|own| own.found.title.as_str());
        names.collect::<String>()
    };
    // What the same person made comes a little later each time.
    assert_eq!(names(["a", "a", "a", "b", "c", "d"]), "031452");
    // Nobody knows whether these are.
    assert_eq!(names([""; 6]), "012345");
}

/// A small picture of one of a few things.
fn picture(kind: u8) -> Vec<u8> {
    let ground = Color::from_rgb(kind.wrapping_mul(70), 90, 160);
    let picture = drawn((120, 80), ground, |canvas| {
        let left = 20.0 + f32::from(kind) * 25.0;
        canvas.draw_circle((left, 40.0), 18.0, &paint(Color::WHITE));
    });
    picture.file(Format::Jpeg(80 + kind)).unwrap()
}

#[test]
fn pictures_are_looked_at_before_they_are_shown() {
    let shelf = Shelf::default()
        .with("one", picture(0))
        .with("two", picture(1))
        .with("again", picture(0))
        .with("odd", "not a picture")
        .without("gone", 404);
    let all = vec![
        found("a", "", "one"),
        found("b", "", "odd"),
        found("c", "", "again"),
        found("d", "", "gone"),
        found("e", "", "two"),
    ];
    let art = seen(&shelf, &all, Wanted::Art);
    let names: Vec<_> = art.iter().map(|own| own.found.title.as_str()).collect();
    assert_eq!(names, ["a", "e"]);
    assert!(art.iter().all(|own| own.score.is_none()));
    assert_eq!(art[0].small, picture(0));
    let photos = seen(&shelf, &all, Wanted::Photo);
    assert_eq!(photos.len(), 2);
}

#[test]
fn a_web_page_says_what_it_says() {
    let words = |page: &str| plain(page);
    assert_eq!(words("<b>Ana</b>  &amp;<br/>Bo\n&lt;3"), "Ana & Bo <3");
    assert_eq!(
        words("<span style=\"display:none\">Unknown author</span>Unknown author"),
        "Unknown author"
    );
    assert_eq!(words("2 > 1"), "2 > 1");
    let long = words(&format!("Ana {}", "né ".repeat(60)));
    assert!(
        long.ends_with(" né…") && long.chars().count() == 91,
        "{long}"
    );
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn words_stay_the_same_in_an_address(words in ".{0,40}") {
        let own = quoted(&words);
        prop_assert!(own.bytes().all(|own| own.is_ascii_alphanumeric() || b"-_.~%".contains(&own)));
        let address = format!("data:,{own}");
        let back = crate::Web::new(crate::Reach::Public).get(&address, 1_000).unwrap();
        prop_assert_eq!(back, words.into_bytes());
    }

    #[test]
    fn a_page_becomes_one_short_line(page in ".{0,200}") {
        let words = plain(&page);
        prop_assert!(words.chars().count() <= 91);
        prop_assert!(!words.contains('\n') && !words.contains("  "));
    }
}
