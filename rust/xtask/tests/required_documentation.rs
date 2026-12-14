//! Check the purpose of Rust documentation that the file policy allows.

use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    fs,
    path::Path,
};
use syn::{
    Attribute, ImplItem, Item, Meta, Token, TraitItem, UseTree, Visibility, punctuated::Punctuated,
    visit::Visit,
};

fn command(attrs: &[Attribute]) -> bool {
    derives(attrs, &["Args", "Parser", "Subcommand", "ValueEnum"])
}

fn derives(attrs: &[Attribute], names: &[&str]) -> bool {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("derive"))
        .any(|attr| {
            attr.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)
                .expect("derive paths")
                .iter()
                .any(|path| {
                    let parts = &path.segments;
                    let clap = parts.len() == 1
                        || (parts.len() == 2
                            && (parts[0].ident == "clap" || parts[0].ident == "clap_derive"));
                    clap && parts
                        .last()
                        .is_some_and(|segment| names.iter().any(|name| segment.ident == *name))
                })
        })
}

fn command_help(attrs: &[Attribute], roles: &[&str]) -> bool {
    if !derives(attrs, roles) {
        return false;
    }
    let mut short_overridden = false;
    let mut long_overridden = false;
    let mut force_long = false;
    for attr in attrs
        .iter()
        .filter(|attr| attr.path().is_ident("command") || attr.path().is_ident("clap"))
    {
        let Ok(options) = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
        else {
            continue;
        };
        for option in options {
            if matches!(option, Meta::Path(_)) {
                force_long |= option.path().is_ident("long_about");
            } else {
                short_overridden |= option.path().is_ident("about");
                long_overridden |= option.path().is_ident("long_about");
            }
        }
    }
    if !short_overridden {
        return true;
    }
    if long_overridden {
        return false;
    }
    let text = attrs
        .iter()
        .filter_map(doc_value)
        .collect::<Vec<_>>()
        .join("\n");
    force_long || text.trim().lines().any(|line| line.trim().is_empty())
}

fn doc_value(attr: &Attribute) -> Option<String> {
    if attr.path().is_ident("doc")
        && let Meta::NameValue(meta) = &attr.meta
        && let syn::Expr::Lit(expr) = &meta.value
        && let syn::Lit::Str(value) = &expr.lit
    {
        Some(value.value())
    } else {
        None
    }
}

#[derive(Default)]
struct Docs(BTreeSet<proc_macro2::LineColumn>);

impl Docs {
    fn macro_docs(&mut self, tokens: proc_macro2::TokenStream) {
        use proc_macro2::{Delimiter, TokenTree};

        let mut pound = None;
        for token in tokens {
            match token {
                TokenTree::Punct(p) if p.as_char() == '#' => {
                    pound = Some(p.span().start());
                }
                TokenTree::Punct(p) if p.as_char() == '!' => {}
                TokenTree::Group(group) => {
                    let mut body = group.stream().into_iter();
                    if let Some(start) = pound.take()
                        && group.delimiter() == Delimiter::Bracket
                        && matches!(body.next(), Some(TokenTree::Ident(name)) if name == "doc")
                        && matches!(body.next(), Some(TokenTree::Punct(p)) if p.as_char() == '=')
                    {
                        self.0.insert(start);
                    }
                    self.macro_docs(group.stream());
                }
                TokenTree::Punct(_) | TokenTree::Ident(_) | TokenTree::Literal(_) => pound = None,
            }
        }
    }
}

fn is_documentation(attr: &Attribute) -> bool {
    attr.path().is_ident("doc") && matches!(attr.meta, Meta::NameValue(_))
}

impl Visit<'_> for Docs {
    fn visit_macro(&mut self, invocation: &syn::Macro) {
        self.macro_docs(invocation.tokens.clone());
    }

    fn visit_attribute(&mut self, attr: &Attribute) {
        if is_documentation(attr) {
            self.0.insert(attr.pound_token.spans[0].start());
        }
    }
}

fn check_example(code: &str, origins: &[(usize, proc_macro2::LineColumn)], docs: &mut Docs) {
    use ocomment_core::{Language, Policy, ScanOptions, scan};

    let options = ScanOptions {
        policy: Policy::Conservative,
        ..ScanOptions::default()
    };
    let report = scan(code.as_bytes(), Language::Rust, options);
    for comment in report.comments {
        if comment.action().removes() {
            let index = origins.partition_point(|&(byte, _)| byte <= comment.span.start);
            docs.0.insert(origins[index - 1].1);
        }
    }
}

fn check_examples(attributes: &[Attribute], docs: &mut Docs) {
    let mut code = String::new();
    let mut origins = Vec::new();
    let mut fence = None;
    for attr in attributes {
        let Some(value) = doc_value(attr) else {
            continue;
        };
        let start = attr.pound_token.spans[0].start();
        for (offset, line) in value.lines().enumerate() {
            let trimmed = line.trim();
            if let Some((marker, width, rust)) = fence {
                if trimmed.len() >= width && trimmed.trim_start_matches(marker).is_empty() {
                    if rust {
                        check_example(&code, &origins, docs);
                    }
                    code.clear();
                    origins.clear();
                    fence = None;
                } else if rust {
                    origins.push((
                        code.len(),
                        proc_macro2::LineColumn {
                            line: start.line + offset,
                            ..start
                        },
                    ));
                    code.push_str(line);
                    code.push('\n');
                }
            } else if let Some(marker) = trimmed.chars().next().filter(|c| matches!(c, '`' | '~')) {
                let suffix = trimmed.trim_start_matches(marker);
                let width = trimmed.len() - suffix.len();
                if width >= 3 {
                    let info = suffix.trim().split(',').next().unwrap_or_default();
                    let rust = matches!(
                        info,
                        "" | "rust"
                            | "no_run"
                            | "ignore"
                            | "compile_fail"
                            | "should_panic"
                            | "edition2015"
                            | "edition2018"
                            | "edition2021"
                            | "edition2024"
                    );
                    fence = Some((marker, width, rust));
                }
            }
        }
    }
    if !code.is_empty() {
        check_example(&code, &origins, docs);
    }
}

fn hidden(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attr| {
        attr.path().is_ident("doc")
            && attr
                .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
                .is_ok_and(|options| {
                    options
                        .iter()
                        .any(|option| option.path().is_ident("hidden"))
                })
    })
}

fn optional_lines(source: &str, library: bool, root: bool) -> Vec<usize> {
    let file = syn::parse_file(source).expect("Rust source");
    let mut docs = Docs::default();
    docs.visit_file(&file);
    let mut allow = |attributes: &[Attribute]| {
        if hidden(attributes) {
            return;
        }
        for attr in attributes {
            docs.0.remove(&attr.pound_token.spans[0].start());
        }
        check_examples(attributes, &mut docs);
    };
    if root {
        if library {
            allow(&file.attrs);
        } else if let Some(first) = file.attrs.iter().find(|attr| is_documentation(attr)) {
            allow(std::slice::from_ref(first));
        }
    }
    let exports = Exports::collect(&file.items, library, root);
    allow_items(&file.items, &[], library, &exports, &mut allow);
    docs.0.into_iter().map(|start| start.line).collect()
}

fn is_public(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

fn receiver_path(ty: &syn::Type) -> Option<&syn::Path> {
    if let syn::Type::Reference(reference) = ty {
        receiver_path(&reference.elem)
    } else if let syn::Type::Paren(paren) = ty {
        receiver_path(&paren.elem)
    } else if let syn::Type::Path(ty) = ty
        && ty.qself.is_none()
    {
        Some(&ty.path)
    } else {
        None
    }
}

fn is_parameter(generics: &syn::Generics, path: &syn::Path) -> bool {
    generics
        .type_params()
        .any(|param| path.is_ident(&param.ident))
}

fn argument_paths(path: &syn::Path) -> impl Iterator<Item = &syn::Path> {
    path.segments
        .iter()
        .filter_map(|segment| {
            if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
                Some(&args.args)
            } else {
                None
            }
        })
        .flatten()
        .filter_map(|arg| {
            if let syn::GenericArgument::Type(ty) = arg {
                receiver_path(ty)
            } else {
                None
            }
        })
}

