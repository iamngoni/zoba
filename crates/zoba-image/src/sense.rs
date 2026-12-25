//
//  Zoba
//  sense.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is known about words: which of them are names, which say what somebody
//! does, and what would be seen in a picture of them. Each system has its own
//! way to know.

#[cfg_attr(target_os = "macos", path = "sense/mac.rs")]
#[cfg_attr(target_os = "linux", path = "sense/linux.rs")]
#[cfg_attr(windows, path = "sense/windows.rs")]
mod system;

pub(crate) use self::system::Sense;
use crate::look::THINGS;

/// What a word is in what somebody wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    /// A place, a firm or a person, or something so rare that it says most
    /// about what is meant.
    Name,
    /// A thing.
    Noun,
    /// What somebody does.
    Verb,
    /// Anything else.
    Other,
}

/// Something a Mac may see in a picture, and how close it is to what is meant,
/// from 0 to 1.
pub(crate) type Sign = (&'static str, f32);

/// What shows up in pictures of these, where the closest words say something
/// else. Whoever has a profession is a person first.
const MEANS: [(&str, &str); 63] = [
    (
        "woman women man men girl girls boy boys person people human lady ladies guy guys somebody \
         someone family families couple couples friend friends team teams group groups colleague \
         colleagues crowd crowds audience doctor doctors nurse nurses surgeon patient patients \
         teacher teachers student students pupil pupils scientist engineer engineers developer \
         developers programmer designer designers artist artists musician musicians singer dancer \
         dancers runner runners athlete athletes player players surfer driver drivers rider \
         passenger passengers tourist tourists traveller travellers customer customers client \
         clients shopper shoppers waiter waitress barista chef chefs cook cooks baker bakers \
         farmer farmers gardener fisherman worker workers builder builders carpenter mechanic \
         electrician plumber cleaner tailor barber hairdresser soldier soldiers policeman fireman \
         lawyer accountant businessman businesswoman entrepreneur boss manager vendor vendors \
         seller sellers portrait portraits face faces smile smiling grandmother grandfather \
         mother father parents bride groom elderly adult adults teenager teenagers",
        "people adult",
    ),
    (
        "child children kid kids toddler toddlers schoolchildren",
        "child teen",
    ),
    ("baby babies newborn", "baby child"),
    (
        "home homes house houses village villages township suburb hut huts rondavel cottage",
        "house_single domicile building living_room interior_room",
    ),
    ("architecture facade facades", "building skyscraper tower"),
    (
        "city cities town towns downtown urban skyline cityscape",
        "cityscape skyscraper building street",
    ),
    ("metro subway underground", "train train_station"),
    ("taxi taxis cab traffic", "automobile car vehicle"),
    (
        "port ports harbour harbours harbor marina",
        "harbour dock pier boat",
    ),
    (
        "travel travelling holiday holidays vacation",
        "luggage suitcase airplane beach backpack",
    ),
    (
        "hotel hotels hostel",
        "bedroom bed interior_room building pool",
    ),
    ("safari savanna savannah wildlife animal animals", "animal"),
    (
        "breakfast lunch dinner meal meals dish dishes cuisine",
        "food",
    ),
    ("sea seas ocean oceans wave waves seaside", "ocean"),
    ("coast coastline shore", "shore beach ocean cliff"),
    ("cloud clouds cloudy", "cloudy"),
    ("summer sunny", "blue_sky sun beach"),
    ("winter wintry frost frosty", "snow ice frozen"),
    ("autumn", "foliage maple_tree tree"),
    ("spring", "blossom flower"),
    (
        "sunrise sunset dawn dusk evening twilight sundown morning",
        "sunset_sunrise night_sky",
    ),
    ("night midnight nighttime", "night_sky cityscape"),
    (
        "star stars starry galaxy space universe cosmos milky",
        "night_sky celestial_body",
    ),
    ("planet planets earth", "celestial_body"),
    (
        "rain rainy raining raindrops",
        "umbrella storm thunderstorm",
    ),
    (
        "robot robots satellite engine engines factory industry industrial",
        "machine",
    ),
    (
        "screen screens monitor monitors display",
        "computer_monitor television computer laptop",
    ),
    ("smartphone smartphones mobile", "phone"),
    ("speaker speakers", "speakers_music stereo"),
    (
        "party parties festival festivals celebration",
        "celebration crowd concert balloon",
    ),
    ("stage", "concert performance spotlight"),
    ("theatre theatres cinema cinemas", "theater auditorium"),
    ("gallery galleries exhibition", "museum art painting"),
    ("letter letters mail post", "envelope mailbox handwriting"),
    (
        "package packages parcel parcels delivery deliveries courier",
        "cardboard_box carton van",
    ),
    (
        "shop shops store stores shopping mall supermarket boutique grocery groceries",
        "interior_shop storefront shopping_cart",
    ),
    (
        "market markets marketplace stall stalls",
        "storefront vegetable fruit crate crowd",
    ),
    ("cash bank banking finance", "currency money coin"),
    (
        "jewellery jewelry ring rings necklace earrings bracelet diamond diamonds",
        "jewelry",
    ),
    (
        "fashion outfit clothes dress dresses shirt shirts",
        "clothing",
    ),
    ("tie ties", "necktie"),
    ("handbag handbags", "purse bag"),
    (
        "fabric fabrics cotton wool leather cloth linen textiles",
        "textile yarn",
    ),
    ("tool tools drill workshop", "tool hammer power_saw"),
    (
        "wood wooden timber plank planks",
        "wood_processed wood_natural",
    ),
    (
        "construction scaffolding",
        "crane_construction hardhat safety_vest",
    ),
    ("stone stones rock rocks rocky boulder boulders", "rocks"),
    (
        "school schools university college lesson lecture",
        "classroom chalkboard",
    ),
    (
        "lab laboratory science chemistry research",
        "lab_coat microscope optical_equipment",
    ),
    ("pill pills pharmacy", "medicine"),
    (
        "running jogging marathon race sprint track",
        "athletics sport track_rail",
    ),
    (
        "gym fitness workout exercise training",
        "workout treadmill dumbbell barbell",
    ),
    (
        "church churches cathedral mosque temple chapel",
        "belltower dome tower building stained_glass",
    ),
    ("neon", "light sign"),
    ("leaf leaves greenery jungle", "foliage vegetation plant"),
    (
        "field fields meadow countryside pasture",
        "grass agriculture farm rice_field",
    ),
    (
        "maize harvest crop crops farming",
        "agriculture corn grain farm",
    ),
    (
        "energy electricity turbine turbines",
        "solar_panel wind_turbine",
    ),
    ("pottery ceramic ceramics clay", "vase bowl tableware"),
    (
        "office offices work workspace workplace coworking desk desks",
        "desk computer laptop cubicle conference office_supplies",
    ),
    (
        "meeting meetings discussion presentation brainstorming",
        "conference people adult",
    ),
    (
        "contract document documents paperwork invoice invoices",
        "document printed_page",
    ),
    (
        "bakery bakeries loaf loaves dough flour",
        "bread baked_goods pastry",
    ),
];

/// Words that belong together, for systems that see nothing in a picture and so
/// have no names for that either.
const PAIRS: &str = "living_room dining_room bathroom bedroom classroom meeting_room waiting_room \
     laundry_room changing_room hot_dog ice_cream solar_panel wind_turbine traffic_light \
     street_light street_food fast_food swimming_pool washing_machine sewing_machine \
     coffee_machine coffee_shop coffee_cup coffee_bean credit_card business_card \
     post_office fire_engine fire_truck police_car police_officer train_station bus_stop \
     bus_station petrol_station gas_station parking_lot car_park shopping_cart \
     shopping_bag shopping_center shopping_centre stained_glass orange_juice maize_field \
     rice_field wheat_field football_pitch football_field tennis_court golf_course \
     power_line palm_tree christmas_tree birthday_cake wedding_dress wedding_ring \
     lab_coat high_heel running_shoe tea_cup wine_glass";

/// British words, and what they are called in American, which is all the Mac
/// knows.
const BRITISH: [(&str, &str); 24] = [
    ("aeroplane", "airplane"),
    ("aluminium", "aluminum"),
    ("aubergine", "eggplant"),
    ("cheque", "check"),
    ("cosy", "cozy"),
    ("courgette", "zucchini"),
    ("grey", "gray"),
    ("jewellery", "jewelry"),
    ("kerb", "curb"),
    ("lorry", "truck"),
    ("lorries", "trucks"),
    ("moustache", "mustache"),
    ("mould", "mold"),
    ("mum", "mother"),
    ("nappy", "diaper"),
    ("petrol", "gasoline"),
    ("plough", "plow"),
    ("pram", "stroller"),
    ("programme", "program"),
    ("pyjamas", "pajamas"),
    ("storey", "story"),
    ("telly", "television"),
    ("tv", "television"),
    ("tyre", "tire"),
];

/// How many other British words are spelled, and what Americans make of that.
const SPELLED: [(&str, &str); 9] = [
    ("our", "or"),
    ("ise", "ize"),
    ("isa", "iza"),
    ("yse", "yze"),
    ("tre", "ter"),
    ("bre", "ber"),
    ("ence", "ense"),
    ("ogue", "og"),
    ("ll", "l"),
];

/// What Americans call something, when they have another word for it.
fn american(word: &str) -> Option<String> {
    BRITISH.iter().find_map(|(own, american)| {
        let end = word.strip_prefix(own)?;
        matches!(end, "" | "s").then(|| format!("{american}{end}"))
    })
}

/// A word, which is in small letters, so that it is the same however it is
/// spelled. That isn't how anybody would write it.
pub(crate) fn alike(word: String) -> String {
    let word = american(&word).unwrap_or(word);
    SPELLED.iter().fold(word, |word, (own, american)| {
        if word.contains(own) {
            word.replace(own, american)
        } else {
            word
        }
    })
}

/// What two plain words mean together, such as `living room`.
pub(crate) fn pair(one: &str, other: &str) -> Option<&'static str> {
    let both = one_of(other).flat_map(|other| [format!("{one}_{other}"), format!("{one}{other}")]);
    let both: Vec<String> = both.collect();
    if THINGS.is_empty() {
        let mut pairs = PAIRS.split(' ');
        return pairs.find(|own| both.iter().any(|both| both == own));
    }
    both.iter().find_map(|own| thing(own))
}

fn means(word: &str) -> Option<&'static str> {
    let has = |words: &str| words.split(' ').any(|own| own == word);
    let own = MEANS.iter().find(|(words, _)| has(words))?;
    Some(own.1)
}

/// The name the Mac has for something, when it can see it.
fn thing(name: &str) -> Option<&'static str> {
    let own = THINGS.iter().find(|own| *own == name)?;
    Some(own)
}

/// The word, and what one of it may be called.
fn one_of(word: &str) -> impl Iterator<Item = &str> {
    let ends = ["", "s", "es"];
    ends.into_iter().filter_map(|end| word.strip_suffix(end))
}

#[cfg(test)]
#[path = "sense_tests.rs"]
mod tests;
