mod native;

#[cfg(feature = "server")]
fn main() {
    native::install_server_ops();
    dioxus::launch(ui::App);
}

#[cfg(all(feature = "desktop", not(feature = "server")))]
fn main() {
    native::launch_client();
}

#[cfg(not(any(feature = "server", feature = "desktop")))]
fn main() {
    dioxus::launch(ui::App);
}