fn allow_implementation(
    implementation: &syn::ItemImpl,
    scope: &[syn::Ident],
    exports: &Exports,
    allow: &mut impl FnMut(&[Attribute]),
) {
    let trait_visibility = implementation
        .trait_
        .as_ref()
        .and_then(|(path, _)| exports.type_visibility(scope, path));
    let visible = exports.receiver_visibility(scope, implementation);
    if hidden(&implementation.attrs)
        || !visible
            .unwrap_or_else(|| trait_visibility == Some(true) || exports.exposed.contains(scope))
    {
        return;
    }
    let mut has_public_member = false;
    for member in &implementation.items {
        let attrs = if let ImplItem::Fn(method) = member
            && is_public(&method.vis)
        {
            &method.attrs
        } else if let ImplItem::Const(c) = member
            && is_public(&c.vis)
        {
            &c.attrs
        } else {
            continue;
        };
        allow(attrs);
        has_public_member |= !hidden(attrs);
    }
    let generics = &implementation.generics;
    let concealed =
        |path: &syn::Path| exports.contains_hidden(scope, path, generics, &mut BTreeSet::new());
    let visible_trait = implementation.trait_.as_ref().is_some_and(|(path, _)| {
        trait_visibility != Some(false)
            && argument_paths(path).all(|arg| {
                is_parameter(generics, arg) || exports.type_visibility(scope, arg) != Some(false)
            })
            && !concealed(path)
            && !receiver_path(&implementation.self_ty).is_some_and(concealed)
    });
    if has_public_member || visible_trait {
        allow(&implementation.attrs);
    }
}

type Name = Vec<syn::Ident>;
type Position = proc_macro2::LineColumn;

fn child(scope: &[syn::Ident], ident: &syn::Ident) -> Name {
    let mut path = scope.to_vec();
    path.push(ident.clone());
    path
}

struct Import<'a> {
    item: &'a syn::ItemUse,
    scope: Name,
    path: Name,
    alias: Option<syn::Ident>,
}

impl<'a> Import<'a> {
    fn collect(
        item: &'a syn::ItemUse,
        scope: &[syn::Ident],
        tree: &UseTree,
        prefix: &[syn::Ident],
        imports: &mut Vec<Self>,
    ) {
        let (path, alias) = match tree {
            UseTree::Path(part) => {
                Self::collect(
                    item,
                    scope,
                    &part.tree,
                    &child(prefix, &part.ident),
                    imports,
                );
                return;
            }
            UseTree::Group(group) => {
                for part in &group.items {
                    Self::collect(item, scope, part, prefix, imports);
                }
                return;
            }
            UseTree::Name(name) => {
                let alias = if name.ident == "self" {
                    prefix.last().unwrap_or(&name.ident)
                } else {
                    &name.ident
                };
                (child(prefix, &name.ident), Some(alias.clone()))
            }
            UseTree::Rename(rename) => (child(prefix, &rename.ident), Some(rename.rename.clone())),
            UseTree::Glob(_) => (prefix.to_vec(), None),
        };
        imports.push(Self {
            item,
            scope: scope.to_vec(),
            path,
            alias,
        });
    }
}

fn access_root(scope: &[syn::Ident], vis: &Visibility) -> Name {
    let mut root = scope.to_vec();
    match vis {
        Visibility::Public(_) => root.clear(),
        Visibility::Inherited => {}
        Visibility::Restricted(restriction) => {
            for segment in &restriction.path.segments {
                let name = &segment.ident;
                if name == "crate" {
                    root.clear();
                } else if name == "super" {
                    root.pop();
                } else if name != "self" {
                    root.push(name.clone());
                }
            }
        }
    }
    root
}

#[derive(Clone)]
struct Binding {
    access: Name,
    target: Name,
    public: bool,
    concealed: bool,
    through: Vec<Position>,
}

#[derive(Default)]
struct Namespace {
    bindings: BTreeMap<Name, Binding>,
    reexports: BTreeSet<Name>,
}

impl Namespace {
    fn release_unbound(&self, reserved: &mut BTreeSet<Name>, other: &Self) -> bool {
        let before = reserved.len();
        reserved
            .retain(|name| self.bindings.contains_key(name) || !other.bindings.contains_key(name));
        before != reserved.len()
    }

    fn define(
        &mut self,
        scope: &[syn::Ident],
        ident: &syn::Ident,
        vis: &Visibility,
        attrs: &[Attribute],
    ) {
        let target = child(scope, ident);
        let access = access_root(scope, vis);
        let concealed = hidden(attrs);
        let public = is_public(vis) && !concealed;
        self.bindings
            .entry(target.clone())
            .and_modify(|binding| {
                if access.len() < binding.access.len() {
                    binding.access.clone_from(&access);
                }
                binding.public |= public;
                binding.concealed &= concealed;
            })
            .or_insert(Binding {
                access,
                public,
                concealed,
                target,
                through: Vec::new(),
            });
    }

    fn bind(
        &mut self,
        import: &Import<'_>,
        path: &[syn::Ident],
        source: &[syn::Ident],
        named: &BTreeSet<Name>,
    ) -> bool {
        let public = is_public(&import.item.vis) && !hidden(&import.item.attrs);
        let access = access_root(&import.scope, &import.item.vis);
        let position = import.item.use_token.span.start();
        if let Some(alias) = &import.alias {
            if let Some(mut binding) = self.bindings.get(path).cloned()
                && import.scope.starts_with(&binding.access)
                && let Entry::Vacant(slot) = self.bindings.entry(child(&import.scope, alias))
            {
                binding.access = access;
                binding.public = public;
                binding.through.push(position);
                slot.insert(binding);
                return true;
            }
            return false;
        }
        let mut additions = Vec::new();
        for (original, binding) in &self.bindings {
            let Some((ident, parent)) = original.split_last() else {
                continue;
            };
            if parent != source || !import.scope.starts_with(&binding.access) {
                continue;
            }
            let name = child(&import.scope, ident);
            if !named.contains(&name) {
                let mut binding = binding.clone();
                if access.len() > binding.access.len() {
                    binding.access.clone_from(&access);
                }
                binding.public &= public;
                if let Some(previous) = self.bindings.get(&name) {
                    let wider = (binding.public && !previous.public)
                        || binding.access.len() < previous.access.len();
                    if !wider || previous.target != binding.target || previous.through.is_empty() {
                        continue;
                    }
                }
                binding.through.push(position);
                additions.push((name, binding));
            }
        }
        let changed = !additions.is_empty();
        self.bindings.extend(additions);
        changed
    }
}

#[derive(Default)]
struct Exports {
    root: bool,
    library: bool,
    exposed: BTreeSet<Name>,
    types: Namespace,
    values: Namespace,
    aliases: BTreeMap<Name, (syn::Path, syn::Generics)>,
    selected: BTreeSet<Position>,
}

impl Exports {
    fn collect(items: &[Item], library: bool, root: bool) -> Self {
        let mut api = Self {
            root,
            library,
            ..Self::default()
        };
        if library {
            let mut imports = Vec::new();
            api.index(&[], items, &mut imports);
            api.bind(&imports);
            api.expose();
        }
        api
    }

