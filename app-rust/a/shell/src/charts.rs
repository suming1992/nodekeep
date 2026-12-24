use crate::panel::{Panel, attribute, find};
use js_sys::{Array, Function, JsString, Object, Reflect, Intl::{SegmentData, Segmenter, SegmenterGranularity, SegmenterOptions}};
use std::{cell::RefCell, collections::{HashMap, VecDeque}, rc::Rc};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d as Canvas, Document, Element, HtmlCanvasElement, PointerEvent, Window};

const HISTORY: usize = 60;
const FRAME: [f64; 4] = [54.0, 12.0, 15.0, 28.0];

#[derive(Clone, Copy)]
struct Sample { second: u32, upload: u32, download: u32 }

fn sample(second: u32) -> Sample {
    Sample { second, upload: 9_000 + second.wrapping_mul(7907) % 55_000, download: 14_000 + second.wrapping_mul(18779) % 92_000 }
}

struct Chart {
    window: Window,
    canvas: HtmlCanvasElement,
    ctx: Canvas,
    output: Element,
    samples: VecDeque<Sample>,
    next: u32,
    hover: Option<usize>,
}

impl Chart {
    fn tick(&mut self) {
        self.samples.pop_front();
        self.samples.push_back(sample(self.next));
        self.next += 1;
        self.draw();
    }

    fn hover(&mut self, x: f64) {
        let rect = self.canvas.get_bounding_client_rect();
        let [left, _, right, _] = FRAME;
        let fraction = ((x - rect.left() - left) / (rect.width() - left - right).max(1.0)).clamp(0.0, 1.0);
        self.hover = Some((fraction * (self.samples.len() - 1) as f64).round() as usize);
        self.draw();
    }

    fn draw(&self) {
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
        let ctx = &self.ctx;
        let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
        ctx.clear_rect(0.0, 0.0, width, height);
        let style = self.window.get_computed_style(&self.canvas).ok().flatten();
        let color = |name| style.as_ref().and_then(|s| s.get_property_value(name).ok()).unwrap_or_default();
        let axis = self.samples.iter().map(|point| point.upload.max(point.download)).max().unwrap_or(0).max(60_000).next_multiple_of(20_000);
        let y = |value: u32| top + plot_height * (1.0 - f64::from(value) / f64::from(axis));
        let x = |index: usize| left + plot_width * index as f64 / (self.samples.len() - 1) as f64;
        ctx.set_font("12px system-ui");
        ctx.set_fill_style_str(&color("--text"));
        ctx.set_stroke_style_str(&color("--line"));
        ctx.set_line_width(1.0);
        for step in 0..=4 {
            let value = axis * step / 4;
            let y = y(value);
            ctx.begin_path();
            ctx.move_to(left, y);
            ctx.line_to(width - right, y);
            ctx.stroke();
            let _ = ctx.fill_text(&format!("{} kB/s", value / 1000), 0.0, y + 4.0);
        }
        let first = self.samples.front().expect("chart prefilled");
        let last = self.samples.back().expect("chart prefilled");
        let _ = ctx.fill_text(&format!("{} s", first.second), left, height - 7.0);
        let end = format!("{} s", last.second);
        let _ = ctx.fill_text(&end, width - right - 34.0, height - 7.0);
        for (line, palette) in [(0, "--upload"), (1, "--download")] {
            ctx.set_stroke_style_str(&color(palette));
            ctx.set_line_width(1.7);
            ctx.begin_path();
            for (index, sample) in self.samples.iter().enumerate() {
                let value = if line == 0 { sample.upload } else { sample.download };
                if index == 0 { ctx.move_to(x(index), y(value)); } else { ctx.line_to(x(index), y(value)); }
            }
            ctx.stroke();
        }
        if let Some(index) = self.hover {
            ctx.set_stroke_style_str(&color("--text"));
            ctx.set_line_width(1.0);
            ctx.begin_path();
            ctx.move_to(x(index), top);
            ctx.line_to(x(index), top + plot_height);
            ctx.stroke();
        }
        let point = self.hover.map_or(last, |index| &self.samples[index]);
        self.output.set_text_content(Some(&format!("{} s · ↑ {} B/s · ↓ {} B/s", point.second, point.upload, point.download)));
        attribute(&self.canvas, "data-latest", format!("{}, {}, {}", last.second, last.upload, last.download));
    }
}

