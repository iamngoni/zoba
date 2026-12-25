//
//  Zoba
//  others.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is known about words where the system says nothing about them. It goes by
//! how they are written, and by the words that are in Zoba's own lists.

use super::super::{Class, SPELLED, Sign, american, means};

/// Countries and cities, which say most about what is meant.
const PLACES: &str = "abidjan abuja accra addis adelaide afghanistan africa albania algeria algiers amman \
     amsterdam angola ankara antananarivo antwerp argentina armenia asia asmara asuncion \
     athens atlanta auckland austin australia austria azerbaijan baghdad bahrain baku \
     bali baltimore bamako bangalore bangkok bangladesh barbados barcelona beijing beirut \
     belarus belfast belgium belgrade belize belmopan bengaluru benin berlin bern bhutan \
     birmingham blantyre bogota bolivia bologna bordeaux boston botswana brasilia \
     bratislava brazil brazzaville brisbane bristol brooklyn brunei brussels bucharest \
     budapest bujumbura bulawayo bulgaria burundi cairo calgary cambodia cambridge \
     cameroon canada canberra caracas cardiff casablanca chennai chicago chile china \
     chitungwiza cologne colombia colombo comoros conakry congo copenhagen croatia cuba \
     cyprus czechia dakar dallas damascus delhi denmark denver detroit dhaka djibouti \
     dodoma doha dominica dortmund dubai dublin durban ecuador edinburgh egypt england \
     entebbe eritrea estonia eswatini ethiopia europe fiji finland florence france \
     frankfurt freetown gabon gaborone gambia geneva genoa germany ghana glasgow \
     gothenburg greece greenland grenada guangzhou guatemala guinea guyana gweru haiti \
     hamburg hanoi harare havana helsinki honduras honolulu houston hungary hyderabad \
     iceland india indonesia iran iraq ireland israel istanbul italy jaipur jakarta \
     jamaica japan jerusalem johannesburg jordan juba kabul kampala karachi kariba \
     kazakhstan kenya khartoum kigali kingston kinshasa kolkata kosovo krakow kuwait kyiv \
     kyoto kyrgyzstan lagos lahore laos latvia lebanon leeds lesotho liberia libreville \
     libya lilongwe lima lisbon lithuania liverpool livingstone ljubljana lome london \
     luanda lucerne lusaka luxembourg lyon maasai madagascar madrid malabo malawi \
     malaysia maldives mali malta manchester manhattan manila maputo marrakech marrakesh \
     marseille maseru masvingo mauritania mauritius mbabane melbourne mexico miami milan \
     minsk mogadishu moldova mombasa monaco mongolia monrovia montenegro montevideo \
     montreal morocco moscow mozambique mumbai munich mutare myanmar nairobi namibia \
     naples nassau ndola nepal netherlands niamey nicaragua niger nigeria norway oman \
     osaka oslo ottawa ouagadougou oxford pakistan palestine panama paraguay paris peru \
     philadelphia philippines poland porto portugal prague pretoria qatar quito rabat \
     reykjavik riga riyadh romania rome rotterdam russia rwanda salzburg samoa santiago \
     santorini sarajevo scotland seattle senegal seoul serbia serengeti seville \
     seychelles shanghai shenzhen singapore slovakia slovenia sofia somalia soweto spain \
     stockholm stuttgart sudan suriname sweden switzerland sydney syria taiwan tajikistan \
     tallinn tanzania tashkent tbilisi tehran thailand togo tokyo tonga toronto tripoli \
     tunis tunisia turin turkmenistan tuvalu uganda ukraine ulaanbaatar uruguay \
     uzbekistan valencia valletta vancouver vanuatu venezuela venice vienna vietnam \
     vilnius wales warsaw wellington windhoek yemen yerevan zagreb zambia zanzibar \
     zimbabwe zurich";

