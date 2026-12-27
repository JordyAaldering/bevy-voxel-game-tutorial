//! Source tools for the voxel tutorial, built on `syn`.
//!
//! - `expand <chapter> <out-dir> [--test] [--root FILE]`: copy the crate of a chapter with all
//!   `#[cfg(sinceNN/untilNN/onlyNN)]` gates resolved. Disabled items, fields, variants, params, arms,
//!   statements and expressions are removed. Enabled `cfg` attributes are dropped, and enabled `cfg_attr`s
//!   are unwrapped. Only modules that the chapter actually includes are written. Comments and formatting are kept.
//! - `doc <name|Type::name> [--chapter N] [--body]`: print the location, attributes, doc comment and
//!   signature of every item with that name under `src/`. Also finds items inside an item macro, when the macro
//!   body is normal Rust items (`voxel_ids! { enum ... }`).
//! - `outline <file> [--chapter N]`: list the items of a file with line ranges, cfg gates and a doc summary.
//! - `audit [--all] [FILE...]`: count the chapter gates per file, list the functions and types that have several
//!   versions, and find gates that do nothing in the chapters that compile the file.
//!
//! Predicates other than chapter flags, `test` and `debug_assertions` are unknown: nodes gated by them are kept.

use std::{
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use proc_macro2::{LineColumn, Span, TokenStream};
use syn::{
    Attribute, Expr, FnArg, ImplItem, Item, Meta, Token, TraitItem,
    parse::ParseStream,
    punctuated::Punctuated,
    spanned::Spanned,
    visit::{self, Visit},
};

/// `println!` that exits quietly when stdout is closed (e.g. piped into `head`).
macro_rules! out {
    ($($arg:tt)*) => {{
        use std::io::Write;
        if writeln!(std::io::stdout(), $($arg)*).is_err() {
            std::process::exit(0);
        }
    }};
}

// ---------------------------------------------------------------- cfg evaluation

#[derive(Clone, Copy)]
struct Cfg {
    chapter: u32,
    test: bool,
}

fn eval_meta(meta: &Meta, cfg: Cfg) -> Option<bool> {
    match meta {
        Meta::Path(path) => {
            let id = path.get_ident()?.to_string();
            let num = |prefix: &str| id.strip_prefix(prefix).and_then(|n| n.parse::<u32>().ok());
            match id.as_str() {
                "test" => Some(cfg.test),
                "debug_assertions" => Some(true),
                _ => {
                    if let Some(n) = num("since") {
                        Some(cfg.chapter >= n)
                    } else if let Some(n) = num("until") {
                        Some(cfg.chapter <= n)
                    } else if let Some(n) = num("only") {
                        Some(cfg.chapter == n)
                    } else {
                        None
                    }
                }
            }
        }
        Meta::List(list) => {
            let args = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated).ok()?;
            let vals: Vec<Option<bool>> = args.iter().map(|m| eval_meta(m, cfg)).collect();
            if list.path.is_ident("all") {
                all(&vals)
            } else if list.path.is_ident("any") {
                if vals.contains(&Some(true)) {
                    Some(true)
                } else if vals.iter().all(|v| *v == Some(false)) {
                    Some(false)
                } else {
                    None
                }
            } else if list.path.is_ident("not") && vals.len() == 1 {
                vals[0].map(|b| !b)
            } else {
                None
            }
        }
        Meta::NameValue(_) => None,
    }
}

fn all(vals: &[Option<bool>]) -> Option<bool> {
    if vals.contains(&Some(false)) {
        Some(false)
    } else if vals.iter().all(|v| *v == Some(true)) {
        Some(true)
    } else {
        None
    }
}

enum AttrKind {
    Cfg(Option<bool>),
    /// Predicate value and the span of the predicate.
    CfgAttr(Option<bool>, Span),
    Other,
}

fn classify(attr: &Attribute, cfg: Cfg) -> AttrKind {
    if attr.path().is_ident("cfg") {
        AttrKind::Cfg(attr.parse_args::<Meta>().ok().and_then(|m| eval_meta(&m, cfg)))
    } else if attr.path().is_ident("cfg_attr") {
        let pred = attr.parse_args_with(|input: ParseStream| {
            let meta: Meta = input.parse()?;
            let _rest: TokenStream = input.parse()?;
            Ok(meta)
        });
        match pred {
            Ok(meta) => AttrKind::CfgAttr(eval_meta(&meta, cfg), meta.span()),
            Err(_) => AttrKind::Other,
        }
    } else {
        AttrKind::Other
    }
}

/// `Some(false)` when any `cfg` attribute is disabled, `Some(true)` when all are enabled.
fn enabled(attrs: &[Attribute], cfg: Cfg) -> Option<bool> {
    let vals: Vec<Option<bool>> = attrs
        .iter()
        .filter_map(|a| match classify(a, cfg) {
            AttrKind::Cfg(v) => Some(v),
            _ => None,
        })
        .collect();
    all(&vals)
}

fn item_attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(i) => &i.attrs,
        Item::Enum(i) => &i.attrs,
        Item::ExternCrate(i) => &i.attrs,
        Item::Fn(i) => &i.attrs,
        Item::ForeignMod(i) => &i.attrs,
        Item::Impl(i) => &i.attrs,
        Item::Macro(i) => &i.attrs,
        Item::Mod(i) => &i.attrs,
        Item::Static(i) => &i.attrs,
        Item::Struct(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::TraitAlias(i) => &i.attrs,
        Item::Type(i) => &i.attrs,
        Item::Union(i) => &i.attrs,
        Item::Use(i) => &i.attrs,
        _ => &[],
    }
}