    fn index<'a>(
        &mut self,
        scope: &[syn::Ident],
        items: &'a [Item],
        imports: &mut Vec<Import<'a>>,
    ) {
        for item in items {
            if let Item::Use(import) = item {
                if import.leading_colon.is_none() {
                    Import::collect(import, scope, &import.tree, &[], imports);
                }
                continue;
            }
            if let Item::Mod(module) = item
                && let Some((_, contents)) = &module.content
            {
                self.index(&child(scope, &module.ident), contents, imports);
            }
            if let Item::ForeignMod(block) = item {
                for member in &block.items {
                    if let syn::ForeignItem::Fn(f) = member {
                        self.values.define(scope, &f.sig.ident, &f.vis, &f.attrs);
                    } else if let syn::ForeignItem::Static(s) = member {
                        self.values.define(scope, &s.ident, &s.vis, &s.attrs);
                    }
                }
            }
            let (namespace, name, vis, attrs) = match item {
                Item::Mod(m) => (&mut self.types, &m.ident, &m.vis, &m.attrs),
                Item::Struct(s) => {
                    if !matches!(s.fields, syn::Fields::Named(_)) {
                        let constructor = s
                            .fields
                            .iter()
                            .map(|field| &field.vis)
                            .chain(std::iter::once(&s.vis))
                            .max_by_key(|vis| (access_root(scope, vis).len(), !is_public(vis)))
                            .unwrap_or(&s.vis);
                        self.values.define(scope, &s.ident, constructor, &s.attrs);
                    }
                    (&mut self.types, &s.ident, &s.vis, &s.attrs)
                }
                Item::Enum(e) => (&mut self.types, &e.ident, &e.vis, &e.attrs),
                Item::Union(u) => (&mut self.types, &u.ident, &u.vis, &u.attrs),
                Item::Trait(t) => (&mut self.types, &t.ident, &t.vis, &t.attrs),
                Item::Type(t) => {
                    if let Some(path) = receiver_path(&t.ty)
                        && !is_parameter(&t.generics, path)
                    {
                        self.aliases
                            .insert(child(scope, &t.ident), (path.clone(), t.generics.clone()));
                    }
                    (&mut self.types, &t.ident, &t.vis, &t.attrs)
                }
                Item::Const(c) => (&mut self.values, &c.ident, &c.vis, &c.attrs),
                Item::Static(s) => (&mut self.values, &s.ident, &s.vis, &s.attrs),
                Item::Fn(f) => (&mut self.values, &f.sig.ident, &f.vis, &f.attrs),
                Item::Use(_)
                | Item::Impl(_)
                | Item::ForeignMod(_)
                | Item::Macro(_)
                | Item::ExternCrate(_)
                | Item::TraitAlias(_)
                | Item::Verbatim(_) => continue,
                _ => continue,
            };
            namespace.define(scope, name, vis, attrs);
        }
    }

    fn lookup<'a>(
        &self,
        scope: &[syn::Ident],
        path: impl IntoIterator<Item = &'a syn::Ident>,
    ) -> Option<Name> {
        let mut name = scope.to_vec();
        for part in path {
            if part == "crate" {
                if !self.root {
                    return None;
                }
                name.clear();
            } else if part == "super" {
                name.pop()?;
            } else if part != "self" {
                if !name.is_empty() {
                    name.clone_from(&self.types.bindings.get(&name)?.target);
                }
                name.push(part.clone());
            }
        }
        Some(name)
    }

    fn bind(&mut self, imports: &[Import<'_>]) {
        let mut type_names = imports
            .iter()
            .filter_map(|import| {
                import
                    .alias
                    .as_ref()
                    .map(|alias| child(&import.scope, alias))
            })
            .collect::<BTreeSet<_>>();
        let mut value_names = type_names.clone();
        loop {
            let mut changed = false;
            for import in imports {
                let Some(path) = self.lookup(&import.scope, &import.path) else {
                    continue;
                };
                let source = self
                    .types
                    .bindings
                    .get(&path)
                    .map_or(&path, |b| &b.target)
                    .clone();
                changed |= self.types.bind(import, &path, &source, &type_names);
                if !import.path.last().is_some_and(|part| part == "self") || import.alias.is_none()
                {
                    changed |= self.values.bind(import, &path, &source, &value_names);
                }
            }
            if !changed {
                let types = self.types.release_unbound(&mut type_names, &self.values);
                let values = self.values.release_unbound(&mut value_names, &self.types);
                if !types && !values {
                    break;
                }
            }
        }
    }

    fn expose(&mut self) {
        self.exposed.insert(Vec::new());
        loop {
            let before = self.exposed.len();
            for (name, binding) in &self.types.bindings {
                if binding.public && self.exposed.contains(&name[..name.len() - 1]) {
                    self.exposed.insert(binding.target.clone());
                }
            }
            if self.exposed.len() == before {
                break;
            }
        }
        for namespace in [&mut self.types, &mut self.values] {
            for (name, binding) in &namespace.bindings {
                if binding.public
                    && !binding.through.is_empty()
                    && self.exposed.contains(&name[..name.len() - 1])
                {
                    namespace.reexports.insert(binding.target.clone());
                    self.selected.extend(&binding.through);
                }
            }
        }
    }

    fn declaration(&self, scope: &[syn::Ident], path: &syn::Path) -> Option<&Name> {
        if path.leading_colon.is_some() {
            return None;
        }
        let path = self.lookup(scope, path.segments.iter().map(|part| &part.ident))?;
        Some(&self.types.bindings.get(&path)?.target)
    }

    fn type_visibility(&self, scope: &[syn::Ident], path: &syn::Path) -> Option<bool> {
        let name = self.declaration(scope, path)?;
        Some(self.types.bindings.get(name)?.public && self.exposed.contains(name))
    }

    fn contains_hidden(
        &self,
        scope: &[syn::Ident],
        path: &syn::Path,
        generics: &syn::Generics,
        visited: &mut BTreeSet<Name>,
    ) -> bool {
        if is_parameter(generics, path) {
            return false;
        }
        if let Some(name) = self.declaration(scope, path) {
            if self
                .types
                .bindings
                .get(name)
                .is_some_and(|binding| binding.concealed)
            {
                return true;
            }
            if !self.exposed.contains(name)
                && let Some((alias, params)) = self.aliases.get(name)
                && visited.insert(name.clone())
                && self.contains_hidden(&name[..name.len() - 1], alias, params, visited)
            {
                return true;
            }
        }
        argument_paths(path).any(|arg| self.contains_hidden(scope, arg, generics, visited))
    }

    fn receiver_visibility(
        &self,
        scope: &[syn::Ident],
        implementation: &syn::ItemImpl,
    ) -> Option<bool> {
        let path = receiver_path(&implementation.self_ty)?;
        if is_parameter(&implementation.generics, path) {
            return None;
        }
        let mut name = self.declaration(scope, path)?;
        let mut visited = BTreeSet::new();
        while let Some((alias, _)) = self.aliases.get(name) {
            if !visited.insert(name) {
                return Some(false);
            }
            let public = self.exposed.contains(name);
            if public && implementation.trait_.is_some() {
                return Some(true);
            }
            name = self.declaration(&name[..name.len() - 1], alias)?;
            if public
                && self
                    .types
                    .bindings
                    .get(name)
                    .is_some_and(|binding| binding.concealed)
            {
                return Some(true);
            }
        }
        Some(self.types.bindings.get(name)?.public && self.exposed.contains(name))
    }
}

