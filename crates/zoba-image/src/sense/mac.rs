//
//  Zoba
//  mac.rs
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

use super::{Class, SPELLED, Sign, american, means, one_of, thing};
use crate::look::THINGS;

/// How close words have to be to mean nearly the same.
pub(super) const NEAR: f32 = 0.58;

/// How much further away than the closest one the others may be.
const SPREAD: f32 = 0.08;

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
