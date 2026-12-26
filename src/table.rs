//! Tables: a grid of cells to type in, each with its own words, look and
//! color. Cells can be merged; rows and columns can be added, removed and
//! resized. Drawn by raster.rs, clicked and typed into by canvas.rs.

use eframe::egui::{self, Sense, Stroke, vec2};
use serde::{Deserialize, Serialize};

use crate::app::{Act, App};
use crate::model::{Content, Frame, Item, Rgba, Span, TextLook, VAlign};

pub const MOST_ROWS: usize = 60;
pub const MOST_COLS: usize = 20;
/// The smallest a row or column can be dragged to (inches).
pub const LEAST: f32 = 0.12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    #[serde(default)]
    pub text: String,
    pub look: TextLook,
    #[serde(default)]
    pub runs: Vec<Span>,
    pub fill: Rgba,
    /// Columns and rows this cell covers (more than 1 when merged). The
    /// cells underneath are kept, empty, so the grid stays regular.
    #[serde(default = "one")]
    pub across: usize,
    #[serde(default = "one")]
    pub down: usize,
}

fn one() -> usize {
    1
}

impl Cell {
    pub fn new(look: TextLook) -> Self {
        Self { text: String::new(), look, runs: Vec::new(), fill: Rgba::NONE, across: 1, down: 1 }
    }
}

/// Which grid lines are drawn (in the item's line color and thickness).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lines {
    #[default]
    All,
    Outside,
    /// Across only: above, below and between rows.
    Rows,
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Stored")]
pub struct Table {
    /// Widths and heights in proportion to each other; the item's frame
    /// sets the real size.
    pub cols: Vec<f32>,
    pub rows: Vec<f32>,
    /// Row by row, left to right.
    pub cells: Vec<Cell>,
    pub lines: Lines,
}

/// A table as it was saved; made sound when a project opens, so a damaged
/// file can't stop PrintCraft.
#[derive(Deserialize)]
struct Stored {
    cols: Vec<f32>,
    rows: Vec<f32>,
    cells: Vec<Cell>,
    #[serde(default)]
    lines: Lines,
}

impl From<Stored> for Table {
    fn from(s: Stored) -> Self {
        let sizes = |mut v: Vec<f32>, most: usize| {
            v.truncate(most);
            v.iter_mut().filter(|x| !x.is_finite() || **x <= 0.0).for_each(|x| *x = 1.0);
            if v.is_empty() { vec![1.0] } else { v }
        };
        let (cols, rows) = (sizes(s.cols, MOST_COLS), sizes(s.rows, MOST_ROWS));
        let mut t = Table { cols, rows, cells: s.cells, lines: s.lines };
        let look = t.cells.first().map(|c| c.look.clone()).unwrap_or_default();
        t.cells.resize(t.cols.len() * t.rows.len(), Cell::new(look));
        for i in 0..t.cells.len() {
            let (r, c) = t.place(i);
            t.cells[i].across = t.cells[i].across.clamp(1, t.cols.len() - c);
            t.cells[i].down = t.cells[i].down.clamp(1, t.rows.len() - r);
        }
        t
    }
}

/// A block of cells: first row, first column, last row, last column.
pub type Block = (usize, usize, usize, usize);

impl Table {
    pub fn new(rows: usize, cols: usize, look: TextLook) -> Self {
        let (rows, cols) = (rows.clamp(1, MOST_ROWS), cols.clamp(1, MOST_COLS));
        Self { cols: vec![1.0; cols], rows: vec![1.0; rows], cells: vec![Cell::new(look); rows * cols], lines: Lines::All }
    }

    pub fn index(&self, row: usize, col: usize) -> usize {
        row * self.cols.len() + col
    }

    /// Row and column of a cell.
    pub fn place(&self, i: usize) -> (usize, usize) {
        (i / self.cols.len(), i % self.cols.len())
    }

    /// For every place in the grid, the cell that shows there.
    pub fn owners(&self) -> Vec<usize> {
        let n = self.cells.len();
        let mut own: Vec<Option<usize>> = vec![None; n];
        for i in 0..n {
            if own[i].is_some() {
                continue; // under a merged cell
            }
            let (r, c) = self.place(i);
            for rr in r..(r + self.cells[i].down).min(self.rows.len()) {
                for cc in c..(c + self.cells[i].across).min(self.cols.len()) {
                    own[rr * self.cols.len() + cc].get_or_insert(i);
                }
            }
        }
        own.into_iter().enumerate().map(|(i, o)| o.unwrap_or(i)).collect()
    }

    /// Where the lines between columns (or rows) fall in `size`, ends included.
    fn edges(v: &[f32], size: f32) -> Vec<f32> {
        let total: f32 = v.iter().sum::<f32>().max(1e-6);
        let mut out = vec![0.0];
        let mut at = 0.0;
        for x in v {
            at += x;
            out.push(at / total * size);
        }
        out
    }
    pub fn xs(&self, w: f32) -> Vec<f32> {
        Self::edges(&self.cols, w)
    }
    pub fn ys(&self, h: f32) -> Vec<f32> {
        Self::edges(&self.rows, h)
    }