const COLORS: [&str; 4] = ["#6a6fc5", "#a8d4a0", "#fddb8a", "#f2a0a0"];
const KINDS: [&str; 4] = ["Source IP address", "Rule match", "Proxy chain entry", "Proxy chain exit"];
const FIXTURE: &str = include_str!("topology.tsv");
const SANKEY_HEIGHT: f64 = 220.0;
const SANKEY_RIGHT: f64 = 628.0;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Node<'a> { layer: usize, name: &'a str }

struct Edge { source: usize, target: usize, count: u32 }

impl Edge {
    fn weight(&self) -> f64 { (f64::from(self.count) + 1.0).log10() * 10.0 }
}

fn topology(fixture: &str) -> (Vec<Node<'_>>, Vec<Edge>) {
    let mut nodes = Vec::new();
    let mut ids = HashMap::new();
    let mut edges: Vec<Edge> = Vec::new();
    let mut links = HashMap::new();
    let mut id = |layer, name| {
        let node = Node { layer, name };
        *ids.entry(node.clone()).or_insert_with(|| {
            nodes.push(node);
            nodes.len() - 1
        })
    };
    for row in fixture.lines() {
        let mut fields = row.split('\t');
        let Some((source, rule)) = fields.next().zip(fields.next()) else { continue; };
        let Some(exit) = fields.next() else { continue; };
        let entry = fields.last().unwrap_or(exit);
        let source = id(0, source);
        let rule = id(1, rule);
        let mut path = vec![source, rule];
        if entry != exit { path.push(id(2, entry)); }
        path.push(id(3, exit));
        for pair in path.windows(2) {
            let (source, target) = (pair[0], pair[1]);
            let index: usize = *links.entry((source, target)).or_insert_with(|| {
                edges.push(Edge { source, target, count: 0 });
                edges.len() - 1
            });
            edges[index].count += 1;
        }
    }
    let compare = js_sys::Intl::Collator::new(&Array::new(), &Object::new()).compare();
    let mut order: Vec<_> = (0..nodes.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (&nodes[a], &nodes[b]);
        a.layer.cmp(&b.layer).then_with(|| {
            let result = compare.call2(&JsValue::UNDEFINED, &JsString::from(a.name), &JsString::from(b.name));
            result.ok().and_then(|v| v.as_f64()).unwrap_or_default().total_cmp(&0.0)
        })
    });
    let mut new_ids = vec![0; nodes.len()];
    let nodes = order.iter().enumerate().map(|(id, &old)| {
        new_ids[old] = id;
        nodes[old].clone()
    }).collect();
    for edge in &mut edges {
        edge.source = new_ids[edge.source];
        edge.target = new_ids[edge.target];
    }
    (nodes, edges)
}

fn svg(document: &Document, parent: &Element, name: &str, props: &[(&str, String)]) -> Result<Element, JsValue> {
    let element = document.create_element_ns(Some("http://www.w3.org/2000/svg"), name)?;
    for (key, value) in props { element.set_attribute(key, value)?; }
    parent.append_child(&element)?;
    Ok(element)
}

struct Label {
    element: Element,
    name: String,
    width: f64,
}

fn segmenter() -> Option<Segmenter> {
    let intl = Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
    if !Reflect::get(&intl, &"Segmenter".into()).ok()?.is_function() { return None; }
    let options = SegmenterOptions::new();
    options.set_granularity(SegmenterGranularity::Grapheme);
    Some(Segmenter::new(&Array::new(), options.as_ref()))
}