fn impl_item_attrs(item: &ImplItem) -> &[Attribute] {
    match item {
        ImplItem::Const(i) => &i.attrs,
        ImplItem::Fn(i) => &i.attrs,
        ImplItem::Type(i) => &i.attrs,
        ImplItem::Macro(i) => &i.attrs,
        _ => &[],
    }
}

fn trait_item_attrs(item: &TraitItem) -> &[Attribute] {
    match item {
        TraitItem::Const(i) => &i.attrs,
        TraitItem::Fn(i) => &i.attrs,
        TraitItem::Type(i) => &i.attrs,
        TraitItem::Macro(i) => &i.attrs,
        _ => &[],
    }
}

fn expr_attrs(expr: &Expr) -> &[Attribute] {
    macro_rules! attrs {
        ($($v:ident),*) => {
            match expr {
                $(Expr::$v(e) => &e.attrs,)*
                _ => &[],
            }
        };
    }
    attrs!(
        Array, Assign, Async, Await, Binary, Block, Break, Call, Cast, Closure, Const, Continue, Field, ForLoop, Group,
        If, Index, Infer, Let, Lit, Loop, Macro, Match, MethodCall, Paren, Path, Range, RawAddr, Reference, Repeat,
        Return, Struct, Try, TryBlock, Tuple, Unary, Unsafe, While, Yield
    )
}

// ---------------------------------------------------------------- source text

struct Src {
    text: String,
    line_starts: Vec<usize>,
}

impl Src {
    fn new(text: String) -> Self {
        let mut line_starts = vec![0];
        line_starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        Self { text, line_starts }
    }

    fn offset(&self, lc: LineColumn) -> usize {
        let start = self.line_starts.get(lc.line.saturating_sub(1)).copied().unwrap_or(self.text.len());
        self.text[start..].char_indices().nth(lc.column).map_or(self.text.len(), |(i, _)| start + i)
    }

    fn range(&self, span: Span) -> (usize, usize) {
        (self.offset(span.start()), self.offset(span.end()))
    }

    fn slice(&self, span: Span) -> &str {
        let (s, e) = self.range(span);
        &self.text[s..e]
    }

    /// Extend `end` past a following comma (separated by whitespace only).
    fn skip_comma(&self, end: usize) -> usize {
        let rest = &self.text[end..];
        let trimmed = rest.trim_start();
        if trimmed.starts_with(',') {
            end + (rest.len() - trimmed.len()) + 1
        } else {
            end
        }
    }

    /// Widen a range to whole lines when nothing else is on those lines.
    fn widen(&self, s: usize, e: usize) -> (usize, usize) {
        let line_start = self.text[..s].rfind('\n').map_or(0, |i| i + 1);
        let line_end = self.text[e..].find('\n').map_or(self.text.len(), |i| e + i);
        if self.text[line_start..s].trim().is_empty() && self.text[e..line_end].trim().is_empty() {
            (line_start, (line_end + 1).min(self.text.len()))
        } else {
            // Also eat the whitespace after an inline removal.
            let ws = self.text[e..line_end].len() - self.text[e..line_end].trim_start().len();
            (s, e + ws)
        }
    }
}

// ---------------------------------------------------------------- expand

struct Edit {
    start: usize,
    end: usize,
    text: String,
}

struct ModDecl {
    /// Names of the inline modules this declaration is nested in.
    inline: Vec<String>,
    name: String,
    path_attr: Option<String>,
}

/// The value of a `#[path = "..."]` attribute.
fn path_attr(attrs: &[Attribute]) -> Option<String> {
    attrs.iter().find(|a| a.path().is_ident("path")).and_then(|a| match &a.meta {
        Meta::NameValue(nv) => match &nv.value {
            Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(s), ..
            }) => Some(s.value()),
            _ => None,
        },
        _ => None,
    })
}

struct Expander<'a> {
    src: &'a Src,
    cfg: Cfg,
    edits: Vec<Edit>,
    inline: Vec<String>,
    mods: Vec<ModDecl>,
}

impl Expander<'_> {
    fn remove(&mut self, span: Span, comma: bool) {
        let (s, e) = self.src.range(span);
        let e = if comma { self.src.skip_comma(e) } else { e };
        let (start, end) = self.src.widen(s, e);
        self.edits.push(Edit {
            start,
            end,
            text: String::new(),
        });
    }

    /// Remove the node when disabled; otherwise strip its resolved cfg attributes. Returns whether to recurse.
    fn handle(&mut self, attrs: &[Attribute], span: Span, comma: bool) -> bool {
        if enabled(attrs, self.cfg) == Some(false) {
            self.remove(span, comma);
            return false;
        }
        for attr in attrs {
            match classify(attr, self.cfg) {
                AttrKind::Cfg(Some(true)) | AttrKind::CfgAttr(Some(false), _) => self.remove(attr.span(), false),
                AttrKind::CfgAttr(Some(true), pred) => {
                    let (s, e) = self.src.range(attr.span());
                    let (_, pred_end) = self.src.range(pred);
                    // `#[cfg_attr(pred, rest)]` -> `#[rest]`
                    let rest = self.src.text[pred_end..e].trim_start().trim_start_matches(',');
                    let rest = rest.trim_end().strip_suffix(']').unwrap_or(rest).trim_end();
                    let rest = rest.strip_suffix(')').unwrap_or(rest).trim();
                    self.edits.push(Edit {
                        start: s,
                        end: e,
                        text: format!("#[{rest}]"),
                    });
                }
                _ => {}
            }
        }
        true
    }

    fn apply(mut self) -> String {
        self.edits.sort_by_key(|e| (e.start, std::cmp::Reverse(e.end)));
        let mut kept: Vec<Edit> = Vec::new();
        for edit in self.edits {
            if kept.last().is_some_and(|last| edit.start < last.end) {
                continue; // nested in (or overlapping) an earlier edit
            }
            kept.push(edit);
        }
        let mut out = self.src.text.clone();
        for edit in kept.iter().rev() {
            out.replace_range(edit.start..edit.end, &edit.text);
        }
        collapse_blank_lines(&out)
    }
}