    /// A cell's place in a table `w` by `h`.
    pub fn cell_frame(&self, i: usize, w: f32, h: f32) -> Frame {
        let ((r, c), xs, ys) = (self.place(i), self.xs(w), self.ys(h));
        let cell = &self.cells[i];
        let (r1, c1) = ((r + cell.down).min(self.rows.len()), (c + cell.across).min(self.cols.len()));
        Frame::new(xs[c], ys[r], xs[c1] - xs[c], ys[r1] - ys[r])
    }

    /// The cell showing at a point.
    pub fn cell_at(&self, x: f32, y: f32, w: f32, h: f32) -> usize {
        let find = |e: &[f32], v: f32| e[1..e.len() - 1].iter().filter(|x| **x <= v).count();
        self.owners()[self.index(find(&self.ys(h), y), find(&self.xs(w), x))]
    }

    /// The line between two columns or rows at a point, if one is within
    /// `near`: (it runs up and down, its number).
    pub fn line_at(&self, x: f32, y: f32, w: f32, h: f32, near: f32) -> Option<(bool, usize)> {
        let owners = self.owners();
        let find = |e: &[f32], v: f32| (1..e.len() - 1).find(|k| (e[*k] - v).abs() <= near);
        let inside = |e: &[f32], v: f32| e[1..e.len() - 1].iter().filter(|x| **x <= v).count();
        let (xs, ys) = (self.xs(w), self.ys(h));
        let (row, col) = (inside(&ys, y), inside(&xs, x));
        if let Some(k) = find(&xs, x)
            && owners[self.index(row, k - 1)] != owners[self.index(row, k)]
        {
            return Some((true, k));
        }
        let k = find(&ys, y)?;
        (owners[self.index(k - 1, col)] != owners[self.index(k, col)]).then_some((false, k))
    }

    /// The block covering cells `a` and `b`, grown so no merged cell is cut.
    pub fn block(&self, a: usize, b: usize) -> Block {
        let last = self.cells.len() - 1;
        let ((ar, ac), (br, bc)) = (self.place(a.min(last)), self.place(b.min(last)));
        let (mut r0, mut c0, mut r1, mut c1) = (ar.min(br), ac.min(bc), ar.max(br), ac.max(bc));
        let owners = self.owners();
        loop {
            let was = (r0, c0, r1, c1);
            for r in was.0..=was.2 {
                for c in was.1..=was.3 {
                    let o = owners[self.index(r, c)];
                    let (or, oc) = self.place(o);
                    (r0, c0) = (r0.min(or), c0.min(oc));
                    r1 = r1.max((or + self.cells[o].down - 1).min(self.rows.len() - 1));
                    c1 = c1.max((oc + self.cells[o].across - 1).min(self.cols.len() - 1));
                }
            }
            if was == (r0, c0, r1, c1) {
                return was;
            }
        }
    }

