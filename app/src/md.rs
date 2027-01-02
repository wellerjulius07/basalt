//! Markdown lesen: Textstücke in einer Zeile, Blöcke einer Notiz und ihre Kopfdaten.
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// Ziel (evtl. mit #Abschnitt), eingebettet
    Note(String, bool),
    Url(String),
    Tag(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sty {
    pub bold: bool,
    pub ital: bool,
    pub strike: bool,
    pub hl: bool,
    pub code: bool,
    pub comment: bool,
    pub math: bool,
    /// Steuerzeichen, die in der Leseansicht verschwinden
    pub mark: bool,
    pub link: Option<Link>,
}

#[derive(Clone, Debug)]
pub struct Seg {
    pub r: Range<usize>,
    pub s: Sty,
}

pub fn inline(t: &str) -> Vec<Seg> {
    let mut out = Vec::new();
    scan(t, 0, &Sty::default(), &mut out, 0);
    out
}

fn push(out: &mut Vec<Seg>, r: Range<usize>, s: Sty) {
    if r.is_empty() {
        return;
    }
    if let Some(l) = out.last_mut() {
        // Klammern zweier Links hintereinander bleiben getrennt
        if l.r.end == r.start && l.s == s && !(s.mark && s.link.is_some()) {
            l.r.end = r.end;
            return;
        }
    }
    out.push(Seg { r, s });
}

fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '/') || c as u32 > 0x2FFF
}