fn collapse_blank_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.split_inclusive('\n') {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line);
    }
    out
}

impl<'ast> Visit<'ast> for Expander<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        if !self.handle(item_attrs(item), item.span(), false) {
            return;
        }
        if let Item::Mod(m) = item {
            let name = m.ident.to_string();
            if m.content.is_none() {
                self.mods.push(ModDecl {
                    inline: self.inline.clone(),
                    name,
                    path_attr: path_attr(&m.attrs),
                });
            } else {
                self.inline.push(name);
                visit::visit_item(self, item);
                self.inline.pop();
            }
            return;
        }
        visit::visit_item(self, item);
    }

    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        if self.handle(impl_item_attrs(item), item.span(), false) {
            visit::visit_impl_item(self, item);
        }
    }

    fn visit_trait_item(&mut self, item: &'ast TraitItem) {
        if self.handle(trait_item_attrs(item), item.span(), false) {
            visit::visit_trait_item(self, item);
        }
    }

    fn visit_field(&mut self, field: &'ast syn::Field) {
        if self.handle(&field.attrs, field.span(), true) {
            visit::visit_field(self, field);
        }
    }

    fn visit_variant(&mut self, variant: &'ast syn::Variant) {
        if self.handle(&variant.attrs, variant.span(), true) {
            visit::visit_variant(self, variant);
        }
    }

    fn visit_fn_arg(&mut self, arg: &'ast FnArg) {
        let attrs = match arg {
            FnArg::Receiver(r) => &r.attrs,
            FnArg::Typed(t) => &t.attrs,
        };
        if self.handle(attrs, arg.span(), true) {
            visit::visit_fn_arg(self, arg);
        }
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        if self.handle(&arm.attrs, arm.span(), false) {
            visit::visit_arm(self, arm);
        }
    }

    fn visit_stmt(&mut self, stmt: &'ast syn::Stmt) {
        let attrs: &[Attribute] = match stmt {
            syn::Stmt::Local(l) => &l.attrs,
            syn::Stmt::Macro(m) => &m.attrs,
            syn::Stmt::Expr(e, _) => expr_attrs(e),
            syn::Stmt::Item(_) => &[], // handled by visit_item
        };
        if self.handle(attrs, stmt.span(), false) {
            visit::visit_stmt(self, stmt);
        }
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        if self.handle(expr_attrs(expr), expr.span(), true) {
            visit::visit_expr(self, expr);
        }
    }

    /// Macro bodies are opaque to syn. Look inside the ones that are comma-separated expressions (`vec!`, `format!`, ...).
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if let Ok(exprs) = mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            for expr in &exprs {
                <Self as Visit<'_>>::visit_expr(self, expr);
            }
        }
    }

    fn visit_field_value(&mut self, fv: &'ast syn::FieldValue) {
        if self.handle(&fv.attrs, fv.span(), true) {
            visit::visit_field_value(self, fv);
        }
    }
}

fn parse(path: &Path) -> Result<(Src, syn::File), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file = syn::parse_file(&text).map_err(|e| {
        let lc = e.span().start();
        format!("{}:{}:{}: {e}", path.display(), lc.line, lc.column + 1)
    })?;
    Ok((Src::new(text), file))
}

/// The file of a `mod name;` declaration in `file`, and the directory that holds the child modules of that file.
/// `mod_dir` is that directory for `file` itself. Prints a warning and returns `None` when the file does not exist.
fn resolve_module(file: &Path, mod_dir: &Path, m: &ModDecl) -> Option<(PathBuf, PathBuf)> {
    let mut dir = mod_dir.to_path_buf();
    dir.extend(&m.inline);
    let child = if let Some(p) = &m.path_attr {
        file.parent().unwrap_or(Path::new(".")).join(p)
    } else if dir.join(format!("{}.rs", m.name)).exists() {
        dir.join(format!("{}.rs", m.name))
    } else {
        dir.join(&m.name).join("mod.rs")
    };
    if !child.exists() {
        eprintln!("warning: module `{}` declared in {} not found", m.name, file.display());
        return None;
    }

    let child_mod_dir = if m.path_attr.is_some() || child.file_name().is_some_and(|n| n == "mod.rs") {
        child.parent().unwrap().to_path_buf()
    } else {
        dir.join(&m.name)
    };
    Some((child, child_mod_dir))
}

