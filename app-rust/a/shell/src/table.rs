use crate::panel::{Panel, attribute, find};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, HtmlElement, KeyboardEvent, PointerEvent, Window};

const TOTAL: usize = 10_000;
const HEIGHT: i32 = 36;
const OVERSCAN: usize = 6;
const WIDTHS: [i32; 3] = [110, 250, 155];

struct Row {
    element: HtmlElement,
    cells: [Element; 3],
    value: Option<(usize, u32, usize)>,
}

impl Row {
    fn new(document: &Document) -> Result<Self, JsValue> {
        let element = document.create_element("tr")?.dyn_into::<HtmlElement>()?;
        let cells = [document.create_element("td")?, document.create_element("td")?, document.create_element("td")?];
        for cell in &cells { element.append_child(cell)?; }
        Ok(Self { element, cells, value: None })
    }

    fn set(&mut self, index: usize, id: usize, rate: u32) {
        if self.value == Some((id, rate, index)) { return; }
        if self.value.is_none_or(|(prev, _, _)| prev != id) {
            self.cells[0].set_text_content(Some(&id.to_string()));
            self.cells[1].set_text_content(Some(&format!("connection-{id:05}.example")));
            attribute(&self.element, "data-row", id);
        }
        if self.value.is_none_or(|(_, prev, _)| prev != rate) {
            self.cells[2].set_text_content(Some(&rate.to_string()));
        }
        if self.value.is_none_or(|(_, _, prev)| prev != index) {
            attribute(&self.element, "aria-rowindex", index + 2);
        }
        self.value = Some((id, rate, index));
    }
}

struct WidthDrag { column: usize, pointer: i32, x: i32, width: i32 }

struct Table {
    document: Document,
    scroller: HtmlElement,
    tbody: Element,
    top: HtmlElement,
    bottom: HtmlElement,
    status: Element,
    header: HtmlElement,
    table: HtmlElement,
    columns: Vec<HtmlElement>,
    handles: Vec<Element>,
    headings: Vec<Element>,
    widths: [i32; 3],
    drag: Option<WidthDrag>,
    pool: Vec<Row>,
    order: Vec<usize>,
    rates: Vec<u32>,
    tick: u32,
    sorting: Option<(usize, bool)>,
    previous_window: Option<(usize, usize)>,
}

impl Table {
    fn render(&mut self) -> Result<(), JsValue> {
        let view = (self.scroller.client_height() - self.header.offset_height()).max(1);
        let offset = self.scroller.scroll_top().max(0);
        let start = (offset / HEIGHT) as usize;
        let end = ((offset + view + HEIGHT - 1) / HEIGHT) as usize;
        let from = start.saturating_sub(OVERSCAN);
        let to = (end + OVERSCAN).min(TOTAL);
        let count = to.saturating_sub(from);
        if self.previous_window == Some((from, to)) { return Ok(()); }
        self.previous_window = Some((from, to));
        while self.pool.len() < count {
            let row = Row::new(&self.document)?;
            self.tbody.insert_before(&row.element, Some(&self.bottom))?;
            self.pool.push(row);
        }
        while self.pool.len() > count {
            if let Some(row) = self.pool.pop() { row.element.remove(); }
        }
        self.top.style().set_property("height", &format!("{}px", from as i32 * HEIGHT))?;
        self.bottom.style().set_property("height", &format!("{}px", (TOTAL - to) as i32 * HEIGHT))?;
        for (index, row) in (from..to).zip(&mut self.pool) {
            let id = self.order[index];
            row.set(index, id, self.rates[id]);
        }
        attribute(&self.scroller, "data-first", from);
        attribute(&self.scroller, "data-end", to);
        Ok(())
    }

    fn sort(&mut self) {
        if let Some((column, descending)) = self.sorting {
            let rates = &self.rates;
            self.order.sort_unstable_by(|&a, &b| {
                let order = if column == 2 { rates[a].cmp(&rates[b]) } else { a.cmp(&b) };
                let order = if descending { order.reverse() } else { order };
                order.then(a.cmp(&b))
            });
        }
        self.previous_window = None;
    }

    fn choose(&mut self, column: usize) -> Result<(), JsValue> {
        let descending = match self.sorting {
            Some((selected, direction)) if selected == column => !direction,
            _ => column == 2,
        };
        self.sorting = Some((column, descending));
        for (index, heading) in self.headings.iter().enumerate() {
            if index == column {
                attribute(heading, "aria-sort", if descending { "descending" } else { "ascending" });
            } else {
                heading.remove_attribute("aria-sort")?;
            }
        }
        self.sort();
        self.scroller.set_scroll_top(0);
        self.render()
    }

    fn live(&mut self) -> Result<(), JsValue> {
        let offset = self.scroller.scroll_top().max(0);
        let index = (offset / HEIGHT) as usize;
        let anchor = self.order[index.min(TOTAL - 1)];
        self.tick = self.tick.wrapping_add(1);
        for step in 0..36 {
            let index = (self.tick as usize * 101 + step * 787) % TOTAL;
            self.rates[index] = (self.rates[index] + 2017 + step as u32 * 811) % 105_601;
        }
        // Update a visible value even during a short, stationary test.
        let visible = self.order[(index + 1).min(TOTAL - 1)];
        self.rates[visible] = (self.rates[visible] + 431) % 105_601;
        if matches!(self.sorting, Some((2, _))) {
            self.sort();
            if offset > 0 && let Some(position) = self.order.iter().position(|id| *id == anchor) {
                self.scroller.set_scroll_top(position as i32 * HEIGHT + offset % HEIGHT);
            }
        }
        self.previous_window = None;
        self.render()?;
        self.status.set_text_content(Some(&format!("{TOTAL} rows · update {}", self.tick)));
        attribute(&self.scroller, "data-update", self.tick);
        Ok(())
    }

