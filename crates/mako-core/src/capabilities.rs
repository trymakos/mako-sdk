//! Backdrop capability policy shared by shell hosts and the future compositor.
//!
//! This module performs no OS probing. A host reports what it supports through
//! [`Capabilities`]; [`Capabilities::select_backdrop`] applies the quality-aware fallback order
//! `DwmSharedVisual` -> `DxgiFallback` -> `WallpaperBlur`.

use crate::QualityTier;

/// Backdrop implementation tier advertised by a shell host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackdropTier {
    /// GPU capture/composition through a DWM shared visual (the preferred Windows path).
    DwmSharedVisual,
    /// GPU capture/composition through the DXGI desktop-duplication fallback.
    DxgiFallback,
    /// CPU/wallpaper-based backdrop for `Lite` or when capture is unavailable.
    WallpaperBlur,
}

impl BackdropTier {
    /// Stable diagnostic name for logs and telemetry.
    pub const fn label(self) -> &'static str {
        match self {
            Self::DwmSharedVisual => "DwmSharedVisual",
            Self::DxgiFallback => "DxgiFallback",
            Self::WallpaperBlur => "WallpaperBlur",
        }
    }
}

/// Backdrop tiers available on a host.
///
/// A host must fill this from real probes; absence of a probe is represented by all fields being
/// `false`, not by assuming a tier works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub dwm_shared_visual: bool,
    pub dxgi_fallback: bool,
    pub wallpaper_blur: bool,
}

impl Capabilities {
    /// No backdrop tier is available.
    pub const NONE: Self = Self {
        dwm_shared_visual: false,
        dxgi_fallback: false,
        wallpaper_blur: false,
    };

    /// Constructs a capability set from explicit probe results.
    pub const fn new(dwm_shared_visual: bool, dxgi_fallback: bool, wallpaper_blur: bool) -> Self {
        Self {
            dwm_shared_visual,
            dxgi_fallback,
            wallpaper_blur,
        }
    }

    /// Whether `tier` is advertised as available.
    pub const fn supports(self, tier: BackdropTier) -> bool {
        match tier {
            BackdropTier::DwmSharedVisual => self.dwm_shared_visual,
            BackdropTier::DxgiFallback => self.dxgi_fallback,
            BackdropTier::WallpaperBlur => self.wallpaper_blur,
        }
    }

    /// Picks the backdrop tier for `quality`, or `None` when no advertised tier is usable.
    ///
    /// `High` and `Balanced` prefer DWM shared visual, then DXGI fallback, then wallpaper blur.
    /// `Lite` never requests GPU capture: it uses wallpaper blur only when advertised.
    pub const fn select_backdrop(self, quality: QualityTier) -> Option<BackdropTier> {
        match quality {
            QualityTier::Lite => {
                if self.wallpaper_blur {
                    Some(BackdropTier::WallpaperBlur)
                } else {
                    None
                }
            }
            QualityTier::High | QualityTier::Balanced => {
                if self.dwm_shared_visual {
                    Some(BackdropTier::DwmSharedVisual)
                } else if self.dxgi_fallback {
                    Some(BackdropTier::DxgiFallback)
                } else if self.wallpaper_blur {
                    Some(BackdropTier::WallpaperBlur)
                } else {
                    None
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_prefers_dwm_then_dxgi_then_wallpaper() {
        let all = Capabilities::new(true, true, true);
        assert_eq!(
            all.select_backdrop(QualityTier::High),
            Some(BackdropTier::DwmSharedVisual)
        );
        assert_eq!(
            all.select_backdrop(QualityTier::Balanced),
            Some(BackdropTier::DwmSharedVisual)
        );

        let dxgi = Capabilities::new(false, true, true);
        assert_eq!(
            dxgi.select_backdrop(QualityTier::High),
            Some(BackdropTier::DxgiFallback)
        );

        let wallpaper = Capabilities::new(false, false, true);
        assert_eq!(
            wallpaper.select_backdrop(QualityTier::High),
            Some(BackdropTier::WallpaperBlur)
        );
    }

    #[test]
    fn lite_never_uses_gpu_capture() {
        let all = Capabilities::new(true, true, true);
        assert_eq!(
            all.select_backdrop(QualityTier::Lite),
            Some(BackdropTier::WallpaperBlur)
        );

        let no_wallpaper = Capabilities::new(true, true, false);
        assert_eq!(no_wallpaper.select_backdrop(QualityTier::Lite), None);
    }

    #[test]
    fn no_advertised_tier_returns_none() {
        assert_eq!(Capabilities::NONE.select_backdrop(QualityTier::High), None);
        assert_eq!(
            Capabilities::NONE.select_backdrop(QualityTier::Balanced),
            None
        );
        assert_eq!(Capabilities::NONE.select_backdrop(QualityTier::Lite), None);
    }

    #[test]
    fn supports_and_labels_match_the_probe_bits() {
        let caps = Capabilities::new(true, false, true);

        assert!(caps.supports(BackdropTier::DwmSharedVisual));
        assert!(!caps.supports(BackdropTier::DxgiFallback));
        assert!(caps.supports(BackdropTier::WallpaperBlur));
        assert_eq!(BackdropTier::DwmSharedVisual.label(), "DwmSharedVisual");
        assert_eq!(BackdropTier::DxgiFallback.label(), "DxgiFallback");
        assert_eq!(BackdropTier::WallpaperBlur.label(), "WallpaperBlur");
    }
}
