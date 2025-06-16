use codee::string::FromToStringCodec;
use leptos::{ev::SubmitEvent, html::Input, prelude::*};
use leptos_meta::{provide_meta_context, MetaTags, Stylesheet, Title};
use leptos_router::{
    components::{Route, Router, Routes},
    StaticSegment,
};
use leptos_use::use_cookie;

use serde::{Deserialize, Serialize};

mod feed;

#[derive(Serialize, Deserialize, Clone)]
struct Settings {
    notification_settings: NotificationSetting,
}
#[derive(Serialize, Deserialize, Clone)]
enum NotificationSetting {
    AwayOnly,
    Always,
    Never,
}

pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone() />
                <HydrationScripts options/>
                <MetaTags/>
                <script type="module" src="https://cdn.jsdelivr.net/npm/emoji-picker-element@^1/index.js"></script>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    // Provides context that manages stylesheets, titles, meta tags, etc.
    provide_meta_context();

    let style_url = if std::env::var("NIX_BUILD").is_ok_and(|v| v == "1") {
        let version = env!("CARGO_PKG_VERSION");
        format!("/pkg/rss-chat-{version}.css")
    } else {
        "/pkg/rss-chat.css".to_string()
    };

    view! {
        // injects a stylesheet into the document <head>
        // id=leptos means cargo-leptos will hot-reload this stylesheet
        <Stylesheet id="leptos" href=style_url/>

        // sets the document title
        <Title text="RSS Chat"/>

        // content for this welcome page
        <Router>
            <main>
                <Routes fallback=|| "Page not found.".into_view()>
                    <Route path=StaticSegment("") view=HomePage/>
                </Routes>
            </main>
        </Router>
    }
}

#[component]
fn HomePage() -> impl IntoView {
    use leptos_use::{use_permission, PermissionState};
    let (name, set_name) = use_cookie::<String, FromToStringCodec>("rss-name");

    let notification_permission = use_permission("notifications");
    let req_perm_node_ref: NodeRef<leptos::html::Dialog> = NodeRef::new();

    Effect::new(move || match notification_permission.get() {
        PermissionState::Prompt => {
            if let Some(v) = req_perm_node_ref.get() {
                let _ = v.show_modal();
            }
        }
        _ => {
            if let Some(v) = req_perm_node_ref.get() {
                v.close();
            }
        }
    });

    view! {
        <dialog class="p-8 rounded" node_ref=req_perm_node_ref>
            <button
                class="p-3 rounded shadow bg-gray-100 hover:bg-gray-200 active:bg-gray-400 transition"
                on:click=|_| {
                    let Ok(promise) = web_sys::Notification::request_permission() else {
                        return;
                    };
                    leptos::task::spawn_local(async move {
                        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
                    });
                }
            >
                "Allow notifications"
            </button>
        </dialog>
        {move || match name.get() {
            Some(name) => view! {<feed::Feed name=name/>}.into_any(),
            _ => view! {<SelectName set_name=set_name/>}.into_any(),
        }}
    }
}

/// Check whether a name is acceptable to use
fn validate_name(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    !(name.ends_with("(bot)")
        | name.contains("system")
        | name.contains("admin")
        | (name.is_empty()))
}

#[component]
fn SelectName(set_name: WriteSignal<Option<String>>) -> impl IntoView {
    let input_node_ref: NodeRef<Input> = NodeRef::new();
    let on_submit = move |ev: SubmitEvent| {
        ev.prevent_default();
        let Some(name) = input_node_ref.get().map(|v| v.value()) else {
            return;
        };
        if validate_name(&name) {
            set_name.set(Some(name.trim().to_string()));
        }
    };
    view! {
        <main class="h-screen w-screen flex items-center">
            <div class="flex flex-col items-center w-full">
                <form class="bg-gray-100 rounded shadow p-6" on:submit=on_submit>
                    <input node_ref=input_node_ref placeholder="Enter your name..." class="p-2"/>
                    <button type="submit" class="p-2 ml-2 rounded bg-white hover:bg-gray-200 active:bg-gray-400 active:shadow transition-all">"Join"</button>
                </form>
            </div>
        </main>
    }
}
