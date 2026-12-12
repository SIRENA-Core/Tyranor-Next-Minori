//! 从素材和游戏数据推导子目录界面（路线选择、`ask\` 确认页、回想版面）的按钮与脚本。
//!
//! 不按作品名写死：
//! - 按钮区域从 `*Over.png` 推导。白底或透明底的按钮拼图，取与底色（边框上最多的颜色）不同的连通区域；
//!   整屏高亮图，取与底图有差异的连通区域。
//! - 按钮对应的脚本从游戏目录的 exe 里推：exe 数据段里连续的、指向 `.sc` 文件名的指针数组就是原程序的脚本表；
//!   同样项数的矩形表（int32 左上右下）给出“第几项对应画面上哪一块”。
//! - 没有 exe 时退回按脚本命名规律推（`<前缀><路线字母><编号>.sc`、回想脚本列表）。

use crate::vfs::Image;

pub type Rect = [f32; 4];

/// 推导时把图分成 4x4 像素的小块，按小块的平均差异判断“画了东西”。
const TILE: u32 = 4;
/// 相距不超过这么多逻辑像素的区域合并成一块（字母、碎片拼成一个按钮）。
const MERGE_GAP: f32 = 6.0;
/// 小于这个面积（逻辑像素²）的区域当作杂点。
const MIN_AREA: f32 = 1024.0;
/// 依次尝试的差异阈值（0..255）；取第一个得到预期块数的阈值。
const THRESHOLDS: [f32; 8] = [8.0, 12.0, 16.0, 20.0, 24.0, 32.0, 48.0, 64.0];
/// 按钮拼图里“画了东西”的小块超过这个比例，就不是拼图而是整屏高亮图。
const SHEET_MAX_COVERAGE: f32 = 0.6;

fn px(img: &Image, x: u32, y: u32) -> [f32; 4] {
    let i = ((y * img.w + x) * 4) as usize;
    let a = img.rgba[i + 3] as f32;
    let k = a / 255.0;
    [img.rgba[i] as f32 * k, img.rgba[i + 1] as f32 * k, img.rgba[i + 2] as f32 * k, a]
}
fn pdiff(a: [f32; 4], b: [f32; 4]) -> f32 {
    (0..4).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max)
}

/// 底色：图边框上出现最多的颜色（按钮可能贴着某个角画）。
fn border_color(img: &Image) -> [f32; 4] {
    let mut counts: std::collections::HashMap<[u8; 4], u32> = std::collections::HashMap::new();
    let mut add = |x: u32, y: u32| {
        let i = ((y * img.w + x) * 4) as usize;
        let mut c = [0u8; 4];
        c.copy_from_slice(&img.rgba[i..i + 4]);
        if c[3] == 0 {
            c = [0; 4];
        }
        *counts.entry(c).or_default() += 1;
    };
    for x in 0..img.w {
        add(x, 0);
        add(x, img.h - 1);
    }
    for y in 0..img.h {
        add(0, y);
        add(img.w - 1, y);
    }
    let c = counts.into_iter().max_by_key(|(c, n)| (*n, *c)).map(|(c, _)| c).unwrap_or([0; 4]);
    let k = c[3] as f32 / 255.0;
    [c[0] as f32 * k, c[1] as f32 * k, c[2] as f32 * k, c[3] as f32]
}

/// 每个小块的平均差异。`reference` 为 None 时与底色（`border_color`）比较。
struct DiffGrid {
    cols: u32,
    rows: u32,
    cell: Vec<f32>,
    /// 一个小块对应的逻辑像素宽高。
    sx: f32,
    sy: f32,
}
impl DiffGrid {
    fn new(img: &Image, reference: Option<&Image>) -> Option<Self> {
        if img.w == 0 || img.h == 0 || img.rgba.len() < (img.w * img.h * 4) as usize {
            return None;
        }
        if let Some(r) = reference {
            if r.w != img.w || r.h != img.h || r.rgba.len() < img.rgba.len() {
                return None;
            }
        }
        let (cols, rows) = (img.w / TILE, img.h / TILE);
        let corner = border_color(img);
        let mut cell = vec![0.0; (cols * rows) as usize];
        for ty in 0..rows {
            for tx in 0..cols {
                let mut sum = 0.0;
                for y in ty * TILE..(ty + 1) * TILE {
                    for x in tx * TILE..(tx + 1) * TILE {
                        let other = reference.map_or(corner, |r| px(r, x, y));
                        sum += pdiff(px(img, x, y), other);
                    }
                }
                cell[(ty * cols + tx) as usize] = sum / (TILE * TILE) as f32;
            }
        }
        let sx = TILE as f32 * img.logical_w.max(1.0) / img.w as f32;
        let sy = TILE as f32 * img.logical_h.max(1.0) / img.h as f32;
        Some(Self { cols, rows, cell, sx, sy })
    }
    fn coverage(&self, threshold: f32) -> f32 {
        self.cell.iter().filter(|&&v| v > threshold).count() as f32 / self.cell.len().max(1) as f32
    }
    /// 超过阈值的小块的 4 连通区域（逻辑坐标），合并相邻区域并去掉杂点。
    fn regions(&self, threshold: f32) -> Vec<Rect> {
        self.regions_min(threshold, MIN_AREA)
    }
    fn regions_min(&self, threshold: f32, min_area: f32) -> Vec<Rect> {
        let (cols, rows) = (self.cols as usize, self.rows as usize);
        let mut seen = vec![false; cols * rows];
        let mut boxes = Vec::new();
        for start in 0..cols * rows {
            if seen[start] || self.cell[start] <= threshold {
                continue;
            }
            seen[start] = true;
            let mut stack = vec![start];
            let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
            while let Some(i) = stack.pop() {
                let (x, y) = (i % cols, i / cols);
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
                let mut push = |j: usize| {
                    if !seen[j] && self.cell[j] > threshold {
                        seen[j] = true;
                        stack.push(j);
                    }
                };
                if x > 0 {
                    push(i - 1);
                }
                if x + 1 < cols {
                    push(i + 1);
                }
                if y > 0 {
                    push(i - cols);
                }
                if y + 1 < rows {
                    push(i + cols);
                }
            }
            boxes.push([
                x0 as f32 * self.sx,
                y0 as f32 * self.sy,
                (x1 + 1) as f32 * self.sx,
                (y1 + 1) as f32 * self.sy,
            ]);
        }
        let mut merged = merge_near(boxes, MERGE_GAP);
        merged.retain(|r| area(*r) >= min_area);
        merged
    }
}

fn area(r: Rect) -> f32 {
    (r[2] - r[0]) * (r[3] - r[1])
}
fn union(a: Rect, b: Rect) -> Rect {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}
fn center_in(r: Rect, outer: Rect) -> bool {
    let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
    cx >= outer[0] && cx < outer[2] && cy >= outer[1] && cy < outer[3]
}
fn merge_by(mut boxes: Vec<Rect>, near: impl Fn(Rect, Rect) -> bool) -> Vec<Rect> {
    loop {
        let mut changed = false;
        'outer: for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                if near(boxes[i], boxes[j]) {
                    boxes[i] = union(boxes[i], boxes[j]);
                    boxes.swap_remove(j);
                    changed = true;
                    break 'outer;
                }
            }
        }
        if !changed {
            return boxes;
        }
    }
}
fn merge_near(boxes: Vec<Rect>, gap: f32) -> Vec<Rect> {
    merge_by(boxes, |a, b| a[0] - gap < b[2] && b[0] - gap < a[2] && a[1] - gap < b[3] && b[1] - gap < a[3])
}
/// 横向重叠超过较窄一方一半的区域并成一列（竖条里与底图相同的部分会把高亮切成几段）。
fn merge_columns(boxes: Vec<Rect>) -> Vec<Rect> {
    merge_by(boxes, |a, b| {
        let overlap = a[2].min(b[2]) - a[0].max(b[0]);
        overlap > 0.5 * (a[2] - a[0]).min(b[2] - b[0])
    })
}

/// 按阅读顺序排：先按行（纵向有重叠算同一行），行内从左到右。
pub fn reading_order(rects: &mut [Rect]) {
    rects.sort_by(|a, b| {
        let same_row = a[1] < b[3] && b[1] < a[3];
        if same_row {
            a[0].total_cmp(&b[0])
        } else {
            a[1].total_cmp(&b[1])
        }
    });
}
/// 按列排：左缘相差 16 像素以内算同一列，列内从上到下。
pub fn column_order(rects: &mut [Rect]) {
    rects.sort_by(|a, b| {
        if (a[0] - b[0]).abs() <= 16.0 {
            a[1].total_cmp(&b[1])
        } else {
            a[0].total_cmp(&b[0])
        }
    });
}

/// 按钮拼图（白底或透明底上只画按钮）里的各个按钮；不是拼图时返回 None。
pub fn sheet_regions(over: &Image) -> Option<Vec<Rect>> {
    let grid = DiffGrid::new(over, None)?;
    if grid.coverage(24.0) > SHEET_MAX_COVERAGE {
        return None;
    }
    let regions = grid.regions(24.0);
    (!regions.is_empty()).then_some(regions)
}

/// 整屏高亮图与底图相比得到恰好 `expected` 块时的各块。
pub fn regions_with_count(over: &Image, base: &Image, expected: usize) -> Option<Vec<Rect>> {
    let grid = DiffGrid::new(over, Some(base))?;
    THRESHOLDS.iter().map(|&t| grid.regions(t)).find(|r| r.len() == expected)
}

