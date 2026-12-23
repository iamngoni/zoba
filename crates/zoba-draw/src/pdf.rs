//
//  Zoba
//  pdf.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Writes PDFs. Shapes stay shapes, and words can be selected and searched.

use skia_safe::pdf;
use zoba_doc::{Node, Rect};
use zoba_file::Color;

use crate::{
    export::{CantExport, Shot},
    look::Look,
    num::{px, sk_color},
    scene::Artist,
};

/// The longest side a page can have, by the PDF standard.
const LONGEST: f64 = 14_400.0;

/// How well photos are kept.
const QUALITY: i32 = 92;

/// A page of a PDF.
#[derive(Clone, Copy, Debug)]
pub struct Page<'a> {
    /// What is on it.
    pub nodes: &'a [&'a Node],
    /// The part of the design it shows.
    pub area: Rect,
    /// What is behind the layers. Paper is white without one.
    pub background: Option<Color>,
}

impl Artist {
    /// Writes layers as a PDF. A unit is a point, except on pages too long for
    /// that.
    ///
    /// # Errors
    ///
    /// When there are no pages, or one of them has no size.
    pub fn pdf(
        &mut self,
        title: &str,
        pages: &[Page<'_>],
        look: &Look<'_>,
    ) -> Result<Vec<u8>, CantExport> {
        let has_size = |page: &Page<'_>| page.area.w > 0.0 && page.area.h > 0.0;
        if pages.is_empty() || !pages.iter().all(has_size) {
            return Err(CantExport::Empty);
        }
        let look = Look {
            snap: false,
            ..*look
        };
        let about = pdf::Metadata {
            title: title.to_owned(),
            creator: "Zoba".to_owned(),
            producer: "Zoba".to_owned(),
            // At any other resolution Skia scales the page inside, and Apple's
            // reader then puts soft masks in the wrong place.
            raster_dpi: Some(72.0),
            encoding_quality: Some(QUALITY),
            ..pdf::Metadata::default()
        };
        let mut bytes = Vec::new();
        let mut document = pdf::new_document(&mut bytes, Some(&about));
        for page in pages {
            let area = page.area;
            let scale = (LONGEST / area.w.max(area.h)).min(1.0);
            let size = (px(area.w * scale), px(area.h * scale));
            let mut paper = document.begin_page(size, None);
            let canvas = paper.canvas();
            if let Some(color) = page.background {
                canvas.clear(sk_color(color));
            }
            canvas.scale((px(scale), px(scale)));
            canvas.translate((px(-area.x), px(-area.y)));
            let shot = Shot {
                area,
                scale: 1.0,
                background: page.background.or(Some(Color::WHITE)),
            };
            self.write(canvas, page.nodes, &shot, &look)?;
            document = paper.end_page();
        }
        document.close();
        Ok(bytes)
    }
}

#[cfg(test)]
#[path = "pdf_tests.rs"]
mod tests;