fn expand(chapter: u32, out_dir: &Path, test: bool, root: Option<PathBuf>) -> Result<(), String> {
    let cfg = Cfg { chapter, test };
    let src_dir = PathBuf::from("src");
    let root = root.unwrap_or_else(|| src_dir.join(format!("chapter{chapter:02}.rs")));
    let root_name =
        if root.starts_with(&src_dir) && root.file_stem().is_some_and(|s| s.to_string_lossy().starts_with("chapter")) {
            PathBuf::from("main.rs")
        } else {
            root.strip_prefix(&src_dir).map(Path::to_path_buf).unwrap_or_else(|_| root.clone())
        };
    // (file, output path, directory that holds its child modules)
    let mut queue = vec![(root.clone(), root_name, root.parent().unwrap_or(Path::new(".")).to_path_buf())];
    let mut seen = std::collections::HashSet::new();

    while let Some((file, out_rel, mod_dir)) = queue.pop() {
        if !seen.insert(file.clone()) {
            continue;
        }
        let (src, ast) = parse(&file)?;
        let mut ex = Expander {
            src: &src,
            cfg,
            edits: vec![],
            inline: vec![],
            mods: vec![],
        };
        ex.visit_file(&ast);
        let mods = std::mem::take(&mut ex.mods);
        let out = ex.apply();

        let out_path = out_dir.join(&out_rel);
        fs::create_dir_all(out_path.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&out_path, out).map_err(|e| e.to_string())?;

        for m in mods {
            let Some((child, child_mod_dir)) = resolve_module(&file, &mod_dir, &m) else {
                continue;
            };
            let rel = child.strip_prefix(&src_dir).map(Path::to_path_buf).unwrap_or_else(|_| child.clone());
            queue.push((child, rel, child_mod_dir));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- doc / outline

struct Found {
    file: PathBuf,
    start: usize,
    end: usize,
    owner: Option<String>,
    header: String,
    full: String,
    enabled: Option<bool>,
}

struct Finder<'a> {
    src: &'a Src,
    file: &'a Path,
    cfg: Option<Cfg>,
    name: &'a str,
    owner_filter: Option<&'a str>,
    /// Enclosing impl/trait/mod: (type for `Type::name` filtering, label, cfg).
    owner: Vec<(String, String, Option<bool>)>,
    found: Vec<Found>,
}

fn last_ident(ty: &str) -> &str {
    let ty = ty.split('<').next().unwrap_or(ty).trim();
    ty.rsplit("::").next().unwrap_or(ty).trim()
}

impl Finder<'_> {
    fn check(&mut self, ident: &syn::Ident, attrs: &[Attribute], span: Span, sig_end: Span) {
        if ident != self.name {
            return;
        }
        let owner = self.owner.last().map(|(_, label, _)| label.clone());
        if let Some(filter) = self.owner_filter
            && self.owner.last().map(|(ty, _, _)| last_ident(ty)) != Some(filter)
        {
            return;
        }
        let en = self.cfg.map(|cfg| {
            let mut vals: Vec<Option<bool>> = self.owner.iter().map(|(_, _, e)| *e).collect();
            vals.push(enabled(attrs, cfg));
            all(&vals)
        });
        let (s, e) = self.src.range(span);
        let (_, h) = self.src.range(sig_end);
        let full = &self.src.text[s..e];
        let header = &self.src.text[s..h.clamp(s, e)];
        self.found.push(Found {
            file: self.file.to_path_buf(),
            start: span.start().line,
            end: span.end().line,
            owner,
            header: header.to_string(),
            full: full.to_string(),
            enabled: en.flatten(),
        });
    }
}

/// The span up to which an item is shown without `--body`: the signature of a function, the whole of short items.
fn header_end(item: &Item) -> Option<(&syn::Ident, &[Attribute], Span)> {
    let whole = item.span();
    Some(match item {
        Item::Fn(i) => (&i.sig.ident, &i.attrs, i.sig.span()),
        Item::Struct(i) => (&i.ident, &i.attrs, whole),
        Item::Enum(i) => (&i.ident, &i.attrs, whole),
        Item::Union(i) => (&i.ident, &i.attrs, whole),
        Item::Trait(i) => (&i.ident, &i.attrs, i.ident.span()),
        Item::Type(i) => (&i.ident, &i.attrs, whole),
        Item::Const(i) => (&i.ident, &i.attrs, i.ty.span()),
        Item::Static(i) => (&i.ident, &i.attrs, i.ty.span()),
        Item::Mod(i) => (&i.ident, &i.attrs, i.ident.span()),
        Item::Macro(i) => (i.ident.as_ref()?, &i.attrs, i.ident.as_ref()?.span()),
        _ => return None,
    })
}

impl<'ast> Visit<'ast> for Finder<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        if let Some((ident, attrs, end)) = header_end(item) {
            self.check(ident, attrs, item.span(), end);
        }
        match item {
            Item::Impl(i) => {
                let ty = self.src.slice(i.self_ty.span()).to_string();
                let label = match &i.trait_ {
                    Some((_, path, _)) => format!("impl {} for {ty}", self.src.slice(path.span())),
                    None => format!("impl {ty}"),
                };
                let en = self.cfg.map(|cfg| enabled(&i.attrs, cfg)).flatten();
                self.owner.push((ty, label, en));
                for it in &i.items {
                    match it {
                        ImplItem::Fn(f) => self.check(&f.sig.ident, &f.attrs, f.span(), f.sig.span()),
                        ImplItem::Const(c) => self.check(&c.ident, &c.attrs, c.span(), c.ty.span()),
                        ImplItem::Type(t) => self.check(&t.ident, &t.attrs, t.span(), t.span()),
                        _ => {}
                    }
                }
                self.owner.pop();
            }
            Item::Trait(t) => {
                let en = self.cfg.map(|cfg| enabled(&t.attrs, cfg)).flatten();
                self.owner.push((t.ident.to_string(), format!("trait {}", t.ident), en));
                for it in &t.items {
                    if let TraitItem::Fn(f) = it {
                        self.check(&f.sig.ident, &f.attrs, f.span(), f.sig.span());
                    }
                }
                self.owner.pop();
            }
            Item::Mod(m) if m.content.is_some() => {
                let en = self.cfg.map(|cfg| enabled(&m.attrs, cfg)).flatten();
                self.owner.push((m.ident.to_string(), format!("mod {}", m.ident), en));
                visit::visit_item(self, item);
                self.owner.pop();
            }
            // Macros around normal items, such as `voxel_ids! { enum ... }` and `since22! { ... }`. The macro counts as
            // a gate when its name is a chapter flag.
            Item::Macro(m) if m.ident.is_none() => {
                if let Ok(body) = m.mac.parse_body::<syn::File>() {
                    let en = self.cfg.and_then(|cfg| eval_meta(&Meta::Path(m.mac.path.clone()), cfg));
                    // Keep the type of the enclosing owner, so that `voxel::BlockType` still matches
                    let ty = self.owner.last().map_or(String::new(), |(ty, _, _)| ty.clone());
                    self.owner.push((ty, format!("{}!", self.src.slice(m.mac.path.span())), en));
                    for item in &body.items {
                        <Self as Visit<'_>>::visit_item(self, item);
                    }

                    self.owner.pop();
                }
            }
            _ => visit::visit_item(self, item), // items nested in function bodies
        }
    }
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn doc(query: &str, cfg: Option<Cfg>, body: bool) -> Result<bool, String> {
    let (owner_filter, name) = match query.rsplit_once("::") {
        Some((o, n)) => (Some(o), n),
        None => (None, query),
    };
    let mut files = vec![];
    rust_files(Path::new("src"), &mut files);
    let mut any = false;
    for file in files {
        let (src, ast) = parse(&file)?;
        let mut finder = Finder {
            src: &src,
            file: &file,
            cfg,
            name,
            owner_filter,
            owner: vec![],
            found: vec![],
        };
        finder.visit_file(&ast);
        for f in finder.found {
            if f.enabled == Some(false) {
                continue;
            }
            any = true;
            let owner = f.owner.map(|o| format!("  ({o})")).unwrap_or_default();
            out!("== {}:{}-{}{owner}", f.file.display(), f.start, f.end);
            let short = f.end - f.start < 30;
            let text = if body || short {
                f.full
            } else {
                format!("{}  {{ … }}", f.header)
            };
            out!("{}\n", dedent(&text));
        }
    }
    Ok(any)
}