/// `ask\` 确认页的按钮，按阅读顺序。第一个是“继续”一侧，最后一个是“返回／另一选项”一侧。
///
/// 有 `*Blur.png`（各按钮的常态图）时，只保留底图上已经画着常态按钮的那些：
/// 其余按钮属于要满足条件才出现的选项。
pub fn ask_buttons(over: &Image, base: &Image, blur: Option<&Image>) -> Option<Vec<Rect>> {
    let mut buttons = match sheet_regions(over) {
        Some(r) => r,
        None => {
            let grid = DiffGrid::new(over, Some(base))?;
            grid.regions(20.0)
        }
    };
    if let Some(blur) = blur {
        let shown: Vec<Rect> = buttons.iter().copied().filter(|r| same_fraction(base, blur, *r) >= 0.8).collect();
        if !shown.is_empty() {
            buttons = shown;
        }
    }
    reading_order(&mut buttons);
    (!buttons.is_empty()).then_some(buttons)
}
/// 区域内两张图几乎相同（差异 < 16）的像素比例。
fn same_fraction(a: &Image, b: &Image, r: Rect) -> f32 {
    if a.w != b.w || a.h != b.h || a.w == 0 {
        return 0.0;
    }
    let sx = a.w as f32 / a.logical_w.max(1.0);
    let sy = a.h as f32 / a.logical_h.max(1.0);
    let (x0, y0) = ((r[0] * sx) as u32, (r[1] * sy) as u32);
    let (x1, y1) = (((r[2] * sx) as u32).min(a.w), ((r[3] * sy) as u32).min(a.h));
    let (mut same, mut total) = (0u32, 0u32);
    for y in y0..y1 {
        for x in x0..x1 {
            total += 1;
            if pdiff(px(a, x, y), px(b, x, y)) < 16.0 {
                same += 1;
            }
        }
    }
    same as f32 / total.max(1) as f32
}

/// 路线选择页上一排 `expected` 根竖条（从左到右）。竖条顶边对齐、宽度相近；
/// 高亮只出现在立绘以外的部分，所以先按列合并，再把一排统一成同样的上下边。
pub fn route_bars(over: &Image, base: &Image, expected: usize) -> Option<Vec<Rect>> {
    if expected == 0 {
        return None;
    }
    let grid = DiffGrid::new(over, Some(base))?;
    for t in THRESHOLDS {
        let columns = merge_columns(grid.regions(t));
        for anchor in &columns {
            let mut row: Vec<Rect> = columns
                .iter()
                .copied()
                .filter(|r| {
                    let w = r[2] - r[0];
                    let aw = anchor[2] - anchor[0];
                    (r[1] - anchor[1]).abs() <= 12.0 && (w - aw).abs() <= 0.25 * aw
                })
                .collect();
            if row.len() != expected {
                continue;
            }
            let top = row.iter().map(|r| r[1]).fold(f32::MAX, f32::min);
            let bottom = row.iter().map(|r| r[3]).fold(0.0, f32::max);
            for r in &mut row {
                r[1] = top;
                r[3] = bottom;
            }
            row.sort_by(|a, b| a[0].total_cmp(&b[0]));
            return Some(row);
        }
    }
    None
}

/// exe 脚本表里的一项（只认游戏里确实存在的脚本）。`bang` 是原程序加在名字前的 `!` 标记。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableEntry {
    pub bang: bool,
    pub script: String,
}

/// PE 文件里虚拟地址到文件偏移的换算。
struct PeMap {
    image_base: u64,
    pointer: usize,
    /// (虚拟地址, 虚拟大小, 文件偏移, 文件内大小)
    sections: Vec<(u64, u64, usize, usize)>,
}
impl PeMap {
    fn parse(exe: &[u8]) -> Option<Self> {
        let u16_at = |o: usize| exe.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
        let u32_at = |o: usize| exe.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        if exe.get(0..2)? != b"MZ" {
            return None;
        }
        let pe = u32_at(0x3c)? as usize;
        if exe.get(pe..pe + 4)? != b"PE\0\0" {
            return None;
        }
        let count = u16_at(pe + 6)? as usize;
        let opt = pe + 24;
        let opt_size = u16_at(pe + 20)? as usize;
        let (image_base, pointer) = match u16_at(opt)? {
            0x10b => (u32_at(opt + 28)? as u64, 4),
            0x20b => (u32_at(opt + 24)? as u64 | (u32_at(opt + 28)? as u64) << 32, 8),
            _ => return None,
        };
        let sections = (0..count)
            .filter_map(|k| {
                let h = opt + opt_size + k * 40;
                Some((u32_at(h + 12)? as u64, u32_at(h + 8)? as u64, u32_at(h + 20)? as usize, u32_at(h + 16)? as usize))
            })
            .collect();
        Some(Self { image_base, pointer, sections })
    }
    fn offset(&self, va: u64) -> Option<usize> {
        let rva = va.checked_sub(self.image_base)?;
        self.sections.iter().find_map(|&(v, vsize, raw, rsize)| {
            let d = rva.checked_sub(v)?;
            (d < vsize.max(rsize as u64) && (d as usize) < rsize).then(|| raw + d as usize)
        })
    }
}

/// exe 里的脚本表：连续的指针，每个都指向一个游戏里存在的 `.sc` 文件名（可带 `!`）。只保留 2 项以上的表。
pub fn script_tables(exe: &[u8], scripts: &[String]) -> Vec<Vec<TableEntry>> {
    let Some(pe) = PeMap::parse(exe) else { return Vec::new() };
    let find = |name: &str| scripts.iter().find(|s| s.eq_ignore_ascii_case(name)).cloned();
    let entry_at = |o: usize| -> Option<TableEntry> {
        let bytes = exe.get(o..o + pe.pointer)?;
        let va = bytes.iter().rev().fold(0u64, |acc, &b| acc << 8 | b as u64);
        let start = pe.offset(va)?;
        let len = exe.get(start..)?.iter().take(64).position(|&b| b == 0)?;
        let text = std::str::from_utf8(&exe[start..start + len]).ok()?;
        if !text.to_ascii_lowercase().ends_with(".sc") {
            return None;
        }
        let bang = text.starts_with('!');
        Some(TableEntry { bang, script: find(text.trim_start_matches('!'))? })
    };
    let mut tables = Vec::new();
    for (raw, size) in pe.sections.iter().map(|s| (s.2, s.3)) {
        let mut current: Vec<TableEntry> = Vec::new();
        let mut o = raw;
        while o + pe.pointer <= (raw + size).min(exe.len()) {
            match entry_at(o) {
                Some(e) => current.push(e),
                None => {
                    if current.len() >= 2 {
                        tables.push(std::mem::take(&mut current));
                    }
                    current.clear();
                }
            }
            o += pe.pointer;
        }
        if current.len() >= 2 {
            tables.push(current);
        }
    }
    tables
}

/// 在 exe 里找一张由 `n` 个矩形（int32 左、上、右、下）组成的表，每个矩形与推导出的某一块
/// （各不相同）互相包含对方中心。返回第 k 项对应 `targets` 的下标。
pub fn find_rect_table(exe: &[u8], targets: &[Rect], n: usize) -> Option<Vec<usize>> {
    if n < 2 || n > targets.len() || exe.len() < n * 16 {
        return None;
    }
    let read = |o: usize| i32::from_le_bytes([exe[o], exe[o + 1], exe[o + 2], exe[o + 3]]) as f32;
    let quad = |o: usize| -> Option<Rect> {
        let r = [read(o), read(o + 4), read(o + 8), read(o + 12)];
        (r[0] >= 0.0 && r[1] >= 0.0 && r[0] < r[2] && r[1] < r[3] && r[2] <= 8192.0 && r[3] <= 8192.0).then_some(r)
    };
    let matches = |q: Rect, t: Rect| center_in(q, t) && center_in(t, q);
    let mut offset = 0;
    while offset + n * 16 <= exe.len() {
        let mut order = Vec::with_capacity(n);
        for k in 0..n {
            let Some(q) = quad(offset + k * 16) else { break };
            let Some(j) = (0..targets.len()).find(|&j| !order.contains(&j) && matches(q, targets[j])) else { break };
            order.push(j);
        }
        if order.len() == n {
            return Some(order);
        }
        offset += 4;
    }
    None
}

/// 推导出的路线选择数据，按原程序的路线顺序。
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub hit: Rect,
    /// 从头开始的脚本。
    pub script: String,
    /// 有体验版内容可跳过时，跳过后的脚本。
    pub skip_script: Option<String>,
}

fn stem_letters(name: &str) -> &str {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    stem.trim_end_matches(|c: char| c.is_ascii_digit())
}

/// exe 里的路线脚本表：同样长度的两张表，一张全部带 `!`（从头开始），
/// 另一张不带（跳过体验版内容之后），逐项去掉末尾编号后同名。
pub fn route_tables(tables: &[Vec<TableEntry>], is_recall: impl Fn(&str) -> bool) -> Option<(Vec<String>, Vec<Option<String>>)> {
    let fresh = tables.iter().find(|t| t.iter().all(|e| e.bang && !is_recall(&e.script)))?;
    let starts: Vec<String> = fresh.iter().map(|e| e.script.clone()).collect();
    let skips = tables
        .iter()
        .find(|t| {
            t.len() == fresh.len()
                && t.iter().all(|e| !e.bang)
                && t.iter().zip(fresh).all(|(a, b)| stem_letters(&a.script).eq_ignore_ascii_case(stem_letters(&b.script)))
        })
        .map(|t| {
            t.iter()
                .zip(&starts)
                .map(|(e, s)| (!e.script.eq_ignore_ascii_case(s)).then(|| e.script.clone()))
                .collect()
        })
        .unwrap_or_else(|| vec![None; starts.len()]);
    Some((starts, skips))
}

/// 没有 exe 时按命名推路线：`<前缀><路线字母><编号>.sc`，同一前缀下有 `count` 个字母的那组。
/// 每条路线取编号最小的脚本开始；最小编号是 00（体验版收录部分）时，跳过后从下一个编号开始。
pub fn routes_by_name(scripts: &[String], count: usize) -> Option<(Vec<String>, Vec<Option<String>>)> {
    use std::collections::BTreeMap;
    let mut groups: BTreeMap<String, BTreeMap<char, Vec<(u32, String)>>> = BTreeMap::new();
    for s in scripts {
        let lower = s.to_ascii_lowercase();
        let Some(stem) = lower.strip_suffix(".sc") else { continue };
        let digits = stem.len() - stem.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 || digits == stem.len() {
            continue;
        }
        let (head, num) = stem.split_at(stem.len() - digits);
        let Some(letter) = head.chars().last().filter(|c| c.is_ascii_alphabetic()) else { continue };
        let prefix = &head[..head.len() - 1];
        if prefix.is_empty() || !prefix.chars().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        groups.entry(prefix.to_owned()).or_default().entry(letter).or_default().push((num.parse().unwrap_or(u32::MAX), s.clone()));
    }
    let routes = groups.into_values().find(|g| g.len() == count)?;
    let mut starts = Vec::new();
    let mut skips = Vec::new();
    for mut list in routes.into_values() {
        list.sort();
        starts.push(list[0].1.clone());
        skips.push((list[0].0 == 0 && list.len() > 1).then(|| list[1].1.clone()));
    }
    Some((starts, skips))
}

