//! Reusable multi-line `TextArea` component with newline preservation,
//! word wrapping, auto-grow height, and max-height vertical scrolling.

use std::ops::Range;

use gpui::{
    App, ClipboardItem, Context, CursorStyle, EntityInputHandler, FocusHandle, Focusable, Render,
    ScrollHandle, SharedString, UTF16Selection, Window, actions, div, prelude::*, px,
};
use unicode_segmentation::UnicodeSegmentation;

use super::input::{Backspace, Copy, Cut, Delete, End, Home, Left, Paste, Right, SelectAll};
use super::theme::Theme;

actions!(text_area, [InsertNewline]);

pub struct TextArea {
    focus_handle: FocusHandle,
    content: String,
    placeholder: SharedString,
    selected_range: Range<usize>,
    marked_range: Option<Range<usize>>,
    scroll_handle: ScrollHandle,
    min_height: f32,
    max_height: f32,
    theme: Theme,
}

impl TextArea {
    pub fn new(
        placeholder: impl Into<SharedString>,
        theme: Theme,
        min_height: f32,
        max_height: f32,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: String::new(),
            placeholder: placeholder.into(),
            selected_range: 0..0,
            marked_range: None,
            scroll_handle: ScrollHandle::new(),
            min_height: min_height.max(36.),
            max_height: max_height.max(min_height.max(36.)),
            theme,
        }
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme.dark != theme.dark {
            self.theme = theme;
            cx.notify();
        }
    }

    pub fn set_content(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.content = normalize_newlines(text);
        let end = self.content.len();
        self.selected_range = end..end;
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_content("", window, cx);
    }

    fn insert_newline(&mut self, _: &InsertNewline, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, "\n", window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let start = self.previous_boundary(self.selected_range.end);
            self.selected_range = start..self.selected_range.end;
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let end = self.next_boundary(self.selected_range.start);
            self.selected_range = self.selected_range.start..end;
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn left(&mut self, _: &Left, _window: &mut Window, cx: &mut Context<Self>) {
        let offset = if self.selected_range.is_empty() {
            self.previous_boundary(self.selected_range.start)
        } else {
            self.selected_range.start
        };
        self.selected_range = offset..offset;
        cx.notify();
    }

    fn right(&mut self, _: &Right, _window: &mut Window, cx: &mut Context<Self>) {
        let offset = if self.selected_range.is_empty() {
            self.next_boundary(self.selected_range.end)
        } else {
            self.selected_range.end
        };
        self.selected_range = offset..offset;
        cx.notify();
    }

    fn home(&mut self, _: &Home, _window: &mut Window, cx: &mut Context<Self>) {
        self.selected_range = 0..0;
        cx.notify();
    }

    fn end(&mut self, _: &End, _window: &mut Window, cx: &mut Context<Self>) {
        let end = self.content.len();
        self.selected_range = end..end;
        cx.notify();
    }

    fn select_all(&mut self, _: &SelectAll, _window: &mut Window, cx: &mut Context<Self>) {
        self.selected_range = 0..self.content.len();
        cx.notify();
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let normalized = normalize_newlines(&text);
            self.replace_text_in_range(None, &normalized, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let clamped = offset.min(self.content.len());
        self.content[..clamped].encode_utf16().count()
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

impl EntityInputHandler for TextArea {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range.as_ref().map(|r| self.range_to_utf16(r))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.take())
            .unwrap_or_else(|| self.selected_range.clone());
        let normalized = normalize_newlines(new_text);
        self.content.replace_range(range.clone(), &normalized);
        let cursor = range.start + normalized.len();
        self.selected_range = cursor..cursor;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|r| self.range_from_utf16(r))
            .or(self.marked_range.take())
            .unwrap_or_else(|| self.selected_range.clone());
        let normalized = normalize_newlines(new_text);
        self.content.replace_range(range.clone(), &normalized);
        if !normalized.is_empty() {
            self.marked_range = Some(range.start..range.start + normalized.len());
        }
        self.selected_range = match new_selected_range_utf16 {
            Some(r) => {
                let rel = self.range_from_utf16(&r);
                (range.start + rel.start).min(self.content.len())
                    ..(range.start + rel.end).min(self.content.len())
            }
            None => {
                let end = range.start + normalized.len();
                end..end
            }
        };
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        bounds: gpui::Bounds<gpui::Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<gpui::Bounds<gpui::Pixels>> {
        Some(bounds)
    }

    fn character_index_for_point(
        &mut self,
        _point: gpui::Point<gpui::Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.len())
    }
}

impl Focusable for TextArea {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextArea {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus_handle.is_focused(window);
        let theme = self.theme;
        let is_empty = self.content.is_empty();
        let all_selected = !is_empty && self.selected_range == (0..self.content.len());
        let line_strings: Vec<String> = if is_empty {
            vec![self.placeholder.to_string()]
        } else {
            self.content.split('\n').map(str::to_string).collect()
        };
        let last_idx = line_strings.len().saturating_sub(1);

        let scroll_box = div()
            .id("textarea-root")
            .key_context("TextArea")
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::insert_newline))
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    cx.notify();
                }),
            )
            .w_full()
            .min_h(px(self.min_height))
            .max_h(px(self.max_height))
            .overflow_y_scroll()
            .track_scroll(&self.scroll_handle)
            .pl(px(10.))
            .pr(px(14.))
            .py(px(8.))
            .rounded(theme.r(6.))
            .bg(theme.input_bg)
            .border_1()
            .border_color(if focused { theme.accent } else { theme.border })
            .flex()
            .flex_col()
            .gap(px(2.))
            .text_size(px(12.))
            .line_height(px(18.))
            .children(line_strings.into_iter().enumerate().map(|(idx, line)| {
                let show_caret = focused && idx == last_idx && !all_selected;
                let text = if is_empty {
                    line
                } else if line.is_empty() {
                    " ".to_string()
                } else {
                    line
                };
                div()
                    .w_full()
                    .min_w(px(0.))
                    .when(all_selected, |el| el.bg(theme.accent_bg()))
                    .text_color(if is_empty { theme.muted } else { theme.text })
                    .child(if show_caret { format!("{text}|") } else { text })
            }));

        div()
            .relative()
            .w_full()
            .child(scroll_box)
            .child(super::widgets::scrollbar_overlay(
                "textarea-scrollbar",
                self.scroll_handle.clone(),
                theme,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_newlines_converts_crlf_and_cr() {
        assert_eq!(normalize_newlines("a\r\nb\rc\nd"), "a\nb\nc\nd");
    }
}
