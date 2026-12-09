use accrete::Accrete;
use leptos::prelude::IntoAny;
use ui_leptos_macro::gen_dispatch;

gen_dispatch! {
    file = "../accrete/src/lib.rs",
    entry = "Accrete",
    object = "accrete"
}