fn dedent(text: &str) -> String {
    // The first line starts at the item; later lines keep their original indentation. Remove the common indent.
    let mut lines = text.lines();
    let first = lines.next().unwrap_or("");
    let rest: Vec<&str> = lines.collect();
    let indent =
        rest.iter().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let mut out = first.to_string();
    for l in rest {
        out.push('\n');
        out.push_str(l.get(indent.min(l.len() - l.trim_start().len())..).unwrap_or(l));
    }
    out
}

fn cfg_summary(src: &Src, attrs: &[Attribute]) -> String {
    let gates: Vec<String> = attrs
        .iter()
        .filter(|a| a.path().is_ident("cfg") || a.path().is_ident("cfg_attr"))
        .map(|a| {
            let s = src.slice(a.meta.span());
            let s = s.strip_prefix("cfg(").and_then(|s| s.strip_suffix(')')).unwrap_or(s);
            s.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .collect();
    if gates.is_empty() {
        String::new()
    } else {
        format!(" [{}]", gates.join("; "))
    }
}

fn doc_summary(attrs: &[Attribute]) -> String {
    for a in attrs {
        if a.path().is_ident("doc")
            && let Meta::NameValue(nv) = &a.meta
            && let Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(s), ..
            }) = &nv.value
        {
            let line = s.value().trim().to_string();
            if !line.is_empty() {
                let mut short: String = line.chars().take(90).collect();
                if short.len() < line.len() {
                    short.push('…');
                }
                return format!("  // {short}");
            }
        }
    }
    String::new()
}

fn one_line(text: &str) -> String {
    let s = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.replace("( ", "(").replace(" )", ")").replace(", )", ")");
    if s.chars().count() > 140 {
        s.chars().take(140).collect::<String>() + "…"
    } else {
        s
    }
}

