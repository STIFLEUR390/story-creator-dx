mod native;

#[cfg(feature = "server")]
fn main() {
    let _observability = api::observability::init("desktop");
    native::install_server_ops();
    dioxus::launch(ui::App);
}

#[cfg(all(feature = "desktop", not(feature = "server")))]
fn main() {
    let _observability = api::observability::init("desktop");
    native::launch_client();
}

#[cfg(not(any(feature = "server", feature = "desktop")))]
fn main() {
    dioxus::launch(ui::App);
}
