//
//  Zoba
//  sense.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What the Mac knows about words: which of them are names, which say what
//! somebody does, and what it would see in a picture of them.

use std::{ptr, sync::LazyLock};

use objc2::{AllocAnyThread as _, rc::Retained};
use objc2_foundation::{NSArray, NSRange, NSString};
use objc2_natural_language::{
    NLEmbedding, NLLanguageEnglish, NLTagNoun, NLTagOrganizationName, NLTagPersonalName,
    NLTagPlaceName, NLTagSchemeLexicalClass, NLTagSchemeNameType, NLTagVerb, NLTagger, NLTokenUnit,
};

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

/// How close words have to be to mean nearly the same.
const NEAR: f32 = 0.58;

/// How much further away than the closest one the others may be.
const SPREAD: f32 = 0.08;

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

/// Something the Mac can see, and where it is among all words.
struct Thing {
    name: &'static str,
    place: Option<Vec<f32>>,
}

static PLACES: LazyLock<Vec<Thing>> = LazyLock::new(|| {
    let sense = Sense::new();
    let things = THINGS.iter().map(|name| Thing {
        name,
        place: sense.place(name),
    });
    things.collect()
});

/// What the Mac knows about words.
pub(crate) struct Sense {
    words: Option<Retained<NLEmbedding>>,
}

impl Sense {
    pub(crate) fn new() -> Self {
        // SAFETY: the name of a language is always there, and this only reads
        // what comes with the Mac.
        let words =
            unsafe { NLLanguageEnglish.and_then(|own| NLEmbedding::wordEmbeddingForLanguage(own)) };
        Self { words }
    }

    /// Where a word, or something with a name of a few words, is among all
    /// words. What lies in the same direction means nearly the same.
    fn place(&self, name: &str) -> Option<Vec<f32>> {
        let words = self.words.as_ref()?;
        // SAFETY: this only reads a number.
        let count = unsafe { words.dimension() };
        let mut sum = vec![0.0_f32; count];
        for part in name.split('_') {
            let mut own = vec![0.0_f32; count];
            let start = ptr::NonNull::from(own.as_mut_slice()).cast();
            // SAFETY: there is room for as many numbers as it writes.
            if unsafe { words.getVector_forString(start, &NSString::from_str(part)) } {
                sum.iter_mut().zip(own).for_each(|(sum, own)| *sum += own);
            }
        }
        let length = sum.iter().map(|own| own * own).sum::<f32>().sqrt();
        (length > 0.0).then(|| sum.into_iter().map(|own| own / length).collect())
    }

    /// A word as the Mac knows it: in small letters, and as Americans write
    /// it. There is none for names and for what is hardly ever said.
    pub(crate) fn plain(&self, word: &str) -> Option<String> {
        let is_known = |word: &str| {
            let is_there = |words: &Retained<NLEmbedding>| {
                // SAFETY: this only looks something up.
                unsafe { words.containsString(&NSString::from_str(word)) }
            };
            means(word).is_some() || self.words.as_ref().is_none_or(is_there)
        };
        let word = word.trim_end_matches("'s").to_lowercase();
        if is_known(&word) {
            return Some(word);
        }
        if let Some(own) = american(&word) {
            return Some(own);
        }
        let spelled = SPELLED.iter().filter(|(own, _)| word.contains(own));
        let mut spelled = spelled.map(|(own, american)| word.replacen(own, american, 1));
        spelled.find(|own| is_known(own))
    }

    /// What each of these words, which are parts of a text, is in it.
    pub(crate) fn classes(&self, text: &str, words: &[&str]) -> Vec<Class> {
        // SAFETY: these are names that are always there.
        let names = unsafe {
            (
                NLTagSchemeNameType,
                NLTagSchemeLexicalClass,
                NLLanguageEnglish,
            )
        };
        let (Some(names), Some(classes), Some(english)) = names else {
            return vec![Class::Other; words.len()];
        };
        let schemes = NSArray::from_slice(&[names, classes]);
        let whole = NSString::from_str(text);
        // SAFETY: it only reads the text, and the range is all of it.
        let tagger = unsafe {
            let tagger = NLTagger::initWithTagSchemes(NLTagger::alloc(), &schemes);
            tagger.setString(Some(&whole));
            tagger.setLanguage_range(english, NSRange::new(0, whole.length()));
            tagger
        };
        let class = |word: &&str| {
            let start = word.as_ptr().addr() - text.as_ptr().addr();
            let start = text.get(..start).unwrap_or_default().encode_utf16().count();
            // SAFETY: the word starts somewhere in the text, and nothing is
            // written when there is no place for the range.
            let tag = |scheme| unsafe {
                let word = NLTokenUnit::Word;
                tagger.tagAtIndex_unit_scheme_tokenRange(start, word, scheme, ptr::null_mut())
            };
            let is = |tag: &Option<Retained<NSString>>, name: Option<&NSString>| {
                tag.as_deref().is_some_and(|tag| Some(tag) == name)
            };
            let is_known = self.plain(word).is_some();
            let mut letters = word.trim_end_matches("'s").chars();
            let is_rare = !is_known && word.len() > 2 && letters.all(char::is_alphabetic);
            let (name, class) = (tag(names), tag(classes));
            // SAFETY: these are names that are always there.
            unsafe {
                // Any word at the start of a sentence may look like somebody.
                let is_somebody = is(&name, NLTagPersonalName) && !is_known;
                if is_rare
                    || is_somebody
                    || is(&name, NLTagPlaceName)
                    || is(&name, NLTagOrganizationName)
                {
                    Class::Name
                } else if is(&class, NLTagNoun) {
                    Class::Noun
                } else if is(&class, NLTagVerb) {
                    Class::Verb
                } else {
                    Class::Other
                }
            }
        };
        words.iter().map(class).collect()
    }

    /// What a Mac would see in a picture of a plain word. There is nothing when
    /// it wouldn't know it.
    pub(crate) fn signs(&self, word: &str) -> Vec<Sign> {
        if let Some(things) = means(word) {
            let things = things.split(' ').filter_map(thing);
            return things.map(|own| (own, 1.0)).collect();
        }
        if let Some(own) = one_of(word).find_map(thing) {
            return vec![(own, 1.0)];
        }
        let Some(place) = self.place(word) else {
            return Vec::new();
        };
        let near = |own: &Thing| {
            let parts = own.place.as_ref()?.iter().zip(&place);
            Some((own.name, parts.map(|(one, other)| one * other).sum()))
        };
        let mut near: Vec<Sign> = PLACES.iter().filter_map(near).collect();
        let best = near.iter().map(|(_, own)| *own).fold(0.0, f32::max);
        near.retain(|(_, own)| *own >= NEAR.max(best - SPREAD));
        near
    }
}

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
    both.collect::<Vec<_>>().iter().find_map(|own| thing(own))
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