    /// The cells showing in a block.
    pub fn in_block(&self, b: Block) -> Vec<usize> {
        let owners = self.owners();
        let mut v: Vec<usize> = (b.0..=b.2).flat_map(|r| (b.1..=b.3).map(move |c| (r, c))).map(|(r, c)| owners[self.index(r, c)]).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    pub fn insert_row(&mut self, at: usize) {
        if self.rows.len() >= MOST_ROWS {
            return;
        }
        let at = at.min(self.rows.len());
        let owners = self.owners();
        // like the row above (or the first row)
        let like = at.saturating_sub(1);
        let n = self.cols.len();
        let mut grow: Vec<usize> = Vec::new();
        let new: Vec<Cell> = (0..n)
            .map(|c| {
                if at > 0 && at < self.rows.len() && owners[self.index(at - 1, c)] == owners[self.index(at, c)] {
                    grow.push(owners[self.index(at, c)]);
                }
                let from = &self.cells[owners[self.index(like, c)]];
                Cell { fill: from.fill, ..Cell::new(from.look.clone()) }
            })
            .collect();
        grow.dedup();
        for g in grow {
            self.cells[g].down += 1;
        }
        self.rows.insert(at, self.rows[like]);
        self.cells.splice(at * n..at * n, new);
    }

    pub fn insert_col(&mut self, at: usize) {
        self.turn();
        if self.rows.len() < MOST_COLS {
            self.insert_row(at);
        }
        self.turn();
    }

    pub fn remove_rows(&mut self, first: usize, last: usize) {
        let last = last.min(self.rows.len() - 1);
        if first > last || last - first + 1 >= self.rows.len() {
            return;
        }
        for _ in first..=last {
            self.remove_row(first);
        }
    }

    fn remove_row(&mut self, at: usize) {
        let n = self.cols.len();
        let owners = self.owners();
        let mut seen = Vec::new();
        for c in 0..n {
            let o = owners[self.index(at, c)];
            if self.cells[o].down < 2 || seen.contains(&o) {
                continue;
            }
            seen.push(o);
            self.cells[o].down -= 1;
            if o == self.index(at, c) {
                // The merged cell starts in this row: it moves down one.
                let below = self.index(at + 1, c);
                self.cells[below] = self.cells[o].clone();
            }
        }
        self.cells.drain(at * n..(at + 1) * n);
        self.rows.remove(at);
    }

    pub fn remove_cols(&mut self, first: usize, last: usize) {
        self.turn();
        self.remove_rows(first, last);
        self.turn();
    }

    /// Rows become columns and columns rows, so both share one set of steps.
    fn turn(&mut self) {
        let (r, c) = (self.rows.len(), self.cols.len());
        let mut old: Vec<Option<Cell>> = std::mem::take(&mut self.cells).into_iter().map(Some).collect();
        for cc in 0..c {
            for rr in 0..r {
                let mut cell = old[rr * c + cc].take().expect("each cell moves once");
                std::mem::swap(&mut cell.across, &mut cell.down);
                self.cells.push(cell);
            }
        }
        std::mem::swap(&mut self.rows, &mut self.cols);
    }

    /// One cell in place of a block; their words follow each other.
    pub fn merge(&mut self, b: Block) {
        let cells = self.in_block(b);
        let words: Vec<String> = cells.iter().map(|i| self.cells[*i].text.trim_end().to_string()).filter(|t| !t.is_empty()).collect();
        // each paragraph brings its spacing and indents
        let paras: Vec<_> = cells
            .iter()
            .map(|i| &self.cells[*i])
            .filter(|c| !c.text.trim_end().is_empty())
            .flat_map(|c| (0..crate::paragraph::count(c.text.trim_end())).map(|k| c.look.para(k)))
            .collect();
        let keep = self.index(b.0, b.1);
        let one_text = words.len() <= 1 && !self.cells[keep].text.is_empty();
        for i in cells {
            let c = &mut self.cells[i];
            (c.across, c.down) = (1, 1);
            if i != keep {
                c.text.clear();
                c.runs.clear();
            }
        }
        let c = &mut self.cells[keep];
        if !one_text {
            c.text = words.join("\n");
            if !paras.is_empty() {
                c.look.set_paras(paras);
            }
            c.runs.retain(|r| r.end <= c.text.chars().count());
        }
        (c.across, c.down) = (b.3 - b.1 + 1, b.2 - b.0 + 1);
    }

    /// A merged cell back into single ones.
    pub fn split(&mut self, i: usize) {
        let (r, c) = self.place(i);
        let (like, across, down) = (self.cells[i].clone(), self.cells[i].across, self.cells[i].down);
        for rr in r..(r + down).min(self.rows.len()) {
            for cc in c..(c + across).min(self.cols.len()) {
                let k = self.index(rr, cc);
                if k != i {
                    self.cells[k] = Cell { fill: like.fill, ..Cell::new(like.look.clone()) };
                }
            }
        }
        (self.cells[i].across, self.cells[i].down) = (1, 1);
    }

    /// Moves the line between two columns (or rows) by `d`, in a table that
    /// is `size` wide (or tall).
    pub fn move_line(&mut self, vertical: bool, k: usize, d: f32, size: f32) {
        let v = if vertical { &mut self.cols } else { &mut self.rows };
        if k == 0 || k >= v.len() {
            return;
        }
        let unit = v.iter().sum::<f32>() / size.max(1e-6);
        let both = v[k - 1] + v[k];
        let least = (LEAST * unit).min(both / 2.0);
        let a = (v[k - 1] + d * unit).clamp(least, both - least);
        (v[k - 1], v[k]) = (a, both - a);
    }

    /// The cell after `i` (or before it), reading across then down.
    pub fn next(&self, i: usize, back: bool) -> Option<usize> {
        let owners = self.owners();
        let shows = |k: &usize| owners[*k] == *k;
        if back { (0..i).rev().find(shows) } else { (i + 1..self.cells.len()).find(shows) }
    }
}

/// Things to do to the chosen cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    RowAbove,
    RowBelow,
    ColumnLeft,
    ColumnRight,
    DeleteRows,
    DeleteColumns,
    Merge,
    Split,
    EvenRows,
    EvenColumns,
    /// Empty the chosen cells.
    Clear,
    DeleteTable,
    Lines(Lines),
}

/// The cells chosen in a table: first and last of a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub item: u64,
    pub from: usize,
    pub to: usize,
}

impl Item {
    pub fn table(&self) -> Option<&Table> {
        if let Content::Table(t) = &self.content { Some(t) } else { None }
    }
    pub fn table_mut(&mut self) -> Option<&mut Table> {
        if let Content::Table(t) = &mut self.content { Some(t) } else { None }
    }
}

impl App {
    /// The one table that's selected.
    pub fn chosen_table(&self) -> Option<(&Item, &Table)> {
        let it = self.first_selected().filter(|_| self.selected.len() == 1)?;
        Some((it, it.table()?))
    }

