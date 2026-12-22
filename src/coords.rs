//! Coordinate mapping between output window pixels and `fwui` stage space.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn is_valid_stage(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.w.is_finite()
            && self.h.is_finite()
            && self.w >= 640.0
            && self.h >= 360.0
    }

    pub fn is_valid_item(self, stage: Rect) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.w.is_finite()
            && self.h.is_finite()
            && self.w >= 4.0
            && self.h >= 4.0
            && self.w <= stage.w * 1.1
            && self.h <= stage.h * 1.1
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn area(self) -> f32 {
        self.w * self.h
    }
}

/// Computes the effective stage rect from an optional page global rect and the title's UI size.
pub fn resolve_stage(page_rect: Option<Rect>, ui_size: (u32, u32)) -> Rect {
    if let Some(r) = page_rect
        && r.is_valid_stage()
    {
        return r;
    }
    let w = if ui_size.0 >= 640 { ui_size.0 as f32 } else { 3840.0 };
    let h = if ui_size.1 >= 360 { ui_size.1 as f32 } else { 2160.0 };
    Rect { x: 0.0, y: 0.0, w, h }
}

/// Computes the output-pixel viewport occupied by `stage` inside an `(out_w, out_h)` screen.
///
/// If the stage aspect matches the output aspect (within 2%), it fills the screen.
/// If the stage is narrower than the output (e.g. a 16:9 menu on 21:9 ultrawide), it is
/// assumed centered horizontally (pillarboxed).
fn stage_viewport(out_w: f32, out_h: f32, stage: Rect) -> Rect {
    let out_aspect = out_w / out_h.max(1.0);
    let stage_aspect = stage.w / stage.h.max(1.0);
    if (out_aspect - stage_aspect).abs() <= 0.02 * stage_aspect.max(1.0) {
        return Rect { x: 0.0, y: 0.0, w: out_w, h: out_h };
    }
    if out_aspect > stage_aspect {
        let vw = out_h * stage_aspect;
        Rect { x: (out_w - vw) * 0.5, y: 0.0, w: vw, h: out_h }
    } else {
        let vh = out_w / stage_aspect.max(0.1);
        Rect { x: 0.0, y: (out_h - vh) * 0.5, w: out_w, h: vh }
    }
}

/// Maps an output-pixel pointer `(px, py)` into `stage` coordinates.
pub fn window_to_stage(px: f32, py: f32, out_w: f32, out_h: f32, stage: Rect) -> Option<(f32, f32)> {
    if out_w < 64.0 || out_h < 64.0 || !stage.is_valid_stage() {
        return None;
    }
    let vp = stage_viewport(out_w, out_h, stage);
    if vp.w <= 1.0 || vp.h <= 1.0 {
        return None;
    }
    let u = (px - vp.x) / vp.w;
    let v = (py - vp.y) / vp.h;
    Some((stage.x + u * stage.w, stage.y + v * stage.h))
}

/// Maps a `stage`-space rect back into output pixels for debug / highlight overlays.
pub fn stage_rect_to_window(rect: Rect, out_w: f32, out_h: f32, stage: Rect) -> Option<Rect> {
    if out_w < 64.0 || out_h < 64.0 || !stage.is_valid_stage() {
        return None;
    }
    let vp = stage_viewport(out_w, out_h, stage);
    let sx = vp.w / stage.w;
    let sy = vp.h / stage.h;
    Some(Rect {
        x: vp.x + (rect.x - stage.x) * sx,
        y: vp.y + (rect.y - stage.y) * sy,
        w: rect.w * sx,
        h: rect.h * sy,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_16_by_9_full_frame() {
        let stage = Rect { x: 0.0, y: 0.0, w: 3840.0, h: 2160.0 };
        let (sx, sy) = window_to_stage(960.0, 540.0, 1920.0, 1080.0, stage).unwrap();
        assert!((sx - 1920.0).abs() < 0.1);
        assert!((sy - 1080.0).abs() < 0.1);
        let back = stage_rect_to_window(Rect { x: 1920.0, y: 1080.0, w: 400.0, h: 100.0 }, 1920.0, 1080.0, stage).unwrap();
        assert!((back.x - 960.0).abs() < 0.1);
        assert!((back.y - 540.0).abs() < 0.1);
        assert!((back.w - 200.0).abs() < 0.1);
        assert!((back.h - 50.0).abs() < 0.1);
    }

    #[test]
    fn maps_ultrawide_native_stage() {
        let stage = Rect { x: 0.0, y: 0.0, w: 5160.0, h: 2160.0 };
        let (sx, sy) = window_to_stage(1720.0, 720.0, 3440.0, 1440.0, stage).unwrap();
        assert!((sx - 2580.0).abs() < 0.5);
        assert!((sy - 1080.0).abs() < 0.5);
    }

    #[test]
    fn maps_ultrawide_pillarboxed_16_by_9_stage() {
        let stage = Rect { x: 0.0, y: 0.0, w: 3840.0, h: 2160.0 };
        // At 1440p height, a 16:9 viewport is 2560px wide, centered at x = (3440 - 2560) / 2 = 440.
        let (sx, sy) = window_to_stage(440.0, 720.0, 3440.0, 1440.0, stage).unwrap();
        assert!(sx.abs() < 0.5, "sx={sx}");
        assert!((sy - 1080.0).abs() < 0.5, "sy={sy}");
        let (sx_end, _) = window_to_stage(440.0 + 2560.0, 720.0, 3440.0, 1440.0, stage).unwrap();
        assert!((sx_end - 3840.0).abs() < 0.5, "sx_end={sx_end}");
    }

    #[test]
    fn resolve_stage_falls_back_to_ui_size() {
        let invalid = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        let stage = resolve_stage(Some(invalid), (5160, 2160));
        assert_eq!(stage, Rect { x: 0.0, y: 0.0, w: 5160.0, h: 2160.0 });
    }
}