/// 推导出的回想版面：各块与对应脚本，以及 EXIT。
#[derive(Debug, Clone, PartialEq)]
pub struct RecallBoard {
    pub slots: Vec<(Rect, String)>,
    pub exit: Rect,
}

/// exe 里的回想脚本表：恰好包含游戏全部回想脚本、各一次的那一张
/// （只列出一部分的表是别的用途，例如前奏诗 exe 里的两项表）。
pub fn recall_table(tables: &[Vec<TableEntry>], scripts: &[String], is_recall: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let all = scripts.iter().filter(|s| is_recall(s)).count();
    tables
        .iter()
        .find(|t| {
            t.len() == all
                && t.iter().all(|e| is_recall(&e.script))
                && t.iter().enumerate().all(|(i, e)| !t[..i].iter().any(|o| o.script.eq_ignore_ascii_case(&e.script)))
        })
        .map(|t| t.iter().map(|e| e.script.clone()).collect())
}

/// 把推导出的 `scripts.len() + 1` 块分给各脚本和 EXIT。`order` 是 exe 矩形表给出的对应关系；
/// 没有时按列排（左上到右下），面积最小的一块当作 EXIT。
pub fn assign_recall(mut regions: Vec<Rect>, scripts: &[String], order: Option<Vec<usize>>) -> Option<RecallBoard> {
    if regions.len() != scripts.len() + 1 {
        return None;
    }
    if let Some(order) = order.filter(|o| o.len() == scripts.len()) {
        let exit_index = (0..regions.len()).find(|i| !order.contains(i))?;
        let slots = order.iter().zip(scripts).map(|(&i, s)| (regions[i], s.clone())).collect();
        return Some(RecallBoard { slots, exit: regions[exit_index] });
    }
    let exit_index = (0..regions.len()).min_by(|&a, &b| area(regions[a]).total_cmp(&area(regions[b])))?;
    let exit = regions.remove(exit_index);
    column_order(&mut regions);
    Some(RecallBoard { slots: regions.into_iter().zip(scripts.iter().cloned()).collect(), exit })
}

/// 小图（按钮的悬停图）在整屏底图上的位置。底图上画着同一个按钮的常态（颜色不同），
/// 所以在悬停图不透明的像素上比较亮度的归一化相关。整图对不上时（常态与悬停的排版略有不同，
/// 例如图标与文字的间距），只用最大的一组不透明列（通常是图标）来定位。`exclude` 内（文字区）不找。
pub fn locate_template(template: &Image, base: &Image, exclude: Option<Rect>) -> Option<Rect> {
    let (tw, th, bw, bh) = (template.w, template.h, base.w, base.h);
    if tw == 0 || th == 0 || tw > bw || th > bh {
        return None;
    }
    let lum = |r: u8, g: u8, b: u8| r as f32 * 0.3 + g as f32 * 0.59 + b as f32 * 0.11;
    let base_lum: Vec<f32> = base
        .rgba
        .chunks_exact(4)
        .map(|p| lum(p[0], p[1], p[2]) * p[3] as f32 / 255.0)
        .collect();
    let opaque: Vec<(u32, u32, f32)> = (0..th)
        .flat_map(|y| (0..tw).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let i = ((y * tw + x) * 4) as usize;
            let p = &template.rgba[i..i + 4];
            (p[3] > 128).then(|| (x, y, lum(p[0], p[1], p[2])))
        })
        .collect();
    let sx = base.logical_w.max(1.0) / bw as f32;
    let sy = base.logical_h.max(1.0) / bh as f32;
    let excluded = |ox: u32, oy: u32| {
        exclude.is_some_and(|r| {
            let (cx, cy) = ((ox as f32 + tw as f32 / 2.0) * sx, (oy as f32 + th as f32 / 2.0) * sy);
            cx >= r[0] && cx < r[2] && cy >= r[1] && cy < r[3]
        })
    };
    // 在 `pixels` 上算模板放在 (ox, oy) 时的归一化相关。
    let ncc = |pixels: &[(u32, u32, f32)], ox: u32, oy: u32| -> f32 {
        let n = pixels.len() as f32;
        let (mut st, mut sb, mut stt, mut sbb, mut stb) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for &(x, y, t) in pixels {
            let b = base_lum[((oy + y) * bw + ox + x) as usize];
            st += t;
            sb += b;
            stt += t * t;
            sbb += b * b;
            stb += t * b;
        }
        let cov = stb - st * sb / n;
        let vt = stt - st * st / n;
        let vb = sbb - sb * sb / n;
        if vt <= 1e-3 || vb <= 1e-3 {
            return -1.0;
        }
        cov / (vt * vb).sqrt()
    };
    let search = |pixels: &[(u32, u32, f32)]| -> (f32, u32, u32) {
        if pixels.len() < 16 {
            return (-1.0, 0, 0);
        }
        let coarse: Vec<_> = pixels.iter().copied().filter(|p| p.0 % 2 == 0 && p.1 % 2 == 0).collect();
        let mut best = (-2.0, 0, 0);
        for oy in (0..=bh - th).step_by(2) {
            for ox in (0..=bw - tw).step_by(2) {
                if excluded(ox, oy) {
                    continue;
                }
                let c = ncc(&coarse, ox, oy);
                if c > best.0 {
                    best = (c, ox, oy);
                }
            }
        }
        let (_, cx, cy) = best;
        let mut fine = (-2.0, cx, cy);
        for oy in cy.saturating_sub(2)..=(cy + 2).min(bh - th) {
            for ox in cx.saturating_sub(2)..=(cx + 2).min(bw - tw) {
                let c = ncc(pixels, ox, oy);
                if c > fine.0 {
                    fine = (c, ox, oy);
                }
            }
        }
        fine
    };
    let rect = |ox: u32, oy: u32| [ox as f32 * sx, oy as f32 * sy, (ox + tw) as f32 * sx, (oy + th) as f32 * sy];
    let whole = search(&opaque);
    if whole.0 >= 0.45 {
        return Some(rect(whole.1, whole.2));
    }
    // 按全透明的列把不透明部分分组，取像素最多的一组。
    let mut groups: Vec<(u32, u32, usize)> = Vec::new();
    let mut col_count = vec![0usize; tw as usize];
    for p in &opaque {
        col_count[p.0 as usize] += 1;
    }
    let mut x = 0;
    while x < tw {
        if col_count[x as usize] == 0 {
            x += 1;
            continue;
        }
        let start = x;
        let mut n = 0;
        while x < tw && col_count[x as usize] > 0 {
            n += col_count[x as usize];
            x += 1;
        }
        groups.push((start, x, n));
    }
    let (g0, g1, _) = groups.into_iter().max_by_key(|g| g.2)?;
    let part: Vec<_> = opaque.iter().copied().filter(|p| p.0 >= g0 && p.0 < g1).collect();
    if part.len() == opaque.len() {
        return None;
    }
    let found = search(&part);
    (found.0 >= 0.8).then(|| rect(found.1, found.2))
}

/// 整屏底图中央那块颜色连成一片的面板：从中心向四周找到颜色明显变化处，再往里收 `inset`。
pub fn center_panel(base: &Image, inset: f32) -> Option<Rect> {
    let (w, h) = (base.w, base.h);
    if w < 8 || h < 8 {
        return None;
    }
    let (cx, cy) = (w / 2, h / 2);
    let c = px(base, cx, cy);
    if c[3] < 128.0 {
        return None;
    }
    let same = |x: u32, y: u32| pdiff(px(base, x, y), c) < 24.0;
    let left = (0..cx).rev().find(|&x| !same(x, cy)).map_or(0, |x| x + 1);
    let right = (cx..w).find(|&x| !same(x, cy)).unwrap_or(w);
    let top = (0..cy).rev().find(|&y| !same(cx, y)).map_or(0, |y| y + 1);
    let bottom = (cy..h).find(|&y| !same(cx, y)).unwrap_or(h);
    let sx = base.logical_w.max(1.0) / w as f32;
    let sy = base.logical_h.max(1.0) / h as f32;
    let r = [left as f32 * sx + inset, top as f32 * sy + inset, right as f32 * sx - inset, bottom as f32 * sy - inset];
    (r[2] - r[0] > 64.0 && r[3] - r[1] > 64.0).then_some(r)
}

/// 截取底图的一块（逻辑坐标），用于在局部范围里找按钮。
fn crop(img: &Image, r: Rect) -> Option<(Image, f32, f32)> {
    let sx = img.w as f32 / img.logical_w.max(1.0);
    let sy = img.h as f32 / img.logical_h.max(1.0);
    let x0 = (r[0].max(0.0) * sx) as u32;
    let y0 = (r[1].max(0.0) * sy) as u32;
    let x1 = ((r[2] * sx) as u32).min(img.w);
    let y1 = ((r[3] * sy) as u32).min(img.h);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (w, h) = (x1 - x0, y1 - y0);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in y0..y1 {
        let start = ((y * img.w + x0) * 4) as usize;
        rgba.extend_from_slice(&img.rgba[start..start + (w * 4) as usize]);
    }
    let out = Image { w, h, logical_w: w as f32 / sx, logical_h: h as f32 / sy, offsets: [0; 4], rgba };
    Some((out, x0 as f32 / sx, y0 as f32 / sy))
}
/// 在底图的 `region` 范围内找小图（见 `locate_template`）。
pub fn locate_template_in(template: &Image, base: &Image, region: Rect) -> Option<Rect> {
    let (part, ox, oy) = crop(base, region)?;
    let r = locate_template(template, &part, None)?;
    Some([r[0] + ox, r[1] + oy, r[2] + ox, r[3] + oy])
}