    /// The block of cells chosen in the selected table.
    pub fn chosen_block(&self) -> Option<Block> {
        let (it, t) = self.chosen_table()?;
        let p = self.cell_pick.filter(|p| p.item == it.id && p.from < t.cells.len() && p.to < t.cells.len())?;
        Some(t.block(p.from, p.to))
    }

    /// The cells a change applies to; None is all of them.
    pub fn cells_for(&self, id: u64) -> Option<Vec<usize>> {
        if self.editing.as_ref().is_some_and(|e| e.0 == id) {
            return self.edit_cell.map(|c| vec![c]);
        }
        let (_, t) = self.chosen_table().filter(|(it, _)| it.id == id)?;
        self.chosen_block().map(|b| t.in_block(b))
    }

    /// Start typing in a cell.
    pub fn edit_table_cell(&mut self, id: u64, cell: usize) {
        self.commit_edit();
        let Some(text) = self.item(id).and_then(|i| i.table()).and_then(|t| t.cells.get(cell)).map(|c| c.text.clone()) else { return };
        self.checkpoint();
        self.selected = vec![id];
        self.cell_pick = Some(Pick { item: id, from: cell, to: cell });
        self.edit_cell = Some(cell);
        self.edit_sel = None;
        self.editing = Some((id, text));
    }

    /// Tab and Shift+Tab while typing: the next or previous cell. Tab in
    /// the last cell adds a row.
    pub fn edit_next_cell(&mut self, back: bool) {
        let (Some((id, _)), Some(cell)) = (self.editing.clone(), self.edit_cell) else { return };
        let Some(t) = self.item(id).and_then(|i| i.table()) else { return };
        let next = t.next(cell, back);
        let rows = t.rows.len();
        match next {
            Some(n) => self.edit_table_cell(id, n),
            None if !back && rows < MOST_ROWS => {
                self.commit_edit();
                self.cell_pick = Some(Pick { item: id, from: cell, to: cell });
                self.checkpoint();
                self.change_table(id, |t| t.insert_row(rows));
                let first = self.item(id).and_then(|i| i.table()).map_or(0, |t| t.index(rows, 0));
                self.edit_table_cell(id, first);
            }
            None => {}
        }
    }

    /// Change a table, keeping its other rows and columns the size they were.
    fn change_table(&mut self, id: u64, f: impl FnOnce(&mut Table)) {
        let Some(it) = self.item_mut(id) else { return };
        let Some(t) = it.table_mut() else { return };
        let sum = |t: &Table| (t.cols.iter().sum::<f32>(), t.rows.iter().sum::<f32>());
        let was = sum(t);
        f(t);
        let now = sum(t);
        it.frame.w *= now.0 / was.0;
        it.frame.h *= now.1 / was.1;
    }

    /// Make rows tall enough for their words. Rows never shrink here.
    pub fn fit_rows(&mut self, id: u64) {
        let Some(it) = self.item(id) else { return };
        let Some(t) = it.table() else { return };
        let (w, h) = (it.frame.w, it.frame.h);
        let stroke = if it.stroke.is_clear() { 0.0 } else { it.stroke_pt };
        let owners = t.owners();
        let ys = t.ys(h);
        let mut tall: Vec<f32> = ys.windows(2).map(|y| y[1] - y[0]).collect();
        let was = tall.clone();
        for (i, c) in t.cells.iter().enumerate() {
            if owners[i] != i || c.text.is_empty() {
                continue;
            }
            let need = crate::raster::cell_height(c, t.cell_frame(i, w, h).w, stroke, &self.fonts);
            let (r, last) = (t.place(i).0, (t.place(i).0 + c.down).min(tall.len()) - 1);
            let have: f32 = tall[r..=last].iter().sum();
            // a merged cell's extra room comes from its last row
            if need > have + 0.002 {
                tall[last] += need - have;
            }
        }
        if tall != was
            && let Some(it) = self.item_mut(id)
        {
            it.frame.h = tall.iter().sum();
            if let Some(t) = it.table_mut() {
                t.rows = tall;
            }
        }
    }

    pub fn table_op_works(&self, op: Op) -> bool {
        let Some((it, t)) = self.chosen_table() else { return false };
        if it.locked {
            return false;
        }
        let b = self.chosen_block();
        match op {
            Op::Merge => b.is_some_and(|b| t.in_block(b).len() > 1),
            Op::Split => b.is_some_and(|b| t.in_block(b).iter().any(|i| t.cells[*i].across * t.cells[*i].down > 1)),
            Op::Clear => b.is_some(),
            Op::DeleteRows => b.is_some_and(|b| b.2 - b.0 + 1 < t.rows.len()),
            Op::DeleteColumns => b.is_some_and(|b| b.3 - b.1 + 1 < t.cols.len()),
            Op::RowAbove | Op::RowBelow => t.rows.len() < MOST_ROWS,
            Op::ColumnLeft | Op::ColumnRight => t.cols.len() < MOST_COLS,
            _ => true,
        }
    }