fn outline_items(src: &Src, items: &[Item], cfg: Option<Cfg>, depth: usize) {
    let pad = "  ".repeat(depth);
    for item in items {
        let attrs = item_attrs(item);
        if cfg.is_some_and(|c| enabled(attrs, c) == Some(false)) {
            continue;
        }
        let lines = format!("{}-{}", item.span().start().line, item.span().end().line);
        let gates = cfg_summary(src, attrs);
        let docs = doc_summary(attrs);
        let label = match item {
            Item::Fn(i) => one_line(src.slice(i.sig.span())),
            Item::Struct(i) => format!("struct {}", i.ident),
            Item::Enum(i) => format!("enum {}", i.ident),
            Item::Union(i) => format!("union {}", i.ident),
            Item::Trait(i) => format!("trait {}", i.ident),
            Item::Type(i) => one_line(&format!("type {} = {}", i.ident, src.slice(i.ty.span()))),
            Item::Const(i) => one_line(&format!("const {}: {}", i.ident, src.slice(i.ty.span()))),
            Item::Static(i) => one_line(&format!("static {}: {}", i.ident, src.slice(i.ty.span()))),
            Item::Mod(i) => format!("mod {}", i.ident),
            Item::Macro(i) => match &i.ident {
                Some(id) => format!("macro_rules! {id}"),
                None => one_line(&format!("{}!", src.slice(i.mac.path.span()))),
            },
            Item::Impl(i) => match &i.trait_ {
                Some((_, p, _)) => {
                    one_line(&format!("impl {} for {}", src.slice(p.span()), src.slice(i.self_ty.span())))
                }
                None => one_line(&format!("impl {}", src.slice(i.self_ty.span()))),
            },
            Item::Use(_) | Item::ExternCrate(_) => continue,
            _ => "<item>".to_string(),
        };
        out!("{pad}{lines:>9}  {label}{gates}{docs}");
        match item {
            Item::Impl(i) => {
                for it in &i.items {
                    let attrs = impl_item_attrs(it);
                    if cfg.is_some_and(|c| enabled(attrs, c) == Some(false)) {
                        continue;
                    }
                    let label = match it {
                        ImplItem::Fn(f) => one_line(src.slice(f.sig.span())),
                        ImplItem::Const(c) => format!("const {}", c.ident),
                        ImplItem::Type(t) => format!("type {}", t.ident),
                        _ => continue,
                    };
                    let lines = format!("{}-{}", it.span().start().line, it.span().end().line);
                    out!("{pad}  {lines:>9}  {label}{}{}", cfg_summary(src, attrs), doc_summary(attrs));
                }
            }
            Item::Mod(m) => {
                if let Some((_, items)) = &m.content {
                    outline_items(src, items, cfg, depth + 1);
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------- audit

/// A set of chapters, one bit per chapter number.
type Chapters = u64;

/// The chapters of `within` in which `meta` holds. Tests count as enabled, and so do predicates that
/// are no chapter flag.
fn chapters_where(meta: &Meta, within: Chapters) -> Chapters {
    (0..64)
        .filter(|&n| within & (1 << n) != 0)
        .filter(|&n| eval_meta(meta, Cfg { chapter: n, test: true }) != Some(false))
        .fold(0, |set, n| set | 1 << n)
}

/// Whether the predicate depends on the chapter: it holds in only some of the chapters 0-63, whatever the file.
fn mentions_chapter(meta: &Meta) -> bool {
    chapters_where(meta, Chapters::MAX) != Chapters::MAX
}

/// A set of chapters as text: `17-18`, `10, 22-24` or `none`.
fn show_chapters(set: Chapters) -> String {
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for n in (0..64).filter(|n| set & (1 << n) != 0) {
        match ranges.last_mut() {
            Some((_, end)) if *end + 1 == n => *end = n,
            _ => ranges.push((n, n)),
        }
    }
    if ranges.is_empty() {
        return "none".into();
    }

    let show = |&(a, b): &(u32, u32)| {
        if a == b {
            format!("{a:02}")
        } else {
            format!("{a:02}-{b:02}")
        }
    };
    ranges.iter().map(show).collect::<Vec<_>>().join(", ")
}

/// One definition of a function, struct or enum.
struct Version {
    line: usize,
    chapters: Chapters,
    /// The lines of the item without attributes and comments. Lines with only punctuation are left out, because they
    /// match in any two functions.
    lines: Vec<String>,
}

/// Collects the gates of one file. `chapters` is the set in which the code at the current position is compiled: it
/// starts with the chapters that include the file, and every gate on the way down makes it smaller.
struct Auditor<'a> {
    src: &'a Src,
    chapters: Chapters,
    /// Enclosing inline modules and impl blocks, so that equal names in different places stay apart.
    owner: Vec<String>,
    inline: Vec<String>,
    gates: usize,
    /// Gates that do nothing: (line, what is wrong).
    useless: Vec<(usize, String)>,
    versions: std::collections::BTreeMap<String, Vec<Version>>,
    mods: Vec<(ModDecl, Chapters)>,
}

impl Auditor<'_> {
    /// Counts the gates in `attrs`, and calls `visit` with `chapters` narrowed to where the node is compiled.
    fn scoped(&mut self, attrs: &[Attribute], visit: impl FnOnce(&mut Self)) {
        let outer = self.chapters;
        for attr in attrs {
            let is_cfg = attr.path().is_ident("cfg");
            if !is_cfg && !attr.path().is_ident("cfg_attr") {
                continue;
            }
            let pred = attr.parse_args_with(|input: ParseStream| {
                let meta: Meta = input.parse()?;
                let _rest: TokenStream = input.parse()?;
                Ok(meta)
            });
            let Ok(meta) = pred else {
                continue;
            };
            if !mentions_chapter(&meta) {
                continue;
            }

            self.gates += 1;
            let enabled = chapters_where(&meta, self.chapters);
            if let Some(problem) = self.problem(&meta, enabled) {
                self.useless.push((attr.span().start().line, problem));
            }
            if is_cfg {
                self.chapters = enabled;
            }
        }
        visit(self);
        self.chapters = outer;
    }

    /// Why a gate can be removed or shortened without changing any chapter.
    fn problem(&self, meta: &Meta, enabled: Chapters) -> Option<String> {
        let text = one_line(self.src.slice(meta.span()));
        let here = show_chapters(self.chapters);
        if self.chapters == 0 {
            return None; // inside a gate that is never true, which is already reported
        }
        if enabled == 0 {
            return Some(format!("{text} is never true (compiled in {here})"));
        }
        if enabled == self.chapters {
            return Some(format!("{text} is always true (compiled in {here})"));
        }

        let Meta::List(list) = meta else {
            return None;
        };
        if !list.path.is_ident("all") {
            return None;
        }
        let terms = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated).ok()?;
        let extra = terms
            .iter()
            .filter(|term| mentions_chapter(term))
            .find(|term| chapters_where(term, self.chapters) == self.chapters)?;
        Some(format!("{text}: {} is always true (compiled in {here})", one_line(self.src.slice(extra.span()))))
    }

    fn add_version(&mut self, name: &syn::Ident, attrs: &[Attribute], span: Span) {
        let (_, end) = self.src.range(span);
        let start = attrs.last().map_or(self.src.range(span).0, |a| self.src.range(a.span()).1);
        let lines = self.src.text[start..end]
            .lines()
            .map(str::trim)
            .filter(|l| !l.starts_with("//") && !l.starts_with("#[") && l.contains(char::is_alphanumeric))
            .map(str::to_string)
            .collect();
        let mut path = self.owner.clone();
        path.push(name.to_string());
        self.versions.entry(path.join("::")).or_default().push(Version {
            line: span.start().line,
            chapters: self.chapters,
            lines,
        });
    }
}

impl<'ast> Visit<'ast> for Auditor<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        let attrs = item_attrs(item);
        self.scoped(attrs, |a| match item {
            Item::Mod(m) if m.content.is_none() => {
                let decl = ModDecl {
                    inline: a.inline.clone(),
                    name: m.ident.to_string(),
                    path_attr: path_attr(&m.attrs),
                };
                a.mods.push((decl, a.chapters));
            }
            Item::Mod(m) => {
                a.owner.push(m.ident.to_string());
                a.inline.push(m.ident.to_string());
                visit::visit_item(a, item);
                a.inline.pop();
                a.owner.pop();
            }
            Item::Impl(i) => {
                let ty = one_line(a.src.slice(i.self_ty.span()));
                // Without the generics, so that `MeshData` and `MeshData<'a>` count as the same type
                let ty = last_ident(&ty).to_string();
                a.owner.push(match &i.trait_ {
                    Some((_, path, _)) => format!("<{ty} as {}>", one_line(a.src.slice(path.span()))),
                    None => ty,
                });
                visit::visit_item(a, item);
                a.owner.pop();
            }
            // `since22! { ... }` is a gate around normal items; other item macros only count when they hold items
            Item::Macro(m) if m.ident.is_none() => {
                if let Ok(body) = m.mac.parse_body::<syn::File>() {
                    let outer = a.chapters;
                    a.chapters = chapters_where(&Meta::Path(m.mac.path.clone()), outer);
                    for item in &body.items {
                        <Self as Visit<'_>>::visit_item(a, item);
                    }
                    a.chapters = outer;
                }
            }
            _ => {
                if let Item::Fn(_) | Item::Struct(_) | Item::Enum(_) = item
                    && let Some((name, attrs, _)) = header_end(item)
                {
                    a.add_version(name, attrs, item.span());
                }
                visit::visit_item(a, item);
            }
        });
    }

    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        self.scoped(impl_item_attrs(item), |a| {
            if let ImplItem::Fn(f) = item {
                a.add_version(&f.sig.ident, &f.attrs, f.span());
            }
            visit::visit_impl_item(a, item);
        });
    }

    fn visit_trait_item(&mut self, item: &'ast TraitItem) {
        self.scoped(trait_item_attrs(item), |a| visit::visit_trait_item(a, item));
    }

    fn visit_field(&mut self, field: &'ast syn::Field) {
        self.scoped(&field.attrs, |a| visit::visit_field(a, field));
    }

    fn visit_variant(&mut self, variant: &'ast syn::Variant) {
        self.scoped(&variant.attrs, |a| visit::visit_variant(a, variant));
    }

    fn visit_fn_arg(&mut self, arg: &'ast FnArg) {
        let attrs = match arg {
            FnArg::Receiver(r) => &r.attrs,
            FnArg::Typed(t) => &t.attrs,
        };
        self.scoped(attrs, |a| visit::visit_fn_arg(a, arg));
    }

    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        self.scoped(&arm.attrs, |a| visit::visit_arm(a, arm));
    }

    fn visit_stmt(&mut self, stmt: &'ast syn::Stmt) {
        // The attributes of an expression statement belong to the expression, see `visit_expr`
        let attrs: &[Attribute] = match stmt {
            syn::Stmt::Local(l) => &l.attrs,
            syn::Stmt::Macro(m) => &m.attrs,
            syn::Stmt::Expr(..) | syn::Stmt::Item(_) => &[],
        };
        self.scoped(attrs, |a| visit::visit_stmt(a, stmt));
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        self.scoped(expr_attrs(expr), |a| visit::visit_expr(a, expr));
    }

    fn visit_field_value(&mut self, fv: &'ast syn::FieldValue) {
        self.scoped(&fv.attrs, |a| visit::visit_field_value(a, fv));
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if let Ok(exprs) = mac.parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated) {
            for expr in &exprs {
                <Self as Visit<'_>>::visit_expr(self, expr);
            }
        }
    }
}

