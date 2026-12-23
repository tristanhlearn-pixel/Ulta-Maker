//! Captures engine warnings and errors so an agent sees them next to its own results.
use bevy::log::{
    BoxedLayer,
    tracing::{self, Level, Subscriber, field::Visit},
    tracing_subscriber::{Layer, layer::Context},
};
use bevy::prelude::*;
use std::{collections::VecDeque, fmt::Debug, sync::Mutex};

#[derive(Clone, Debug, serde::Serialize)]
pub struct Entry {
    pub level: &'static str,
    pub text: String,
    #[serde(skip_serializing_if = "is_one")]
    pub count: u32,
}
fn is_one(n: &u32) -> bool {
    *n == 1
}

static LOG: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());
const KEEP: usize = 400;

pub fn push(level: &'static str, text: impl Into<String>) {
    let text = text.into();
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    // A script failing every frame should read as one line, not hundreds.
    if let Some(e) = log.iter_mut().rev().take(12).find(|e| e.text == text && e.level == level) {
        e.count += 1;
        return;
    }
    if log.len() >= KEEP {
        log.pop_front();
    }
    log.push_back(Entry { level, text, count: 1 });
}

/// Takes everything logged since the last call.
pub fn drain() -> Vec<Entry> {
    LOG.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect()
}

pub fn recent(n: usize) -> Vec<Entry> {
    let log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    log.iter().skip(log.len().saturating_sub(n)).cloned().collect()
}

struct Capture;

impl<S: Subscriber> Layer<S> for Capture {
    fn on_event(&self, event: &tracing::Event<'_>, _: Context<'_, S>) {
        let m = event.metadata();
        if *m.level() > Level::WARN {
            return;
        }
        struct Text(String);
        impl Visit for Text {
            fn record_debug(&mut self, f: &tracing::field::Field, v: &dyn Debug) {
                if f.name() == "message" {
                    self.0 = format!("{v:?}");
                } else if !f.name().starts_with("log.") {
                    self.0 += &format!(" {}={v:?}", f.name());
                }
            }
        }
        let mut t = Text(String::new());
        event.record(&mut t);
        if IGNORE.iter().any(|i| t.0.contains(i)) {
            return;
        }
        push(if *m.level() == Level::ERROR { "error" } else { "warn" }, t.0);
    }
}

/// Environment noise that says nothing about the game.
const IGNORE: &[&str] = &["ALSA", "XDG_RUNTIME_DIR", "Couldn't get monitor", "No audio", "audio device", "software rendering", "llvmpipe", "VK_LAYER", "Fallback adapter"];

pub fn layer(_: &mut App) -> Option<BoxedLayer> {
    Some(Box::new(Capture))
}