    pub fn why_no_table_op(&self, op: Op) -> &'static str {
        let Some((it, _)) = self.chosen_table() else { return "Click a table on the page first" };
        if it.locked {
            return "This table is locked: choose Lock / Unlock first";
        }
        match (op, self.chosen_block()) {
            (Op::Merge, _) => "Choose the cells to merge first: click one, then hold Shift and click another",
            (Op::Split, _) => "Click a merged cell first",
            (Op::RowAbove | Op::RowBelow | Op::ColumnLeft | Op::ColumnRight, _) => "This table is as big as tables can be",
            (Op::DeleteRows | Op::DeleteColumns, Some(_)) => "A table needs at least one row and column. To remove the whole table, choose Delete Table",
            _ => "Click a cell in the table first",
        }
    }

    pub fn table_op(&mut self, op: Op) {
        self.commit_edit();
        if !self.table_op_works(op) {
            return;
        }
        let Some((it, t)) = self.chosen_table() else { return };
        let id = it.id;
        // With no cell chosen, new rows and columns go at the ends.
        let chosen = self.chosen_block();
        let last = t.cells.len() - 1;
        let b = chosen.unwrap_or(if matches!(op, Op::RowAbove | Op::ColumnLeft) { t.block(0, 0) } else { t.block(last, last) });
        self.checkpoint();
        let mut pick = b;
        match op {
            Op::Merge => self.change_table(id, |t| t.merge(b)),
            Op::Split => self.change_table(id, |t| {
                for i in t.in_block(b) {
                    t.split(i);
                }
            }),
            Op::RowAbove => self.change_table(id, |t| t.insert_row(b.0)),
            Op::RowBelow => {
                self.change_table(id, |t| t.insert_row(b.2 + 1));
                pick = (b.2 + 1, b.1, b.2 + 1, b.1);
            }
            Op::ColumnLeft => self.change_table(id, |t| t.insert_col(b.1)),
            Op::ColumnRight => {
                self.change_table(id, |t| t.insert_col(b.3 + 1));
                pick = (b.0, b.3 + 1, b.0, b.3 + 1);
            }
            Op::DeleteRows => self.change_table(id, |t| t.remove_rows(b.0, b.2)),
            Op::DeleteColumns => self.change_table(id, |t| t.remove_cols(b.1, b.3)),
            Op::EvenRows => self.change_table(id, |t| {
                let each = t.rows.iter().sum::<f32>() / t.rows.len() as f32;
                t.rows.fill(each);
            }),
            Op::EvenColumns => self.change_table(id, |t| {
                let each = t.cols.iter().sum::<f32>() / t.cols.len() as f32;
                t.cols.fill(each);
            }),
            Op::Clear => self.change_table(id, |t| {
                for i in t.in_block(b) {
                    t.cells[i].text.clear();
                    t.cells[i].runs.clear();
                }
            }),
            Op::DeleteTable => self.page_mut().items.retain(|i| i.id != id),
            Op::Lines(l) => {
                self.change_table(id, |t| t.lines = l);
                if let Some(it) = self.item_mut(id)
                    && l != Lines::None
                {
                    if it.stroke.is_clear() {
                        it.stroke = Rgba::BLACK;
                    }
                    it.stroke_pt = it.stroke_pt.max(0.5);
                }
            }
        }
        // What's chosen stays in the table.
        if chosen.is_some()
            && let Some(t) = self.item(id).and_then(|i| i.table())
        {
            let (r, c) = (t.rows.len() - 1, t.cols.len() - 1);
            let deleted = matches!(op, Op::DeleteRows | Op::DeleteColumns);
            let from = t.index(pick.0.min(r), pick.1.min(c));
            let to = if deleted { from } else { t.index(pick.2.min(r), pick.3.min(c)) };
            self.cell_pick = Some(Pick { item: id, from, to });
        }
        self.fit_rows(id);
        if op == Op::DeleteTable {
            self.selected.clear();
        }
    }
}

// ------------------------------------------------------------ ready-made looks

pub const LOOKS: [&str; 6] = ["Plain grid", "Colored heading", "Striped rows", "Heading and stripes", "Lines across", "No lines"];

