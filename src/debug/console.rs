use bevy::{log::LogPlugin, prelude::*};
use bevy_egui::{EguiContexts, egui};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tracing::{Event, Level};
use tracing_log::NormalizeEvent;
use tracing_subscriber::{
    Layer, Registry,
    fmt::{
        FormatFields,
        format::{DefaultFields, Writer},
    },
    layer::Context,
};

const CAPACITY: usize = 512;
const MAX_LINE_BYTES: usize = 2048;

pub(crate) fn plugin() -> LogPlugin {
    LogPlugin {
        custom_layer: |app| {
            let buffer = LogBuffer::default();
            app.insert_resource(buffer.clone());
            Some(Box::new(ConsoleLayer {
                buffer,
                start: Instant::now(),
            }))
        },
        ..default()
    }
}

#[derive(Clone, Default, Resource)]
pub(super) struct LogBuffer(Arc<Mutex<VecDeque<Arc<LogEntry>>>>);

struct LogEntry {
    elapsed: Duration,
    level: Level,
    target: Box<str>,
    fields: Box<str>,
}

struct ConsoleLayer {
    buffer: LogBuffer,
    start: Instant,
}

impl Layer<Registry> for ConsoleLayer {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, Registry>) {
        let normalized = event.normalized_metadata();
        let meta = normalized.as_ref().unwrap_or_else(|| event.metadata());
        let mut fields = String::new();
        if DefaultFields::new()
            .format_fields(Writer::new(&mut fields), event)
            .is_err()
        {
            return;
        }
        let mut fields = fields.replace(['\r', '\n'], " ");
        if fields.len() > MAX_LINE_BYTES {
            fields.truncate(fields.floor_char_boundary(MAX_LINE_BYTES - '…'.len_utf8()));
            fields.push('…');
        }
        let entry = LogEntry {
            elapsed: self.start.elapsed(),
            level: *meta.level(),
            target: meta.target().into(),
            fields: fields.into_boxed_str(),
        };
        let mut entries = self.buffer.0.lock().unwrap();
        if entries.len() == CAPACITY {
            entries.pop_front();
        }
        entries.push_back(Arc::new(entry));
    }
}

pub(super) struct Console {
    open: bool,
    level: Level,
    target: String,
}

impl Default for Console {
    fn default() -> Self {
        Self {
            open: false,
            level: Level::TRACE,
            target: String::new(),
        }
    }
}

fn matches(entry: &LogEntry, level: Level, target: &str) -> bool {
    entry.level <= level && entry.target.contains(target)
}

pub(super) fn panel(
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    mut console: Local<Console>,
    buffer: Res<LogBuffer>,
) -> Result {
    let Console {
        open,
        level,
        target,
    } = &mut *console;
    if !super::toggle(&keys, KeyCode::F5, open) {
        return Ok(());
    }
    egui::Window::new("Log console (F5)")
        .open(open)
        .default_width(600.0)
        .show(contexts.ctx_mut()?, |ui| {
            ui.horizontal(|ui| {
                egui::ComboBox::from_label("Minimum severity")
                    .selected_text(if *level == Level::TRACE {
                        "All"
                    } else {
                        level.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for choice in [
                            Level::ERROR,
                            Level::WARN,
                            Level::INFO,
                            Level::DEBUG,
                            Level::TRACE,
                        ] {
                            let label = if choice == Level::TRACE {
                                "All"
                            } else {
                                choice.as_str()
                            };
                            ui.selectable_value(level, choice, label);
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(target)
                        .hint_text("Filter by target (e.g. bevy_render)")
                        .desired_width(230.0),
                );
                if ui.button("Clear").clicked() {
                    buffer.0.lock().unwrap().clear();
                }
            });
            let (total, visible) = {
                let entries = buffer.0.lock().unwrap();
                (
                    entries.len(),
                    entries
                        .iter()
                        .filter(|entry| matches(entry, *level, target.trim()))
                        .cloned()
                        .collect::<Vec<_>>(),
                )
            };
            ui.label(format!(
                "{} matching · {total}/{CAPACITY} retained",
                visible.len()
            ));
            let height = ui.text_style_height(&egui::TextStyle::Monospace);
            egui::ScrollArea::vertical()
                .max_height(340.0)
                .stick_to_bottom(true)
                .show_rows(ui, height, visible.len(), |ui, rows| {
                    for entry in &visible[rows] {
                        let short_target =
                            entry.target.rsplit("::").next().unwrap_or(&entry.target);
                        let line = format!(
                            "{:>8.3}s {:<5} {}: {}",
                            entry.elapsed.as_secs_f64(),
                            entry.level,
                            short_target,
                            entry.fields
                        );
                        ui.add(egui::Label::new(egui::RichText::new(&line).monospace()).truncate())
                            .on_hover_text(format!("{}: {}", entry.target, entry.fields));
                    }
                });
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::prelude::*;

    #[test]
    fn console_keeps_recent_structured_events_and_filters_them() {
        let buffer = LogBuffer::default();
        let subscriber = Registry::default().with(ConsoleLayer {
            buffer: buffer.clone(),
            start: Instant::now(),
        });
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(target: "old", "evict me");
            for index in 0..CAPACITY {
                tracing::info!(target: "terrain", index, "chunk ready");
            }
            tracing::error!(target: "render", "{}", "é".repeat(MAX_LINE_BYTES));
        });
        let entries = buffer.0.lock().unwrap();
        assert_eq!(entries.len(), CAPACITY);
        assert_eq!(&*entries[0].fields, "chunk ready index=1");
        assert!(matches(&entries[0], Level::INFO, "terr"));
        assert!(!matches(&entries[0], Level::WARN, "terr"));
        assert!(!matches(&entries[0], Level::INFO, "render"));
        let last = entries.back().unwrap();
        assert!(matches(last, Level::ERROR, "render"));
        assert!(last.fields.ends_with('…'));
        assert!(last.fields.len() <= MAX_LINE_BYTES);
    }
}
