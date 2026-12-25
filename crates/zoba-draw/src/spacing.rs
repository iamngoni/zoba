//
//  Zoba
//  spacing.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The space that Apple's own fonts put between letters.
//!
//! San Francisco and New York keep a table of how much space letters of each
//! size need. macOS, iOS and browsers go by it, and so does Zoba: otherwise a
//! design in the Mac's font would be up to three hundredths wider than the app
//! it becomes.

use skia_safe::Typeface;

/// The size that the shaper inside Skia takes all letters for, because nobody
/// can tell it theirs. It has given them the space for this one already.
const TAKEN: f32 = 12.0;

/// The space between letters for some sizes, the smallest first. Empty for
/// fonts that have no table of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Spacing(Vec<(f32, f32)>);

/// Reads numbers from a table of a font.
struct Table<'a>(&'a [u8]);

impl Table<'_> {
    fn short(&self, at: usize) -> Option<u16> {
        let own = self.0.get(at..at + 2)?;
        Some(u16::from_be_bytes([own[0], own[1]]))
    }

    fn signed(&self, at: usize) -> Option<i16> {
        self.short(at).map(u16::cast_signed)
    }

    /// A number with 16 bits behind the point.
    fn fixed(&self, at: usize) -> Option<f32> {
        let whole = f32::from(self.signed(at)?);
        Some(whole + f32::from(self.short(at + 2)?) / 65_536.0)
    }

    fn place(&self, at: usize) -> Option<usize> {
        let own = self.0.get(at..at + 4)?;
        let own = u32::from_be_bytes([own[0], own[1], own[2], own[3]]);
        usize::try_from(own).ok()
    }
}

impl Spacing {
    /// What a font says about it.
    pub fn of(typeface: &Typeface) -> Self {
        let table = typeface.copy_table_data(u32::from_be_bytes(*b"trak"));
        let units = typeface.units_per_em().filter(|own| *own > 0);
        #[expect(clippy::cast_precision_loss, reason = "a few thousand at most")]
        let read = |table: skia_safe::Data| Self::read(table.as_bytes(), units? as f32);
        table.and_then(read).unwrap_or_default()
    }

    /// The table has a list of sizes, and for each way to set text a list of
    /// spaces as long. The normal one is called 0.
    fn read(table: &[u8], units: f32) -> Option<Self> {
        let table = Table(table);
        let across = usize::from(table.short(6)?);
        if across == 0 {
            return None;
        }
        let (ways, count) = (table.short(across)?, usize::from(table.short(across + 2)?));
        let sizes = table.place(across + 4)?;
        let mut ways = (0..usize::from(ways)).map(|way| across + 8 + way * 8);
        let normal = ways.find(|way| table.fixed(*way) == Some(0.0))?;
        let spaces = usize::from(table.short(normal + 6)?);
        let one = |at: usize| {
            let size = table.fixed(sizes + at * 4)?;
            let space = table.signed(spaces + at * 2)?;
            Some((size, f32::from(space) / units))
        };
        let all: Vec<(f32, f32)> = (0..count).map(one).collect::<Option<_>>()?;
        all.is_sorted_by(|a, b| a.0 < b.0).then_some(Self(all))
    }

    /// How much space letters this large need that they don't have yet. Below
    /// nothing brings them closer together.
    pub fn at(&self, size: f32) -> f32 {
        (self.share(size) - self.share(TAKEN)) * size
    }

    /// The space for a size, as a share of that.
    fn share(&self, size: f32) -> f32 {
        let after = self.0.partition_point(|(own, _)| *own < size);
        let before = after.checked_sub(1).and_then(|at| self.0.get(at));
        match (before, self.0.get(after)) {
            (Some((low, a)), Some((high, b))) => a + (b - a) * (size - low) / (high - low),
            (Some((_, own)), None) | (None, Some((_, own))) => *own,
            (None, None) => 0.0,
        }
    }
}

#[cfg(test)]
#[path = "spacing_tests.rs"]
mod tests;