fn audit_file<'a>(src: &'a Src, ast: &syn::File, chapters: Chapters) -> Auditor<'a> {
    let mut auditor = Auditor {
        src,
        chapters,
        owner: vec![],
        inline: vec![],
        gates: 0,
        useless: vec![],
        versions: Default::default(),
        mods: vec![],
    };
    auditor.scoped(&ast.attrs, |a| ast.items.iter().for_each(|item| a.visit_item(item)));
    auditor
}

/// The number of lines that two versions share, in the same order (longest common subsequence).
fn common_lines(a: &[String], b: &[String]) -> usize {
    let mut row = vec![0; b.len() + 1];
    for x in a {
        let mut diagonal = 0;
        for (i, y) in b.iter().enumerate() {
            let above = row[i + 1];
            row[i + 1] = if x == y { diagonal + 1 } else { above.max(row[i]) };
            diagonal = above;
        }
    }
    row[b.len()]
}

/// Prints the report of `audit`. Every file is parsed once. The chapters of a file follow from the `mod` lines,
/// starting at the chapter files and the structure editor (whose own `mod` lines are inside `since22!`).
fn audit(only: &[&str], show_all: bool) -> Result<(), String> {
    let mut files = vec![];
    rust_files(Path::new("src"), &mut files);
    let parsed: Vec<(PathBuf, Src, syn::File)> =
        files.into_iter().map(|file| parse(&file).map(|(src, ast)| (file, src, ast))).collect::<Result<_, _>>()?;

    let chapter_of = |file: &Path| -> Option<u32> { file.file_stem()?.to_str()?.strip_prefix("chapter")?.parse().ok() };
    let chapters = parsed.iter().filter_map(|(file, ..)| chapter_of(file)).fold(0, |set, n| set | 1 << n);
    let mut reach = std::collections::HashMap::<PathBuf, Chapters>::new();
    let mut queue: Vec<(PathBuf, PathBuf, Chapters)> = parsed
        .iter()
        .filter_map(|(file, ..)| {
            let set = match chapter_of(file) {
                Some(n) => 1 << n,
                None if file.ends_with("structure_editor.rs") => chapters,
                None => return None,
            };
            Some((file.clone(), PathBuf::from("src"), set))
        })
        .collect();
    while let Some((file, mod_dir, set)) = queue.pop() {
        let known = reach.entry(file.clone()).or_default();
        if *known | set == *known {
            continue;
        }
        *known |= set;
        let Some((_, src, ast)) = parsed.iter().find(|(f, ..)| *f == file) else {
            continue;
        };
        for (decl, set) in audit_file(src, ast, set).mods {
            if set != 0
                && let Some((child, child_mod_dir)) = resolve_module(&file, &mod_dir, &decl)
            {
                queue.push((child, child_mod_dir, set));
            }
        }
    }

    let limit = if show_all { usize::MAX } else { 15 };
    let mut gates = vec![];
    let mut versions = vec![];
    let mut useless = vec![];
    for (file, src, ast) in &parsed {
        let path = file.display().to_string();
        if !only.is_empty() && !only.iter().any(|o| path.ends_with(o)) {
            continue;
        }
        let Some(&set) = reach.get(file) else {
            continue; // no chapter compiles it
        };
        let result = audit_file(src, ast, set);
        gates.push((result.gates, path.clone(), show_chapters(set)));
        useless.extend(result.useless.into_iter().map(|(line, problem)| format!("{path}:{line}  {problem}")));
        for (name, copies) in result.versions {
            if copies.len() < 2 {
                continue;
            }
            // Compare each version with the one before it
            let pairs = copies.windows(2);
            let common: usize = pairs.clone().map(|p| common_lines(&p[0].lines, &p[1].lines)).sum();
            let total: usize = pairs.clone().map(|p| p[0].lines.len() + p[1].lines.len()).sum();
            let identical = pairs.clone().filter(|p| p[0].lines == p[1].lines).count();
            versions.push((
                common,
                (200 * common).checked_div(total).unwrap_or(0),
                identical,
                path.clone(),
                name,
                copies,
            ));
        }
    }

    gates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    out!("Gates  Chapters  File");
    for (count, path, set) in gates.iter().filter(|g| g.0 > 0).take(limit) {
        out!("{count:>5}  {set:<8}  {path}");
    }

    versions.sort_by(|a, b| b.0.cmp(&a.0).then(a.3.cmp(&b.3)));
    out!("\nFunctions and types with several versions (lines shared with the previous version, similarity)");
    for (common, similar, identical, path, name, copies) in versions.iter().take(limit) {
        let ranges: Vec<_> = copies.iter().map(|c| format!("{} :{}", show_chapters(c.chapters), c.line)).collect();
        let note = if *identical > 0 { "  IDENTICAL versions" } else { "" };
        out!("{common:>5}  {similar:>3}%  {name}  {path}  [{}]{note}", ranges.join(" | "));
    }

    out!("\nGates that do nothing");
    for line in &useless {
        out!("  {line}");
    }

    let copies: usize = versions.iter().map(|v| v.5.len()).sum();
    let common: usize = versions.iter().map(|v| v.0).sum();
    let identical: usize = versions.iter().map(|v| v.2).sum();
    out!(
        "\nTotal: {} gates in {} files; {} functions/types with {copies} versions, {common} shared lines, {identical} \
         identical pairs; {} gates that do nothing",
        gates.iter().map(|g| g.0).sum::<usize>(),
        gates.iter().filter(|g| g.0 > 0).count(),
        versions.len(),
        useless.len(),
    );
    Ok(())
}

