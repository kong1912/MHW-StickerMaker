//! GPU textures: the stickers you made (as edited and as the game will show them), whole pictures, the checkerboard.
use super::App;
use crate::tex;
use eframe::egui::{self, pos2, Color32, Rect, TextureHandle, TextureOptions};

impl App {
    /// the edited sticker as a texture, made again when the edit changed; `with_comp` also gives the BC7-compressed look
    pub(super) fn textures_for(
        &mut self,
        ctx: &egui::Context,
        k: (usize, usize),
        with_comp: bool,
    ) -> Option<(TextureHandle, Option<TextureHandle>)> {
        let e = self.edits.get_mut(&k)?;
        let ver = e.version();
        let need_new = self.edit_tex.get(&k).is_none_or(|(v, _, _)| *v != ver);
        if need_new {
            let img = e.result().clone();
            let t = ctx.load_texture(
                format!("ed{}_{}_{}", k.0, k.1, ver),
                egui::ColorImage::from_rgba_unmultiplied([tex::CW, tex::CH], &img),
                TextureOptions::LINEAR,
            );
            self.edit_tex.insert(k, (ver, t, None));
        }
        if with_comp && self.edit_tex[&k].2.is_none() {
            let e = self.edits.get_mut(&k)?;
            let c = e.compressed(&self.game[k.0], k.1).clone();
            let t = ctx.load_texture(
                format!("edc{}_{}_{}", k.0, k.1, ver),
                egui::ColorImage::from_rgba_unmultiplied([tex::CW, tex::CH], &c),
                TextureOptions::LINEAR,
            );
            self.edit_tex.get_mut(&k).unwrap().2 = Some(t);
        }
        let (_, a, b) = &self.edit_tex[&k];
        Some((a.clone(), b.clone()))
    }

    /// the whole picture of a changed sticker as a smooth (mip-mapped) texture
    pub(super) fn picture_tex(&mut self, ctx: &egui::Context, k: (usize, usize)) -> Option<TextureHandle> {
        let e = self.edits.get(&k)?;
        if let Some(t) = self.pic_tex.get(&e.pic_file) {
            return Some(t.clone());
        }
        let opts = TextureOptions {
            magnification: egui::TextureFilter::Linear,
            minification: egui::TextureFilter::Linear,
            wrap_mode: egui::TextureWrapMode::ClampToEdge,
            mipmap_mode: Some(egui::TextureFilter::Linear),
        };
        let t = ctx.load_texture(
            format!("pic_{}", e.pic_file),
            egui::ColorImage::from_rgba_unmultiplied([e.src_w, e.src_h], e.picture()),
            opts,
        );
        self.pic_tex.insert(e.pic_file.clone(), t.clone());
        Some(t)
    }

    /// drop the textures of stickers that are gone
    pub(super) fn forget_unused_textures(&mut self) {
        let live: std::collections::HashSet<String> = self.edits.values().map(|e| e.pic_file.clone()).collect();
        self.pic_tex.retain(|k, _| live.contains(k));
        let edits = &self.edits;
        self.edit_tex.retain(|k, _| edits.contains_key(k));
    }

    fn checker(&mut self, ctx: &egui::Context) -> TextureHandle {
        if let Some(t) = &self.checker {
            return t.clone();
        }
        let n = 16;
        let mut px = vec![];
        for y in 0..n {
            for x in 0..n {
                let c = if (x / 8 + y / 8) % 2 == 0 { 0xE6 } else { 0xFF };
                px.push(Color32::from_gray(c));
            }
        }
        let t = ctx.load_texture(
            "checker",
            egui::ColorImage {
                size: [n, n],
                pixels: px,
            },
            TextureOptions {
                magnification: egui::TextureFilter::Nearest,
                minification: egui::TextureFilter::Nearest,
                wrap_mode: egui::TextureWrapMode::Repeat,
                mipmap_mode: None,
            },
        );
        self.checker = Some(t.clone());
        t
    }

    /// grey checkerboard behind see-through parts
    pub(super) fn draw_checker(&mut self, p: &egui::Painter, ctx: &egui::Context, r: Rect) {
        let t = self.checker(ctx);
        let tiles = r.size() / 16.0;
        p.image(
            t.id(),
            r,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(tiles.x, tiles.y)),
            Color32::WHITE,
        );
    }

    /// where sticker `c` sits in a game file's texture (5 stickers stacked)
    pub(super) fn game_uv(c: usize) -> Rect {
        Rect::from_min_max(
            pos2(0.0, (c * tex::CH) as f32 / tex::TH as f32),
            pos2(
                tex::CW as f32 / tex::TW as f32,
                ((c + 1) * tex::CH) as f32 / tex::TH as f32,
            ),
        )
    }
}
