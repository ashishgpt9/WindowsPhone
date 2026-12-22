//! Subtle depth for the Start canvas. Tiles lean away toward the top and bottom
//! edges as the page scrolls, and their glyphs float slightly above the tile.
//! Only shared native transforms change; packing and hit rectangles do not.
use crate::session::Session;
use ferroui_base::media::{Rotate3DTransform, TranslateTransform};
use ferroui_base::{Ref, Vector, WeakRef};
use ferroui_controls::ScrollViewer;
use phone_domain::Id;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// Largest lean, in degrees, for a tile at the very edge of the viewport.
const MAX_LEAN: f64 = 11.0;
/// Glyph travel relative to its tile, in logical pixels.
const GLYPH_TRAVEL: f64 = 5.0;
const CAMERA_DISTANCE: f64 = 700.0;

struct Layer {
    lean: Ref<Rotate3DTransform>,
    glyph: Ref<TranslateTransform>,
    center: f64,
}

#[derive(Default)]
pub(crate) struct Depth {
    layers: RefCell<HashMap<Id, Layer>>,
    offset: Cell<f64>,
    viewport: Cell<f64>,
    enabled: Cell<bool>,
    scroll: RefCell<Option<WeakRef<ScrollViewer>>>,
}

impl Depth {
    /// Retained per tile identity, so a reorder never restarts the effect.
    pub(super) fn attach(
        &self,
        id: Id,
        center: f64,
    ) -> (Ref<Rotate3DTransform>, Ref<TranslateTransform>) {
        let mut layers = self.layers.borrow_mut();
        let layer = layers.entry(id).or_insert_with(|| {
            let lean = Rotate3DTransform::new();
            lean.set_depth(CAMERA_DISTANCE);
            Layer {
                lean,
                glyph: TranslateTransform::new(),
                center,
            }
        });
        layer.center = center;
        (layer.lean.clone(), layer.glyph.clone())
    }

    pub(super) fn glyph(&self, id: Id) -> Option<Ref<TranslateTransform>> {
        self.layers
            .borrow()
            .get(&id)
            .map(|layer| layer.glyph.clone())
    }

    pub(super) fn retain(&self, keep: impl Fn(Id) -> bool) {
        self.layers.borrow_mut().retain(|id, _| keep(*id));
    }

    pub(super) fn observe(&self, scroll: &Ref<ScrollViewer>) {
        *self.scroll.borrow_mut() = Some(scroll.downgrade());
        self.offset.set(scroll.offset().y);
        self.viewport.set(scroll.viewport().height);
        self.apply();
    }

    /// Arranging tiles needs flat, exact rectangles.
    pub(super) fn set_enabled(&self, enabled: bool) {
        self.enabled.set(enabled);
        self.apply();
    }

    fn apply(&self) {
        for layer in self.layers.borrow().values() {
            let position = if self.enabled.get() {
                position(layer.center, self.offset.get(), self.viewport.get())
            } else {
                0.0
            };
            let angle = lean(position);
            if (layer.lean.angle_x() - angle).abs() > 0.01 {
                layer.lean.set_angle_x(angle);
            }
            let travel = position * GLYPH_TRAVEL;
            if (layer.glyph.y() - travel).abs() > 0.01 {
                layer.glyph.set_y(travel);
            }
        }
    }
}

/// Pressing Home while already on Start returns to the first row.
pub(crate) fn scroll_to_top(ui: &Session) {
    let scroll = ui
        .state::<Depth>()
        .scroll
        .borrow()
        .as_ref()
        .and_then(WeakRef::upgrade);
    if let Some(scroll) = scroll {
        scroll.set_offset(Vector::new(0.0, 0.0));
    }
}

/// -1 at the top edge, 0 in the middle, 1 at the bottom edge.
fn position(center: f64, offset: f64, viewport: f64) -> f64 {
    if !viewport.is_finite() || viewport <= 1.0 || !offset.is_finite() || !center.is_finite() {
        return 0.0;
    }
    ((center - offset) / viewport * 2.0 - 1.0).clamp(-1.0, 1.0)
}

/// The middle of the page stays nearly flat; the lean grows toward each edge.
fn lean(position: f64) -> f64 {
    -position * position.abs() * MAX_LEAN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_flat_in_the_middle_and_lean_away_at_both_edges() {
        assert_eq!(lean(position(400.0, 0.0, 800.0)), 0.0);
        assert!((lean(position(0.0, 0.0, 800.0)) - MAX_LEAN).abs() < 1e-9);
        assert!((lean(position(800.0, 0.0, 800.0)) + MAX_LEAN).abs() < 1e-9);
    }

    #[test]
    fn invalid_or_distant_geometry_stays_bounded() {
        assert_eq!(position(100.0, 0.0, 0.0), 0.0);
        assert_eq!(position(f64::NAN, 0.0, 800.0), 0.0);
        assert_eq!(position(90_000.0, 0.0, 800.0), 1.0);
        assert!(lean(position(-90_000.0, 0.0, 800.0)).abs() <= MAX_LEAN);
    }
}