/// Words for what something is like. They matter less than the thing.
const LIKE: &str = "abstract aerial african american ancient angry antique asian asleep authentic awake \
     bare beautiful beige big black blank blue bold bright broken brown busy calm casual \
     cheap classic clean clear cloudy cold colorful colourful comfortable contemporary \
     cool cosy cozy cracked creative crisp crispy crowded cute damp dark deep delicious \
     different digital dirty dramatic dry dusty dynamic early easy elegant empty english \
     european exotic expensive fast fat festive fine flat fluffy foggy formal free fresh \
     friendly frozen full fuzzy gentle giant glossy golden good gray great green grey \
     handmade happy hard healthy heavy hidden high historic hot huge icy indian indoor \
     industrial informal inner innocent italian japanese juicy large late lazy little \
     local lonely long loud lovely low lush luxurious massive matte mature medical medium \
     messy metallic minimal minimalist misty mixed modern moody muddy multicolored narrow \
     natural neat new nice noisy old open ordinary organic ornate outdoor pale pastel \
     peaceful perfect pink plain playful poor powerful pretty private professional proud \
     public pure purple quiet rare raw real red relaxed remote rich ripe romantic rough \
     round rural rustic sad safe sandy scenic serene shallow sharp shiny short shy silent \
     simple single sleepy slow small smart smoky smooth snowy social soft solid sour \
     spicy steep sticky still strong stylish sunny sweet tall tasty thick thin tiny tired \
     traditional transparent tropical ugly unique urban vast vegan vegetarian vibrant \
     vintage violet warm weathered weird wet white wide wild windy wise wooden woolen \
     woollen yellow young";

/// Things that sound like something somebody does.
const DONE: &str = "bedding beginning being blessing boxing branding building camping ceiling clothing \
     coating covering crossing cycling dining drawing dressing dwelling earring \
     engineering evening farming fencing fishing flooring frosting gardening gathering \
     greeting hiking icing jogging landing lettering lighting lightning marketing meeting \
     morning offering opening packaging painting parking plumbing pudding railing roofing \
     rowing sailing seating setting shopping skiing spring stocking string surfing \
     swimming training wedding wiring wrestling writing";

/// Whether a word is in a list, or one of what is in it.
fn is_among(list: &str, word: &str) -> bool {
    let has = |word: &str| list.split(' ').any(|own| own == word);
    has(word) || word.strip_suffix('s').is_some_and(has)
}

/// What is known about words.
pub(crate) struct Sense;

impl Sense {
    pub(crate) const fn new() -> Self {
        Self
    }

    /// A word in small letters, and as Americans write it. There is none for
    /// what looks like a name.
    #[expect(clippy::unused_self, reason = "it knows more elsewhere")]
    pub(crate) fn plain(&self, word: &str) -> Option<String> {
        let word = word.trim_end_matches("'s");
        let lower = word.to_lowercase();
        if means(&lower).is_some() {
            return Some(lower);
        }
        if let Some(own) = american(&lower) {
            return Some(own);
        }
        if word.chars().next().is_some_and(char::is_uppercase) {
            return None;
        }
        let spelled = SPELLED.iter().filter(|(own, _)| lower.contains(own));
        let mut spelled = spelled.map(|(own, american)| lower.replacen(own, american, 1));
        Some(spelled.find(|own| means(own).is_some()).unwrap_or(lower))
    }

    /// What each of these words, which are parts of a text, is in it.
    pub(crate) fn classes(&self, text: &str, words: &[&str]) -> Vec<Class> {
        let class = |word: &&str| {
            let start = word.as_ptr().addr() - text.as_ptr().addr();
            let is_first = text.get(..start).is_some_and(|own| own.trim().is_empty());
            let lower = word.trim_end_matches("'s").to_lowercase();
            if is_among(PLACES, &lower) || (self.plain(word).is_none() && !is_first) {
                Class::Name
            } else if is_among(LIKE, &lower) {
                Class::Other
            } else if lower.len() > 5 && lower.ends_with("ing") && !is_among(DONE, &lower) {
                Class::Verb
            } else if word.chars().all(char::is_alphabetic) {
                Class::Noun
            } else {
                Class::Other
            }
        };
        words.iter().map(class).collect()
    }

    /// What would be seen in a picture of a plain word: nothing, as nobody
    /// looks.
    #[expect(clippy::unused_self, reason = "it knows more elsewhere")]
    pub(crate) const fn signs(&self, _: &str) -> Vec<Sign> {
        Vec::new()
    }
}

#[cfg(test)]
#[path = "others_tests.rs"]
mod tests;