/// Dress a table in one of LOOKS. The words stay.
pub fn dress(it: &mut Item, which: usize, color: Rgba) {
    let color = if color.is_clear() { Rgba::hex("#2f6fb0") } else { color };
    let dark = 0.299 * color.0 as f32 + 0.587 * color.1 as f32 + 0.114 * color.2 as f32 <= 150.0;
    let (heading, stripes) = (matches!(which, 1 | 3), matches!(which, 2 | 3));
    let pale = crate::gradient::mix(color, Rgba::WHITE, 0.85);
    it.stroke = if which == 0 { Rgba::hex("#555555") } else { color };
    it.stroke_pt = 1.0;
    it.line_style = 0;
    let Some(t) = it.table_mut() else { return };
    t.lines = match which {
        4 => Lines::Rows,
        5 => Lines::None,
        _ => Lines::All,
    };
    for i in 0..t.cells.len() {
        let row = t.place(i).0;
        let c = &mut t.cells[i];
        let head = heading && row == 0;
        // Undo an earlier heading's light words.
        if row == 0 {
            c.look.bold = head;
            c.look.color = if head && dark { Rgba::WHITE } else { Rgba::BLACK };
            c.runs.iter_mut().for_each(|r| r.color = None);
        }
        c.fill = if head { color } else if stripes && (row + heading as usize) % 2 == 1 { pale } else { Rgba::NONE };
    }
}

/// The Insert Table window, and Table Look for a table that's there.
pub struct State {
    pub change: bool,
    pub rows: u32,
    pub cols: u32,
    pub look: usize,
    pub color: Rgba,
}

impl State {
    pub fn new(change: bool) -> Self {
        Self { change, rows: 4, cols: 3, look: 1, color: Rgba::hex("#2f6fb0") }
    }
}

pub fn window(ctx: &egui::Context, app: &mut App, st: &mut State, open: &mut bool, close: &mut bool) {
    if st.change && app.chosen_table().is_none() {
        *close = true;
        return;
    }
    let mut go = false;
    crate::dialogs::window(if st.change { "Table Look" } else { "Insert Table" }).live(st.change).open(open).resizable(false).show(ctx, |ui| {
        crate::phone::set_width(ui, 430.0);
        if !st.change {
            crate::widgets::heading(ui, "Size");
            size_picker(ui, st);
            ui.add_space(8.0);
            let rows = |ui: &mut egui::Ui, st: &mut State| crate::widgets::stepper(ui, &mut st.rows, 1, MOST_ROWS as u32, "Rows");
            let cols = |ui: &mut egui::Ui, st: &mut State| crate::widgets::stepper(ui, &mut st.cols, 1, MOST_COLS as u32, "Columns");
            if crate::phone::narrow(ui) {
                rows(ui, st);
                cols(ui, st);
            } else {
                ui.horizontal(|ui| {
                    rows(ui, st);
                    ui.add_space(18.0);
                    cols(ui, st);
                });
            }
            crate::widgets::hint(ui, "You can add and remove rows and columns later.");
            ui.add_space(16.0);
        }
        crate::widgets::heading(ui, "Look");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            let tile = crate::phone::tile_width(ui, 138.0);
            let tall = if crate::phone::narrow(ui) { 80.0 } else { 92.0 };
            for (k, name) in LOOKS.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(tile, tall), Sense::click());
                crate::widgets::chosen_tile(ui, r, 12.0, st.look == k, resp.hovered());
                look_picture(ui.painter(), egui::Rect::from_center_size(r.center() - vec2(0.0, 11.0), vec2(96.0, 48.0)), k, st.color);
                ui.painter().text(r.center_bottom() - vec2(0.0, 7.0), egui::Align2::CENTER_BOTTOM, *name, egui::FontId::proportional(12.5), ui.visuals().text_color());
                crate::widgets::named(&resp, egui::WidgetType::Button, Some(st.look == k), name);
                if resp.clicked() {
                    st.look = k;
                }
            }
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label("Color");
            ui.add_space(8.0);
            crate::dialogs::color_only(ui, &mut app.settings, &mut app.eyedropper, "table-color", &mut st.color);
        });
        let (ok, no) = crate::widgets::footer_end(ui, if st.change { "Use This Look" } else { "Insert Table" }, true, Some("Cancel"), |_| {});
        go = ok;
        *close |= no;
    });
    if !go {
        return;
    }
    *close = true;
    if st.change {
        app.commit_edit();
        app.checkpoint();
        let id = app.selected[0];
        if let Some(it) = app.item_mut(id) {
            dress(it, st.look, st.color);
        }
        app.fit_rows(id);
        return;
    }
    let (rows, cols) = (st.rows as usize, st.cols as usize);
    let look = TextLook { size: 12.0, valign: VAlign::Middle, color: Rgba::BLACK, ..Default::default() };
    let (w, h) = ((cols as f32 * 1.5).min(app.doc.width * 0.85), (rows as f32 * 0.36).min(app.doc.height * 0.85));
    let id = app.add_item(w, h, Content::Table(Box::new(Table::new(rows, cols, look))));
    if let Some(it) = app.item_mut(id) {
        dress(it, st.look, st.color);
    }
    // Inserting is one step to undo; typing begins another.
    app.edit_table_cell(id, 0);
}

