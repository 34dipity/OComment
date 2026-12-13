//! Check the purpose of Rust documentation that the file policy allows.

use std::collections::BTreeSet;
use syn::{
    Attribute, ImplItem, Item, Meta, Token, Visibility, punctuated::Punctuated, visit::Visit,
};

fn command(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("derive"))
        .any(|attr| {
            attr.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)
                .expect("derive paths")
                .iter()
                .any(|path| {
                    path.segments.last().is_some_and(|segment| {
                        matches!(
                            segment.ident.to_string().as_str(),
                            "Args" | "Parser" | "Subcommand" | "ValueEnum"
                        )
                    })
                })
        })
}

#[derive(Default)]
struct Docs(BTreeSet<usize>);

impl Docs {
    fn macro_docs(&mut self, tokens: proc_macro2::TokenStream) {
        for token in tokens {
            match token {
                proc_macro2::TokenTree::Group(group) => self.macro_docs(group.stream()),
                proc_macro2::TokenTree::Punct(punct)
                    if punct.as_char() == '#'
                        && punct
                            .span()
                            .source_text()
                            .is_some_and(|text| text.starts_with('/')) =>
                {
                    self.0.insert(punct.span().start().line);
                }
                proc_macro2::TokenTree::Punct(_)
                | proc_macro2::TokenTree::Ident(_)
                | proc_macro2::TokenTree::Literal(_) => {}
            }
        }
    }
}

impl Visit<'_> for Docs {
    fn visit_macro(&mut self, invocation: &syn::Macro) {
        self.macro_docs(invocation.tokens.clone());
    }

    fn visit_attribute(&mut self, attr: &Attribute) {
        if attr.path().is_ident("doc") && matches!(attr.meta, Meta::NameValue(_)) {
            self.0.insert(attr.pound_token.spans[0].start().line);
        }
    }
}

fn optional_lines(source: &str, library: bool, root: bool) -> Vec<usize> {
    let file = syn::parse_file(source).expect("Rust source");
    let mut docs = Docs::default();
    docs.visit_file(&file);
    let mut allow = |attributes: &[Attribute]| {
        if attributes.iter().any(|attr| {
            attr.path().is_ident("doc")
                && attr
                    .parse_args::<syn::Ident>()
                    .is_ok_and(|name| name == "hidden")
        }) {
            return;
        }
        for attr in attributes {
            docs.0.remove(&attr.pound_token.spans[0].start().line);
        }
    };
    if root {
        if library {
            allow(&file.attrs);
        } else if let Some(first) = file.attrs.first() {
            allow(std::slice::from_ref(first));
        }
    }
    let public = |vis: &Visibility| library && matches!(vis, Visibility::Public(_));
    for item in &file.items {
        if let Item::Fn(f) = item
            && public(&f.vis)
        {
            allow(&f.attrs);
        } else if let Item::Type(t) = item
            && public(&t.vis)
        {
            allow(&t.attrs);
        } else if let Item::Const(c) = item
            && public(&c.vis)
        {
            allow(&c.attrs);
        } else if let Item::Struct(s) = item {
            let help = command(&s.attrs);
            if public(&s.vis) || help {
                if public(&s.vis) {
                    allow(&s.attrs);
                }
                for field in &s.fields {
                    if public(&field.vis)
                        || (help && !field.attrs.iter().any(|a| a.path().is_ident("command")))
                    {
                        allow(&field.attrs);
                    }
                }
            }
        } else if let Item::Enum(e) = item
            && (public(&e.vis) || command(&e.attrs))
        {
            if public(&e.vis) {
                allow(&e.attrs);
            }
            for variant in &e.variants {
                allow(&variant.attrs);
                for field in &variant.fields {
                    allow(&field.attrs);
                }
            }
        } else if let Item::Impl(i) = item
            && library
        {
            for member in &i.items {
                if let ImplItem::Fn(method) = member
                    && public(&method.vis)
                {
                    allow(&method.attrs);
                } else if let ImplItem::Const(c) = member
                    && public(&c.vis)
                {
                    allow(&c.attrs);
                }
            }
        }
    }
    docs.0.into_iter().collect()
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