impl Label {
    fn fit(&self, measure: &impl Fn(&str) -> Option<f64>, segmenter: Option<&Segmenter>, limit: usize) {
        let name = self.name.as_str();
        let fits = |text: &str| measure(text).is_some_and(|width| width <= self.width);
        if name.len() <= limit && fits(name) {
            self.element.set_text_content(Some(name));
            return;
        }
        let mut ends = vec![0];
        if name.is_ascii() {
            ends.extend(1..=limit.min(name.len()));
        } else if let Some(segmenter) = segmenter {
            let segments = segmenter.segment(name);
            if let Ok(Some(iter)) = js_sys::try_iter(segments.as_ref()) {
                let mut end = 0;
                for item in iter.take(limit) {
                    let Some(piece) = item.ok().and_then(|value| value.unchecked_into::<SegmentData>().segment().as_string()) else { break; };
                    end += piece.len();
                    ends.push(end);
                }
            }
        }
        // Keep the whole name on hover even where the visible column needs less text.
        for end in ends.into_iter().rev() {
            let prefix = &name[..end];
            let display = if end == name.len() { prefix.to_owned() } else { format!("{prefix}...") };
            if fits(&display) {
                self.element.set_text_content(Some(&display));
                return;
            }
        }
        self.element.set_text_content(None);
    }
}

fn sankey(document: &Document, host: &Element) -> Result<Vec<Label>, JsValue> {
    let (nodes, edges) = topology(FIXTURE);
    let mut incoming = vec![0.0_f64; nodes.len()];
    let mut outgoing = incoming.clone();
    for edge in &edges {
        outgoing[edge.source] += edge.weight();
        incoming[edge.target] += edge.weight();
    }
    let weights: Vec<_> = incoming.iter().zip(&outgoing).map(|(&a, &b)| a.max(b)).collect();
    let mut totals = [0.0_f64; 4];
    let mut counts = [0; 4];
    for (node, weight) in nodes.iter().zip(&weights) {
        totals[node.layer] += weight;
        counts[node.layer] += 1;
    }
    let largest_column = counts.into_iter().max().unwrap_or(0).max(1);
    // Bound the common spacing budget so dense columns retain space for the weighted flows.
    let gap = 13.0_f64.min(SANKEY_HEIGHT / (2.0 * f64::from(largest_column)));
    let mut y = [30.0; 4];
    let scale = totals.into_iter().zip(counts).filter(|&(weight, _)| weight > 0.0)
        .map(|(weight, count)| (SANKEY_HEIGHT - f64::from(count) * gap) / weight)
        .reduce(f64::min).unwrap_or_default();
    let geometry: Vec<_> = nodes.iter().zip(&weights).map(|(node, w)| {
        let column = node.layer;
        let position = (10.0 + column as f64 * 151.0, y[column], w * scale);
        y[column] += position.2 + gap;
        position
    }).collect();
    let mut start = vec![0.0; nodes.len()];
    let mut end = start.clone();
    for edge in &edges {
        let (sx, sy, _) = geometry[edge.source];
        let (tx, ty, _) = geometry[edge.target];
        let width = edge.weight() * scale;
        let left = sx + 11.0;
        let mid = (left + tx) / 2.0;
        let y1 = sy + start[edge.source] + width / 2.0;
        let y2 = ty + end[edge.target] + width / 2.0;
        start[edge.source] += width;
        end[edge.target] += width;
        let description = format!("{} → {} · {} connections", nodes[edge.source].name, nodes[edge.target].name, edge.count);
        let edge_path = svg(document, host, "path", &[
            ("d", format!("M {left} {y1} C {mid} {y1} {mid} {y2} {tx} {y2}")),
            ("stroke", COLORS[nodes[edge.source].layer].into()), ("stroke-width", width.to_string()),
            ("class", "sankey-flow".into()), ("tabindex", "0".into()),
            ("data-edge", format!("{},{},{},{}", edge.source, edge.target, edge.count, edge.weight())),
            ("data-description", description.clone()), ("aria-label", description),
        ])?;
        attribute(&edge_path, "fill", "none");
    }
    let mut labels = Vec::with_capacity(nodes.len());
    for (id, (node, &(x, y, height))) in nodes.iter().zip(&geometry).enumerate() {
        let description = format!("{} · {}", node.name, KINDS[node.layer]);
        let group = svg(document, host, "g", &[
            ("tabindex", "0".into()), ("data-node", format!("{id},{},{}", node.layer, node.name)),
            ("data-description", description.clone()), ("aria-label", description),
        ])?;
        svg(document, &group, "rect", &[("x", x.to_string()), ("y", y.to_string()), ("width", "11".into()), ("height", height.to_string()), ("fill", COLORS[node.layer].into())])?;
        let text_x = x + 15.0;
        let element = svg(document, &group, "text", &[("x", text_x.to_string()), ("y", (y + height / 2.0 + 5.0).to_string())])?;
        labels.push(Label { element, name: node.name.to_owned(), width: SANKEY_RIGHT - text_x });
    }
    Ok(labels)
}

