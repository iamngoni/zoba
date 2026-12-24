//
//  Zoba
//  way_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the way to what a field is for.

use proptest::prelude::*;
use serde_json::{Value as Json, json};
use zoba_file::{Key, testing::config};

use super::{Way, whole};

#[test]
fn a_way_leads_into_what_a_key_holds() {
    let effects = json!([{"effect": "shadow", "blur": 4}, {"effect": "blur", "radius": 2}]);
    let blur = Way::from(Key::Effects).item(0).named("blur");
    assert_eq!(&*blur.id(), "effects.0.blur");
    assert_eq!(blur.get(&effects), Some(&json!(4)));
    assert_eq!(blur.put(effects.clone(), json!(8))[0]["blur"], 8);
    // Nothing takes it out.
    let without = blur.put(effects.clone(), Json::Null);
    assert_eq!(without[0], json!({"effect": "shadow"}));
    let second = Way::from(Key::Effects).item(1);
    assert_eq!(
        second
            .put(effects.clone(), Json::Null)
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // What isn't there can't be changed, but a name can be new.
    let third = Way::from(Key::Effects).item(2).named("blur");
    assert_eq!(third.get(&effects), None);
    assert_eq!(third.put(effects.clone(), json!(8)), effects);
    let spread = Way::from(Key::Effects).item(0).named("spread");
    assert_eq!(spread.put(effects, json!(1))[0]["spread"], 1);
}

#[test]
fn a_key_is_a_way_by_itself() {
    let opacity = Way::from(Key::Opacity);
    assert!(opacity.is_key());
    assert!(!opacity.named("more").is_key());
    assert_eq!(opacity.get(&json!(0.5)), Some(&json!(0.5)));
    assert_eq!(opacity.get(&Json::Null), None);
    assert_eq!(opacity.put(json!(0.5), json!(1)), json!(1));
    let count = Way::from(Key::Inputs).named("count");
    assert_eq!(count.put(Json::Null, json!(3)), json!({"count": 3}));
}

#[test]
fn short_ways_of_saying_something_are_written_out() {
    let red = json!({"paint": "solid", "color": "#FF0000"});
    assert_eq!(whole(Key::Fill, json!("#FF0000")), json!([red]));
    assert_eq!(whole(Key::Fill, json!(["#FF0000", red])), json!([red, red]));
    assert_eq!(whole(Key::Fill, Json::Null), json!([]));
    assert_eq!(
        whole(Key::Stroke, json!("#FF0000")),
        json!([{"paint": [red], "width": 1}])
    );
    assert_eq!(
        whole(Key::Stroke, json!([{"paint": "#FF0000", "width": 2}])),
        json!([{"paint": [red], "width": 2}])
    );
    assert_eq!(
        whole(
            Key::Stroke,
            json!({"paint": ["#FF0000", red], "dash": [1, 2]})
        ),
        json!([{"paint": [red, red], "dash": [1, 2], "width": 1}])
    );
    assert_eq!(whole(Key::Effects, Json::Null), json!([]));
    assert_eq!(whole(Key::Span, Json::Null), json!([1, 1]));
    assert_eq!(whole(Key::Span, json!(3)), json!([3, 1]));
    assert_eq!(whole(Key::Span, json!([3, 2])), json!([3, 2]));
    assert_eq!(whole(Key::Opacity, json!(0.5)), json!(0.5));
}

#[test]
fn only_some_keys_follow_variables() {
    for key in Key::ALL {
        let way = Way::from(*key);
        let own = way.follow("a");
        // What reads as a variable is also shown as one.
        let is_shown = way.follows(&own).is_some() && key.read(&own).is_ok();
        assert_eq!(way.can_follow(Json::Null), is_shown, "{key}");
    }
    let blur = Way::from(Key::Effects).item(0).named("blur");
    let align = Way::from(Key::Stroke).item(0).named("align");
    assert!(blur.can_follow(json!([{"effect": "shadow"}])));
    assert!(!align.can_follow(json!([{"paint": ["#FF0000"], "width": 1}])));
    assert!(!Way::from(Key::Url).can_follow(Json::Null));
    assert_eq!(Way::from(Key::About).follows(&json!("$5 a month")), None);
}

proptest! {
    #![proptest_config(config(200))]

    #[test]
    fn what_is_written_out_says_the_same(
        colors in proptest::collection::vec("#[0-9A-F]{6}", 1..4),
        width in 1..9,
    ) {
        for (key, short) in [
            (Key::Fill, json!(colors)),
            (Key::Fill, json!(colors[0])),
            (Key::Stroke, json!({"paint": colors, "width": width})),
            (Key::Stroke, json!({"paint": colors[0], "width": width, "align": "center"})),
        ] {
            let read = key.read(&short).unwrap();
            let long = whole(key, short);
            prop_assert_eq!(&key.read(&long).unwrap(), &read);
            prop_assert_eq!(whole(key, long.clone()), long);
        }
    }
}
