#![feature(macro_metavar_expr)]

use leptos::prelude::ServerFnError;

pub mod app;
pub mod socket;

macro_rules! log_macros {
    ($($name:ident,$lvl:expr);+;) => {
        $(#[allow(unused_macros)]
        macro_rules! $name {
            ($$($$arg:tt)*) => {
                $crate::log_f($lvl, format!($$($$arg)*));
            }
        })+

        #[allow(unused_imports)]
        pub(crate) use {$($name),+};
    };
}

log_macros!(
    server_log, log::Level::Info;
    server_error, log::Level::Error;
    server_warn, log::Level::Warn;
);

#[allow(dead_code)]
#[cfg(feature = "ssr")]
fn log_f(level: log::Level, log_str: String) {
    log::log!(level, "{log_str}");
}

#[allow(dead_code)]
#[cfg(not(feature = "ssr"))]
fn log_f(level: log::Level, log_str: String) {
    let action = leptos::server::ServerAction::<ServerLogF>::new();
    action.dispatch(ServerLogF { level, log_str });
}

#[leptos::server]
async fn server_log_f(
    level: log::Level,
    log_str: String,
) -> Result<(), ServerFnError> {
    log::log!(level, "{log_str}");
    Ok(())
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    use crate::app::*;
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(App);
}