fn allow_items(
    items: &[Item],
    scope: &[syn::Ident],
    parent_visible: bool,
    exports: &Exports,
    allow: &mut impl FnMut(&[Attribute]),
) {
    let public = |vis: &Visibility, name: &syn::Ident| {
        is_public(vis) && (parent_visible || exports.types.reexports.contains(&child(scope, name)))
    };
    let public_value = |vis: &Visibility, name: &syn::Ident| {
        is_public(vis) && (parent_visible || exports.values.reexports.contains(&child(scope, name)))
    };
    for item in items {
        if let Item::Mod(module) = item {
            let visible = public(&module.vis, &module.ident) && !hidden(&module.attrs);
            if visible {
                allow(&module.attrs);
            }
            if let Some((_, contents)) = &module.content {
                allow_items(
                    contents,
                    &child(scope, &module.ident),
                    visible,
                    exports,
                    allow,
                );
            }
        } else if let Item::Macro(m) = item
            && exports.library
            && m.mac.path.is_ident("macro_rules")
            && m.attrs.iter().any(|a| a.path().is_ident("macro_export"))
        {
            allow(&m.attrs);
        } else if let Item::Fn(f) = item
            && public_value(&f.vis, &f.sig.ident)
        {
            allow(&f.attrs);
        } else if let Item::Use(import) = item
            && is_public(&import.vis)
            && (parent_visible || exports.selected.contains(&import.use_token.span.start()))
        {
            allow(&import.attrs);
        } else if let Item::Type(t) = item
            && public(&t.vis, &t.ident)
        {
            allow(&t.attrs);
        } else if let Item::Const(c) = item
            && public_value(&c.vis, &c.ident)
        {
            allow(&c.attrs);
        } else if let Item::Static(s) = item
            && public_value(&s.vis, &s.ident)
        {
            allow(&s.attrs);
        } else if let Item::Trait(t) = item
            && public(&t.vis, &t.ident)
            && !hidden(&t.attrs)
        {
            allow(&t.attrs);
            for member in &t.items {
                match member {
                    TraitItem::Const(c) => allow(&c.attrs),
                    TraitItem::Fn(f) => allow(&f.attrs),
                    TraitItem::Type(ty) => allow(&ty.attrs),
                    TraitItem::Macro(_) | TraitItem::Verbatim(_) => {}
                    _ => continue,
                }
            }
        } else if let Item::Struct(s) = item {
            let visible = public(&s.vis, &s.ident) && !hidden(&s.attrs);
            let help = command(&s.attrs);
            if visible || help {
                if visible || command_help(&s.attrs, &["Parser", "Args"]) {
                    allow(&s.attrs);
                }
                for field in &s.fields {
                    if (visible && is_public(&field.vis))
                        || (help && !field.attrs.iter().any(|a| a.path().is_ident("command")))
                    {
                        allow(&field.attrs);
                    }
                }
            }
        } else if let Item::Union(u) = item
            && public(&u.vis, &u.ident)
            && !hidden(&u.attrs)
        {
            allow(&u.attrs);
            for field in &u.fields.named {
                if is_public(&field.vis) {
                    allow(&field.attrs);
                }
            }
        } else if let Item::Enum(e) = item {
            let visible = public(&e.vis, &e.ident) && !hidden(&e.attrs);
            let help = command(&e.attrs);
            if !visible && !help {
                continue;
            }
            if visible || command_help(&e.attrs, &["Parser", "Subcommand"]) {
                allow(&e.attrs);
            }
            for variant in &e.variants {
                if hidden(&variant.attrs) && !help {
                    continue;
                }
                allow(&variant.attrs);
                for field in &variant.fields {
                    allow(&field.attrs);
                }
            }
        } else if let Item::ForeignMod(block) = item
            && !hidden(&block.attrs)
        {
            for member in &block.items {
                if let syn::ForeignItem::Fn(f) = member
                    && public_value(&f.vis, &f.sig.ident)
                {
                    allow(&f.attrs);
                } else if let syn::ForeignItem::Static(s) = member
                    && public_value(&s.vis, &s.ident)
                {
                    allow(&s.attrs);
                }
            }
        } else if let Item::Impl(i) = item
            && exports.library
        {
            allow_implementation(i, scope, exports, allow);
        }
    }
}

#[test]
fn a_rust_example_can_end_at_the_end_of_the_documentation() {
    let source = "/// ```rust\n/// // optional\npub fn example() {}";
    assert_eq!(optional_lines(source, true, false), [2]);
}

#[test]
fn longer_rust_fences_and_edition_attributes_preserve_source_locations() {
    let example = r##"/// ````rust,edition2024
/// # // optional
/// let text = "```";
/// `````
/// ~~~edition2021
/// /* optional */
/// ~~~
pub fn example() {}"##;
    assert_eq!(optional_lines(example, true, false), [2, 6]);
}

#[test]
fn rust_examples_keep_comment_inputs_and_reject_explanations() {
    let examples = r##"/// ```
/// // explanation
/// let data = r#"
/// // input
/// "#;
/// ```
/// ```text
/// // text input
/// ```
/// ```rust,no_run
/// let x = "// input"; /* explanation */
/// ```
pub fn example() {}"##;
    assert_eq!(optional_lines(examples, true, false), [2, 11]);
}

#[test]
fn binary_crate_documentation_can_follow_other_attributes() {
    let source = "#![warn(dead_code)]\n#![doc(test(no_crate_inject))]\n//! Crate.\n//! Extra.\n";
    assert_eq!(optional_lines(source, false, true), [4]);
    assert_eq!(optional_lines(source, false, false), [3, 4]);
}

#[test]
fn module_documentation_requires_public_visibility() {
    let source = "/// Library\npub mod api {}\n/// External\npub mod other;\n/// Private\nmod inner {}\n/// Restricted\npub(crate) mod shared {}\n#[doc(hidden)]\n/// Hidden\npub mod hidden {}";
    assert_eq!(optional_lines(source, true, false), [5, 7, 10]);
    assert_eq!(optional_lines(source, false, false), [1, 3, 5, 7, 10]);
}

#[test]
fn inline_items_need_a_visible_module_path() {
    let source = r#"pub mod outer {
//! Intro.
pub mod inner {
/// API.
pub fn visible() {}
/// Private.
fn private() {}
}
}"#;
    assert_eq!(optional_lines(source, true, false), [6]);
    assert_eq!(optional_lines(source, false, false), [2, 4, 6]);
    for visibility in ["", "pub(crate) ", "#[doc(hidden)] pub "] {
        let restricted = source.replacen("pub mod", &format!("{visibility}mod"), 1);
        assert_eq!(optional_lines(&restricted, true, false), [2, 4, 6]);
    }
    let nested =
        "mod commands { #[derive(clap::Args)] struct Options {\n/// Help.\nforce: bool,\n} }";
    assert!(optional_lines(nested, false, false).is_empty());
}

#[test]
fn parser_documentation_supplies_command_help() {
    for item in ["struct Cli {}", "enum Cli { Status }"] {
        let source = format!("/// Display status.\n#[derive(clap::Parser)]\n{item}");
        assert!(optional_lines(&source, false, false).is_empty(), "{item}");
    }
    let values = "/// Internal.\n#[derive(clap::ValueEnum)]\nenum Mode {\n/// Help.\nFast,\n}";
    assert_eq!(optional_lines(values, false, false), [1]);
}

#[test]
fn argument_and_subcommand_groups_supply_help() {
    let source = "/// Options.\n#[derive(Args)]\nstruct Flags {}\n/// Commands.\n#[derive(clap::Subcommand)]\nenum Actions { Run }";
    assert!(optional_lines(source, false, false).is_empty());
    let private = "/// Internal.\n#[derive(Clone)]\nstruct Data {}";
    assert_eq!(optional_lines(private, false, false), [1]);
}

#[test]
fn explicit_command_descriptions_replace_container_documentation() {
    let source = r#"/// Unused.
///
/// More unused text.
#[derive(Parser)]
#[command(about = "Status")]
#[command(long_about = None)]
pub struct Cli {
/// Field help.
verbose: bool,
}"#;
    assert_eq!(optional_lines(source, false, false), [1, 2, 3]);
    assert!(optional_lines(source, true, false).is_empty());
    let long = source.replace("#[command(long_about = None)]", "");
    assert!(optional_lines(&long, false, false).is_empty());
}

#[test]
fn a_replaced_summary_needs_a_long_help_consumer() {
    let source =
        "/// Summary.\n#[derive(clap::Parser)]\n#[command(about = \"Explicit\")]\nstruct Cli {}";
    assert_eq!(optional_lines(source, false, false), [1]);
    let forced = source.replace("about =", "long_about, about =");
    assert!(optional_lines(&forced, false, false).is_empty());
    let trailing = source.replace("Summary.", "Summary.\n///");
    assert_eq!(optional_lines(&trailing, false, false), [1, 2]);
    let detailed = source.replace("Summary.", "Summary.\n///\n/// Description.");
    assert!(optional_lines(&detailed, false, false).is_empty());
}

#[test]
fn unrelated_derives_do_not_exempt_private_documentation() {
    let source =
        "/// Extra.\n#[derive(pest_derive::Parser)]\nstruct Grammar {\n/// Extra.\nfield: bool,\n}";
    assert_eq!(optional_lines(source, false, false), [1, 4]);
    for path in [
        "Parser",
        "clap::Parser",
        "::clap::Parser",
        "clap_derive::Parser",
    ] {
        let cli = source.replace("pest_derive::Parser", path);
        assert!(optional_lines(&cli, false, false).is_empty(), "{path}");
    }
}

