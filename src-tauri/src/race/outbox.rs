use std::collections::VecDeque;
use std::future::Future;
use std::pin::pin;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use super::counters::Sample;
use crate::logging::warn;
use crate::server::http::{retry, ApiError, LobbyAction};

const FINISH_WAITS_AT_MOST: Duration = Duration::from_secs(15);
pub(super) const MAX_SAMPLES: usize = 500;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    RunStarted {
        at: Instant,
        guessed: bool,
    },
    Split {
        index: u32,
        name: String,
        start_ms: u64,
        end_ms: u64,
        before_gun_ms: Option<u64>,
    },
    Counter {
        name: String,
        samples: Vec<Sample>,
    },
    Finish {
        time_ms: u64,
        run_started_at_ms: Option<i64>,
        start_rebuild: Option<bool>,
    },
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum MessageRequest<'a> {
    RunStarted {
        elapsed_ms: u64,
        start_rebuild: bool,
    },
    Split {
        split_index: u32,
        segment_name: &'a str,
        start_ms: u64,
        end_ms: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        before_gun_ms: Option<u64>,
    },
    Counter {
        counter_name: &'a str,
        samples: &'a [Sample],
    },
    Finish {
        finishing_time_ms: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        run_started_at_ms: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        start_rebuild: Option<bool>,
    },
}

impl Message {
    pub fn action(&self) -> LobbyAction {
        match self {
            Self::RunStarted { .. } => LobbyAction::RunStarted,
            Self::Split { .. } => LobbyAction::Split,
            Self::Counter { .. } => LobbyAction::Counter,
            Self::Finish { .. } => LobbyAction::Finish,
        }
    }

    pub fn request(&self, now: Instant) -> MessageRequest<'_> {
        match self {
            Self::RunStarted { at, guessed } => MessageRequest::RunStarted {
                elapsed_ms: now.saturating_duration_since(*at).as_millis() as u64,
                start_rebuild: *guessed,
            },
            Self::Split {
                index,
                name,
                start_ms,
                end_ms,
                before_gun_ms,
            } => MessageRequest::Split {
                split_index: *index,
                segment_name: name,
                start_ms: *start_ms,
                end_ms: *end_ms,
                before_gun_ms: *before_gun_ms,
            },
            Self::Counter { name, samples } => MessageRequest::Counter {
                counter_name: name,
                samples,
            },
            Self::Finish {
                time_ms,
                run_started_at_ms,
                start_rebuild,
            } => MessageRequest::Finish {
                finishing_time_ms: *time_ms,
                run_started_at_ms: *run_started_at_ms,
                start_rebuild: *start_rebuild,
            },
        }
    }
}

pub struct Outbox {
    new: UnboundedSender<Message>,
}

impl Outbox {
    pub fn new() -> (Self, UnboundedReceiver<Message>) {
        let (new, receiver) = unbounded_channel();
        (Self { new }, receiver)
    }

    pub fn push(&self, message: Message) {
        let _ = self.new.send(message);
    }
}

#[derive(Default)]
struct Waiting {
    messages: VecDeque<Message>,
    finish_at: Option<tokio::time::Instant>,
}

impl Waiting {
    fn add(&mut self, message: Message) {
        if let Message::Finish { .. } = message {
            self.finish_at
                .get_or_insert_with(|| tokio::time::Instant::now() + FINISH_WAITS_AT_MOST);
        }
        if let Message::Counter { name, samples } = &message {
            let same = self
                .messages
                .iter_mut()
                .rev()
                .map_while(|waiting| match waiting {
                    Message::Counter { name, samples } => Some((name, samples)),
                    _ => None,
                })
                .find(|(other, _)| *other == name);
            if let Some((_, waiting)) = same {
                if waiting.len() + samples.len() <= MAX_SAMPLES {
                    waiting.extend(samples);
                    return;
                }
            }
        }
        self.messages.push_back(message);
    }

    fn next(&mut self) -> Option<Message> {
        let message = self.messages.pop_front()?;
        if let Message::Finish { .. } = message {
            self.finish_at = None;
        }
        Some(message)
    }

    fn drop_before_finish(&mut self) {
        let is_finish = |message: &Message| matches!(message, Message::Finish { .. });
        let kept_from = self.messages.iter().position(is_finish);
        let dropped = self.messages.drain(..kept_from.unwrap_or(0)).count();
        warn!(
            "finish waiting for too long, {} messages dropped",
            dropped + 1
        );
    }
}

pub async fn run<F: Future<Output = Result<(), ApiError>>>(
    mut new: UnboundedReceiver<Message>,
    send: impl Fn(Message) -> F,
) {
    let mut waiting = Waiting::default();
    loop {
        while let Ok(message) = new.try_recv() {
            waiting.add(message);
        }
        let Some(message) = waiting.next() else {
            let Some(message) = new.recv().await else {
                return;
            };
            waiting.add(message);
            continue;
        };
        let mut sending = pin!(retry(|| send(message.clone())));
        loop {
            let finish_at = waiting.finish_at;
            let finish_is_due = async {
                match finish_at {
                    Some(at) => tokio::time::sleep_until(at).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                biased;
                _ = &mut sending => break,
                Some(message) = new.recv() => waiting.add(message),
                _ = finish_is_due => {
                    waiting.drop_before_finish();
                    break;
                }
            }
        }
    }
}