/// `t` ist ein Ausschnitt, der im Gesamttext bei `base` beginnt.
fn scan(t: &str, base: usize, sty: &Sty, out: &mut Vec<Seg>, depth: u8) {
    let b = t.as_bytes();
    let mut i = 0;
    let mark = |s: &Sty| Sty { mark: true, ..s.clone() };
    while i < b.len() {
        let rest = &t[i..];
        let prev = t[..i].chars().next_back();
        match b[i] {
            b'\\' if b.get(i + 1).is_some_and(|c| c.is_ascii_punctuation()) => {
                push(out, base + i..base + i + 1, mark(sty));
                push(out, base + i + 1..base + i + 2, sty.clone());
                i += 2;
                continue;
            }
            b'`' => {
                let n = rest.bytes().take_while(|c| *c == b'`').count();
                if let Some(e) = rest[n..].find(&"`".repeat(n)) {
                    let s = Sty { code: true, ..sty.clone() };
                    push(out, base + i..base + i + n, mark(&s));
                    push(out, base + i + n..base + i + n + e, s.clone());
                    push(out, base + i + n + e..base + i + 2 * n + e, mark(&s));
                    i += 2 * n + e;
                } else {
                    push(out, base + i..base + i + n, sty.clone());
                    i += n;
                }
                continue;
            }
            b'%' if rest.starts_with("%%") => {
                let e = rest[2..].find("%%").map(|e| e + 4).unwrap_or(rest.len());
                push(out, base + i..base + i + e, Sty { comment: true, ..sty.clone() });
                i += e;
                continue;
            }
            b'$' => {
                if let Some(e) = rest[1..].find('$').filter(|e| *e > 0) {
                    let inner = &rest[1..1 + e];
                    let ok = !inner.starts_with(' ') && !inner.ends_with(' ') && !rest[e + 2..].starts_with(|c: char| c.is_ascii_digit());
                    if ok {
                        let s = Sty { math: true, ..sty.clone() };
                        push(out, base + i..base + i + 1, mark(&s));
                        push(out, base + i + 1..base + i + 1 + e, s.clone());
                        push(out, base + i + 1 + e..base + i + 2 + e, mark(&s));
                        i += e + 2;
                        continue;
                    }
                }
            }
            b'!' | b'[' => {
                let embed = b[i] == b'!';
                let o = i + embed as usize;
                if t[o..].starts_with("[[") {
                    if let Some(e) = t[o + 2..].find("]]").filter(|e| *e > 0 && !t[o + 2..o + 2 + e].contains('\n')) {
                        let inner = &t[o + 2..o + 2 + e];
                        // in Tabellen steht der Trenner als \|
                        let (target, disp) = match inner.find('|') {
                            Some(p) => (inner[..p].trim_end_matches('\\'), p + 1),
                            None => (inner, 0),
                        };
                        let s = Sty { link: Some(Link::Note(target.trim().into(), embed)), ..sty.clone() };
                        push(out, base + i..base + o + 2 + disp, mark(&s));
                        push(out, base + o + 2 + disp..base + o + 2 + e, s.clone());
                        push(out, base + o + 2 + e..base + o + 4 + e, mark(&s));
                        i = o + 4 + e;
                        continue;
                    }
                }
                if t[o..].starts_with('[') {
                    if let Some((mid, end)) = md_link(&t[o..]) {
                        let url = t[o + mid + 2..o + end].trim();
                        let url = url.strip_prefix('<').and_then(|u| u.strip_suffix('>')).unwrap_or(url);
                        let url = url.split(" \"").next().unwrap_or(url);
                        let link = if url.contains("://") || url.starts_with("mailto:") {
                            Link::Url(url.into())
                        } else {
                            Link::Note(unescape(url), embed)
                        };
                        let s = Sty { link: Some(link), ..sty.clone() };
                        push(out, base + i..base + o + 1, mark(&s));
                        push(out, base + o + 1..base + o + mid, s.clone());
                        push(out, base + o + mid..base + o + end + 1, mark(&s));
                        i = o + end + 1;
                        continue;
                    }
                }
            }
            b'#' if prev.is_none_or(|c| c.is_whitespace() || c == '(') => {
                let n: usize = rest[1..].chars().take_while(|c| is_tag_char(*c)).map(char::len_utf8).sum();
                if rest[1..1 + n].chars().any(|c| !c.is_ascii_digit()) {
                    let s = Sty { link: Some(Link::Tag(rest[1..1 + n].into())), ..sty.clone() };
                    push(out, base + i..base + i + 1 + n, s);
                    i += 1 + n;
                    continue;
                }
            }
            b'h' if (rest.starts_with("https://") || rest.starts_with("http://")) && !prev.is_some_and(char::is_alphanumeric) => {
                let mut n = rest.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"')).unwrap_or(rest.len());
                loop {
                    let s = &rest[..n];
                    if s.ends_with(['.', ',', ';', ':', '!', '?']) || (s.ends_with(')') && s.matches(')').count() > s.matches('(').count()) {
                        n -= 1;
                    } else {
                        break;
                    }
                }
                push(out, base + i..base + i + n, Sty { link: Some(Link::Url(rest[..n].into())), ..sty.clone() });
                i += n;
                continue;
            }
            b'*' | b'_' | b'~' | b'=' if depth < 6 => {
                let ch = b[i];
                let run = rest.bytes().take_while(|x| *x == ch).count();
                let n = match ch {
                    b'~' | b'=' => 2,
                    _ => run.min(3),
                };
                let word_ok = ch != b'_' || !prev.is_some_and(char::is_alphanumeric);
                if run >= n && word_ok && rest[n..].chars().next().is_some_and(|c| !c.is_whitespace()) {
                    let d = &rest[..n];
                    if let Some(e) = find_close(&rest[n..], d) {
                        let mut s = sty.clone();
                        match (ch, n) {
                            (b'~', _) => s.strike = true,
                            (b'=', _) => s.hl = true,
                            (_, 1) => s.ital = true,
                            (_, 2) => s.bold = true,
                            _ => {
                                s.bold = true;
                                s.ital = true;
                            }
                        }
                        push(out, base + i..base + i + n, mark(&s));
                        scan(&rest[n..n + e], base + i + n, &s, out, depth + 1);
                        push(out, base + i + n + e..base + i + 2 * n + e, mark(&s));
                        i += 2 * n + e;
                        continue;
                    }
                }
                push(out, base + i..base + i + run, sty.clone());
                i += run;
                continue;
            }
            _ => {}
        }
        let l = rest.chars().next().unwrap().len_utf8();
        push(out, base + i..base + i + l, sty.clone());
        i += l;
    }
}

fn find_close(t: &str, d: &str) -> Option<usize> {
    let c = d.chars().next()?;
    let mut from = 0;
    while let Some(p) = t[from..].find(d) {
        let p = from + p;
        let run = t[p..].chars().take_while(|x| *x == c).count();
        let before = t[..p].chars().next_back();
        let after = t[p + run..].chars().next();
        let ok = p > 0 && before.is_some_and(|x| !x.is_whitespace()) && (c != '_' || !after.is_some_and(char::is_alphanumeric));
        // ein einzelner Stern schließt nicht an einem Doppelstern
        if ok && (run == d.len() || run > 2 && d.len() < 3) {
            return Some(p + run - d.len());
        }
        from = p + run;
    }
    None
}