#[test]
fn field_documentation_needs_a_visible_parent() {
    let source = r#"pub mod api {
pub struct Entry {
/// Id.
pub id: u8,
}
pub enum Mode {
/// Name.
Named {
/// Id.
id: u8,
},
}
}"#;
    assert!(optional_lines(source, true, false).is_empty());
    for (item, lines) in [
        ("pub struct", vec![3]),
        ("pub enum", vec![7, 9]),
        ("Named", vec![7, 9]),
    ] {
        let restricted = source.replace(item, &format!("#[doc(hidden)] {item}"));
        assert_eq!(optional_lines(&restricted, true, false), lines, "{item}");
    }
}

fn check_item_visibility(item: &str) {
    let source = format!("/// Public.\npub {item}");
    assert!(optional_lines(&source, true, false).is_empty());
    assert_eq!(optional_lines(&source, false, false), [1]);
    for prefix in ["", "pub(crate) ", "#[doc(hidden)] pub "] {
        let restricted = format!("/// Internal.\n{prefix}{item}");
        assert_eq!(
            optional_lines(&restricted, true, false),
            [1],
            "{prefix}{item}"
        );
    }
}

#[test]
fn static_documentation_requires_public_visibility() {
    check_item_visibility("static LIMIT: u32 = 1;");
}

#[test]
fn only_public_library_unions_need_documentation() {
    check_item_visibility("union Bits { pub word: u32 }");
}

#[test]
fn union_fields_need_a_visible_union_and_public_visibility() {
    let source = r#"pub union Bits {
/// Word.
pub word: u32,
/// Private.
bytes: [u8; 4],
/// Hidden.
#[doc(hidden)]
pub hidden: i32,
}"#;
    assert_eq!(optional_lines(source, true, false), [4, 6]);
    for visibility in ["", "pub(crate) ", "#[doc(hidden)] pub "] {
        let restricted = source.replacen("pub union", &format!("{visibility}union"), 1);
        assert_eq!(optional_lines(&restricted, true, false), [2, 4, 6]);
    }
    assert_eq!(optional_lines(source, false, false), [2, 4, 6]);
}

#[test]
fn only_exported_library_macros_supply_public_documentation() {
    let source = r#"/// Public.
#[macro_export]
macro_rules! limit { () => { 1 } }
/// Local.
macro_rules! other { () => { 2 } }
/// Hidden.
#[macro_export]
#[doc(hidden)]
macro_rules! hidden { () => { 3 } }"#;
    assert_eq!(optional_lines(source, true, false), [4, 6]);
    assert_eq!(optional_lines(source, false, false), [1, 4, 6]);
}

#[test]
fn macro_export_places_the_macro_at_the_crate_root() {
    for module in ["mod details", "#[doc(hidden)] pub mod details"] {
        let source = format!(
            "{module} {{\n/// Exported.\n#[macro_export(local_inner_macros)]\nmacro_rules! say {{ () => {{ 1 }} }}\n/// Internal.\npub fn local() {{}}\n}}"
        );
        assert_eq!(optional_lines(&source, true, false), [5]);
        assert_eq!(optional_lines(&source, false, false), [2, 5]);
    }
}

#[test]
fn documentation_on_a_public_reexport_belongs_to_the_api() {
    check_item_visibility("use details::Data;");
}

fn check_foreign_visibility(item: &str) {
    let block = |prefix: &str| format!("unsafe extern \"C\" {{\n/// Entry.\n{prefix}{item}\n}}");
    let source = block("pub ");
    assert!(optional_lines(&source, true, false).is_empty());
    assert_eq!(optional_lines(&source, false, false), [2]);
    let hidden = format!("#[doc(hidden)] {source}");
    assert_eq!(optional_lines(&hidden, true, false), [2]);
    for prefix in ["", "pub(crate) ", "#[doc(hidden)] pub "] {
        assert_eq!(
            optional_lines(&block(prefix), true, false),
            [2],
            "{prefix}{item}"
        );
    }
}

#[test]
fn foreign_functions_need_public_visibility() {
    check_foreign_visibility("fn increment(count: u32) -> u32;");
}

#[test]
fn foreign_statics_need_public_visibility() {
    check_foreign_visibility("static TOTAL: u32;");
}

#[test]
fn members_of_hidden_implementations_are_not_public() {
    let source = r#"pub struct Api;
impl Api {
/// Read.
pub fn read() {}
/// Limit.
pub const LIMIT: usize = 1;
}"#;
    assert!(optional_lines(source, true, false).is_empty());
    let hidden = source.replace("impl Api", "#[doc(hidden)] impl Api");
    assert_eq!(optional_lines(&hidden, true, false), [3, 5]);
}

#[test]
fn hidden_is_effective_next_to_other_documentation_options() {
    let source = r#"#[doc(hidden, alias = "Phantom")]
/// Hidden.
pub struct Grouped;
#[doc(alias = "Excluded", hidden)]
/// Hidden.
pub static VALUE: u32 = 1;
#[doc(alias = "Shown")]
/// Visible.
pub struct Normal;"#;
    assert_eq!(optional_lines(source, true, false), [2, 5]);
}

#[test]
fn public_methods_need_a_visible_receiver_type() {
    let source = r#"impl Api {
/// Read.
pub fn read() {}
/// Limit.
pub const LIMIT: usize = 1;
}
pub struct Api;"#;
    assert!(optional_lines(source, true, false).is_empty());
    for item in [
        "struct Api;",
        "pub(crate) enum Api {}",
        "#[doc(hidden)] pub union Api { pub value: u32 }",
    ] {
        let restricted = source.replace("pub struct Api;", item);
        assert_eq!(optional_lines(&restricted, true, false), [2, 4], "{item}");
    }
}

#[test]
fn inherent_documentation_needs_a_public_implementation() {
    let source = r#"pub struct Api;
/// Accessors.
impl self::Api {
    pub fn read() {}
}
/// Internal.
impl Api {
    fn check() {}
}"#;
    assert_eq!(optional_lines(source, true, false), [6]);
    assert_eq!(optional_lines(source, false, false), [2, 6]);
    for visibility in ["", "pub(crate) ", "#[doc(hidden)] pub "] {
        let restricted = source.replace("pub struct", &format!("{visibility}struct"));
        assert_eq!(optional_lines(&restricted, true, false), [2, 6]);
    }
}

#[test]
fn trait_implementation_documentation_requires_a_public_trait_and_type() {
    let source = r#"pub struct Api;
pub trait Action {}
/// Behavior.
impl self::Action for Api {}"#;
    assert!(optional_lines(source, true, false).is_empty());
    assert_eq!(optional_lines(source, false, false), [3]);
    for item in ["pub trait", "pub struct", "impl self"] {
        let hidden = source.replace(item, &format!("#[doc(hidden)] {item}"));
        assert_eq!(optional_lines(&hidden, true, false), [3]);
    }
    for item in ["trait", "struct"] {
        let local = source.replace(&format!("pub {item}"), item);
        assert_eq!(optional_lines(&local, true, false), [3]);
    }
    let private = format!("mod inner {{\n{source}\n}}");
    assert_eq!(optional_lines(&private, true, false), [4]);
}

#[test]
fn a_reexport_keeps_the_public_declaration_in_a_private_module() {
    let source = r#"mod details {
/// Data.
pub struct Data {
    /// Value.
    pub value: u32,
}
impl Data {
    /// Reset.
    pub fn reset(&mut self) {}
}
/// Other.
pub struct Other;
}
pub use details::Data;"#;
    assert_eq!(optional_lines(source, true, true), [11]);
    assert_eq!(optional_lines(source, false, true), [2, 4, 8, 11]);
    for prefix in ["", "pub(crate) ", "#[doc(hidden)] pub "] {
        let local = source.replace("pub use", &format!("{prefix}use"));
        assert_eq!(optional_lines(&local, true, true), [2, 4, 8, 11]);
    }
}

#[test]
fn grouped_exports_preserve_only_the_listed_items() {
    let source = r#"pub use details::{Data, helper};
mod details {
/// Data.
pub struct Data;
/// Helper.
pub fn helper() {}
/// Other.
pub fn other() {}
}"#;
    assert_eq!(optional_lines(source, true, true), [7]);
}

#[test]
fn an_exported_alias_names_the_original_declaration() {
    let source = r#"pub use details::Value as Public;
mod details {
/// Value.
pub struct Value;
/// Other.
pub struct Public;
}"#;
    assert_eq!(optional_lines(source, true, true), [5]);
}