/// Squares to sweep across: 8 columns by 6 rows. Click to choose the size.
fn size_picker(ui: &mut egui::Ui, st: &mut State) {
    // On a phone wider for fingers, but not taller: the buttons need to show.
    let step = vec2(if crate::phone::narrow(ui) { ((ui.available_width() - 110.0) / 8.0).min(36.0) } else { 26.0 }, 26.0);
    let (r, resp) = ui.allocate_exact_size(vec2(8.0, 6.0) * step, Sense::click());
    crate::widgets::named(&resp, egui::WidgetType::Button, None, "Table size");
    let over = resp.hover_pos().map(|p| ((((p.y - r.top()) / step.y) as u32 + 1).min(6), (((p.x - r.left()) / step.x) as u32 + 1).min(8)));
    if resp.clicked()
        && let Some((rows, cols)) = resp.interact_pointer_pos().map(|p| ((((p.y - r.top()) / step.y) as u32 + 1).min(6), (((p.x - r.left()) / step.x) as u32 + 1).min(8)))
    {
        (st.rows, st.cols) = (rows, cols);
    }
    let (rows, cols) = over.unwrap_or((st.rows, st.cols));
    let pal = crate::theme::palette(crate::widgets::look(ui));
    let t = crate::theme::tones(crate::widgets::look(ui));
    for y in 0..6 {
        for x in 0..8 {
            let cell = egui::Rect::from_min_size(r.min + vec2(x as f32, y as f32) * step, step - vec2(4.0, 4.0));
            let on = y < rows && x < cols;
            ui.painter().rect_filled(cell, 4.0, if on { pal.accent } else { t.button });
        }
    }
    let words = format!("{cols} × {rows}");
    ui.painter().text(r.right_top() + vec2(14.0, 0.0), egui::Align2::LEFT_TOP, words, egui::FontId::new(18.0, egui::FontFamily::Name(crate::fonts::UI_BOLD.into())), pal.text);
    ui.painter().text(r.right_top() + vec2(14.0, 26.0), egui::Align2::LEFT_TOP, "columns × rows", egui::FontId::proportional(13.0), pal.muted);
}

fn look_picture(p: &egui::Painter, r: egui::Rect, which: usize, color: Rgba) {
    let mut it = Item::new(0, Frame::new(0.0, 0.0, 1.0, 1.0), Content::Table(Box::new(Table::new(4, 3, TextLook::default()))));
    dress(&mut it, which, color);
    p.rect_filled(r, 0.0, egui::Color32::WHITE);
    let line = Stroke::new(1.0, crate::colors::c32(it.stroke));
    let Some(t) = it.table() else { return };
    for (i, c) in t.cells.iter().enumerate() {
        let f = t.cell_frame(i, r.width(), r.height());
        let cell = egui::Rect::from_min_size(r.min + vec2(f.x, f.y), vec2(f.w, f.h));
        if !c.fill.is_clear() {
            p.rect_filled(cell, 0.0, crate::colors::c32(c.fill));
        }
        // a gray stroke for the words
        let mid = cell.left_center() + vec2(5.0, 0.0);
        p.line_segment([mid, mid + vec2(f.w * 0.5, 0.0)], Stroke::new(2.0, crate::colors::c32(c.look.color).gamma_multiply(0.45)));
        if t.lines == Lines::All {
            p.rect_stroke(cell, 0.0, line, egui::StrokeKind::Middle);
        }
    }
    if t.lines == Lines::Rows {
        for y in t.ys(r.height()) {
            p.line_segment([r.left_top() + vec2(0.0, y), r.right_top() + vec2(0.0, y)], line);
        }
    }
}

/// The Table menu; also on the bar over a selected table, and its
/// right-click menu.
pub fn menu(ui: &mut egui::Ui, app: &App, out: &mut Option<Act>) {
    let mut entry = |ui: &mut egui::Ui, words: &str, act: Act| {
        let mut r = ui.add_enabled(app.enabled(&act), egui::Button::new(words));
        if let Some(why) = app.why_disabled(&act) {
            r = r.on_disabled_hover_text(why);
        }
        if r.clicked() {
            *out = Some(act);
            ui.close();
        }
    };
    for (words, op) in [("Add Row Above", Op::RowAbove), ("Add Row Below", Op::RowBelow), ("Add Column Left", Op::ColumnLeft), ("Add Column Right", Op::ColumnRight)] {
        entry(ui, words, Act::Table(op));
    }
    ui.separator();
    for (words, op) in [("Delete Rows", Op::DeleteRows), ("Delete Columns", Op::DeleteColumns)] {
        entry(ui, words, Act::Table(op));
    }
    ui.separator();
    for (words, op) in [("Merge Cells", Op::Merge), ("Split Cell", Op::Split), ("Clear Cells", Op::Clear)] {
        entry(ui, words, Act::Table(op));
    }
    ui.separator();
    for (words, op) in [("Make Rows Even", Op::EvenRows), ("Make Columns Even", Op::EvenColumns)] {
        entry(ui, words, Act::Table(op));
    }
    ui.menu_button("Lines", |ui| {
        for (words, l) in [("All", Lines::All), ("Outside Only", Lines::Outside), ("Across Only", Lines::Rows), ("None", Lines::None)] {
            entry(ui, words, Act::Table(Op::Lines(l)));
        }
    });
    entry(ui, "Table Look...", Act::TableLook);
    ui.separator();
    entry(ui, "Delete Table", Act::Table(Op::DeleteTable));
}

