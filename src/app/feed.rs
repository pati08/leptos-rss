use std::sync::Arc;

use codee::string::FromToStringCodec;
use js_sys::Object;
use leptos::wasm_bindgen::{prelude::Closure, JsCast};
use leptos::{html::Textarea, prelude::*};
use leptos_use::{
    use_web_notification, use_websocket_with_options, use_window_focus,
    UseWebSocketOptions,
};
use web_sys::{CustomEvent, EventTarget, MouseEvent};

use crate::socket::UserMessageClient;

#[derive(Clone)]
enum MessageReference {
    None,
    Replying(ArcRwSignal<UserMessageClient>),
}

#[derive(Clone)]
struct Editor(Arc<dyn Fn(u32, String) + Send + Sync + 'static>);

/// Renders the home page of your application.
#[component]
pub fn Feed(name: String) -> impl IntoView {
    use crate::socket::*;
    use leptos_use::UseWebSocketReturn;

    let UseWebSocketReturn {
        ready_state,
        message,
        send,
        ..
    } = use_websocket_with_options::<
        ClientMessage,
        ServerMessage,
        codee::binary::MsgpackSerdeCodec,
        Heartbeat,
        FromToStringCodec,
    >("/api/ws", UseWebSocketOptions::default().heartbeat(2000));

    let connection = Arc::new(ConnectionState::new(
        ready_state,
        message,
        send,
        name.clone(),
    ));

    let editor = {
        let connection = connection.clone();
        move |message, new_message| {
            connection.edit_message(message, new_message)
        }
    };

    provide_context(Editor(Arc::new(editor)));

    provide_context(Arc::clone(&connection));

    let users = connection.users();
    let users = {
        let name = name.clone();
        Memo::new(move |_| {
            users
                .get()
                .into_iter()
                .filter(|i| i.0 != name)
                .collect::<Vec<_>>()
        })
    };

    let messages = connection.messages();

    let visible = use_window_focus();

    {
        let conn = connection.clone();
        Effect::new(move || {
            conn.update_visiblity(visible.get());
        });
    }

    // Handle read receipts and notifications when receiving new messages
    {
        let conn = connection.clone();
        Effect::new(move || {
            if let Some(ServerMessage::MessageSent { message }) =
                conn.message.get()
            {
                if visible.get_untracked() {
                    conn.read_messages();
                } else {
                    (use_web_notification().show)(
                        leptos_use::ShowOptions::default()
                            .title(format!("Message from {}", message.sender))
                            .body(message.get_short()),
                    );
                }
            }
        });
    }
    // Read receipts when returning to the page
    {
        let conn = connection.clone();
        Effect::new(move |prev: Option<bool>| {
            if visible.get() {
                if prev.is_some_and(|v| !v) {
                    conn.read_messages();
                }
                true
            } else {
                false
            }
        });
    }

    let (message_input, set_message_input) = signal(String::new());
    let message_node_ref: NodeRef<Textarea> = NodeRef::new();

    let ref_info = RwSignal::new(MessageReference::None);

    let on_submit = {
        let connection = connection.clone();
        let name = name.clone();
        move || {
            let reply = if let MessageReference::Replying(msg) = ref_info.get()
            {
                Some(msg.get().message.id)
            } else {
                None
            };
            // if let MessageReference::Editing(msg) = ref_info.get() {
            //     connection
            //         .edit_message(msg.get().message.id, message_input.get());
            // } else {
            connection.send_message(name.clone(), message_input.get(), reply);
            // }
            set_message_input.set(String::new());
            if let Some(message_el) = message_node_ref.get() {
                let _ = message_el.focus();
            }
            ref_info.set(MessageReference::None);
        }
    };

    let (users_info_open, set_users_info_open) = signal(true);
    let user_info_div_classes = move || {
        "absolute right-8 bottom-28 p-4 rounded shadow transition-all bg-white"
            .to_string()
            + if users_info_open.get() {
                " w-60 h-60"
            } else {
                " hover:bg-gray-200 active:bg-gray-400 hover:cursor-pointer"
            }
    };

    let (emoji_picker_open, set_emoji_picker_open) = signal(false);

    view! {
        {
            move || {
                let typing_users: Vec<_> = users
                    .get()
                    .into_iter()
                    .filter(|i| i.1)
                    .map(|i| view! {
                        <li>
                            {i.0} " is typing..."
                        </li>
                    })
                    .collect();
                if typing_users.is_empty() {
                    ().into_any()
                } else {
                    view! {
                        <div class="absolute top-4 right-4 p-4 rounded shadow bg-white">
                            <ul class="list-none">
                                {typing_users}
                            </ul>
                        </div>
                    }.into_any()
                }
            }
        }
        {
            let connection = connection.clone();
            view! {
                <EmojiPicker
                    callback=move |emoji: String| {
                        set_message_input.update(|v| v.push_str(&emoji));
                        connection.type_();
                        set_emoji_picker_open.set(false);
                    }
                    open=emoji_picker_open.into()
                />
            }
        }
        <div
            class=user_info_div_classes
            on:click=move |_ev| if !users_info_open.get() {
                set_users_info_open.set(true);
            }
        >
            {move || match users_info_open.get() {
                true => view!{
                    <UsersList users=Signal::derive(users) close=move || set_users_info_open.set(false) />
                }.into_any(),
                false => view!{"Users"}.into_any(),
            }}
        </div>
        <Messages messages=messages name=name.clone() ref_info=ref_info />
        <div class="fixed bottom-0 left-0 flex w-screen flex-col items-center justify-center">
            // <ReplyInfo message=reply_message />
            // <EditingInfo message=editing_message />
            <TypingReferenceInfo ref_info=ref_info/>
            <form
                class="flex w-screen flex-row items-center justify-center gap-2 bg-gray-200 p-3"
                on:submit={
                    let on_submit = on_submit.clone();
                    move |ev| {
                        ev.prevent_default();
                        on_submit();
                    }
                }
            >
                <div class="h-12 basis-2/3 rounded-sm bg-gray-50 shadow-xl ring-2 ring-gray-100 transition focus:outline-none focus:ring-gray-700 flex flex-row">
                    <textarea
                        placeholder="Your message..."
                        required
                        name="contents"
                        class="h-12 basis-2/3 rounded-sm bg-gray-50 px-3 ring-2 ring-gray-100 transition focus:outline-none focus:ring-gray-700 w-full flex-grow resize-none"
                        autocomplete="off"
                        spellcheck="false"
                        on:input:target=move |ev| {
                            ev.prevent_default();
                            set_message_input.set(ev.target().value());
                            connection.type_();
                        }
                        on:keydown={
                            let on_submit = on_submit.clone();
                            move |ev| {
                                if ev.key() == "Enter" && !ev.shift_key() {
                                    ev.prevent_default();
                                    on_submit();
                                }
                            }
                        }
                        prop:value=message_input
                        node_ref=message_node_ref
                    ></textarea>
                    <img src="emoji.png" class="max-h-full hover:cursor-pointer" on:click=move |_ev| set_emoji_picker_open.set(true) />
                </div>
                <button type="submit" class="h-12 basis-10 cursor-pointer rounded-sm bg-gray-50 px-3 font-bold shadow-xl ring-2 ring-gray-100 transition hover:bg-gray-800 hover:text-white hover:ring-0">"Send"</button>
            </form>
        </div>
    }
}

#[component]
fn TypingReferenceInfo(ref_info: RwSignal<MessageReference>) -> impl IntoView {
    move || {
        let str_info: &'static str;
        let msg: ArcRwSignal<UserMessageClient>;
        match ref_info.get() {
            MessageReference::None => return ().into_any(),
            MessageReference::Replying(rmsg) => {
                str_info = "Replying to ";
                msg = rmsg;
            }
        }
        view! {
            <div class="bg-gray-100 px-2 py-1 rounded mb-2 flex flex-row w-1/2">
                <div class="grow">
                    <div class="text-gray-700 text-sm">
                        <span class="italic">{str_info}</span>
                        {let msg = msg.clone(); move || msg.get().message.sender}
                    </div>
                    <div inner_html=move || msg.get().message.message_short></div>
                </div>
                <button
                    class="p-1 rounded shadow m-2"
                    on:click=move |_ev| {
                        ref_info.set(MessageReference::None);
                    }
                >"❌"</button>
            </div>
        }
        .into_any()
    }
}
#[component]
fn ShowReply(msg: UserMessageClient) -> impl IntoView {
    view! {
        <div class="bg-gray-100 pl-2 pr-12 py-1 rounded mb-2 w-max">
            <div class="text-gray-700 text-sm grow">
                <span class="italic">"Replying to "</span>
                {let msg = msg.clone(); move || msg.message.sender.clone()}
            </div>
            <div inner_html=move || msg.message.message_short.clone()></div>
        </div>
    }
    .into_any()
}

#[component]
fn Messages(
    messages: ReadSignal<Vec<ArcRwSignal<crate::socket::UserMessageClient>>>,
    name: String,
    ref_info: RwSignal<MessageReference>,
) -> impl IntoView {
    view! {
        <div>
            <For
                each=move || messages.get().into_iter().rev()
                key=|message| message.get().message.id
                let:message>
                <MessageDisplay
                    name=name.clone()
                    message=message.clone()
                    ref_info=ref_info
                    messages=messages/>
            </For>
        </div>
    }
}

#[component]
fn MessageDisplay(
    name: String,
    message: ArcRwSignal<UserMessageClient>,
    messages: ReadSignal<Vec<ArcRwSignal<UserMessageClient>>>,
    ref_info: RwSignal<MessageReference>,
) -> impl IntoView {
    let message_2 = message.clone();
    let reply_message = move || {
        message_2.get().message.reply_to.and_then(|r| {
            messages
                .get()
                .iter()
                .find(|m| m.get().message.id == r)
                .map(|v| v.get().clone())
        })
    };
    let is_edited = {
        let message = message.clone();
        move || message.get().message.is_edited
    };
    let edited_html = move || {
        if is_edited() {
            view! {
                <p class="text-it">"(Edited)"</p>
            }
            .into_any()
        } else {
            ().into_any()
        }
    };
    let can_edit = {
        let msg = message.clone();
        let name = name.clone();
        move || msg.get().message.sender == name
    };
    let editing_text: RwSignal<Option<String>> = RwSignal::new(None);
    let editing_node_ref: NodeRef<Textarea> = NodeRef::new();

    let edit_button_text = move || {
        if editing_text.get().is_some() {
            "✔️"
        } else {
            "✏️"
        }
    };

    let editor: Editor = use_context().expect("editor not provided in context");
    let m2 = message.clone();
    let edit_button_action = {
        let message = message.clone();
        move |ev: MouseEvent| {
            ev.prevent_default();
            if editing_text.get().is_some() {
                (editor.0)(
                    m2.get_untracked().message.id,
                    editing_node_ref
                        .get_untracked()
                        .expect("hanging node ref")
                        .value(),
                );
                editing_text.set(None);
            } else {
                editing_text
                    .set(Some(message.get_untracked().message.message_md));
            }
        }
    };
    Effect::new(move || {
        if let Some(v) = editing_node_ref.get() {
            if let Err(e) = v.focus() {
                leptos::logging::log!("failed to focus editing box: {e:?}");
            };
            if let Err(e) = v.set_selection_start(Some(v.value().len() as u32))
            {
                leptos::logging::log!(
                    "failed to move cursor in editing box: {e:?}"
                );
            };
        }
    });

    view! {
        <div class="hover:bg-gray-200 transition w-screen px-2 py-4">
            {let message = message.clone(); let name = name.clone(); move || {
                let read_by = message.get().read_by.into_iter().filter(|i| *i != name && *i != message.get().message.sender).collect::<Vec<_>>();
                if read_by.is_empty() {
                    ().into_any()
                } else {
                    view!{
                        <div>"Read by: " {read_by.join(", ")}</div>
                    }.into_any()
                }
            }}
            <div class="hover:bg-gray-200 transition flex flex-row w-full">
                <div class="grow pr-8">
                    <div class="text-gray-700">
                        <span class="font-bold">{ let message = message.clone(); move || message.get().message.sender }</span>
                        <span class="text-it">{edited_html}</span>
                    </div>
                    {move || if let Some(msg) = reply_message() {
                        view!{<ShowReply msg=msg/>}.into_any()
                    } else { ().into_any() }}
                    {let message = message.clone(); let edit_button_action = edit_button_action.clone(); move || {
                        if let Some(v) = editing_text.get() {
                            view!{
                                <textarea node_ref=editing_node_ref inner_html=v
                                on:keydown={
                                    let edit_button_action = edit_button_action.clone();
                                    move |ev| {
                                        if ev.key() == "Enter" && !ev.shift_key() {
                                            ev.prevent_default();
                                            edit_button_action(MouseEvent::new("").unwrap());
                                        }
                                    }
                                }
                                class="rounded-sm bg-gray-50 px-3 ring-2 ring-gray-100 transition focus:outline-none focus:ring-gray-700"/>
                            }.into_any()
                        } else {
                            view!{
                                <div inner_html={ let message = message.clone(); move || message.get().message.message_html_safe }></div>
                            }.into_any()
                        }
                    }}
                </div>
                <div class="text-right text-gray-700 flex flex-row items-center shrink-0">
                    <div class="text-right w-full">
                        {
                            let message = message.clone();
                            move || format_datetime(message.get().message.send_time)
                        }
                    </div>
                </div>
                <div class="flex flex-row items-center justify-center ml-3 gap-2">
                    <ReplyButton message=message.clone() ref_info=ref_info/>
                    {
                        let edit_button_action = edit_button_action.clone();
                        move || if can_edit() {
                            let edit_button_action = edit_button_action.clone();
                            view! {
                                <button
                                    class="p-2 rounded shadow bg-white hover:bg-gray-200 active:bg-gray-400 transition hover:cursor-pointer"
                                    on:click=edit_button_action.clone()
                                >
                                    {move || edit_button_text}
                                </button>
                            }.into_any()
                        } else { ().into_any() }
                    }
                </div>
            </div>
        </div>
    }
}

#[component]
fn ReplyButton(
    message: ArcRwSignal<UserMessageClient>,
    ref_info: RwSignal<MessageReference>,
) -> impl IntoView {
    view! {
        <button
            class="p-2 rounded shadow bg-white hover:bg-gray-200 active:bg-gray-400 transition hover:cursor-pointer"
            on:click= {
                let message = message.clone();
                move |ev| {
                    ev.prevent_default();
                    ref_info.set(
                        MessageReference::Replying(message.clone())
                    )
                }
            }
        >
            "Reply"
        </button>
    }
}

#[component]
fn UsersList(
    users: Signal<Vec<(String, bool, bool)>>,
    close: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button
            class="p-1 rounded shadow absolute top-2 right-2"
            on:click=move |ev| {
                close();
                ev.stop_propagation();
            }
        >
            "❌"
        </button>
        {move || if users.get().is_empty() {
            view! {
                <p>"No other users online"</p>
            }.into_any()
        } else {
            view! {
                <ol class="list-decimal">
                    {users.get().into_iter().map(|i| {
                        let mut status = String::with_capacity(4);
                        if i.1 {
                            status.push_str(" ⌨️");
                        }
                        if i.2 {
                            status.push_str(" 👀");
                        }
                        view!{
                            <li class="ml-6">{i.0}{status}</li>
                        }
                    }).collect::<Vec<_>>()}
                </ol>
            }.into_any()
        }}
    }
}