#[test]
fn glob_exports_include_public_members_only() {
    let source = r#"mod details {
/// Data.
pub struct Data;
/// Private.
struct Private;
/// Internal.
pub(crate) struct Shared;
/// Hidden.
#[doc(hidden)]
pub struct Hidden;
}
pub use details::*;"#;
    assert_eq!(optional_lines(source, true, true), [4, 6, 8]);
    assert_eq!(optional_lines(source, false, true), [2, 4, 6, 8]);
}

#[test]
fn reexports_can_start_at_the_current_module_or_crate_root() {
    for prefix in ["self", "crate"] {
        let source = format!(
            "pub use {prefix}::details::Data;\nmod details {{\n/// Data.\npub struct Data;\n}}"
        );
        assert!(optional_lines(&source, true, true).is_empty(), "{prefix}");
    }
}

#[test]
fn root_qualification_does_not_change_receiver_visibility() {
    let source = r#"struct Internal;
impl crate::Internal {
    /// Helper.
    pub fn helper() {}
}"#;
    assert_eq!(optional_lines(source, true, true), [3]);
    let public = format!("pub {source}");
    assert!(optional_lines(&public, true, true).is_empty());
    let hidden = format!("#[doc(hidden)] {public}");
    assert_eq!(optional_lines(&hidden, true, true), [3]);
}

#[test]
fn root_qualification_does_not_change_trait_visibility() {
    let source = r#"trait Secret {}
pub struct Api;
/// Behavior.
impl crate::Secret for Api {}"#;
    assert_eq!(optional_lines(source, true, true), [3]);
    let public = format!("pub {source}");
    assert!(optional_lines(&public, true, true).is_empty());
    let hidden = format!("#[doc(hidden)] {public}");
    assert_eq!(optional_lines(&hidden, true, true), [3]);
}

#[test]
fn a_selected_import_keeps_its_own_and_the_original_documentation() {
    let source = r#"mod details {
    /// Data.
    pub struct Data;
    /// Alias.
    pub use self::Data as Alias;
    /// Other.
    pub struct Other;
    /// Unused alias.
    pub use self::Other as Unused;
}
pub use details::Alias;"#;
    assert_eq!(optional_lines(source, true, true), [6, 8]);
    assert_eq!(optional_lines(source, false, true), [2, 4, 6, 8]);
}

#[test]
fn selected_aliases_follow_the_chain_in_either_order() {
    for imports in [
        "pub use self::{Data as Early, Other as Unused}; pub use self::Early as Final;",
        "pub use self::Early as Final; pub use self::{Data as Early, Other as Unused};",
    ] {
        let source = format!(
            "mod details {{\n/// Data.\npub struct Data;\n/// Other.\npub struct Other;\n{imports}\n}}\npub use details::Final;"
        );
        assert_eq!(optional_lines(&source, true, true), [4], "{imports}");
    }
}

#[test]
fn a_public_receiver_keeps_methods_in_private_modules() {
    for path in ["crate::Api", "super::super::Api"] {
        let source = format!(
            r#"pub struct Api;
mod details {{
    mod nested {{
        impl {path} {{
            /// Read.
            pub fn read() {{}}
        }}
    }}
}}"#
        );
        assert!(optional_lines(&source, true, true).is_empty(), "{path}");
        for prefix in ["", "pub(crate) ", "#[doc(hidden)] pub "] {
            let private = source.replace("pub struct", &format!("{prefix}struct"));
            assert_eq!(optional_lines(&private, true, true), [5], "{prefix}{path}");
        }
        assert_eq!(optional_lines(&source, false, true), [5]);
    }
}

#[test]
fn qualified_implementations_need_a_public_type_and_trait() {
    let source = r#"mod details {
    pub struct Data;
    pub trait Read {}
}
/// Behavior.
impl crate::details::Read for self::details::Data {}"#;
    for exports in ["", "pub use details::Data;", "pub use details::Read;"] {
        let local = format!("{source}\n{exports}");
        assert_eq!(optional_lines(&local, true, true), [5], "{exports}");
    }
    let public = format!("{source}\npub use details::{{Data, Read}};");
    assert!(optional_lines(&public, true, true).is_empty());
    for item in ["pub struct", "pub trait"] {
        let hidden = public.replace(item, &format!("#[doc(hidden)] {item}"));
        assert_eq!(optional_lines(&hidden, true, true), [5], "{item}");
    }
}

#[test]
fn references_and_parentheses_preserve_the_receiver_scope() {
    for ty in ["&Data", "&mut Data", "(Data)", "&(Data)"] {
        let source = format!(
            "pub trait Visible {{}}\nstruct Data;\n/// Behavior.\nimpl Visible for {ty} {{}}"
        );
        assert_eq!(optional_lines(&source, true, true), [3], "{ty}");
        let public = source.replace("struct Data", "pub struct Data");
        assert!(optional_lines(&public, true, true).is_empty(), "{ty}");
    }
}

#[test]
fn aliases_in_implementation_paths_follow_their_local_declarations() {
    let source = r#"pub struct Data;
pub trait Read {}
pub mod outer {
    use super::{Data as Value, Read as Reader};
    /// Behavior.
    impl Reader for Value {}
}
mod inner {
    use crate::Data;
    impl Data {
        /// Value.
        pub fn value() {}
    }
}"#;
    assert!(optional_lines(source, true, true).is_empty());
    for prefix in ["", "pub(crate) ", "#[doc(hidden)] pub "] {
        let private = source.replace("pub struct", &format!("{prefix}struct"));
        let restricted = source.replace("pub trait", &format!("{prefix}trait"));
        assert_eq!(optional_lines(&private, true, true), [5, 11]);
        assert_eq!(optional_lines(&restricted, true, true), [5]);
    }
}

#[test]
fn reexports_follow_qualified_paths_to_sibling_modules() {
    for source in ["super::details", "crate::details"] {
        let input = format!(
            r#"mod details {{
    /// Data.
    pub struct Data;
    /// Other.
    pub struct Other;
}}
mod middle {{
    /// Alias.
    pub use {source}::Data as Alias;
}}
pub use middle::Alias;
mod hidden {{
    impl crate::Alias {{
        /// Value.
        pub fn value() {{}}
    }}
}}"#
        );
        assert_eq!(optional_lines(&input, true, true), [4], "{source}");
    }
}

#[test]
fn public_traits_on_primitives_are_documented_even_in_private_modules() {
    let source = r#"pub trait Read {}
trait Write {}
mod helpers {
    /// Visible.
    impl crate::Read for u32 {}
    /// Private.
    impl crate::Write for u32 {}
}"#;
    assert_eq!(optional_lines(source, true, true), [6]);
}

#[test]
fn glob_imports_resolve_the_original_receiver_visibility() {
    let source = r#"pub struct Api;
struct Internal;
mod private {
    use super::*;
    impl Api {
        /// Visible.
        pub fn read() {}
    }
}
pub mod public {
    use super::*;
    impl Internal {
        /// Private.
        pub fn read() {}
    }
}"#;
    assert_eq!(optional_lines(source, true, true), [13]);
}

#[test]
fn a_selected_glob_import_exposes_only_the_exported_name() {
    let source = r#"mod details {
    mod inner {
        /// Visible.
        pub struct Api;
        /// Private.
        pub struct Internal;
    }
    /// Visible.
    pub use self::inner::*;
}
pub use details::Api;"#;
    assert_eq!(optional_lines(source, true, true), [5]);
}

#[test]
fn cyclic_glob_exports_follow_unshadowed_names() {
    let source = r#"mod first {
    pub use super::second::*;
    pub struct Shadow;
}
mod second {
    pub use super::first::*;
    /// Visible.
    pub struct Api;
    /// Private.
    pub struct Shadow;
}
pub use first::{Api, Shadow};"#;
    assert_eq!(optional_lines(source, true, true), [9]);
}

#[test]
fn method_documentation_follows_type_aliases_to_their_receiver() {
    let source = r#"pub struct Api;
type Alias = Api;
mod private {
    type Local = crate::Alias;
    impl Local {
        /// Visible.
        pub fn read() {}
    }
}"#;
    assert!(optional_lines(source, true, true).is_empty());
}

