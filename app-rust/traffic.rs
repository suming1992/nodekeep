use std::collections::VecDeque;
use web_sys::{CanvasRenderingContext2d as Canvas, Element, HtmlCanvasElement, Window};

#[derive(Clone, Copy)]
pub struct Traffic {
    pub second: u32,
    pub upload: u64,
    pub download: u64,
}

const FRAME: [f64; 4] = [54.0, 12.0, 15.0, 28.0];

pub fn fraction(canvas: &HtmlCanvasElement, x: f64) -> f64 {
    let rect = canvas.get_bounding_client_rect();
    let [left, _, right, _] = FRAME;
    ((x - rect.left() - left) / (rect.width() - left - right).max(1.0)).clamp(0.0, 1.0)
}

pub struct Plot<'a> {
    pub window: &'a Window,
    pub canvas: &'a HtmlCanvasElement,
    pub ctx: &'a Canvas,
    pub output: &'a Element,
    pub border: &'static str,
    pub separator: &'static str,
}

impl Plot<'_> {
    pub fn draw(&self, points: &VecDeque<Traffic>, hover: Option<f64>, waiting: Option<&str>) {
        let dpr = self.window.device_pixel_ratio().clamp(1.0, 3.0);
        let width = f64::from(self.canvas.client_width()).max(1.0);
        let height = f64::from(self.canvas.client_height()).max(1.0);
        let physical = [(width * dpr).round() as u32, (height * dpr).round() as u32];
        if self.canvas.width() != physical[0] || self.canvas.height() != physical[1] {
            self.canvas.set_width(physical[0]);
            self.canvas.set_height(physical[1]);
        }
        let [left, top, right, bottom] = FRAME;
        let plot_width = (width - left - right).max(1.0);
        let plot_height = (height - top - bottom).max(1.0);
        let ctx = self.ctx;
        let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
        ctx.clear_rect(0.0, 0.0, width, height);
        let Some(last) = points.back().filter(|_| waiting.is_none()) else {
            self.output.set_text_content(Some(waiting.unwrap_or_default()));
            let _ = self.canvas.remove_attribute("data-latest");
            return;
        };
        let style = self.window.get_computed_style(self.canvas).ok().flatten();
        let color = |name| style.as_ref().and_then(|s| s.get_property_value(name).ok()).unwrap_or_default();
        let axis = points.iter().map(|p| p.upload.max(p.download)).max().unwrap_or(0).max(60_000);
        let axis = (axis as f64 / 20_000.0).ceil() * 20_000.0;
        let y = |value: f64| top + plot_height * (1.0 - value / axis);
        let x = |index: usize| left + plot_width * index as f64 / (points.len() - 1).max(1) as f64;
        ctx.set_font("12px system-ui");
        ctx.set_fill_style_str(&color("--text"));
        ctx.set_stroke_style_str(&color(self.border));
        ctx.set_line_width(1.0);
        for step in 0..=4 {
            let value = axis * f64::from(step) / 4.0;
            let y = y(value);
            ctx.begin_path();
            ctx.move_to(left, y);
            ctx.line_to(width - right, y);
            ctx.stroke();
            let _ = ctx.fill_text(&format!("{:.0} kB/s", value / 1000.0), 0.0, y + 4.0);
        }
        let first = points.front().expect("nonempty plot");
        let _ = ctx.fill_text(&format!("{} s", first.second), left, height - 7.0);
        let _ = ctx.fill_text(&format!("{} s", last.second), width - right - 34.0, height - 7.0);
        for (palette, value) in [
            ("--upload", (|p: &Traffic| p.upload) as fn(&Traffic) -> u64),
            ("--download", (|p: &Traffic| p.download) as fn(&Traffic) -> u64),
        ] {
            ctx.set_stroke_style_str(&color(palette));
            ctx.set_line_width(1.7);
            ctx.begin_path();
            for (index, sample) in points.iter().enumerate() {
                if index == 0 { ctx.move_to(x(index), y(value(sample) as f64)); }
                else { ctx.line_to(x(index), y(value(sample) as f64)); }
            }
            ctx.stroke();
        }
        let nearest = hover.map(|fraction| (fraction * (points.len() - 1) as f64).round() as usize);
        if let Some(index) = nearest {
            ctx.set_stroke_style_str(&color("--text"));
            ctx.set_line_width(1.0);
            ctx.begin_path();
            ctx.move_to(x(index), top);
            ctx.line_to(x(index), top + plot_height);
            ctx.stroke();
        }
        let point = nearest.map_or(last, |index| &points[index]);
        self.output.set_text_content(Some(&format!("{} s · ↑ {} B/s · ↓ {} B/s", point.second, point.upload, point.download)));
        let _ = self.canvas.set_attribute("data-latest", &format!("{}{sep}{}{sep}{}", last.second, last.upload, last.download, sep = self.separator));
    }
}