/// 设置页底图上的滑轨：明亮、低饱和度的横条（容许刻度标记造成的小间隙），宽 ≥150、高 ≥10。
pub fn slider_tracks(base: &Image) -> Vec<Rect> {
    let (w, h) = (base.w, base.h);
    let bright = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        let p = &base.rgba[i..i + 3];
        let (mn, mx) = (p.iter().min().copied().unwrap_or(0), p.iter().max().copied().unwrap_or(0));
        mn >= 170 && mx - mn <= 40
    };
    let mut tracks: Vec<[u32; 4]> = Vec::new();
    for y in 0..h {
        let mut x = 0;
        while x < w {
            if !bright(x, y) {
                x += 1;
                continue;
            }
            let (start, mut end, mut gap) = (x, x, 0);
            while x < w && gap <= 8 {
                if bright(x, y) {
                    end = x;
                    gap = 0;
                } else {
                    gap += 1;
                }
                x += 1;
            }
            if end + 1 - start >= 150 {
                let run = (start, end + 1);
                match tracks.iter_mut().find(|t| t[3] + 1 == y && t[0].abs_diff(run.0) < 10 && t[2].abs_diff(run.1) < 10) {
                    Some(t) => t[3] = y,
                    None => tracks.push([run.0, y, run.1, y]),
                }
            }
        }
    }
    let sx = base.logical_w.max(1.0) / w as f32;
    let sy = base.logical_h.max(1.0) / h as f32;
    tracks
        .into_iter()
        .filter(|t| t[3] - t[1] >= 10)
        .map(|t| [t[0] as f32 * sx, t[1] as f32 * sy, t[2] as f32 * sx, (t[3] + 1) as f32 * sy])
        .collect()
}

/// `region` 内与 `color` 相近（各通道差 < 40）的圆点中心，直径 14..40；按列排（左缘相差 20 以内算同一列）。
pub fn color_dots(base: &Image, color: [u8; 3], region: Rect) -> Vec<(f32, f32)> {
    let Some((part, ox, oy)) = crop(base, region) else { return Vec::new() };
    let mut probe = part.clone();
    // 把相近颜色的像素标成不透明，其余透明，再按连通区域找圆点。
    for p in probe.rgba.chunks_exact_mut(4) {
        let near = (0..3).all(|c| (p[c] as i32 - color[c] as i32).abs() < 40);
        p.copy_from_slice(if near { &[255, 255, 255, 255] } else { &[0, 0, 0, 0] });
    }
    let Some(grid) = DiffGrid::new(&probe, None) else { return Vec::new() };
    let mut dots: Vec<Rect> = grid
        .regions_min(128.0, 0.0)
        .into_iter()
        .filter(|r| (14.0..=40.0).contains(&(r[2] - r[0])) && (14.0..=40.0).contains(&(r[3] - r[1])))
        .collect();
    dots.sort_by(|a, b| {
        if (a[0] - b[0]).abs() <= 20.0 {
            a[1].total_cmp(&b[1])
        } else {
            a[0].total_cmp(&b[0])
        }
    });
    dots.into_iter().map(|r| ((r[0] + r[2]) / 2.0 + ox, (r[1] + r[3]) / 2.0 + oy)).collect()
}

const NON_VOICE_WORDS: &[&str] = &[
    "ok", "up", "no", "on", "off", "yes", "auto", "skip", "back", "next", "prev", "left", "right",
    "down", "save", "load", "font", "none", "null", "true", "false", "test", "mode", "bgm", "se",
    "hse", "cls", "vol", "pan", "mov", "sys", "scr", "bg", "st", "log", "end", "set", "get", "add",
    "del", "new", "exit", "menu", "help", "info", "warn", "err", "play", "stop", "mute", "wait",
    "fade", "show", "hide", "draw", "text", "char", "page", "line", "file", "path", "dir", "png",
    "wav", "ogg", "avi", "paz", "sav", "txt", "exe", "dll", "dat", "bin",
];

/// 从原程序 PE 数据段扫描角色配音前缀指针表（连续指向 2..=6 字节小写 ASCII 串的指针，包含 `"etc"`）。
/// 当 `voice_prefixes` 非空时（来自 `voice.paz` 条目名），要求表中非 `"etc"` 项至少有两项且过半命中。
pub fn voice_prefix_table(
    exe: &[u8],
    voice_prefixes: &std::collections::HashSet<String>,
) -> Option<Vec<String>> {
    let pe = PeMap::parse(exe)?;
    let read_short = |o: usize| -> Option<String> {
        let bytes = exe.get(o..o + pe.pointer)?;
        let va = bytes.iter().rev().fold(0u64, |acc, &b| acc << 8 | b as u64);
        let start = pe.offset(va)?;
        let len = exe.get(start..)?.iter().take(16).position(|&b| b == 0)?;
        if !(2..=6).contains(&len) {
            return None;
        }
        let s = std::str::from_utf8(&exe[start..start + len]).ok()?;
        if !s.bytes().all(|b| b.is_ascii_lowercase()) {
            return None;
        }
        if s != "etc" && NON_VOICE_WORDS.contains(&s) {
            return None;
        }
        Some(s.to_string())
    };

    let mut best: Option<(usize, usize, Vec<String>)> = None;
    let mut consider = |run: &mut Vec<String>| {
        if !(4..=32).contains(&run.len()) || !run.iter().any(|s| s == "etc") {
            run.clear();
            return;
        }
        // 表中不应有重复键。
        let unique: std::collections::HashSet<&str> = run.iter().map(String::as_str).collect();
        if unique.len() != run.len() {
            run.clear();
            return;
        }
        let named = run.len() - 1;
        let hits = if voice_prefixes.is_empty() {
            named
        } else {
            run.iter().filter(|s| s.as_str() != "etc" && voice_prefixes.contains(*s)).count()
        };
        let min_hits = if voice_prefixes.is_empty() { 3 } else { 2.max((named + 1) / 2) };
        if hits >= min_hits {
            let candidate = (hits, run.len(), std::mem::take(run));
            let better = best
                .as_ref()
                .is_none_or(|b| (candidate.0, candidate.1) > (b.0, b.1));
            if better {
                best = Some(candidate);
            }
        }
        run.clear();
    };

    for (raw, size) in pe.sections.iter().map(|s| (s.2, s.3)) {
        let mut run: Vec<String> = Vec::new();
        let mut o = raw;
        let end = (raw + size).min(exe.len());
        while o + pe.pointer <= end {
            match read_short(o) {
                Some(s) => {
                    if run.contains(&s) {
                        consider(&mut run);
                    }
                    run.push(s);
                }
                None => consider(&mut run),
            }
            o += pe.pointer;
        }
        consider(&mut run);
    }
    best.map(|(_, _, list)| list)
}

/// 通用推导当前作品的角色配音开关前缀列表：
/// 1. 优先从游戏目录可执行文件 PE 表读取原程序定义（顺序与设置页底图严格一致）；
/// 2. 无可执行文件或 PE 加壳无法扫出时，从 `voice.paz` 条目名统计非 `"etc"` 高频前缀并附 `"etc"`；
/// 3. 均不可用时返回空（由调用方按位置兜底）。
pub fn derive_voice_keys(executables: &[Vec<u8>], voice_entries: &[String]) -> Vec<String> {
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for entry in voice_entries {
        if let Some(prefix) = crate::settings::voice_file_prefix(entry) {
            *counts.entry(prefix).or_default() += 1;
        }
    }
    let voice_prefixes: std::collections::HashSet<String> = counts.keys().cloned().collect();
    for exe in executables {
        if let Some(table) = voice_prefix_table(exe, &voice_prefixes) {
            return table;
        }
    }
    if counts.is_empty() {
        return Vec::new();
    }
    let has_etc = counts.remove("etc").is_some();
    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut out: Vec<String> = ranked.into_iter().take(31).map(|(k, _)| k).collect();
    if has_etc || !out.is_empty() {
        out.push("etc".to_string());
    }
    out
}