#[test]
fn a_type_alias_does_not_publish_methods_on_private_types() {
    let source = r#"struct Internal;
pub type Alias = Internal;
impl Alias {
    /// Private.
    pub fn read() {}
}"#;
    assert_eq!(optional_lines(source, true, true), [4]);
}

#[test]
fn a_public_alias_can_carry_an_implementation_on_a_hidden_type() {
    let source = r#"#[doc(hidden)] pub struct Internal;
pub type Alias = Internal;
mod helpers {
    impl crate::Internal {
        /// Hidden.
        pub fn read() {}
    }
    impl crate::Alias {
        /// Visible.
        pub fn clear() {}
    }
}"#;
    assert_eq!(optional_lines(source, true, true), [5]);
}

#[test]
fn trait_implementations_need_visible_type_arguments() {
    let source = r#"pub trait Read<T> {}
pub struct Api;
struct Private;
#[doc(hidden)] pub struct Hidden;
/// Visible.
impl Read<Api> for u32 {}
/// Private.
impl Read<Private> for u32 {}
/// Hidden.
impl Read<crate::Hidden> for u32 {}"#;
    assert_eq!(optional_lines(source, true, true), [7, 9]);
}

#[test]
fn hidden_arguments_suppress_trait_documentation_inside_wrappers() {
    let source = r#"pub trait Read<T=()> {}
#[doc(hidden)] pub struct Hidden;
struct Private;
/// Visible.
impl Read for Box<Private> {}
/// Hidden.
impl Read for Box<Hidden> {}
/// Hidden.
impl Read<Option<Box<crate::Hidden>>> for u32 {}"#;
    assert_eq!(optional_lines(source, true, true), [6, 8]);
}

#[test]
fn hidden_arguments_are_effective_through_type_aliases() {
    let source = r#"pub trait Read {}
#[doc(hidden)] pub struct Hidden;
type Alias = Hidden;
type Wrapped = Option<Hidden>;
/// Hidden.
impl Read for Box<Alias> {}
/// Hidden.
impl Read for Wrapped {}"#;
    assert_eq!(optional_lines(source, true, true), [5, 7]);
}

#[test]
fn generic_parameters_shadow_module_types_in_implementations() {
    let source = r#"#[doc(hidden)] pub struct T;
pub trait Read<A> {} pub trait Inspect {}
pub struct Wrapper<A>(A);
/// Visible.
impl<T> Read<T> for u32 {}
/// Visible.
impl<T> Read<u32> for Wrapper<T> {}
/// Visible.
impl<T> Inspect for T {}
/// Hidden.
impl<T> Read<crate::T> for Wrapper<T> {}"#;
    assert_eq!(optional_lines(source, true, true), [10]);
}

#[test]
fn a_grouped_self_import_binds_the_parent_name() {
    let source = r#"mod details {
    pub mod api {
        /// Public data.
        pub struct Data;
        /// Unrelated data.
        pub struct Other;
    }
}
use details::api::{self};
pub use api::Data;"#;
    assert_eq!(optional_lines(source, true, true), [5]);
    let renamed = source.replace("{self}", "{self as api}");
    assert_eq!(optional_lines(&renamed, true, true), [5]);
}

#[test]
fn hidden_and_visible_alternatives_keep_their_own_documentation() {
    let hidden = "#[cfg(unix)]\n#[doc(hidden)]\n/// Internal data.\npub struct Api;";
    let visible = "#[cfg(not(unix))]\n/// Public data.\npub struct Api;";
    for (first, second, hidden_line) in [(hidden, visible, 3), (visible, hidden, 6)] {
        let source = format!("{first}\n{second}\nimpl Api {{\n/// Read.\npub fn read() {{}}\n}}");
        assert_eq!(optional_lines(&source, true, true), [hidden_line]);
    }
    let private = visible.replace("pub struct", "struct");
    assert_eq!(
        optional_lines(&format!("{hidden}\n{private}"), true, true),
        [3, 6]
    );
}

#[test]
fn methods_follow_type_visibility_even_when_a_function_has_the_same_name() {
    let source = r#"/// Data.
pub struct Api {}
/// Function.
fn Api() {}
impl Api {
    /// Read.
    pub fn read() {}
}"#;
    assert_eq!(optional_lines(source, true, true), [3]);
    let reverse = source
        .replace("pub struct", "struct")
        .replace("fn Api", "pub fn Api");
    assert_eq!(optional_lines(&reverse, true, true), [1, 6]);
    let hidden = source
        .replace("pub struct", "#[doc(hidden)] pub struct")
        .replace("fn Api", "pub fn Api");
    assert_eq!(optional_lines(&hidden, true, true), [1, 6]);
}

#[test]
fn a_grouped_self_reexport_selects_only_the_type_namespace() {
    let source = r#"mod details {
    /// Public module.
    pub mod api {
        /// Public function.
        pub fn read() {}
    }
    /// A function with the same name.
    pub fn api() {}
}
pub use details::api::{self as public};"#;
    assert_eq!(optional_lines(source, true, true), [7]);
    let both = source.replace("::{self as public}", " as public");
    assert!(optional_lines(&both, true, true).is_empty());
}

#[test]
fn an_inaccessible_glob_candidate_does_not_shadow_an_export() {
    for visibility in ["", "pub(self)"] {
        let source = format!(
            r#"mod left {{
    /// Private data.
    {visibility} struct Api;
}}
mod right {{
    /// Public data.
    pub struct Api;
}}
pub use left::*;
pub use right::*;"#
        );
        assert_eq!(optional_lines(&source, true, true), [2], "{visibility}");
    }
}

#[test]
fn restricted_glob_candidates_stop_at_the_named_ancestor() {
    for visibility in ["pub(super)", "pub(in crate::family)", "pub(in super)"] {
        let source = format!(
            r#"mod family {{
    pub mod left {{ {visibility} struct Api; }}
}}
mod right {{
    /// Public data.
    pub struct Api;
}}
pub use family::left::*;
pub use right::*;"#
        );
        assert!(
            optional_lines(&source, true, true).is_empty(),
            "{visibility}"
        );
    }
}

#[test]
fn glob_imports_of_the_same_item_keep_the_widest_visibility() {
    let header = r#"mod original {
    /// Public data.
    pub struct Api;
    impl Api {
        /// Read.
        pub fn read() {}
    }
}
mod mirror { pub use super::original::Api; }"#;
    let local = "use mirror::*;";
    let public = "pub use original::*;";
    for (first, second) in [(local, public), (public, local)] {
        let source = format!("{header}\n{first}\n{second}");
        assert!(optional_lines(&source, true, true).is_empty(), "{source}");
    }
    let private = format!("{header}\n{local}\nuse original::*;");
    assert_eq!(optional_lines(&private, true, true), [2, 5]);
}

#[test]
fn wider_glob_visibility_propagates_through_earlier_exports() {
    let source = r#"mod original {
    /// Public data.
    pub struct Api;
}
mod mirror { pub use crate::original::Api; }
pub use relay::*;
mod relay {
    use crate::mirror::*;
    pub use crate::second::*;
}
mod second {
    use crate::mirror::*;
    pub use crate::original::*;
}"#;
    assert!(optional_lines(source, true, true).is_empty());
}

#[test]
fn a_visible_module_does_not_publish_the_children_of_a_hidden_alternative() {
    let source = r#"#[cfg(unix)]
#[doc(hidden)]
pub mod api {
    /// Internal.
    pub fn read() {}
    /// Only here.
    pub fn debug() {}
}
#[cfg(not(unix))]
pub mod api {
    /// Public.
    pub fn read() {}
}"#;
    assert_eq!(optional_lines(source, true, true), [4, 6]);
    let exported = "#[doc(hidden)] mod api {\n/// Data.\npub struct Data;\n}\npub use api::Data;";
    assert!(optional_lines(exported, true, true).is_empty());
}

