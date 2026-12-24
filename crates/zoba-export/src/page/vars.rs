//
//  Zoba
//  vars.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The values of layers as a style sheet has them, with the names of the
//! variables they follow.

use std::collections::BTreeSet;

use zoba_doc::Part;
use zoba_file::{Bind, Color, Key, Name, Props, Real, Theme, Value};

use super::style::{number, px};
use crate::{
    fonts::font_family,
    vars::{
        css::{Property, Sheet, reference},
        uses::Use,
    },
};

/// A layer the way it is written in the design. One that a script drew isn't
/// written anywhere.
pub(crate) type Said<'p, 'a> = Option<&'p Part<'a>>;

/// The variables of a design, and those that a page needs.
#[derive(Debug)]
pub(crate) struct Vars<'a> {
    pub sheet: Sheet<'a>,
    pub used: BTreeSet<usize>,
}

impl<'a> Vars<'a> {
    pub const fn new(sheet: Sheet<'a>) -> Self {
        Self {
            sheet,
            used: BTreeSet::new(),
        }
    }

    /// The property for a variable that one of a layer's keys follows, when
    /// it comes to something.
    fn property(
        &mut self,
        part: Said<'_, 'a>,
        key: Key,
        name: Option<&Name>,
        own: Option<Use>,
    ) -> Option<&Property> {
        let tokens = &self.sheet.tokens;
        let at = tokens.at(part?.doc_for(key), name?)?;
        tokens.value(at, &Theme::default())?;
        self.used.insert(at);
        self.sheet.property(at, own)
    }

    /// A length of a layer. `is` is what it comes to.
    pub fn length(
        &mut self,
        part: Said<'_, 'a>,
        key: Key,
        bind: Option<&Bind<Real>>,
        own: Use,
        is: f64,
    ) -> String {
        let name = bind.and_then(Bind::variable);
        let property = self.property(part, key, name, Some(own));
        property.map_or_else(|| px(is), |property| reference(property, true))
    }

    /// Any other number of a layer.
    pub fn number(
        &mut self,
        part: Said<'_, 'a>,
        key: Key,
        bind: Option<&Bind<Real>>,
    ) -> Option<String> {
        let name = bind.and_then(Bind::variable);
        let property = self.property(part, key, name, Some(Use::of(key)))?;
        // A length can't be made into a number again.
        (!property.is_length).then(|| reference(property, false))
    }

    /// A colour of a layer, `opacity` of it.
    pub fn color(
        &mut self,
        part: Said<'_, 'a>,
        key: Key,
        bind: Option<&Bind<Color>>,
        is: Color,
        opacity: f32,
    ) -> String {
        match self.followed(part, key, bind) {
            Some(color) => {
                if opacity >= 1.0 {
                    return color;
                }
                let share = number(f64::from(opacity.max(0.0)) * 100.0);
                format!("color-mix(in srgb, {color} {share}%, transparent)")
            }
            None => faded(is, opacity).to_string(),
        }
    }

    /// The variable that a colour follows, if there is one.
    pub fn followed(
        &mut self,
        part: Said<'_, 'a>,
        key: Key,
        bind: Option<&Bind<Color>>,
    ) -> Option<String> {
        let name = bind.and_then(Bind::variable);
        let property = self.property(part, key, name, None)?;
        Some(reference(property, false))
    }

    /// The font of some words. `value` is what was written for it.
    pub fn font(&mut self, part: Said<'_, 'a>, value: Option<&Value>, is: &str) -> String {
        let name = match value {
            Some(Value::Name(font)) => font.variable(),
            _ => None,
        };
        let property = self.property(part, Key::Font, name, Some(Use::Font));
        property.map_or_else(|| font_family(is), |property| reference(property, false))
    }
}

/// A colour that lets more through.
pub(crate) fn faded(color: Color, opacity: f32) -> Color {
    if opacity >= 1.0 {
        return color;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped first"
    )]
    let alpha = (f32::from(color.a) * opacity.clamp(0.0, 1.0)).round() as u8;
    color.with_alpha(alpha)
}

/// The number that a layer has for a key.
pub(crate) fn number_in(props: Option<&Props>, key: Key) -> Option<&Bind<Real>> {
    match props?.get(key) {
        Some(Value::Number(number)) => Some(number),
        _ => None,
    }
}