/// `[text](ziel)` → Lage von `]` und `)`
fn md_link(t: &str) -> Option<(usize, usize)> {
    let mut depth = 0;
    let mut mid = None;
    for (i, c) in t.char_indices() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    mid = Some(i);
                    break;
                }
            }
            '\n' => return None,
            _ => {}
        }
    }
    let mid = mid?;
    if !t[mid + 1..].starts_with('(') {
        return None;
    }
    let mut d = 0;
    for (i, c) in t[mid + 1..].char_indices() {
        match c {
            '(' => d += 1,
            ')' => {
                d -= 1;
                if d == 0 {
                    return Some((mid, mid + 1 + i));
                }
            }
            '\n' => return None,
            _ => {}
        }
    }
    None
}

pub fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.into())
}

// ---------------------------------------------------------------- Zeilen

/// Der Anfang einer Listenzeile: Einzug, Zeichen ("- ", "1. "), Aufgabe.
#[derive(Clone, Debug)]
pub struct ListHead {
    pub indent: usize,
    pub marker: Range<usize>,
    pub number: Option<u64>,
    /// Lage des Zeichens zwischen den Klammern
    pub task: Option<(usize, char)>,
    pub text: usize,
}

pub fn list_head(l: &str) -> Option<ListHead> {
    let indent = l.len() - l.trim_start_matches([' ', '\t']).len();
    let r = &l[indent..];
    let (mlen, number) = if r.starts_with(['-', '*', '+']) {
        (1, None)
    } else {
        let d = r.bytes().take_while(u8::is_ascii_digit).count();
        if d == 0 || d > 9 || !r[d..].starts_with(['.', ')']) {
            return None;
        }
        (d + 1, r[..d].parse().ok())
    };
    if !r[mlen..].starts_with(' ') {
        return None;
    }
    let mut text = indent + mlen + 1;
    let marker = indent..text;
    let t = &l[text..];
    let mut task = None;
    if t.starts_with('[') {
        let mut it = t[1..].chars();
        if let (Some(c), Some(']')) = (it.next(), it.next()) {
            let after = text + 2 + c.len_utf8();
            if l[after..].is_empty() || l[after..].starts_with(' ') {
                task = Some((text + 1, c));
                text = (after + 1).min(l.len());
            }
        }
    }
    Some(ListHead { indent, marker, number, task, text })
}

pub fn heading(l: &str) -> Option<(usize, usize)> {
    let n = l.bytes().take_while(|b| *b == b'#').count();
    ((1..=6).contains(&n) && l[n..].starts_with(' ')).then_some((n, n + 1))
}

pub fn is_hr(l: &str) -> bool {
    let t: String = l.chars().filter(|c| !c.is_whitespace()).collect();
    t.len() >= 3 && ["-", "*", "_"].iter().any(|c| t.chars().all(|x| x.to_string() == **c))
}

pub fn fence(l: &str) -> Option<&str> {
    let t = l.trim_start();
    (t.starts_with("```") || t.starts_with("~~~")).then(|| t[3..].trim())
}

/// `[!typ]+ Titel`
pub fn callout(l: &str) -> Option<(String, Option<bool>, String)> {
    let r = l.trim_start().strip_prefix("[!")?;
    let e = r.find(']')?;
    let kind = r[..e].split('|').next().unwrap_or("").trim().to_lowercase();
    let mut rest = &r[e + 1..];
    let fold = match rest.as_bytes().first() {
        Some(b'+') => Some(true),
        Some(b'-') => Some(false),
        _ => None,
    };
    if fold.is_some() {
        rest = &rest[1..];
    }
    Some((kind, fold, rest.trim().into()))
}

/// Byte-Ende der Kopfdaten (hinter dem zweiten `---`), 0 ohne Kopfdaten
pub fn front_end(t: &str) -> usize {
    if !(t.starts_with("---\n")) {
        return 0;
    }
    let mut p = 4;
    for l in t[4..].split_inclusive('\n') {
        p += l.len();
        if l.trim_end() == "---" {
            return p;
        }
    }
    0
}

// ---------------------------------------------------------------- Kopfdaten je Notiz