// ---------------------------------------------------------------- main

const USAGE: &str = "usage:
  chapter-src expand <chapter> <out-dir> [--test] [--root FILE]
  chapter-src doc <name|Type::name> [--chapter N] [--body]
  chapter-src outline <file> [--chapter N]
  chapter-src audit [--all] [FILE...]
Run from the repository root.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let chapter = value("--chapter").and_then(|c| c.parse().ok()).map(|chapter| Cfg { chapter, test: true });

    let result = match args.first().map(String::as_str) {
        Some("expand") if args.len() >= 3 => match args[1].parse() {
            Ok(ch) => expand(ch, Path::new(&args[2]), flag("--test"), value("--root").map(PathBuf::from)).map(|_| true),
            Err(_) => Err(USAGE.to_string()),
        },
        Some("doc") if args.len() >= 2 => doc(&args[1], chapter, flag("--body")),
        Some("outline") if args.len() >= 2 => parse(Path::new(&args[1])).map(|(src, ast)| {
            outline_items(&src, &ast.items, chapter, 0);
            true
        }),
        Some("audit") => {
            let only: Vec<&str> = args[1..].iter().map(String::as_str).filter(|a| !a.starts_with("--")).collect();
            audit(&only, flag("--all")).map(|_| true)
        }
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("not found");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