pub fn mount(window: &Window, document: &Document, host: &Element) -> Result<Panel, JsValue> {
    host.set_inner_html(include_str!("charts.html"));
    let mut panel = Panel::new(window, document)?;
    let canvas: HtmlCanvasElement = find(host, "canvas")?.dyn_into()?;
    let output = find(host, "#chart-reading")?;
    let context = canvas.get_context("2d")?.ok_or("Canvas 2D unavailable")?.dyn_into()?;
    let chart = Rc::new(RefCell::new(Chart {
        window: window.clone(), canvas: canvas.clone(), ctx: context, output,
        samples: (0..HISTORY as u32).map(sample).collect(), next: HISTORY as u32, hover: None,
    }));
    let live = chart.clone();
    let doc = document.clone();
    panel.every(1_000, move || { if !doc.hidden() { live.borrow_mut().tick(); } })?;
    let observed = chart.clone();
    panel.resize(&canvas, move || observed.borrow().draw())?;
    let theme = chart.clone();
    panel.theme = Some(Box::new(move || theme.borrow().draw()));
    for event in ["pointermove", "pointerdown"] {
        let chart = chart.clone();
        panel.on(&canvas, event, move |event| chart.borrow_mut().hover(f64::from(event.unchecked_into::<PointerEvent>().client_x())))?;
    }
    let live = chart.clone();
    panel.on(&canvas, "pointerleave", move |_| {
        let mut chart = live.borrow_mut();
        chart.hover = None;
        chart.draw();
    })?;
    chart.borrow().draw();

    let diagram = find(host, "svg")?;
    let labels = sankey(document, &diagram)?;
    let mobile = window.match_media("(max-width: 768px)")?;
    let fullscreen = false;
    let segmenter = segmenter();
    let ctx = chart.borrow().ctx.clone();
    // Use the existing JS binding to keep the globe's shared web-sys features unchanged.
    let measure = Reflect::get(ctx.as_ref(), &"measureText".into())?.dyn_into::<Function>()?;
    let width = JsValue::from_str("width");
    let right = JsValue::from_str("actualBoundingBoxRight");
    let update_labels = move |small_screen| {
        let limit = if fullscreen { 45 } else if small_screen { 20 } else { 30 };
        let measure_text = |text: &str| {
            let metrics = measure.call1(ctx.as_ref(), &text.into()).ok()?;
            let width = Reflect::get(&metrics, &width).ok()?.as_f64()?;
            let right = Reflect::get(&metrics, &right).ok().and_then(|value| value.as_f64());
            Some(width.max(right.unwrap_or(width)))
        };
        ctx.save();
        ctx.set_font("15px system-ui, sans-serif");
        for label in &labels { label.fit(&measure_text, segmenter.as_ref(), limit); }
        ctx.restore();
    };
    update_labels(mobile.as_ref().is_some_and(|query| query.matches()));
    if let Some(query) = mobile {
        let current = query.clone();
        panel.on(&query, "change", move |_| update_labels(current.matches()))?;
    }
    let output = find(host, "#sankey-reading")?;
    for event in ["pointerover", "pointerdown", "focusin"] {
        let output = output.clone();
        panel.on(&diagram, event, move |event| {
            let description = event.target().and_then(|el| el.dyn_into::<Element>().ok())
                .and_then(|el| el.closest("[data-description]").ok().flatten())
                .and_then(|el| el.get_attribute("data-description"));
            output.set_text_content(description.as_deref());
        })?;
    }
    panel.publish();
    Ok(panel)
}