#[derive(Clone, Debug)]
pub struct LinkRef {
    pub target: String,
    pub r: Range<usize>,
    pub wiki: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub links: Vec<LinkRef>,
    /// Schlagwort mit Lage (Kopfdaten: Lage 0..0)
    pub tags: Vec<(String, Range<usize>)>,
    pub heads: Vec<(usize, String, usize)>,
    /// (Zeilenbereich, Zeichen)
    pub tasks: Vec<(Range<usize>, char)>,
    pub props: Vec<(String, Vec<String>)>,
    pub body: usize,
}

impl Meta {
    pub fn prop(&self, k: &str) -> &[String] {
        self.props.iter().find(|p| p.0.eq_ignore_ascii_case(k)).map(|p| &p.1[..]).unwrap_or(&[])
    }
}

fn scalar(s: &str) -> String {
    let s = s.trim();
    let q = |c| s.len() > 1 && s.starts_with(c) && s.ends_with(c);
    if q('"') || q('\'') { s[1..s.len() - 1].into() } else { s.into() }
}

pub fn meta(t: &str) -> Meta {
    let mut m = Meta { body: front_end(t), ..Default::default() };
    if m.body > 0 {
        for l in t[4..m.body].lines() {
            if l.trim_end() == "---" {
                break;
            }
            if let Some(v) = l.trim_start().strip_prefix("- ").filter(|_| !m.props.is_empty()) {
                m.props.last_mut().unwrap().1.push(scalar(v));
            } else if let Some((k, v)) = l.split_once(':').filter(|(k, _)| !k.starts_with(' ')) {
                let v = v.trim();
                let list = match v.strip_prefix('[').and_then(|x| x.strip_suffix(']')).filter(|x| !x.starts_with('[')) {
                    Some(x) => x.split(',').map(scalar).filter(|x| !x.is_empty()).collect(),
                    None if v.is_empty() => vec![],
                    None => vec![scalar(v)],
                };
                m.props.push((k.trim().into(), list));
            }
        }
        for k in ["tags", "tag"] {
            let v: Vec<_> = m.prop(k).iter().flat_map(|x| x.split([',', ' '])).map(|x| x.trim_start_matches('#').to_string()).filter(|x| !x.is_empty()).collect();
            m.tags.extend(v.into_iter().map(|x| (x, 0..0)));
        }
        // Links in Eigenschaften zählen mit
        let mut p = 4;
        for l in t[4..m.body].split_inclusive('\n') {
            collect(l, p, &mut m);
            p += l.len();
        }
    }
    let mut p = m.body;
    let mut code = false;
    for l in t[m.body..].split_inclusive('\n') {
        let line = l.trim_end_matches('\n');
        if fence(line).is_some() {
            code = !code;
        } else if !code {
            if let Some((n, s)) = heading(line) {
                m.heads.push((n, plain(line[s..].trim_end_matches([' ', '#'])), p));
            }
            if let Some((_, c)) = list_head(line.trim_start_matches(['>', ' '])).and_then(|h| h.task) {
                m.tasks.push((p..p + line.len(), c));
            }
            collect(line, p, &mut m);
        }
        p += l.len();
    }
    m
}

fn collect(line: &str, base: usize, m: &mut Meta) {
    if !line.contains(['[', '#']) {
        return;
    }
    let mut last: Option<Link> = None;
    for s in inline(line) {
        if s.s.code || s.s.comment {
            last = None;
            continue;
        }
        match &s.s.link {
            Some(Link::Tag(t)) if base >= m.body => m.tags.push((t.clone(), base + s.r.start..base + s.r.end)),
            Some(Link::Note(t, _)) => {
                // ein Link besteht aus Zeichen + Text + Zeichen
                if s.s.mark && last.as_ref() == s.s.link.as_ref() {
                    if let Some(x) = m.links.last_mut() {
                        x.r.end = base + s.r.end;
                    }
                    last = None;
                    continue;
                }
                if last.as_ref() != s.s.link.as_ref() {
                    m.links.push(LinkRef { target: t.clone(), r: base + s.r.start..base + s.r.end, wiki: line[s.r.start..].trim_start_matches('!').starts_with("[[") });
                }
                last = s.s.link.clone();
            }
            _ => last = None,
        }
    }
}

/// Text ohne Steuerzeichen
pub fn plain(l: &str) -> String {
    inline(l).iter().filter(|s| !s.s.mark && !s.s.comment).map(|s| &l[s.r.clone()]).collect()
}

