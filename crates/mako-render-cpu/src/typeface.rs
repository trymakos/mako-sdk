//! Embedded `MakoiPanema` typeface loader with `mkcm <-> cmap` fast subset (~489 glyphs).
//!
//! Swapping the custom `mkcm` SFNT table into `cmap` before parsing with `load_substitutions: false`
//! reduces parsed font RAM by >10x compared to full system fonts (`segoeui.ttf` ~20 MB -> <1 MB).

use std::cell::OnceCell;

use fontdue::{Font, FontSettings};
use mako_ui::FontWeight;

static REGULAR_TTF: &[u8] = include_bytes!("../assets/ipanema/MakoiPanema-Regular.ttf");
static SEMIBOLD_TTF: &[u8] = include_bytes!("../assets/ipanema/MakoiPanema-SemiBold.ttf");

fn font_settings() -> FontSettings {
    FontSettings {
        collection_index: 0,
        scale: 40.0,
        load_substitutions: false,
    }
}

/// Returns a copy of `font` with its `mkcm` (usual Latin/math glyphs) table swapped into `cmap`.
fn usual_letters(font: &[u8]) -> Option<Vec<u8>> {
    let mut few = font.to_vec();
    let tables = usize::from(u16::from_be_bytes([*font.get(4)?, *font.get(5)?]));
    let dir_end = 12 + 16 * tables;
    let dir = few.get_mut(12..dir_end)?;
    let (mut cmap_off, mut mkcm_off) = (None, None);
    for i in 0..tables {
        let off = i * 16;
        match &dir[off..off + 4] {
            b"cmap" => cmap_off = Some(off),
            b"mkcm" => mkcm_off = Some(off),
            _ => {}
        }
    }
    let (c_off, m_off) = (cmap_off?, mkcm_off?);
    dir[c_off..c_off + 4].copy_from_slice(b"mkcm");
    dir[m_off..m_off + 4].copy_from_slice(b"cmap");
    Some(few)
}

fn parse_face(raw: &[u8], whole: bool) -> Option<Font> {
    if !whole
        && let Some(subset) = usual_letters(raw)
        && let Ok(font) = Font::from_bytes(subset, font_settings())
    {
        return Some(font);
    }
    Font::from_bytes(raw, font_settings()).ok()
}

/// Lazily parsed embedded `MakoiPanema` Regular & Semibold faces with on-demand whole-font fallback.
#[derive(Default)]
pub(crate) struct IpanemaFaces {
    regular: OnceCell<Option<Font>>,
    semibold: OnceCell<Option<Font>>,
    regular_whole: OnceCell<Option<Font>>,
    semibold_whole: OnceCell<Option<Font>>,
}

impl IpanemaFaces {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Drops secondary/whole faces at idle while keeping the tiny 489-glyph Regular subset warm
    /// so waking up to type a digit allocates zero megabytes of font outline data.
    pub(crate) fn trim_idle(&mut self) {
        self.semibold = OnceCell::new();
        self.regular_whole = OnceCell::new();
        self.semibold_whole = OnceCell::new();
    }

    pub(crate) fn regular_subset_glyph_count(&self) -> usize {
        self.get_subset(FontWeight::Regular)
            .map_or(0, |f| f.chars().len())
    }

    pub(crate) fn face_for(&self, weight: FontWeight, ch: char) -> Option<&Font> {
        let subset = self.get_subset(weight)?;
        if subset.lookup_glyph_index(ch) != 0 {
            return Some(subset);
        }
        // Only parse the full `cmap` table if an unusual character outside `mkcm` is requested.
        let whole = self.get_whole(weight)?;
        if whole.lookup_glyph_index(ch) != 0 {
            return Some(whole);
        }
        Some(subset)
    }

    pub(crate) fn has_glyph(&self, weight: FontWeight, ch: char) -> bool {
        if let Some(sub) = self.get_subset(weight)
            && sub.lookup_glyph_index(ch) != 0
        {
            return true;
        }
        self.get_whole(weight)
            .is_some_and(|w| w.lookup_glyph_index(ch) != 0)
    }

    fn get_subset(&self, weight: FontWeight) -> Option<&Font> {
        match weight {
            FontWeight::Regular => self
                .regular
                .get_or_init(|| parse_face(REGULAR_TTF, false))
                .as_ref(),
            FontWeight::Semibold => self
                .semibold
                .get_or_init(|| parse_face(SEMIBOLD_TTF, false))
                .as_ref(),
        }
    }

    fn get_whole(&self, weight: FontWeight) -> Option<&Font> {
        match weight {
            FontWeight::Regular => self
                .regular_whole
                .get_or_init(|| parse_face(REGULAR_TTF, true))
                .as_ref(),
            FontWeight::Semibold => self
                .semibold_whole
                .get_or_init(|| parse_face(SEMIBOLD_TTF, true))
                .as_ref(),
        }
    }
}
