use proc_macro::TokenStream;
use proc_macro2::{Ident, Span};
use quote::quote;
use std::collections::HashMap;
use std::fs::read_to_string;
use std::path::PathBuf;
use syn::{parse_file, parse_macro_input};

mod attrs;
use attrs::Attrs;

/// Walk the accrete source, collecting whether each struct has a `sub` field and each enum variant's info.
struct Field {
    name: String,
    r#type: String,
    has_id: bool,
    skip: bool,
}

enum CompInfo {
    Struct { has_sub: bool, has_id: bool },
    Enum { fields: Vec<Field> },
}

fn walk(ast: &syn::File) -> HashMap<String, CompInfo> {
    let mut map = HashMap::new();
    for item in &ast.items {
        match item {
            syn::Item::Struct(s) => {
                let has_sub = s
                    .fields
                    .iter()
                    .any(|f| f.ident.as_ref().is_some_and(|i| i == "children"));
                let has_id = s
                    .fields
                    .iter()
                    .any(|f| f.ident.as_ref().is_some_and(|i| i == "id"));
                map.insert(s.ident.to_string(), CompInfo::Struct { has_sub, has_id });
            }
            syn::Item::Enum(e) => {
                let fields = e
                    .variants
                    .iter()
                    .map(|v| {
                        // Take the type name of the first field
                        let ty = v
                            .fields
                            .iter()
                            .find_map(|f| {
                                if let syn::Type::Path(p) = &f.ty
                                    && let Some(last) = p.path.segments.last()
                                {
                                    Some(last.ident.to_string())
                                } else {
                                    None
                                }
                            })
                            .unwrap_or_default();
                        // Parse #[ui_acrete(has_id = "true", skip = "true")].
                        let mut skip = false;
                        let has_id = v.attrs.iter().any(|a| {
                            a.path().is_ident("ui_acrete")
                                && a.parse_args_with(|input: syn::parse::ParseStream| {
                                    let mut has = false;
                                    while !input.is_empty() {
                                        let k: syn::Ident = input.parse()?;
                                        let _: syn::Token![=] = input.parse()?;
                                        let val: syn::LitStr = input.parse()?;
                                        if k == "has_id" && val.value() == "true" {
                                            has = true;
                                        }
                                        if k == "skip" && val.value() == "true" {
                                            skip = true;
                                        }
                                        let _: Option<syn::Token![,]> = input.parse()?;
                                    }
                                    Ok(has)
                                })
                                .unwrap_or(false)
                        });
                        Field {
                            name: v.ident.to_string(),
                            r#type: ty,
                            has_id,
                            skip,
                        }
                    })
                    .collect();
                map.insert(e.ident.to_string(), CompInfo::Enum { fields });
            }
            _ => {}
        }
    }
    map
}

#[proc_macro]
pub fn gen_dispatch(input: TokenStream) -> TokenStream {
    let cfg = parse_macro_input!(input as Attrs);
    match gen_dispatch_inner(&cfg) {
        Ok(ts) => ts.into(),
        Err(e) => e.to_compile_error().into(),
    }
}

/// The whole expansion, fallible. A proc macro's failure IS a compile error —
/// `panic!` produced one too, but through the panic machinery and without a
/// span, so the diagnostic landed on the macro call with no hint of which
/// attribute was wrong.
fn gen_dispatch_inner(cfg: &Attrs) -> syn::Result<proc_macro2::TokenStream> {
    let span = Span::call_site();
    let missing = |what: &str| syn::Error::new(span, format!("gen_dispatch requires `{what}`"));
    let file = cfg.get("file").ok_or_else(|| missing("file"))?.to_owned();
    let entry = cfg.get("entry").ok_or_else(|| missing("entry"))?.to_owned();
    let object = cfg
        .get("object")
        .ok_or_else(|| missing("object"))?
        .to_owned();

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(&file);
    let path_str = path.to_string_lossy().into_owned();
    let txt = read_to_string(&path)
        .map_err(|e| syn::Error::new(span, format!("read {file} failed: {e}")))?;
    let ast =
        parse_file(&txt).map_err(|e| syn::Error::new(span, format!("parse {file} failed: {e}")))?;
    let info = walk(&ast);

    let entry = Ident::new(&entry, span);
    let object = Ident::new(&object, span);

    let CompInfo::Enum { fields } = info
        .get(&entry.to_string())
        .ok_or_else(|| syn::Error::new(span, format!("no enum {entry} in {file}")))?
    else {
        return Err(syn::Error::new(
            span,
            format!("{entry} is not an enum in {file}"),
        ));
    };

    let mut arms = Vec::new();
    for f in fields {
        let var = Ident::new(&f.name, Span::call_site());
        let comp = Ident::new(&format!("{}_", f.name), Span::call_site());
        if f.skip {
            arms.push(quote! {
                #entry::#var(_) => ().into_any()
            });
            continue;
        }
        let has_sub = info
            .get(&f.r#type)
            .map(|i| matches!(i, CompInfo::Struct { has_sub: true, .. }))
            .unwrap_or(false);
        let has_id_field = info
            .get(&f.r#type)
            .map(|i| matches!(i, CompInfo::Struct { has_id: true, .. }))
            .unwrap_or(false);

        let call = if f.has_id {
            // Components with an id: generate a fallback id counter and pass it to the component.
            // A component whose own struct has no `id` field always gets the generated id; the
            // producer cannot name it.
            let counter = Ident::new(&format!("ID_{}", f.name.to_uppercase()), Span::call_site());
            let tag = format!("{}-{{}}", f.name);
            let choose_id = if has_id_field {
                quote! {
                    let id = c.id.clone().unwrap_or_else(|| {
                        let mut tc = #counter
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        *tc += 1;
                        format!(#tag, *tc)
                    });
                }
            } else {
                quote! {
                    let id = {
                        let mut tc = #counter
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        *tc += 1;
                        format!(#tag, *tc)
                    };
                }
            };
            quote! {
                {
                    static #counter: std::sync::LazyLock<std::sync::Mutex<u32>> =
                        std::sync::LazyLock::new(|| std::sync::Mutex::new(0));
                    #choose_id
                    crate::components::#comp(c.clone(), ctx, id)
                }
            }
        } else {
            quote! { crate::components::#comp(c.clone(), ctx) }
        };

        // Containers with a sub are dispatched recursively inside the component; the macro only dispatches
        let _ = has_sub;

        arms.push(quote! {
            #entry::#var(c) => #call
        });
    }

    let out = quote! {
        // HACK: make rustc track changes to the accrete source
        const _: &[u8] = include_bytes!(#path_str);

        pub fn dispatch(#object: &#entry, ctx: &crate::Ctx) -> leptos::prelude::AnyView {
            match #object {
                #(#arms),*
            }
        }
    };

    Ok(out)
}