#[test]
fn named_imports_shadow_globs_in_their_own_namespace() {
    for (local, other) in [
        ("fn Api() {}", "struct Api {}"),
        ("struct Api {}", "fn Api() {}"),
        ("mod Api {}", "fn Api() {}"),
        ("fn Api() {}", "mod Api {}"),
    ] {
        let modules = format!(
            "mod local {{\n/// Local.\npub {local}\n}}\nmod other {{\n/// Exported.\npub {other}\n}}"
        );
        for uses in [
            "use local::Api; pub use other::*;",
            "pub use other::*; use local::Api;",
        ] {
            let source = format!("{modules}\n{uses}");
            assert_eq!(optional_lines(&source, true, true), [2], "{source}");
        }
    }
}

#[test]
fn visible_constructors_also_shadow_glob_values() {
    for declaration in ["struct Api;", "struct Api(pub u32);"] {
        let source = format!(
            "mod local {{ pub {declaration} }}\nmod other {{\n/// Hidden by the constructor.\npub fn Api() {{}}\n}}\nuse local::Api;\npub use other::*;"
        );
        assert_eq!(optional_lines(&source, true, true), [3], "{declaration}");
        let direct = source.replace("use local::Api;", declaration);
        assert_eq!(optional_lines(&direct, true, true), [3], "{declaration}");
    }
}

#[test]
fn tuple_constructors_need_access_to_every_field() {
    for fields in ["u32", "pub u8, u32", "pub(self) u32"] {
        let source = format!(
            "mod local {{ pub struct Api({fields}); }}\nmod other {{\n/// Visible function.\npub fn Api() {{}}\n}}\nuse local::Api;\npub use other::*;"
        );
        assert!(optional_lines(&source, true, true).is_empty(), "{fields}");
    }
    let accessible = "mod local { pub struct Api(pub(super) u32); }\nmod other {\n/// Hidden by the constructor.\npub fn Api() {}\n}\nuse local::Api;\npub use other::*;";
    assert_eq!(optional_lines(accessible, true, true), [3]);
}

#[test]
fn only_public_library_traits_need_documentation() {
    let source = "/// API\npub trait Api {}\n/// Private\ntrait Private {}\n/// Internal\npub(crate) trait Internal {}";
    assert_eq!(optional_lines(source, true, false), [3, 5]);
    assert_eq!(optional_lines(source, false, false), [1, 3, 5]);
}

#[test]
fn trait_members_follow_the_visibility_of_the_trait() {
    let members = "/// Type\n type Key;\n/// Limit\n const LIMIT: usize;\n/// Read\n fn read();\n/// Default\n fn fallback() {}\n";
    let source = format!("pub trait Api {{\n{members}}}");
    assert!(optional_lines(&source, true, false).is_empty());
    assert_eq!(optional_lines(&source, false, false), [2, 4, 6, 8]);
    let private = format!("trait Private {{\n{members}}}");
    assert_eq!(optional_lines(&private, true, false), [2, 4, 6, 8]);
    let hidden = format!("#[doc(hidden)]\n{source}");
    assert_eq!(optional_lines(&hidden, true, false), [3, 5, 7, 9]);
    let hidden_method = "pub trait Api {\n#[doc(hidden)]\n/// Internal\n fn internal();\n}";
    assert_eq!(optional_lines(hidden_method, true, false), [3]);
}

#[test]
fn private_documentation_is_not_a_way_around_the_rule() {
    let source = "/// API\npub fn api() {}\n/// prose\nfn private() {}\n/// crate only\npub(crate) fn internal() {}";
    assert_eq!(optional_lines(source, true, false), [3, 5]);
    assert_eq!(optional_lines(source, false, false), [1, 3, 5]);
    let nested = "cases! {\n/// optional\n#[test] fn f() {}\n}";
    assert_eq!(optional_lines(nested, true, false), [2]);
    let cli = "#[derive(clap::Args)]\nstruct Options {\n/// Help.\nforce: bool,\n}";
    assert!(optional_lines(cli, false, false).is_empty());
    assert_eq!(optional_lines("//! Crate.\n//! Extra.\n", false, true), [2]);
    assert!(optional_lines("const INPUT: &str = \"/// input\";", false, false).is_empty());
}

#[test]
fn macros_cannot_hide_documentation_attributes() {
    let nested = r##"cases! {
#[doc = "optional"] fn f() {}
inner! { #[doc = concat!("opt", "ional")] fn g() {} }
#![doc = "more"]
#[doc(hidden)] fn h() {}
const INPUT: &str = "#[doc = \"input\"]";
}"##;
    assert_eq!(optional_lines(nested, true, false), [2, 3, 4]);
}

#[test]
fn public_docs_do_not_exempt_private_docs_on_the_same_line() {
    let source = r#"#[doc = "API"] pub fn api() {} #[doc = "extra"] fn f() {}"#;
    assert_eq!(optional_lines(source, true, false), [1]);
}

fn unexpected_docs(rust: &Path) -> Vec<String> {
    let runtime = rust.join("ocomment/src/runtime");
    let mut unexpected = Vec::new();
    let manifest = fs::read_to_string(rust.join("Cargo.toml")).unwrap();
    let manifest: toml::Value = toml::from_str(&manifest).unwrap();
    for member in manifest["workspace"]["members"].as_array().unwrap() {
        let member = member.as_str().unwrap();
        assert!(
            rust.join(member).is_dir(),
            "Expected a member path: {member}"
        );
        for directory in ["src", "tests", "examples"] {
            let folder = rust.join(member).join(directory);
            if !folder.exists() {
                continue;
            }
            let mut directories = vec![folder.clone()];
            while let Some(current) = directories.pop() {
                for entry in fs::read_dir(&current).unwrap() {
                    let entry = entry.unwrap();
                    let path = entry.path();
                    if entry.file_type().unwrap().is_dir() {
                        let upstream = current == runtime
                            && matches!(
                                entry.file_name().to_str(),
                                Some(
                                    "wasm_component_layer"
                                        | "wasm_runtime_layer"
                                        | "wasmi_runtime_layer"
                                )
                            );
                        if !upstream {
                            directories.push(path);
                        }
                        continue;
                    }
                    if path.extension().is_none_or(|extension| extension != "rs") {
                        continue;
                    }
                    let name = path.file_name().unwrap();
                    let root = (current == folder
                        && (directory != "src" || name == "lib.rs" || name == "main.rs"))
                        || path.ends_with("ocomment/src/runtime/mod.rs");
                    let library = directory == "src"
                        && matches!(member, "ocomment-core" | "ocomment-plugin-sdk");
                    let source = fs::read_to_string(&path).unwrap();
                    let lines = optional_lines(&source, library, root);
                    if !lines.is_empty() {
                        unexpected.push(format!(
                            "{} {lines:?}",
                            path.strip_prefix(rust).unwrap().display()
                        ));
                    }
                }
            }
        }
    }
    unexpected
}

#[test]
fn documentation_serves_the_api_the_compiler_or_clap() {
    let rust = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let unexpected = unexpected_docs(rust);
    assert!(
        unexpected.is_empty(),
        "Optional documentation:\n{}",
        unexpected.join("\n")
    );
}

#[test]
fn every_workspace_member_gets_checked() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = ['extra']\n",
    )
    .unwrap();
    let source = root.join("extra/src");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("main.rs"), "/// optional\nfn main() {}").unwrap();
    let failures = unexpected_docs(root);
    assert_eq!(failures.len(), 1);
    assert!(failures[0].contains("main.rs [1]"));
}

#[test]
fn only_upstream_layers_are_exempt_in_the_runtime() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = ['ocomment']\n",
    )
    .unwrap();
    for name in [
        "host",
        "nested/ocomment/src/runtime/wasm_component_layer",
        "wasm_host_layer",
        "wasm_component_layer",
        "wasm_runtime_layer",
        "wasmi_runtime_layer",
    ] {
        let source = root.join("ocomment/src/runtime").join(name);
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("mod.rs"), "/// optional\nfn internal() {}").unwrap();
    }
    let mut failures = unexpected_docs(root);
    failures.sort();
    assert_eq!(
        failures,
        [
            "host",
            "nested/ocomment/src/runtime/wasm_component_layer",
            "wasm_host_layer"
        ]
        .map(|name| {
            let file = Path::new("ocomment/src/runtime").join(name).join("mod.rs");
            format!("{} [1]", file.display())
        })
    );
}