    fn width(&mut self, column: usize, width: i32) {
        let width = width.clamp(88, 620);
        self.widths[column] = width;
        let _ = self.columns[column].style().set_property("width", &format!("{width}px"));
        attribute(&self.handles[column], "aria-valuenow", width);
        let _ = self.table.style().set_property("width", &format!("{}px", self.widths.iter().sum::<i32>()));
    }
}

fn report(result: Result<(), JsValue>, status: &Element) {
    if let Err(error) = result { status.set_text_content(error.as_string().as_deref()); }
}

pub fn mount(window: &Window, document: &Document, host: &Element) -> Result<Panel, JsValue> {
    host.set_inner_html(include_str!("table.html"));
    let scroller = find(host, ".table-scroll")?.dyn_into::<HtmlElement>()?;
    let tbody = find(host, "tbody")?;
    let status = find(host, "#table-status")?;
    let header = find(host, "thead")?.dyn_into::<HtmlElement>()?;
    let table = find(host, "table")?.dyn_into::<HtmlElement>()?;
    let columns = [0, 1, 2].into_iter().map(|index| find(host, &format!("col[data-column='{index}']"))?.dyn_into::<HtmlElement>()).collect::<Result<Vec<_>, _>>()?;
    let handles = [0, 1, 2].into_iter().map(|index| find(host, &format!("[data-width='{index}']"))).collect::<Result<Vec<_>, _>>()?;
    let headings = [0, 1, 2].into_iter().map(|index| find(host, &format!("th[data-column='{index}']"))).collect::<Result<Vec<_>, _>>()?;
    let state = Rc::new(RefCell::new(Table {
        document: document.clone(), scroller: scroller.clone(), tbody, status: status.clone(), header,
        table, columns, handles: handles.clone(), headings, widths: WIDTHS, drag: None,
        pool: Vec::new(), order: (0..TOTAL).collect(), rates: (0..TOTAL).map(|i| ((i * 4919) % 8191) as u32 * 11).collect(),
        tick: 0, sorting: None, previous_window: None,
        top: find(host, "#table-top")?.dyn_into()?, bottom: find(host, "#table-bottom")?.dyn_into()?,
    }));
    let mut panel = Panel::new(window, document)?;
    for (column, initial) in WIDTHS.into_iter().enumerate() {
        state.borrow_mut().width(column, initial);
        let button = find(host, &format!("[data-sort='{column}']"))?;
        let table = state.clone();
        let out = status.clone();
        panel.on(&button, "click", move |_| report(table.borrow_mut().choose(column), &out))?;
        let handle = &handles[column];
        let table = state.clone();
        panel.on(handle, "keydown", move |event| {
            let key = event.unchecked_into::<KeyboardEvent>();
            let mut table = table.borrow_mut();
            let width = match key.key().as_str() {
                "ArrowLeft" => table.widths[column] - 8,
                "ArrowRight" => table.widths[column] + 8,
                "Home" => WIDTHS[column],
                _ => return,
            };
            table.width(column, width);
            key.prevent_default();
        })?;
        let table = state.clone();
        panel.on(handle, "dblclick", move |_| table.borrow_mut().width(column, initial))?;
    }
    let table = state.clone();
    panel.on(&scroller, "pointerdown", move |event| {
        let pointer = event.unchecked_into::<PointerEvent>();
        if pointer.button() != 0 || !pointer.is_primary() { return; }
        let column = pointer.target().and_then(|node| node.dyn_into::<Element>().ok())
            .and_then(|node| node.get_attribute("data-width"))
            .and_then(|value| value.parse::<usize>().ok());
        let Some(column) = column else { return; };
        let mut table = table.borrow_mut();
        if table.drag.is_some() { return; }
        let id = pointer.pointer_id();
        let _ = table.scroller.set_pointer_capture(id);
        table.drag = Some(WidthDrag {
            column,
            pointer: id,
            x: pointer.client_x(),
            width: table.widths[column],
        });
        pointer.prevent_default();
    })?;
    let table = state.clone();
    panel.on(window, "pointermove", move |event| {
        let pointer = event.unchecked_into::<PointerEvent>();
        let mut table = table.borrow_mut();
        let resizing = table.drag.as_ref().filter(|drag| drag.pointer == pointer.pointer_id())
            .map(|drag| (drag.column, drag.width + pointer.client_x() - drag.x));
        if let Some((column, width)) = resizing { table.width(column, width); }
    })?;
    for name in ["pointerup", "pointercancel", "lostpointercapture"] {
        let table = state.clone();
        panel.on(window, name, move |event| {
            let pointer = event.unchecked_into::<PointerEvent>().pointer_id();
            let mut table = table.borrow_mut();
            if table.drag.as_ref().is_some_and(|drag| drag.pointer == pointer) { table.drag = None; }
        })?;
    }
    let table = state.clone();
    let out = status.clone();
    panel.on(&scroller, "scroll", move |_| report(table.borrow_mut().render(), &out))?;
    let table = state.clone();
    let out = status.clone();
    panel.resize(&scroller, move || report(table.borrow_mut().render(), &out))?;
    let table = state.clone();
    let doc = document.clone();
    panel.every(1_000, move || { if !doc.hidden() { report(table.borrow_mut().live(), &status); } })?;
    state.borrow_mut().render()?;
    panel.publish();
    Ok(panel)
}