#[component]
fn EmojiPicker(
    callback: impl Fn(String) + 'static + Clone + Send,
    open: Signal<bool>,
) -> impl IntoView {
    let dialog_ref = NodeRef::<leptos::html::Dialog>::new();
    let picker_ref = NodeRef::new();

    let on_mount = move || {
        let picker: Option<leptos::web_sys::HtmlElement> = picker_ref.get();
        if let Some(picker) = picker {
            let event_target: &EventTarget = picker.unchecked_ref();

            let callback = callback.clone();
            let closure =
                Closure::wrap(Box::new(move |event: leptos::web_sys::Event| {
                    if let Ok(custom_event) = event.dyn_into::<CustomEvent>() {
                        let obj = Object::from(custom_event.detail());
                        let arr = Object::values(&obj);
                        let emoji = arr.get(2);
                        if let Some(emoji) = emoji.as_string() {
                            callback(emoji);
                        }
                    }
                }) as Box<dyn FnMut(_)>);

            event_target
                .add_event_listener_with_callback(
                    "emoji-click",
                    closure.as_ref().unchecked_ref(),
                )
                .unwrap();

            closure.forget(); // Leak the closure (or store it in state)
        }
    };

    Effect::new(move || {
        if let Some(dialog) = dialog_ref.get() {
            if open.get() {
                let _ = dialog.show_modal();
            } else {
                dialog.close();
            }
        }
    });

    view! {
        <dialog node_ref=dialog_ref>
            <emoji-picker node_ref=picker_ref on_mount=on_mount></emoji-picker>
        </dialog>
    }
}

fn format_datetime(datetime: chrono::DateTime<chrono::Utc>) -> String {
    let now = chrono::Utc::now();
    let is_today = now.date_naive() == datetime.date_naive();
    let datetime: chrono::DateTime<chrono::Local> = datetime.into();
    if is_today {
        datetime.format("%I:%M %P").to_string()
    } else {
        datetime.format("%d %b, %Y - %I:%M %P").to_string()
    }
}
