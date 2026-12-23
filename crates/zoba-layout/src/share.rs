//
//  Zoba
//  share.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Shares room out between layers.

use zoba_file::Justify;

/// The least and most something can be.
pub(crate) type Limits = (f64, f64);

/// A size kept to its limits. The least wins when they disagree.
pub(crate) fn within(size: f64, (least, most): Limits) -> f64 {
    size.min(most).max(least).max(0.0)
}

/// Shares `room` out equally between layers that each have limits. What one
/// can't take, or takes more of, changes what the others get.
pub(crate) fn share(room: f64, limits: &[Limits]) -> Vec<f64> {
    let mut sizes: Vec<Option<f64>> = vec![None; limits.len()];
    loop {
        let open = sizes.iter().filter(|size| size.is_none()).count();
        if open == 0 {
            break;
        }
        let taken: f64 = sizes.iter().flatten().sum();
        #[expect(clippy::cast_precision_loss, reason = "nobody has that many layers")]
        let each = ((room - taken) / open as f64).max(0.0);
        // How much more the limits ask for than an equal share gives.
        let over: f64 = sizes
            .iter()
            .zip(limits)
            .filter(|(size, _)| size.is_none())
            .map(|(_, limits)| within(each, *limits) - each)
            .sum();
        let mut settled = false;
        for (size, limits) in sizes.iter_mut().zip(limits) {
            let given = within(each, *limits);
            let odd = if over > 0.0 {
                given > each
            } else {
                given < each
            };
            if size.is_none() && odd {
                *size = Some(given);
                settled = true;
            }
        }
        if !settled {
            for (size, limits) in sizes.iter_mut().zip(limits) {
                size.get_or_insert_with(|| within(each, *limits));
            }
        }
    }
    sizes.into_iter().flatten().collect()
}

/// Where a line of layers starts and how much space goes between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spread {
    pub start: f64,
    pub between: f64,
}

/// Puts `count` layers that take up `used` in a line of `room`.
///
/// Without a gap of their own, layers that are spread out also share what they
/// are short of, so they overlap evenly rather than run off the end.
pub(crate) fn spread(
    justify: Justify,
    room: f64,
    used: f64,
    count: usize,
    gap: Option<f64>,
) -> Spread {
    #[expect(clippy::cast_precision_loss, reason = "nobody has that many layers")]
    let count = count as f64;
    let least = gap.unwrap_or(0.0);
    let left = room - used - least * (count - 1.0).max(0.0);
    let extra = if gap.is_some() { left.max(0.0) } else { left };
    let (start, between) = match justify {
        Justify::Start => (0.0, least),
        Justify::Center => (left / 2.0, least),
        Justify::End => (left, least),
        Justify::Between if count < 2.0 => (0.0, least),
        Justify::Between => (0.0, least + extra / (count - 1.0)),
        Justify::Around => (extra / count.max(1.0) / 2.0, least + extra / count.max(1.0)),
        Justify::Evenly => (extra / (count + 1.0), least + extra / (count + 1.0)),
    };
    Spread { start, between }
}

#[cfg(test)]
#[path = "share_tests.rs"]
mod tests;