/// Wörter wie im Original: Buchstabenfolgen (mit - und '), Zahlen mit Trennern; CJK je Zeichen
pub fn count_words(t: &str) -> usize {
    let mut n = 0;
    let mut inw = false;
    let mut prev_digit = false;
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        let cjk = matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x9FFF | 0xF900..=0xFAFF);
        if cjk {
            n += 1;
            inw = false;
            prev_digit = false;
        } else if c.is_alphanumeric() || (inw && matches!(c, '-' | '\'' | '’')) {
            if !inw {
                n += 1;
            }
            inw = true;
            prev_digit = c.is_ascii_digit();
        } else if inw && prev_digit && matches!(c, '.' | ',') && it.peek().is_some_and(char::is_ascii_digit) {
            prev_digit = false;
        } else {
            inw = false;
            prev_digit = false;
        }
    }
    n
}

// ---------------------------------------------------------------- Blöcke für die Leseansicht

#[derive(Clone, Debug)]
pub enum Block {
    Head(usize, String, usize),
    Para(String),
    /// Einzug, Zeichen, Aufgabe (Zeile, erledigt), Text
    Item { depth: usize, marker: String, task: Option<(usize, char)>, text: String },
    Quote(Vec<Block>),
    Callout { kind: String, fold: Option<bool>, title: String, body: Vec<Block>, line: usize },
    Code(String, String),
    Table(Vec<Vec<String>>, Vec<i8>),
    Rule,
    Embed(String, Option<f32>),
    Math(String),
    Space,
}

pub fn blocks(t: &str) -> Vec<Block> {
    let skip = t[..front_end(t)].lines().count();
    let l: Vec<(usize, &str)> = t.lines().enumerate().skip(skip).collect();
    parse(&l)
}

pub fn cells(l: &str) -> Vec<String> {
    let l = l.trim().trim_start_matches('|');
    let l = l.strip_suffix('|').unwrap_or(l);
    let mut out = vec![String::new()];
    let mut esc = false;
    for c in l.chars() {
        if c == '|' && !esc {
            out.push(String::new());
        } else {
            if c == '|' {
                out.last_mut().unwrap().pop();
            }
            out.last_mut().unwrap().push(c);
        }
        esc = c == '\\';
    }
    out.iter().map(|x| x.trim().to_string()).collect()
}

