pub const HANG_CHARS: &str = "．。、」』）？！";
pub fn is_hang(c: char) -> bool {
    HANG_CHARS.contains(c)
}
fn is_hang_open(c: char) -> bool {
    c == '―' || c == '｜'
}
fn is_hang_close(c: char) -> bool {
    c == '‖' || c == '／'
}
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub start_x: f32,
    pub explicit_break: bool,
}
pub struct LineBreaker {
    left: f32,
    right: f32,
    cell: f32,
    shadow: bool,
    autowrap: bool,
    pen: f32,
    hang_open: i32,
    hang_width: f32,
    /// 当前行里正在排的西文单词：(在行内文本中的字节起点, 起点处的笔位)。
    word: Option<(usize, f32)>,
    lines: Vec<Line>,
}
/// 西文单词里的字符：非空格的 ASCII 可见字符和拉丁字母。连续的这类字符整体折行，
/// 中日文等其它字符仍逐字折行。
fn is_word_char(c: char) -> bool {
    c.is_ascii_graphic() || ('\u{C0}'..='\u{24F}').contains(&c) || matches!(c, '\u{2019}' | '\u{201D}')
}
impl LineBreaker {
    pub fn new(
        rect_left: f32,
        rect_right: f32,
        cell: f32,
        shadow: bool,
        autowrap: bool,
    ) -> Self {
        LineBreaker {
            left: rect_left,
            right: rect_right,
            cell,
            shadow,
            autowrap,
            pen: rect_left,
            hang_open: 0,
            hang_width: 0.0,
            word: None,
            lines: vec![
                Line { text : String::new(), start_x : rect_left, explicit_break : false,
                }
            ],
        }
    }
    fn limits(&self) -> (f32, f32) {
        let hard = self.right - self.cell + 1.0 - if self.shadow { 2.0 } else { 0.0 };
        (hard - self.cell, hard)
    }
    fn newline(&mut self, explicit: bool) {
        self.word = None;
        let start = self.left + if self.hang_open > 0 { self.hang_width } else { 0.0 };
        self.pen = start;
        self.lines
            .push(Line {
                text: String::new(),
                start_x: start,
                explicit_break: explicit,
            });
    }
    pub fn push_char(&mut self, c: char, advance: f32) {
        let extra = if self.shadow && c != '￥' && c != '№' { 2.0 } else { 0.0 };
        let adv = advance + extra;
        let (soft, hard) = self.limits();
        let word_char = is_word_char(c);
        if !word_char {
            self.word = None;
        }
        if !(self.pen <= soft || (self.pen < hard && (is_hang(c) || !self.autowrap))) {
            match self.word.filter(|&(start, _)| word_char && start > 0) {
                Some((start, word_pen)) => {
                    // 整个单词挪到下一行，不在单词中间断开。
                    let moved = self.lines.last_mut().unwrap().text.split_off(start);
                    let width = self.pen - word_pen;
                    self.newline(false);
                    self.lines.last_mut().unwrap().text.push_str(&moved);
                    self.pen += width;
                    self.word = Some((0, self.pen - width));
                }
                None => self.newline(false),
            }
        }
        if word_char && self.word.is_none() {
            self.word = Some((self.lines.last().unwrap().text.len(), self.pen));
        }
        if is_hang_open(c) {
            if self.hang_open == 0 {
                self.hang_width = adv;
            }
            self.hang_open += 1;
        } else if is_hang_close(c) {
            self.hang_open -= 1;
        }
        self.lines.last_mut().unwrap().text.push(c);
        self.pen += adv;
    }
    pub fn push_break(&mut self) {
        self.newline(true);
    }
    pub fn finish(mut self) -> Vec<Line> {
        if self.lines.last().is_some_and(|l| l.text.is_empty() && !l.explicit_break) {
            self.lines.pop();
        }
        self.lines
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    fn lines(text: &str, right: f32) -> Vec<String> {
        let mut b = LineBreaker::new(0.0, right, 10.0, false, true);
        for c in text.chars() {
            b.push_char(c, if c.is_ascii() { 5.0 } else { 10.0 });
        }
        b.finish().into_iter().map(|l| l.text).collect()
    }
    #[test]
    fn latin_words_wrap_whole() {
        let out = lines("hello wonderful world", 60.0);
        assert!(out.iter().all(|l| !l.starts_with(|c: char| c.is_ascii_lowercase()) || l.split(' ').all(|w| "hello wonderful world".split(' ').any(|x| x == w || w.is_empty()))), "{out:?}");
        assert_eq!(out.concat(), "hello wonderful world");
        assert!(out.iter().any(|l| l.starts_with("wonderful") || l.starts_with("world")), "{out:?}");
    }
    #[test]
    fn punctuation_stays_with_word() {
        let out = lines("aaaa bbbb.", 50.0);
        assert_eq!(out, vec!["aaaa ".to_string(), "bbbb.".to_string()]);
    }
    #[test]
    fn cjk_still_breaks_per_char() {
        let out = lines("一二三四五六七八", 50.0);
        assert_eq!(out.concat(), "一二三四五六七八");
        assert_eq!(out[0].chars().count(), 4);
    }
    #[test]
    fn overlong_word_falls_back_to_chars() {
        let out = lines("abcdefghijklmnopqrstuvwxyz", 50.0);
        assert_eq!(out.concat(), "abcdefghijklmnopqrstuvwxyz");
        assert!(out.len() > 1);
    }
    #[test]
    fn mixed_cjk_and_latin_moves_only_the_word() {
        let out = lines("一二三abcdef", 60.0);
        assert_eq!(out.concat(), "一二三abcdef");
        assert_eq!(out[1], "abcdef");
    }
}