/// The hint shown while a table is selected.
pub fn hint(app: &App) -> Option<&'static str> {
    app.chosen_table()?;
    Some(if app.editing.is_some() { "Tab goes to the next cell; in the last one it adds a row. Press Esc when done." } else { "Click a cell to type in it. Shift+click another to choose several. Drag a line to resize." })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table whose cells hold their own number.
    fn numbered(rows: usize, cols: usize) -> Table {
        let mut t = Table::new(rows, cols, TextLook::default());
        for (i, c) in t.cells.iter_mut().enumerate() {
            c.text = i.to_string();
        }
        t
    }
    fn words(t: &Table) -> Vec<&str> {
        t.cells.iter().map(|c| c.text.as_str()).collect()
    }
    fn sound(t: &Table) {
        assert_eq!(t.cells.len(), t.rows.len() * t.cols.len());
        for (i, c) in t.cells.iter().enumerate() {
            let (r, k) = t.place(i);
            assert!(r + c.down <= t.rows.len() && k + c.across <= t.cols.len(), "cell {i} reaches outside");
        }
    }

    #[test]
    fn rows_and_columns_come_and_go() {
        let mut t = numbered(2, 2);
        t.insert_row(1);
        assert_eq!(words(&t), ["0", "1", "", "", "2", "3"]);
        t.insert_col(0);
        assert_eq!(words(&t), ["", "0", "1", "", "", "", "", "2", "3"]);
        t.remove_cols(0, 0);
        t.remove_rows(1, 1);
        assert_eq!(words(&t), ["0", "1", "2", "3"]);
        // The last row and column stay.
        t.remove_rows(0, 1);
        assert_eq!(t.rows.len(), 2);
        sound(&t);
    }

    #[test]
    fn merged_cells_survive_changes() {
        let mut t = numbered(4, 3);
        t.merge((1, 0, 2, 1));
        sound(&t);
        assert_eq!(t.cells[3].text, "3\n4\n6\n7");
        assert_eq!((t.cells[3].across, t.cells[3].down), (2, 2));
        assert_eq!(t.owners()[7], 3);
        // A block touching it takes in all of it.
        assert_eq!(t.block(7, 8), (1, 0, 2, 2));
        // A row added through the middle makes it taller.
        t.insert_row(2);
        assert_eq!((t.cells[3].across, t.cells[3].down), (2, 3));
        // Removing its first row moves it down, words and all.
        t.remove_rows(1, 1);
        assert_eq!((t.cells[3].text.as_str(), t.cells[3].down), ("3\n4\n6\n7", 2));
        t.remove_cols(0, 0);
        sound(&t);
        assert_eq!((t.cells[2].text.as_str(), t.cells[2].across, t.cells[2].down), ("3\n4\n6\n7", 1, 2));
        t.split(2);
        assert!(t.cells.iter().all(|c| c.across == 1 && c.down == 1));
    }

    #[test]
    fn finds_cells_and_lines() {
        let mut t = numbered(2, 2);
        t.cols = vec![1.0, 3.0];
        assert_eq!((t.cell_at(0.9, 0.1, 4.0, 2.0), t.cell_at(1.1, 1.5, 4.0, 2.0)), (0, 3));
        assert_eq!(t.cell_at(-5.0, 99.0, 4.0, 2.0), 2);
        assert_eq!(t.line_at(1.02, 0.5, 4.0, 2.0, 0.05), Some((true, 1)));
        assert_eq!(t.line_at(2.0, 0.98, 4.0, 2.0, 0.05), Some((false, 1)));
        assert_eq!(t.line_at(2.0, 0.5, 4.0, 2.0, 0.05), None);
        t.move_line(true, 1, 1.0, 4.0);
        assert!((t.xs(4.0)[1] - 2.0).abs() < 1e-4);
        t.move_line(true, 1, 99.0, 4.0);
        assert!((t.xs(4.0)[1] - (4.0 - LEAST)).abs() < 1e-3);
        t.merge((0, 0, 1, 1));
        assert_eq!(t.line_at(2.0, 1.0, 4.0, 2.0, 0.5), None);
    }

    #[test]
    fn damaged_tables_open() {
        let look = serde_json::to_string(&TextLook::default()).unwrap();
        let text = format!(r#"{{"cols":[1.0,-2.0],"rows":[],"cells":[{{"text":"a","look":{look},"fill":[0,0,0,0],"across":9,"down":0}}]}}"#);
        let t: Table = serde_json::from_str(&text).unwrap();
        sound(&t);
        assert_eq!((t.cols.clone(), t.rows.clone(), t.cells[0].across, t.cells[0].down), (vec![1.0, 1.0], vec![1.0], 2, 1));
        let again: Table = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(t, again);
    }
}
