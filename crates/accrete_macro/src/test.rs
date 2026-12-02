use super::*;
use quote::quote;
use syn::DeriveInput;

#[test]
fn a_struct_gets_an_accrete_ops_impl() {
    let input = quote! {
        pub struct Frame {
            pub id: Option<String>,
            pub attrs: Option<ClassAttr>,
            pub children: Option<Vec<Accrete>>,
        }
    };
    let ast = syn::parse2::<DeriveInput>(input).expect("parse");
    let output = impl_accrete_ops(&ast).expect("Macro expansion failed");
    let tokens = output.to_string();
    // `TokenStream::to_string` puts a space between every token; compare without whitespace.
    let compact: String = tokens.split_whitespace().collect();

    assert!(
        compact.contains("implAccreteOpsforFrame"),
        "the derive emits the impl for the named struct: {tokens}"
    );
    // The struct carries `attrs` and `children`, so the impl reads them instead of falling back to `None`.
    assert!(
        compact.contains("self.attrs"),
        "a struct with attrs reads its own: {tokens}"
    );
    assert!(
        compact.contains("self.children"),
        "a struct with children reads its own: {tokens}"
    );
}