/// 在扁平 `configBase.png` 指定区域内通用检测所有 14x14 / 15x15 亮细框勾选框。
/// 利用四条边框相对紧邻内圈与紧邻外圈（含投影）的局部亮度跳变，对亮/暗底图均稳健。
/// 返回按列聚类（左列到右列）、每列按 y 升序排列的逻辑坐标方框左上角 `(bx, by)`。
pub fn flat_voice_checkboxes(base: &Image, region: Rect) -> Vec<Vec<(f32, f32)>> {
    if base.w < 24 || base.h < 24 || base.rgba.len() < (base.w * base.h * 4) as usize {
        return Vec::new();
    }
    let (w, h) = (base.w as usize, base.h as usize);
    let sx = base.w as f32 / base.logical_w.max(1.0);
    let sy = base.h as f32 / base.logical_h.max(1.0);
    let x0 = ((region[0] * sx).floor() as isize).clamp(2, (w as isize) - 18) as usize;
    let y0 = ((region[1] * sy).floor() as isize).clamp(2, (h as isize) - 18) as usize;
    let x1 = ((region[2] * sx).ceil() as isize).clamp(x0 as isize, (w as isize) - 18) as usize;
    let y1 = ((region[3] * sy).ceil() as isize).clamp(y0 as isize, (h as isize) - 18) as usize;

    let lum = |x: usize, y: usize| -> f32 {
        let i = (y * w + x) * 4;
        let r = base.rgba[i] as f32;
        let g = base.rgba[i + 1] as f32;
        let b = base.rgba[i + 2] as f32;
        r * 0.299 + g * 0.587 + b * 0.114
    };

    let mut cands: Vec<(f32, usize, usize)> = Vec::new();
    for by in y0..y1 {
        for bx in x0..x1 {
            let mut best: Option<(f32, usize, usize)> = None;
            for sz in [15usize, 14] {
                if bx + sz + 2 > w || by + sz + 2 > h {
                    continue;
                }
                let span = (sz - 2) as f32;
                let inner_span = (sz - 4) as f32;
                let (mut top_b, mut bot_b, mut lef_b, mut rig_b) = (0.0f32, 0.0, 0.0, 0.0);
                let mut border_min = 255.0f32;
                for i in 1..sz - 1 {
                    let t = lum(bx + i, by);
                    let b = lum(bx + i, by + sz - 1);
                    let l = lum(bx, by + i);
                    let r = lum(bx + sz - 1, by + i);
                    top_b += t;
                    bot_b += b;
                    lef_b += l;
                    rig_b += r;
                    border_min = border_min.min(t).min(b).min(l).min(r);
                }
                if border_min < 120.0 {
                    continue;
                }
                top_b /= span;
                bot_b /= span;
                lef_b /= span;
                rig_b /= span;
                if top_b.min(bot_b).min(lef_b).min(rig_b) < 155.0 {
                    continue;
                }

                let (mut top_in, mut bot_in, mut lef_in, mut rig_in) = (0.0f32, 0.0, 0.0, 0.0);
                for i in 2..sz - 2 {
                    top_in += lum(bx + i, by + 1).min(lum(bx + i, by + 2));
                    bot_in += lum(bx + i, by + sz - 2).min(lum(bx + i, by + sz - 3));
                    lef_in += lum(bx + 1, by + i).min(lum(bx + 2, by + i));
                    rig_in += lum(bx + sz - 2, by + i).min(lum(bx + sz - 3, by + i));
                }
                top_in /= inner_span;
                bot_in /= inner_span;
                lef_in /= inner_span;
                rig_in /= inner_span;
                let in_diffs = [top_b - top_in, bot_b - bot_in, lef_b - lef_in, rig_b - rig_in];
                if in_diffs.into_iter().fold(f32::MAX, f32::min) < 12.0 {
                    continue;
                }

                let (mut top_out, mut bot_out, mut lef_out, mut rig_out) = (0.0f32, 0.0, 0.0, 0.0);
                for i in 1..sz - 1 {
                    top_out += lum(bx + i, by - 1).min(lum(bx + i, by - 2));
                    lef_out += lum(bx - 1, by + i).min(lum(bx - 2, by + i));
                    bot_out += lum(bx + i, by + sz).min(lum(bx + i, by + sz + 1));
                    rig_out += lum(bx + sz, by + i).min(lum(bx + sz + 1, by + i));
                }
                top_out /= span;
                lef_out /= span;
                bot_out /= span;
                rig_out /= span;
                let out_diffs = [top_b - top_out, bot_b - bot_out, lef_b - lef_out, rig_b - rig_out];
                if out_diffs.into_iter().fold(f32::MAX, f32::min) < 12.0 {
                    continue;
                }
                let score: f32 = in_diffs.into_iter().sum::<f32>() + out_diffs.into_iter().sum::<f32>();
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, bx, by));
                }
            }
            if let Some(hit) = best {
                cands.push(hit);
            }
        }
    }

    cands.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept: Vec<(usize, usize)> = Vec::new();
    for &(_, bx, by) in &cands {
        if kept.iter().all(|&(kx, ky)| bx.abs_diff(kx) > 12 || by.abs_diff(ky) > 12) {
            kept.push((bx, by));
        }
    }
    kept.sort_by_key(|&(bx, by)| (bx, by));

    let inv_x = 1.0 / sx;
    let inv_y = 1.0 / sy;
    let mut cols: Vec<Vec<(f32, f32)>> = Vec::new();
    for (bx, by) in kept {
        let pt = (bx as f32 * inv_x, by as f32 * inv_y);
        if let Some(last) = cols.last_mut().filter(|c| (pt.0 - c[0].0).abs() <= 6.0) {
            last.push(pt);
        } else {
            cols.push(vec![pt]);
        }
    }
    for col in &mut cols {
        col.sort_by(|a, b| a.1.total_cmp(&b.1));
    }
    cols
}

