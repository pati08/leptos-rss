use leptos::prelude::*;
use leptos_use::core::ConnectionReadyState;
use serde::{Deserialize, Serialize};

// TODO: Split this into two types for before and after the server does its thing
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UserMessage {
    pub send_time: chrono::DateTime<chrono::Utc>,
    pub sender: String,
    pub message_md: String,
    pub message_short: Option<String>,
    pub message_html_safe: Option<String>,
    pub reply_to: Option<u32>,
    pub id: u32,
    pub is_edited: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum VisibilityState {
    Hidden,
    Visible,
}

impl From<web_sys::VisibilityState> for VisibilityState {
    fn from(value: web_sys::VisibilityState) -> Self {
        match value {
            web_sys::VisibilityState::Visible => Self::Visible,
            _ => Self::Hidden,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ClientMessage {
    InitMessage { name: String },
    SendMessage { message: UserMessage },
    Typed,
    ReadMessages { earliest: u32 },
    VisibilityUpdate(bool),
    MakeEdit { message: u32, new_message: String },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum ServerMessage {
    MessagesRead {
        by_user: String,
        earliest: u32,
    },
    MessageSent {
        message: UserMessage,
    },
    UserTyping {
        user: String,
    },
    UserStoppedTyping {
        user: String,
    },
    OnlineUsersUpdate {
        users: Vec<String>,
    },
    UserObserving {
        user: String,
    },
    UserNotObserving {
        user: String,
    },
    ReplaceMessage {
        message: u32,
        new_md: String,
        new_html: String,
        new_short: String,
    },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UserMessageClient {
    pub message: UserMessage,
    /// List of users who have read the message
    pub read_by: Vec<String>,
}

#[derive(Default)]
pub struct Heartbeat;

impl std::fmt::Display for Heartbeat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<Heartbeat>")
    }
}

impl UserMessage {
    // TODO: reconsider formatting for this
    pub fn get_short(&self) -> String {
        shorten(&self.message_md)
    }
    #[cfg(feature = "ssr")]
    pub fn get_safe_html(&self) -> String {
        md_to_html(&self.message_md)
    }
}

#[cfg(feature = "ssr")]
pub fn md_to_html(md: &str) -> String {
    let mut res = md
        .lines()
        .map(|line| line.trim_end())
        .collect::<Vec<_>>()
        .join("  \n");

    let mut comrak_options = comrak::Options::default();
    macro_rules! enable_exts {
        ($($x:ident),+ $(,)?) => {{
            $(
                comrak_options.extension.$x = true;
            )*
        }};
    }

    enable_exts! {
        table,
        strikethrough,
        autolink,

        // TODO: Implement CSS for this
        alerts,

        // TODO: Implement mathjax to SVG, then add math things

        wikilinks_title_after_pipe,
        underline,
        subscript,
        multiline_block_quotes,
    };
    comrak_options.render.hardbreaks = true;
    comrak_options.render.escape = true;
    comrak_options.render.ignore_empty_links = true;
    comrak_options.parse.smart = true;

    res = comrak::markdown_to_html(&res, &comrak_options);

    res
}
pub fn shorten(md: &str) -> String {
    let message_oneline = md.replace('\n', " ⏎  ");
    if message_oneline.len() <= 40 {
        message_oneline
    } else {
        format!(
            "{}...",
            message_oneline.chars().take(37).collect::<String>()
        )
    }
}

pub struct ConnectionState<SendFn>
where
    SendFn: Fn(&ClientMessage) + Clone + Send + Sync + 'static,
{
    ready: Signal<ConnectionReadyState>,
    pub message: Signal<Option<ServerMessage>>,
    send: SendFn,
    messages: RwSignal<Vec<ArcRwSignal<UserMessageClient>>>,
    typing: RwSignal<Vec<String>>,
    online: RwSignal<Vec<String>>,
    observing: RwSignal<Vec<String>>,
}

impl<SendFn> ConnectionState<SendFn>
where
    SendFn: Fn(&ClientMessage) + Clone + Send + Sync + 'static,
{
    pub fn messages(&self) -> ReadSignal<Vec<ArcRwSignal<UserMessageClient>>> {
        self.messages.read_only()
    }
    pub fn typing(&self) -> ReadSignal<Vec<String>> {
        self.typing.read_only()
    }
    pub fn online(&self) -> ReadSignal<Vec<String>> {
        self.online.read_only()
    }
    pub fn users(&self) -> Signal<Vec<(String, bool, bool)>> {
        let typing = self.typing;
        let online = self.online;
        let observing = self.observing;
        Signal::derive(move || {
            online
                .get()
                .into_iter()
                .map(move |i| {
                    let is_typing = typing.get().contains(&i);
                    let is_observing = observing.get().contains(&i);
                    (i, is_typing, is_observing)
                })
                .collect()
        })
    }
    pub fn observing(&self) -> ReadSignal<Vec<String>> {
        self.observing.read_only()
    }
    pub fn new(
        ready: Signal<ConnectionReadyState>,
        last_message: Signal<Option<ServerMessage>>,
        send: SendFn,
        name: String,
    ) -> Self {
        let messages: RwSignal<Vec<ArcRwSignal<UserMessageClient>>> =
            RwSignal::new(vec![]);
        let typing = RwSignal::new(vec![]);
        let online: RwSignal<Vec<String>> = RwSignal::new(vec![]);
        let observing: RwSignal<Vec<String>> = RwSignal::new(vec![]);
        {
            Effect::new(move || {
                last_message.with(move |last_message| match last_message {
                    None => (),
                    Some(ServerMessage::MessageSent { message }) => {
                        let client_message = UserMessageClient {
                            message: message.clone(),
                            read_by: vec![],
                        };
                        messages.update(|history| {
                            history.push(ArcRwSignal::new(client_message))
                        })
                    }
                    Some(ServerMessage::UserTyping { user }) => {
                        typing.update(move |typing| {
                            if !typing.contains(user) {
                                typing.push(user.clone());
                            }
                        })
                    }
                    Some(ServerMessage::UserStoppedTyping { user }) => typing
                        .update(move |typing| {
                            *typing = typing
                                .iter()
                                .filter(|i| *i != user)
                                .cloned()
                                .collect();
                        }),
                    Some(ServerMessage::OnlineUsersUpdate { users }) => {
                        online.set(users.clone());
                    }
                    Some(ServerMessage::MessagesRead { by_user, earliest }) => {
                        messages.update(move |messages| {
                            for message in messages.iter_mut().filter(|i| {
                                i.get_untracked().message.id >= *earliest
                            }) {
                                if !message
                                    .get_untracked()
                                    .read_by
                                    .contains(by_user)
                                {
                                    message
                                        .get_untracked()
                                        .read_by
                                        .push(by_user.clone())
                                }
                            }
                        });
                    }
                    Some(ServerMessage::UserObserving { user }) => {
                        if !observing.get_untracked().contains(user) {
                            observing.update(|v| v.push(user.to_string()));
                        }
                    }
                    Some(ServerMessage::UserNotObserving { user }) => observing
                        .update(move |observing| {
                            *observing = observing
                                .iter()
                                .filter(|i| *i != user)
                                .cloned()
                                .collect();
                        }),
                    Some(ServerMessage::ReplaceMessage {
                        message,
                        new_md,
                        new_html,
                        new_short,
                    }) => {
                        if let Some(msg) = messages
                            .get()
                            .iter_mut()
                            .find(|i| i.get_untracked().message.id == *message)
                        {
                            msg.update(|msg| {
                                msg.message.message_md = new_md.clone();
                                msg.message.message_html_safe =
                                    Some(new_html.clone());
                                msg.message.message_short =
                                    Some(new_short.clone());
                                msg.message.is_edited = true;
                            });
                        }
                    }
                })
            });
        }
        {
            let send = send.clone();
            Effect::new(move |prev: Option<bool>| match ready.get() {
                ConnectionReadyState::Open => {
                    if prev.is_none_or(|v| !v) {
                        send(&ClientMessage::InitMessage {
                            name: name.clone(),
                        });
                    }
                    true
                }
                _ => false,
            });
        }
        Self {
            ready,
            message: last_message,
            send,
            messages,
            typing,
            online,
            observing,
        }
    }
    pub fn send_message(
        &self,
        sender: String,
        message: String,
        reply_to: Option<u32>,
    ) {
        let send_time = chrono::Utc::now();
        let message = ClientMessage::SendMessage {
            message: UserMessage {
                id: 0,
                send_time,
                sender,
                message_md: message,
                message_short: None,
                message_html_safe: None,
                reply_to,
                is_edited: false,
            },
        };
        (self.send)(&message);
    }
    pub fn read_messages(&self) {
        let messages = self.messages.read();
        let Some(earliest) = messages.first() else {
            return;
        };
        let earliest = earliest.get_untracked().message.id;
        (self.send)(&ClientMessage::ReadMessages { earliest });
    }
    pub fn edit_message(&self, message: u32, new_message: String) {
        let message = ClientMessage::MakeEdit {
            message,
            new_message,
        };
        (self.send)(&message)
    }
    pub fn ready(&self) -> Signal<ConnectionReadyState> {
        self.ready
    }
    pub fn type_(&self) {
        (self.send)(&ClientMessage::Typed);
    }
    pub fn update_visiblity(&self, vis: bool) {
        (self.send)(&ClientMessage::VisibilityUpdate(vis));
    }
}