fn is_table_rule(l: &str) -> bool {
    l.contains('-') && l.contains('|') && l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

fn parse(l: &[(usize, &str)]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut i = 0;
    let mut stack: Vec<usize> = vec![];
    while i < l.len() {
        let (no, s) = l[i];
        let tr = s.trim();
        if tr.is_empty() {
            if !matches!(out.last(), Some(Block::Space) | None) {
                out.push(Block::Space);
            }
            i += 1;
            continue;
        }
        if let Some(h) = list_head(s) {
            let ind = s[..h.indent].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>();
            while stack.last().is_some_and(|x| *x > ind) {
                stack.pop();
            }
            if stack.last().is_none_or(|x| *x < ind) {
                stack.push(ind);
            }
            out.push(Block::Item {
                depth: stack.len() - 1,
                marker: h.number.map(|n| format!("{n}.")).unwrap_or_default(),
                task: h.task.map(|(_, c)| (no, c)),
                text: s[h.text..].into(),
            });
            i += 1;
            continue;
        }
        if !s.starts_with([' ', '\t']) {
            stack.clear();
        }
        if let Some(lang) = fence(s) {
            let mut body = vec![];
            i += 1;
            while i < l.len() && fence(l[i].1).is_none() {
                body.push(l[i].1);
                i += 1;
            }
            i += 1;
            out.push(Block::Code(lang.into(), body.join("\n")));
            continue;
        }
        if tr.starts_with("$$") {
            let mut body = tr.trim_start_matches("$$").to_string();
            let mut done = body.trim_end().ends_with("$$");
            i += 1;
            while !done && i < l.len() {
                body.push('\n');
                body += l[i].1;
                done = l[i].1.trim_end().ends_with("$$");
                i += 1;
            }
            out.push(Block::Math(body.trim().trim_end_matches("$$").trim().into()));
            continue;
        }
        if let Some((n, st)) = heading(s) {
            out.push(Block::Head(n, s[st..].trim().into(), no));
            i += 1;
            continue;
        }
        if is_hr(s) {
            out.push(Block::Rule);
            i += 1;
            continue;
        }
        if tr.starts_with('>') {
            let mut inner = vec![];
            while i < l.len() && l[i].1.trim_start().starts_with('>') {
                let x = &l[i].1.trim_start()[1..];
                inner.push((l[i].0, x.strip_prefix(' ').unwrap_or(x)));
                i += 1;
            }
            out.push(match callout(inner[0].1) {
                Some((kind, fold, title)) => Block::Callout { kind, fold, title, body: parse(&inner[1..]), line: inner[0].0 },
                None => Block::Quote(parse(&inner)),
            });
            continue;
        }
        if s.contains('|') && l.get(i + 1).is_some_and(|x| is_table_rule(x.1)) {
            let al: Vec<i8> = cells(l[i + 1].1).iter().map(|c| match (c.starts_with(':'), c.ends_with(':')) {
                (true, true) => 0,
                (false, true) => 1,
                _ => -1,
            }).collect();
            let mut rows = vec![cells(s)];
            i += 2;
            while i < l.len() && l[i].1.contains('|') {
                rows.push(cells(l[i].1));
                i += 1;
            }
            out.push(Block::Table(rows, al));
            continue;
        }
        if let Some((t, w)) = lone_embed(tr) {
            out.push(Block::Embed(t, w));
            i += 1;
            continue;
        }
        // Absatz: Zeilenumbrüche bleiben sichtbar
        let mut p = tr.to_string();
        i += 1;
        while i < l.len() {
            let x = l[i].1;
            let xt = x.trim();
            if xt.is_empty() || list_head(x).is_some() || heading(x).is_some() || fence(x).is_some() || xt.starts_with('>') || xt.starts_with("$$") || is_hr(x) || lone_embed(xt).is_some() || (x.contains('|') && l.get(i + 1).is_some_and(|y| is_table_rule(y.1))) {
                break;
            }
            p.push('\n');
            p += xt;
            i += 1;
        }
        out.push(Block::Para(p));
    }
    out
}

/// Zeile, die nur aus einer Einbettung besteht → (Ziel, Breite)
pub fn lone_embed(l: &str) -> Option<(String, Option<f32>)> {
    let l = l.trim();
    if !l.starts_with('!') {
        return None;
    }
    let s = inline(l);
    let first = s.first()?.s.link.clone()?;
    if !s.iter().all(|x| x.s.link.as_ref() == Some(&first)) {
        return None;
    }
    let width = s.iter().find(|x| !x.s.mark).and_then(|x| l[x.r.clone()].split('x').next()?.parse().ok());
    match first {
        Link::Note(t, true) => Some((t, width)),
        _ => None,
    }
}

/// Setzt eine Eigenschaft in den Kopfdaten oder nimmt sie heraus (None). Der Rest bleibt unverändert.
pub fn set_prop(t: &str, key: &str, val: Option<&str>) -> String {
    let line = val.map(|v| {
        let plain = !v.is_empty() && !v.starts_with(['"', '\'', '[', '{', '-', '#', '&', '*', '!', '|', '>', '%', '@', ' ']) && !v.contains(": ") && !v.contains(" #") && !v.ends_with([':', ' ']);
        if plain { format!("{key}: {v}") } else { format!("{key}: \"{}\"", v.replace('\\', "\\\\").replace('"', "\\\"")) }
    });
    let end = front_end(t);
    if end == 0 {
        return match line {
            Some(l) => format!("---\n{l}\n---\n{t}"),
            None => t.to_string(),
        };
    }
    let mut out = String::from("---\n");
    let mut done = false;
    let mut skip = false;
    let head = &t[4..end];
    for l in head.split_inclusive('\n') {
        let bare = l.trim_end();
        if bare == "---" {
            if !done {
                if let Some(x) = &line {
                    out += x;
                    out.push('\n');
                }
            }
            out += l;
            break;
        }
        // Folgezeilen einer Liste gehören zur Eigenschaft davor
        if skip && (l.starts_with([' ', '\t']) || bare.starts_with("- ")) {
            continue;
        }
        skip = false;
        let k = l.split_once(':').map(|x| x.0).filter(|k| !k.starts_with([' ', '\t']));
        if k.is_some_and(|k| k.trim().eq_ignore_ascii_case(key)) && !done {
            done = true;
            skip = true;
            if let Some(x) = &line {
                out += x;
                out.push('\n');
            }
            continue;
        }
        out += l;
    }
    out + &t[end..]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn set_prop_keeps_the_rest() {
        let t = "---\ntitel: A\nstatus: offen\ntags:\n  - x\n---\nText";
        assert_eq!(set_prop(t, "status", Some("fertig")), "---\ntitel: A\nstatus: fertig\ntags:\n  - x\n---\nText");
        assert_eq!(set_prop(t, "tags", Some("y")), "---\ntitel: A\nstatus: offen\ntags: y\n---\nText");
        assert_eq!(set_prop(t, "status", None), "---\ntitel: A\ntags:\n  - x\n---\nText");
        assert_eq!(set_prop(t, "neu", Some("a: b")), "---\ntitel: A\nstatus: offen\ntags:\n  - x\nneu: \"a: b\"\n---\nText");
        assert_eq!(set_prop("Text", "status", Some("x")), "---\nstatus: x\n---\nText");
        assert_eq!(set_prop("Text", "status", None), "Text");
        assert_eq!(meta(&set_prop(t, "neu", Some("a: \"b\""))).prop("neu"), ["a: \\\"b\\\""]);
    }
    fn txt(t: &str) -> String {
        plain(t)
    }
    #[test]
    fn inline_marks() {
        assert_eq!(txt("a **b _c_** ~~d~~ ==e== `f*g*`"), "a b c d e f*g*");
        assert_eq!(txt("[[Ziel|Name]] und [x](y.md) snake_case_wort 2*3*4 \\*"), "Name und x snake_case_wort 2*3*4 *".replace("2*3*4", "234"));
        assert_eq!(txt("offen ** nichts"), "offen ** nichts");
        assert_eq!(txt("ä [[ö]] 😀 **ü**"), "ä ö 😀 ü");
    }
    #[test]
    fn meta_finds_all() {
        let m = meta("---\ntags: [a, b]\naliases:\n  - Zwei\n---\n# Kopf\n- [x] fertig #c/d [[N#s|t]]\n```\n[[nein]] #nein\n```\n#123 [q](r%20s.md)");
        assert_eq!(m.tags.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["a", "b", "c/d"]);
        assert_eq!(m.links.iter().map(|l| l.target.as_str()).collect::<Vec<_>>(), ["N#s", "r s.md"]);
        assert_eq!(m.prop("aliases"), ["Zwei"]);
        assert_eq!((m.heads.len(), m.tasks.len(), m.tasks[0].1), (1, 1, 'x'));
    }
    #[test]
    fn link_range_covers_brackets() {
        let t = "vor [[A|b]][[A|b]] nach";
        let m = meta(t);
        assert_eq!(m.links.iter().map(|l| &t[l.r.clone()]).collect::<Vec<_>>(), ["[[A|b]]", "[[A|b]]"]);
    }
    #[test]
    fn block_kinds() {
        let b = blocks("> [!tip]- T\n> - [ ] x\n\n| a | b |\n|--|:-:|\n| 1 | 2 |\n\n![[p.png|200]]");
        assert!(matches!(&b[0], Block::Callout{fold:Some(false),body,..} if matches!(body[0], Block::Item{task:Some((1,' ')),..})));
        assert!(matches!(&b[2], Block::Table(r, _) if r.len()==2));
        assert!(matches!(&b[4], Block::Embed(t, Some(w)) if t=="p.png" && *w==200.0));
        assert_eq!(count_words("Hallo Welt, e-mail 日本"), 5);
        assert_eq!(count_words("Gewicht 72,8 kg und 1.234,56 Euro"), 6);
        assert_eq!(count_words("Version 3.14."), 2);
        assert_eq!(count_words("a,b c.d"), 4);
    }
    #[test]
    fn bare_urls_preserve_balanced_parens() {
        let urls = |t: &str| -> Vec<String> {
            inline(t).into_iter().filter_map(|s| match s.s.link { Some(Link::Url(u)) => Some(u), _ => None }).collect()
        };
        assert_eq!(urls("Siehe https://en.wikipedia.org/wiki/Rust_(programming_language)."), ["https://en.wikipedia.org/wiki/Rust_(programming_language)"]);
        assert_eq!(urls("(https://en.wikipedia.org/wiki/Rust_(programming_language))"), ["https://en.wikipedia.org/wiki/Rust_(programming_language)"]);
        assert_eq!(urls("(https://example.com/a)."), ["https://example.com/a"]);
    }
}