/// 从扁平 `configBase.png` 推导角色配音勾选框的绘制坐标与点击矩形（按版式角色顺序排列）。
pub fn derive_flat_voice_rows(
    base: &Image,
    layout: crate::config::ConfigLayout,
) -> Option<crate::config::FlatVoiceRows> {
    use crate::config::ConfigLayout;
    let region = match layout {
        ConfigLayout::Hd => [555.0, 415.0, 810.0, 600.0],
        ConfigLayout::Standard => [655.0, 360.0, 900.0, 540.0],
        ConfigLayout::Classic => [550.0, 355.0, 795.0, 548.0],
        ConfigLayout::Subdir => return None,
    };
    let cols = flat_voice_checkboxes(base, region);
    let total: usize = cols.iter().map(Vec::len).sum();
    if total < 2 {
        return None;
    }

    // 计算统一行高步长，用于生成紧致且不越界（不碰到 OK/CANCEL）的点击热区。
    let mut min_dy = f32::MAX;
    for col in &cols {
        for pair in col.windows(2) {
            let dy = pair[1].1 - pair[0].1;
            if dy > 8.0 && dy < min_dy {
                min_dy = dy;
            }
        }
    }
    let step = if min_dy.is_finite() { min_dy } else { 32.0 };
    let half_pad = ((step - 15.0) * 0.5).clamp(2.0, 11.0);

    // 按各版式原程序角色表顺序重排 (col_idx, row_idx)：
    // - HD：列优先（先左列自上而下，再右列自上而下）；
    // - Standard：行优先（每行从左到右）；
    // - Classic：两列等长按行优先（ef latter 5+5），左列比右列多 1 时先左前 m 项、再右 m 项、末项为左列底项（ef first 4+3）。
    let mut indices: Vec<(usize, usize)> = Vec::with_capacity(total);
    match layout {
        ConfigLayout::Hd => {
            for (ci, col) in cols.iter().enumerate() {
                for ri in 0..col.len() {
                    indices.push((ci, ri));
                }
            }
        }
        ConfigLayout::Standard => {
            let max_rows = cols.iter().map(Vec::len).max().unwrap_or(0);
            for ri in 0..max_rows {
                for (ci, col) in cols.iter().enumerate() {
                    if ri < col.len() {
                        indices.push((ci, ri));
                    }
                }
            }
        }
        ConfigLayout::Classic => {
            if cols.len() == 2 && cols[0].len() == cols[1].len() + 1 {
                let m = cols[1].len();
                for ri in 0..m {
                    indices.push((0, ri));
                }
                for ri in 0..m {
                    indices.push((1, ri));
                }
                indices.push((0, m));
            } else {
                let max_rows = cols.iter().map(Vec::len).max().unwrap_or(0);
                for ri in 0..max_rows {
                    for (ci, col) in cols.iter().enumerate() {
                        if ri < col.len() {
                            indices.push((ci, ri));
                        }
                    }
                }
            }
        }
        ConfigLayout::Subdir => return None,
    }

    let mut checks = Vec::with_capacity(indices.len());
    let mut hits = Vec::with_capacity(indices.len());
    for (ci, ri) in indices {
        let (bx, by) = cols[ci][ri];
        checks.push((bx - 1.0, by - 12.0));
        let x0 = (bx - 4.0).max(region[0]);
        let x1 = if ci + 1 < cols.len() {
            (cols[ci + 1][0].0 - 4.0).max(x0 + 24.0)
        } else {
            region[2]
        };
        let y0 = (by - half_pad).max(region[1]);
        let y1 = (by + 15.0 + half_pad).min(region[3]);
        hits.push([x0, y0, x1, y1]);
    }
    Some(crate::config::FlatVoiceRows { checks, hits })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(w: u32, h: u32, fill: [u8; 4]) -> Image {
        Image { w, h, logical_w: w as f32, logical_h: h as f32, offsets: [0; 4], rgba: fill.repeat((w * h) as usize) }
    }
    fn paint(img: &mut Image, r: [u32; 4], c: [u8; 4]) {
        for y in r[1]..r[3] {
            for x in r[0]..r[2] {
                let i = ((y * img.w + x) * 4) as usize;
                img.rgba[i..i + 4].copy_from_slice(&c);
            }
        }
    }
    fn close(a: Rect, b: [f32; 4]) -> bool {
        (0..4).all(|i| (a[i] - b[i]).abs() <= 4.0)
    }

    #[test]
    fn sheet_buttons_are_found_on_a_plain_background_in_reading_order() {
        let mut over = image(320, 180, [255, 255, 255, 255]);
        paint(&mut over, [200, 100, 300, 160], [10, 120, 200, 255]);
        paint(&mut over, [20, 100, 120, 160], [10, 120, 200, 255]);
        let base = image(320, 180, [0, 0, 0, 255]);
        let b = ask_buttons(&over, &base, None).unwrap();
        assert_eq!(b.len(), 2);
        assert!(close(b[0], [20.0, 100.0, 120.0, 160.0]) && close(b[1], [200.0, 100.0, 300.0, 160.0]), "{b:?}");
    }

    #[test]
    fn ask_keeps_only_buttons_already_drawn_on_the_base() {
        let mut over = image(320, 180, [255, 255, 255, 255]);
        let mut blur = image(320, 180, [255, 255, 255, 255]);
        let mut base = image(320, 180, [40, 80, 160, 255]);
        for r in [[0, 0, 80, 60], [240, 0, 320, 60], [120, 120, 200, 180]] {
            paint(&mut over, r, [250, 250, 90, 255]);
            paint(&mut blur, r, [90, 90, 90, 255]);
        }
        // 底图上只画着第一个和第三个按钮的常态。
        paint(&mut base, [0, 0, 80, 60], [90, 90, 90, 255]);
        paint(&mut base, [120, 120, 200, 180], [90, 90, 90, 255]);
        let b = ask_buttons(&over, &base, Some(&blur)).unwrap();
        assert_eq!(b.len(), 2, "{b:?}");
        assert!(close(b[0], [0.0, 0.0, 80.0, 60.0]) && close(b[1], [120.0, 120.0, 200.0, 180.0]), "{b:?}");
    }

    #[test]
    fn full_screen_highlight_is_compared_with_the_base_and_merged() {
        let base = image(400, 240, [60, 30, 30, 255]);
        let mut over = base.clone();
        paint(&mut over, [20, 20, 120, 200], [200, 160, 160, 255]);
        paint(&mut over, [140, 20, 240, 100], [200, 160, 160, 255]);
        paint(&mut over, [140, 110, 240, 200], [200, 160, 160, 255]);
        // EXIT 由几个分开的字母组成，间隔很小，应合成一块。
        for x in [300u32, 320, 340, 360] {
            paint(&mut over, [x, 200, x + 16, 232], [250, 230, 80, 255]);
        }
        paint(&mut over, [380, 0, 382, 2], [255, 255, 255, 255]);
        let r = regions_with_count(&over, &base, 4).unwrap();
        let board = assign_recall(r, &["a.sc".into(), "b.sc".into(), "c.sc".into()], None).unwrap();
        assert!(close(board.exit, [300.0, 200.0, 376.0, 232.0]), "{board:?}");
        assert_eq!(board.slots[0].1, "a.sc");
        assert!(close(board.slots[1].0, [140.0, 20.0, 240.0, 100.0]));
        assert!(close(board.slots[2].0, [140.0, 108.0, 240.0, 200.0]));
    }

    #[test]
    fn route_bars_are_rebuilt_from_fragments_into_one_aligned_row() {
        let base = image(640, 360, [230, 230, 230, 255]);
        let mut over = base.clone();
        for (i, x) in [100u32, 220, 340].into_iter().enumerate() {
            // 每根竖条只有立绘以外的部分有高亮，切成上下几段，下沿也不齐。
            paint(&mut over, [x, 60, x + 90, 120], [90, 220, 230, 255]);
            paint(&mut over, [x + 60, 150, x + 90, 250 + i as u32 * 20], [90, 220, 230, 255]);
        }
        // 左边一条更高、顶边不同的“START”装饰不属于这一排。
        paint(&mut over, [20, 40, 80, 360], [250, 120, 60, 255]);
        let bars = route_bars(&over, &base, 3).unwrap();
        assert_eq!(bars.len(), 3);
        assert!(close(bars[0], [100.0, 60.0, 190.0, 292.0]), "{bars:?}");
        assert!(bars.iter().all(|b| b[1] == bars[0][1] && b[3] == bars[0][3]));
    }

    #[test]
    fn hover_images_are_located_on_the_base_by_outline() {
        let mut base = image(200, 120, [0, 0, 0, 0]);
        paint(&mut base, [20, 20, 180, 100], [120, 90, 90, 255]);
        let mut button = image(16, 24, [0, 0, 0, 0]);
        // 亮、暗、亮三段，加一个暗点。
        paint(&mut button, [2, 2, 14, 22], [250, 220, 40, 255]);
        paint(&mut button, [2, 9, 14, 15], [60, 40, 10, 255]);
        paint(&mut button, [4, 18, 8, 21], [40, 40, 40, 255]);
        // 底图右上角画着同样图案、颜色偏暗的常态按钮。
        paint(&mut base, [182, 6, 194, 26], [200, 160, 30, 255]);
        paint(&mut base, [182, 13, 194, 19], [50, 30, 10, 255]);
        paint(&mut base, [184, 22, 188, 25], [30, 30, 30, 255]);
        let panel = center_panel(&base, 4.0).unwrap();
        assert!(close(panel, [24.0, 24.0, 176.0, 96.0]), "{panel:?}");
        let r = locate_template(&button, &base, Some(panel)).unwrap();
        assert!(close(r, [180.0, 4.0, 196.0, 28.0]), "{r:?}");
        let mut other = image(16, 24, [0, 0, 0, 0]);
        paint(&mut other, [0, 0, 16, 4], [250, 200, 0, 255]);
        paint(&mut other, [0, 20, 16, 24], [250, 200, 0, 255]);
        assert_ne!(locate_template(&other, &base, Some(panel)), Some(r));
    }

    /// 合成一个最小的 PE32：一个节，节内放字符串、指针表和矩形表。
    fn tiny_pe(body: impl FnOnce(&mut Vec<u8>, u32) -> ()) -> Vec<u8> {
        const BASE: u32 = 0x400000;
        const RVA: u32 = 0x1000;
        const RAW: u32 = 0x200;
        let mut exe = vec![0u8; RAW as usize];
        exe[0..2].copy_from_slice(b"MZ");
        exe[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
        exe[0x40..0x44].copy_from_slice(b"PE\0\0");
        exe[0x46..0x48].copy_from_slice(&1u16.to_le_bytes());
        exe[0x54..0x56].copy_from_slice(&0xe0u16.to_le_bytes());
        let opt = 0x58;
        exe[opt..opt + 2].copy_from_slice(&0x10bu16.to_le_bytes());
        exe[opt + 28..opt + 32].copy_from_slice(&BASE.to_le_bytes());
        let mut section = Vec::new();
        body(&mut section, BASE + RVA);
        let h = opt + 0xe0;
        exe[h + 8..h + 12].copy_from_slice(&(section.len() as u32).to_le_bytes());
        exe[h + 12..h + 16].copy_from_slice(&RVA.to_le_bytes());
        exe[h + 16..h + 20].copy_from_slice(&(section.len() as u32).to_le_bytes());
        exe[h + 20..h + 24].copy_from_slice(&RAW.to_le_bytes());
        exe.extend_from_slice(&section);
        exe
    }

    #[test]
    fn script_and_rect_tables_are_read_from_the_executable() {
        let scripts: Vec<String> = ["FDA00.sc", "FDA01.sc", "FDB01.sc", "memA.sc", "memB.sc"].map(String::from).to_vec();
        let exe = tiny_pe(|sec, va| {
            let put = |sec: &mut Vec<u8>, text: &str| -> u32 {
                let at = va + sec.len() as u32;
                sec.extend_from_slice(text.as_bytes());
                sec.push(0);
                while sec.len() % 4 != 0 {
                    sec.push(0);
                }
                at
            };
            // 字符串的存放顺序与表里的顺序无关。
            let names = ["!memA.sc", "FDB01.sc", "!FDA00.sc", "FDA01.sc", "!memB.sc", "!FDB01.sc", "other.txt"];
            let at: Vec<u32> = names.iter().map(|n| put(sec, n)).collect();
            let va_of = |n: &str| at[names.iter().position(|x| *x == n).unwrap()];
            for table in [&["FDA01.sc", "FDB01.sc"][..], &["!FDA00.sc", "!FDB01.sc"], &["other.txt"], &["!memB.sc", "!memA.sc"]] {
                for n in table {
                    sec.extend_from_slice(&va_of(n).to_le_bytes());
                }
                sec.extend_from_slice(&0u32.to_le_bytes());
            }
            for q in [[300, 0, 400, 100], [0, 0, 100, 100]] {
                for v in q {
                    sec.extend_from_slice(&(v as i32).to_le_bytes());
                }
            }
        });
        let tables = script_tables(&exe, &scripts);
        assert_eq!(tables.len(), 3, "{tables:?}");
        let is_recall = |s: &str| s.to_ascii_lowercase().starts_with("mem");
        let (starts, skips) = route_tables(&tables, is_recall).unwrap();
        assert_eq!(starts, ["FDA00.sc", "FDB01.sc"]);
        assert_eq!(skips, [Some("FDA01.sc".to_owned()), None]);
        assert_eq!(recall_table(&tables, &scripts, is_recall).unwrap(), ["memB.sc", "memA.sc"]);
        let order = find_rect_table(&exe, &[[2.0, 3.0, 98.0, 97.0], [304.0, 2.0, 398.0, 99.0]], 2).unwrap();
        assert_eq!(order, [1, 0]);
    }

    #[test]
    fn routes_fall_back_to_script_naming_without_an_executable() {
        let scripts: Vec<String> = ["test.sc", "FDA00.sc", "FDA01.sc", "FDA02.sc", "FDB01.sc", "FDB02.sc", "memA.sc", "memE1.sc"]
            .map(String::from)
            .to_vec();
        let (starts, skips) = routes_by_name(&scripts, 2).unwrap();
        assert_eq!(starts, ["FDA00.sc", "FDB01.sc"]);
        assert_eq!(skips, [Some("FDA01.sc".to_owned()), None]);
        assert!(routes_by_name(&scripts, 5).is_none());
    }

    #[test]
    fn synthetic_route_and_recall_end_to_end_derivation_works_with_and_without_exe() {
        let scripts: Vec<String> = [
            "test.sc", "RTA00.sc", "RTA01.sc", "RTB00.sc", "RTB01.sc", "RTC01.sc",
            "memA.sc", "memB.sc", "memC.sc",
        ]
        .map(String::from)
        .to_vec();
        let is_recall = |s: &str| s.to_ascii_lowercase().starts_with("mem");

        // 合成路线选择底图与高亮图：3 根并排竖条（顺序 B, C, A）。
        let r_base = image(640, 360, [220, 220, 220, 255]);
        let mut r_over = r_base.clone();
        for x in [120u32, 260, 400] {
            paint(&mut r_over, [x, 80, x + 90, 280], [60, 200, 220, 255]);
        }
        let bars = route_bars(&r_over, &r_base, 3).expect("合成路线竖条");
        assert_eq!(bars.len(), 3);

        // 合成回想底图与高亮图：3 块场景 + 1 块 EXIT。
        let m_base = image(480, 300, [40, 25, 25, 255]);
        let mut m_over = m_base.clone();
        paint(&mut m_over, [20, 20, 140, 220], [210, 170, 160, 255]);
        paint(&mut m_over, [160, 20, 280, 220], [210, 170, 160, 255]);
        paint(&mut m_over, [300, 20, 420, 220], [210, 170, 160, 255]);
        paint(&mut m_over, [360, 244, 460, 288], [240, 220, 80, 255]);
        let regions = regions_with_count(&m_over, &m_base, 4).expect("合成回想区域");

        // 合成 PE：声明路线表 A/B/C、跳过表、回想表（顺序 memC, memA, memB）以及对应的非顺序矩形表。
        let exe = tiny_pe(|sec, va| {
            let put = |sec: &mut Vec<u8>, text: &str| -> u32 {
                let at = va + sec.len() as u32;
                sec.extend_from_slice(text.as_bytes());
                sec.push(0);
                while sec.len() % 4 != 0 {
                    sec.push(0);
                }
                at
            };
            let names = [
                "!RTA00.sc", "!RTB00.sc", "!RTC01.sc",
                "RTA01.sc", "RTB01.sc", "RTC01.sc",
                "!memC.sc", "!memA.sc", "!memB.sc",
            ];
            let at: Vec<u32> = names.iter().map(|n| put(sec, n)).collect();
            let va_of = |n: &str| at[names.iter().position(|x| *x == n).unwrap()];
            for table in [
                &["!RTA00.sc", "!RTB00.sc", "!RTC01.sc"][..],
                &["RTA01.sc", "RTB01.sc", "RTC01.sc"],
                &["!memC.sc", "!memA.sc", "!memB.sc"],
            ] {
                for n in table {
                    sec.extend_from_slice(&va_of(n).to_le_bytes());
                }
                sec.extend_from_slice(&0u32.to_le_bytes());
            }
            // 路线竖条矩形表：A -> 最右(400), B -> 最左(120), C -> 中间(260)
            for q in [[400, 80, 490, 280], [120, 80, 210, 280], [260, 80, 350, 280]] {
                for v in q {
                    sec.extend_from_slice(&(v as i32).to_le_bytes());
                }
            }
            // 回想矩形表：memC -> 中(160), memA -> 右(300), memB -> 左(20)
            for q in [[160, 20, 280, 220], [300, 20, 420, 220], [20, 20, 140, 220]] {
                for v in q {
                    sec.extend_from_slice(&(v as i32).to_le_bytes());
                }
            }
        });

        let tables = script_tables(&exe, &scripts);
        let (starts, skips) = route_tables(&tables, is_recall).expect("PE 路线脚本表");
        assert_eq!(starts, ["RTA00.sc", "RTB00.sc", "RTC01.sc"]);
        assert_eq!(skips, [Some("RTA01.sc".into()), Some("RTB01.sc".into()), None]);
        let route_order = find_rect_table(&exe, &bars, 3).expect("PE 路线矩形表");
        assert_eq!(route_order, [2, 0, 1]);

        let recall = recall_table(&tables, &scripts, is_recall).expect("PE 回想脚本表");
        assert_eq!(recall, ["memC.sc", "memA.sc", "memB.sc"]);
        let recall_order = find_rect_table(&exe, &regions, 3).expect("PE 回想矩形表");
        let board_exe = assign_recall(regions.clone(), &recall, Some(recall_order)).expect("PE 映射回想");
        assert_eq!(board_exe.slots[0].1, "memC.sc");
        assert!(close(board_exe.slots[0].0, [160.0, 20.0, 280.0, 220.0]));
        assert_eq!(board_exe.slots[1].1, "memA.sc");
        assert!(close(board_exe.slots[1].0, [300.0, 20.0, 420.0, 220.0]));
        assert_eq!(board_exe.slots[2].1, "memB.sc");
        assert!(close(board_exe.slots[2].0, [20.0, 20.0, 140.0, 220.0]));
        assert!(close(board_exe.exit, [360.0, 244.0, 460.0, 288.0]));

        // 无 exe 时：路线按命名推导，回想退回按列映射。
        let (fb_starts, fb_skips) = routes_by_name(&scripts, 3).expect("无 exe 路线命名推导");
        assert_eq!(fb_starts, starts);
        assert_eq!(fb_skips, skips);
        let board_col = assign_recall(regions, &["memA.sc".into(), "memB.sc".into(), "memC.sc".into()], None)
            .expect("无 exe 回想按列映射");
        assert!(close(board_col.slots[0].0, [20.0, 20.0, 140.0, 220.0]));
        assert!(close(board_col.slots[1].0, [160.0, 20.0, 280.0, 220.0]));
        assert!(close(board_col.slots[2].0, [300.0, 20.0, 420.0, 220.0]));
    }

    /// 合成一张左暗右亮、上暗下亮的渐变底图。
    fn gradient(w: u32, h: u32) -> Image {
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                // 亮度最大约 140，确保比亮框（240）暗很多，又不会因为过暗把投影当成边框。
                let rise = (x * 55 / w.max(1)) + (y * 55 / h.max(1));
                let base = (20 + rise).min(140) as u8;
                let i = ((y * w + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&[base.saturating_sub(8), base, base.saturating_sub(4), 255]);
            }
        }
        Image { w, h, logical_w: w as f32, logical_h: h as f32, offsets: [0; 4], rgba }
    }

    /// 画一个 15x15 亮细框，外带 1 像素暗投影（框内为底色）。
    fn voice_frame(img: &mut Image, bx: u32, by: u32) {
        const FRAME: [u8; 4] = [242, 242, 238, 255];
        const SHADOW: [u8; 4] = [8, 8, 8, 255];
        paint(img, [bx - 1, by - 1, bx + 16, by + 16], SHADOW);
        paint(img, [bx, by, bx + 15, by + 1], FRAME);
        paint(img, [bx, by + 14, bx + 15, by + 15], FRAME);
        paint(img, [bx, by, bx + 1, by + 15], FRAME);
        paint(img, [bx + 14, by, bx + 15, by + 15], FRAME);
    }

    fn voice_checks(rows: &[(u32, u32)]) -> Vec<(f32, f32)> {
        rows.iter().map(|&(bx, by)| (bx as f32 - 1.0, by as f32 - 12.0)).collect()
    }

    #[test]
    fn voice_prefix_table_is_read_from_the_executable_and_derived_without_one() {
        // 12 项角色键（sak..etc），与设置页底图上的 12 个勾选框一一对应。
        const KEYS: [&str; 12] = [
            "sak", "hot", "rit", "mio", "sio", "ryk", "rei", "yui", "aka", "nna", "rin", "etc",
        ];
        // 真实风格：文件名形如 `sak-C00-0001.ogg`，部分带目录与 `,音量,声像`。
        let voice_entries: Vec<String> = KEYS
            .iter()
            .enumerate()
            .map(|(i, k)| match i % 3 {
                0 => format!("{k}-C{i:02}-0001.ogg"),
                1 => format!("voice\\{k}-C{i:02}-0001,80,10"),
                _ => format!("{k}_C{i:02}_0001.ogg"),
            })
            .collect();
        // 字符串倒序存放，指针表仍按 KEYS 顺序，确保读出的是表序而不是存放顺序。
        let exe = tiny_pe(|sec, va| {
            let mut at = std::collections::HashMap::new();
            for k in KEYS.iter().rev() {
                let start = va + sec.len() as u32;
                sec.extend_from_slice(k.as_bytes());
                sec.push(0);
                while sec.len() % 4 != 0 {
                    sec.push(0);
                }
                at.insert(*k, start);
            }
            for k in KEYS {
                sec.extend_from_slice(&at[k].to_le_bytes());
            }
        });
        let prefixes: std::collections::HashSet<String> = KEYS.iter().map(|k| k.to_string()).collect();
        let table = voice_prefix_table(&exe, &prefixes).expect("exe 里的 12 项角色配音前缀表");
        assert_eq!(table, KEYS.iter().map(|k| k.to_string()).collect::<Vec<_>>());
        // 传入真实风格 entries 时仍精准读出 12 项，顺序与 PE 表一致。
        assert_eq!(derive_voice_keys(&[exe], &voice_entries), table);

        // 无 PE：按 voice_entries 频次排序，并在末尾附 `etc`。
        let mut entries: Vec<String> = Vec::new();
        for i in 0..3 {
            entries.push(format!("sak-A{i:02}-0001.ogg"));
        }
        for i in 0..2 {
            entries.push(format!("hot-C{i:02}-0001,80,10"));
            entries.push(format!("voice\\ryk-B{i:02}-0001.ogg"));
        }
        entries.push("etc-01".to_string());
        entries.push("etc-02".to_string());
        let derived = derive_voice_keys(&[], &entries);
        assert_eq!(derived, ["sak", "hot", "ryk", "etc"].map(String::from).to_vec(), "按频次推导并附 etc");
        assert!(derive_voice_keys(&[], &[]).is_empty(), "无 exe 也无条目时交给调用方兜底");
    }

    #[test]
    fn flat_voice_rows_are_derived_from_twelve_bright_frames_on_a_gradient() {
        let mut img = gradient(1280, 720);
        let (left, right) = (562u32, 700u32);
        let mut expected = Vec::new();
        for row in 0..6 {
            let by = 415 + 28 * row;
            voice_frame(&mut img, left, by);
            voice_frame(&mut img, right, by);
            expected.push((left, by));
        }
        for row in 0..6 {
            expected.push((right, 415 + 28 * row));
        }
        let rows = derive_flat_voice_rows(&img, crate::config::ConfigLayout::Hd).expect("12 项角色配音开关");
        assert_eq!(rows.checks.len(), 12, "{:?}", rows.checks);
        assert_eq!(rows.hits.len(), 12);
        // 列优先：先左列自上而下，再右列自上而下；勾选标记落在方框左上角偏 (1, 12)。
        assert_eq!(rows.checks, voice_checks(&expected));
        for i in [0usize, 5, 6, 11] {
            let (bx, by) = expected[i];
            let want = crate::config::voice_cmd(i);
            assert_eq!(rows.hit(bx as f32 + 7.0, by as f32 + 7.0), want, "第 {i} 项");
            assert!(rows.table_cmd_replaced(want.unwrap()));
        }
        // 热区不得越过 y=600（HD 版 OK/CANCEL 从 594 开始）。
        assert!(rows.hits.iter().all(|r| r[3] <= 600.0), "{:?}", rows.hits);
        assert_eq!(rows.hit(700.0, 600.0), None);
        assert_eq!(crate::config::hit_layout(crate::config::ConfigLayout::Hd, 700.0, 600.0), Some(101));
    }

    #[test]
    fn flat_voice_rows_handle_five_seven_and_eight_item_layouts() {
        use crate::config::ConfigLayout;
        // HD：左列 4 项 + 右列 1 项。
        let mut img = gradient(1280, 720);
        let mut frames = Vec::new();
        for row in 0..4 {
            voice_frame(&mut img, 562, 415 + 28 * row);
            frames.push((562, 415 + 28 * row));
        }
        voice_frame(&mut img, 700, 415);
        frames.push((700, 415));
        let rows = derive_flat_voice_rows(&img, ConfigLayout::Hd).expect("5 项角色配音开关");
        assert_eq!(rows.checks, voice_checks(&frames));
        assert_eq!(rows.hit(569.0, 506.0), crate::config::voice_cmd(3), "左列末项");
        assert_eq!(rows.hit(707.0, 422.0), crate::config::voice_cmd(4), "右列唯一项");

        // Classic（800x600）：左列 4 项 + 右列 3 项，末项为左列底项。
        let mut img = gradient(800, 600);
        let mut frames = Vec::new();
        for row in 0..4 {
            voice_frame(&mut img, 562, 360 + 30 * row);
            frames.push((562, 360 + 30 * row));
        }
        for row in 0..3 {
            voice_frame(&mut img, 690, 360 + 30 * row);
            frames.push((690, 360 + 30 * row));
        }
        let rows = derive_flat_voice_rows(&img, ConfigLayout::Classic).expect("7 项角色配音开关");
        let order = [0usize, 1, 2, 4, 5, 6, 3];
        let want: Vec<(f32, f32)> = order.iter().map(|&i| voice_checks(&frames)[i]).collect();
        assert_eq!(rows.checks, want, "左前 3 + 右 3 + 左第 4 项");
        // 第 6 项是左列底项，第 3 项是右列首项。
        assert_eq!(rows.hit(569.0, 457.0), crate::config::voice_cmd(6));
        assert_eq!(rows.hit(697.0, 367.0), crate::config::voice_cmd(3));

        // Standard（1024x640）：8 项两列，按行优先排序。
        let mut img = gradient(1024, 640);
        let mut frames = Vec::new();
        for row in 0..4 {
            voice_frame(&mut img, 670, 370 + 30 * row);
            voice_frame(&mut img, 790, 370 + 30 * row);
            frames.push((670, 370 + 30 * row));
            frames.push((790, 370 + 30 * row));
        }
        let rows = derive_flat_voice_rows(&img, ConfigLayout::Standard).expect("8 项角色配音开关");
        assert_eq!(rows.checks, voice_checks(&frames), "行优先：每行从左到右");
        assert_eq!(rows.hit(677.0, 377.0), crate::config::voice_cmd(0));
        assert_eq!(rows.hit(797.0, 467.0), crate::config::voice_cmd(7));
    }

    /// 用真实的 genesis 素材核对：通用推导与原先手写的作品表（取自 exe 数据段）一致。
    /// 需要本机游戏目录，设置 `MINORI_GENESIS_DIR` 后才运行。
    #[test]
    fn genesis_derivation_matches_the_former_hand_written_table() {
        let Ok(dir) = std::env::var("MINORI_GENESIS_DIR") else {
            eprintln!("跳过：未设置 MINORI_GENESIS_DIR");
            return;
        };
        let vfs = crate::vfs::Vfs::open(&dir).expect("打开 genesis");
        let img = |n: &str| vfs.image(n).unwrap_or_else(|| panic!("缺 {n}"));
        let scripts = vfs.script_names();
        let exe = vfs.game_executables().into_iter().next().expect("游戏目录里有 exe");
        let tables = script_tables(&exe, &scripts);
        let is_recall = crate::flashback::is_flashback_script;
        let rect = |r: [u16; 4]| r.map(f32::from);
        let near = |a: Rect, b: Rect| (0..4).all(|i| (a[i] - b[i]).abs() <= 8.0);

        // 路线：原表 A..F 的竖条、开始脚本与跳过脚本。
        let expected_routes = [
            ([980, 240, 1100, 676], "FDA00.sc", Some("FDA01.sc")),
            ([452, 240, 572, 676], "FDB00.sc", Some("FDB01.sc")),
            ([716, 240, 836, 676], "FDC00.sc", Some("FDC01.sc")),
            ([584, 240, 704, 676], "FDD01.sc", None),
            ([848, 240, 968, 676], "FDE01.sc", None),
            ([1112, 240, 1236, 676], "FDF01.sc", None),
        ];
        let (starts, skips) = route_tables(&tables, is_recall).expect("exe 路线脚本表");
        let bars = route_bars(&img("topmenu/SelectRouteOver.png"), &img("topmenu/SelectRoute.png"), starts.len()).expect("竖条");
        let order = find_rect_table(&exe, &bars, bars.len()).expect("exe 竖条矩形表");
        assert_eq!(starts.len(), expected_routes.len());
        for (k, (hit, script, skip)) in expected_routes.iter().enumerate() {
            assert!(near(bars[order[k]], rect(*hit)), "路线 {k}: {:?} vs {hit:?}", bars[order[k]]);
            assert!(starts[k].eq_ignore_ascii_case(script), "{} vs {script}", starts[k]);
            assert_eq!(skips[k].as_deref().map(str::to_ascii_lowercase), skip.map(str::to_ascii_lowercase));
        }
        // 没有 exe 时的兜底顺序（作品表）与 exe 矩形表给出的对应一致。
        let fallback = vfs.profile().fallback_ui.expect("genesis 兜底顺序");
        for (k, start) in starts.iter().enumerate() {
            let screen = fallback.route_screen_order.iter().position(|f| f.eq_ignore_ascii_case(start));
            assert_eq!(screen, Some(order[k]), "兜底顺序与 exe 不符：{start}");
        }
        // 没有 exe 时按命名推出的脚本也一样。
        let (n_starts, n_skips) = routes_by_name(&scripts, 6).expect("按命名");
        let lower = |v: &[String]| v.iter().map(|s| s.to_ascii_lowercase()).collect::<Vec<_>>();
        assert_eq!(lower(&n_starts), lower(&starts));
        assert_eq!(n_skips.iter().map(|s| s.as_ref().map(|s| s.to_ascii_lowercase())).collect::<Vec<_>>(),
                   skips.iter().map(|s| s.as_ref().map(|s| s.to_ascii_lowercase())).collect::<Vec<_>>());

        // askRoute：常态显示的两个按钮，[0] 从头开始、[1] 返回。
        let ask = ask_buttons(&img("ask/askRouteOver.png"), &img("ask/askRouteBase.png"), vfs.image("ask/askRouteBlur.png").as_deref()).unwrap();
        assert_eq!(ask.len(), 2, "{ask:?}");
        assert!(near(ask[0], [0.0, 0.0, 212.0, 180.0]) && near(ask[1], [568.0, 540.0, 716.0, 720.0]), "{ask:?}");
        // askRecall / askContinue：与原程序通用确认页的左右按钮一致。
        for name in ["askRecall", "askContinue"] {
            let b = ask_buttons(&img(&format!("ask/{name}Over.png")), &img(&format!("ask/{name}.png")), None).unwrap();
            assert_eq!(b.len(), 2, "{name}: {b:?}");
            // 原程序通用确认页左右按钮（.data 0x54a568）。
            assert!(near(b[0], [128.0, 480.0, 512.0, 656.0]) && near(b[1], [768.0, 480.0, 1152.0, 656.0]), "{name}: {b:?}");
        }

        // 回看：底图上的常态按钮位置与文字区。
        let base = img("backlog/base.png");
        let panel = center_panel(&base, 16.0).expect("回看文字区");
        // 原程序文字区（exe 数据段回看按钮名表之后）为 (64,64,1184,656)。
        assert!((0..4).all(|i| (panel[i] - [64.0, 64.0, 1184.0, 656.0][i]).abs() <= 8.0), "{panel:?}");
        // 常态按钮画在底图上：右侧一列上一页、上一行、下一行、下一页，底部中间返回。
        // 返回的常态与悬停排版不同（图标与文字间距差约 15 像素），按文字部分对齐，横向允许这段差。
        for (name, x, y, dx) in [("uppage", 1224.0, 164.0, 4.0), ("upline", 1222.0, 264.0, 4.0), ("downline", 1222.0, 376.0, 4.0), ("downpage", 1224.0, 464.0, 4.0), ("back", 532.0, 672.0, 18.0)] {
            let r = locate_template(&img(&format!("backlog/{name}1.png")), &base, Some(panel)).unwrap_or_else(|| panic!("回看按钮 {name}"));
            assert!((r[0] - x).abs() <= dx && (r[1] - y).abs() <= 4.0, "{name}: {r:?}");
        }
        // 设置页：右栏四条音量滑轨（BGM、角色音、效果音、H 场景），每行左侧有 MUTE；角色语音八项。
        let cfg = img("config/configBase.png");
        let mut right: Vec<Rect> = slider_tracks(&cfg).into_iter().filter(|t| t[0] >= 640.0).collect();
        right.sort_by(|a, b| a[1].total_cmp(&b[1]));
        assert_eq!(right.len(), 4, "{right:?}");
        for (t, y) in right.iter().zip([78.0, 115.0, 153.0, 188.0]) {
            assert!((t[0] - 996.0).abs() <= 4.0 && (t[1] - y).abs() <= 4.0, "{t:?}");
            let m = locate_template_in(&img("config/muteFocus.png"), &cfg, [t[0] - 100.0, t[1] - 8.0, t[0], t[3] + 8.0]).expect("MUTE");
            assert!(m[0] > 940.0 && m[2] <= t[0] + 1.0, "{m:?}");
        }
        let (cx, cy) = crate::config::VOICE_CHECKS_SUBDIR[0];
        let i = (((cy as u32) * cfg.w + cx as u32) * 4) as usize;
        let dots = color_dots(&cfg, [cfg.rgba[i], cfg.rgba[i + 1], cfg.rgba[i + 2]], [914.0, 264.0, 1280.0, 402.0]);
        assert_eq!(dots.len(), 8, "{dots:?}");
        // 回想：8 块与脚本的对应、EXIT。
        let expected_recall = [
            ([40, 40, 232, 532], "memB.sc"),
            ([240, 40, 436, 532], "memD.sc"),
            ([444, 40, 640, 532], "memC.sc"),
            ([644, 40, 840, 228], "memE1.sc"),
            ([644, 236, 840, 532], "memE2.sc"),
            ([848, 40, 1044, 532], "memA.sc"),
            ([1048, 40, 1248, 252], "memF1.sc"),
            ([1048, 256, 1248, 532], "memF2.sc"),
        ];
        let recall = recall_table(&tables, &scripts, is_recall).expect("exe 回想脚本表");
        let regions = regions_with_count(&img("memories/recall/recallOver.png"), &img("memories/recall/recall.png"), recall.len() + 1).expect("回想各块");
        assert!(recall.iter().zip(fallback.recall_column_order).all(|(a, b)| a.eq_ignore_ascii_case(b)), "回想兜底顺序与 exe 不符");
        let order = find_rect_table(&exe, &regions, recall.len());
        assert!(order.is_some(), "exe 回想矩形表");
        let board = assign_recall(regions.clone(), &recall, order).unwrap();
        // 不靠 exe 矩形表、只按列排的退路也得到同样结果。
        let by_column = assign_recall(regions, &recall, None).unwrap();
        for b in [&board, &by_column] {
            for (k, (hit, script)) in expected_recall.iter().enumerate() {
                assert!(near(b.slots[k].0, rect(*hit)), "回想 {k}: {:?} vs {hit:?}", b.slots[k].0);
                assert!(b.slots[k].1.eq_ignore_ascii_case(script));
            }
            assert!(near(b.exit, [1116.0, 580.0, 1248.0, 644.0]), "{:?}", b.exit);
        }
    }
}
