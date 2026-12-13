use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use crate::primitives::atoms::key_text;
use crate::theme::ThemePalette;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub key: String,
    pub short: &'static str,
    pub description: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FooterHintItem {
    key: String,
    desc: &'static str,
}

impl FooterHintItem {
    fn new(key: impl Into<String>, desc: &'static str) -> Self {
        Self {
            key: key.into(),
            desc,
        }
    }

    fn width(&self) -> usize {
        UnicodeWidthStr::width(self.key.as_str()) + 2 + UnicodeWidthStr::width(self.desc)
    }
}

impl From<Hint> for FooterHintItem {
    fn from(hint: Hint) -> Self {
        Self::new(hint.key, hint.short)
    }
}

impl From<&Hint> for FooterHintItem {
    fn from(hint: &Hint) -> Self {
        Self::new(hint.key.clone(), hint.short)
    }
}

impl From<(String, &'static str)> for FooterHintItem {
    fn from((key, desc): (String, &'static str)) -> Self {
        Self::new(key, desc)
    }
}

impl From<(&'static str, &'static str)> for FooterHintItem {
    fn from((key, desc): (&'static str, &'static str)) -> Self {
        Self::new(key, desc)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FooterHintBar {
    prefix: Option<String>,
    items: Vec<FooterHintItem>,
}

impl FooterHintBar {
    pub fn new(items: impl IntoIterator<Item = impl Into<FooterHintItem>>) -> Self {
        Self {
            prefix: None,
            items: items.into_iter().map(Into::into).collect(),
        }
    }

    pub fn message(message: impl Into<String>) -> Self {
        Self {
            prefix: Some(message.into()),
            items: Vec::new(),
        }
    }

    pub fn with_prefix(
        prefix: impl Into<String>,
        items: impl IntoIterator<Item = impl Into<FooterHintItem>>,
    ) -> Self {
        Self {
            prefix: Some(prefix.into()),
            items: items.into_iter().map(Into::into).collect(),
        }
    }

    pub fn line(&self, theme: &ThemePalette) -> Line<'static> {
        let mut spans = vec![Span::styled(" ", theme.modal_hint_style())];
        if let Some(prefix) = &self.prefix {
            spans.push(Span::styled(prefix.clone(), theme.modal_hint_style()));
            if !self.items.is_empty() {
                spans.push(Span::styled(" │ ", theme.modal_hint_style()));
            }
        }
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                spans.push(Span::styled(" │ ", theme.modal_hint_style()));
            }
            spans.push(key_text(&item.key, theme));
            spans.push(Span::styled(
                format!(": {}", item.desc),
                theme.modal_hint_style(),
            ));
        }
        spans.push(Span::styled(" ", theme.modal_hint_style()));
        Line::from(spans)
    }

    pub fn width(&self) -> u16 {
        let mut width = 2usize;
        if let Some(prefix) = &self.prefix {
            width += UnicodeWidthStr::width(prefix.as_str());
            if !self.items.is_empty() {
                width += UnicodeWidthStr::width(" │ ");
            }
        }
        width += self
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                item.width()
                    + if i > 0 {
                        UnicodeWidthStr::width(" │ ")
                    } else {
                        0
                    }
            })
            .sum::<usize>();
        width as u16
    }
}

impl From<&str> for FooterHintBar {
    fn from(hint: &str) -> Self {
        Self::message(hint)
    }
}
impl From<String> for FooterHintBar {
    fn from(hint: String) -> Self {
        Self::message(hint)
    }
}

pub fn hint_line(hints: &[(&str, &str)], theme: &ThemePalette) -> Line<'static> {
    let mut spans = Vec::new();
    for (i, (key, desc)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(key_text(key, theme));
        spans.push(Span::raw(format!(":{desc}")));
    }
    Line::from(spans)
}
