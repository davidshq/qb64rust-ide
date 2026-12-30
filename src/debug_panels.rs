//! What the debugger draws: the margin beside the code, and the tabs Breakpoints, Call Stack, Variables and Watch, with
//! what a person does in them (design D5 and D10 of the OpenSpec change `debugger`).

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{
    GutterColumn, Input, InputEvent, InputHitArea, InputState, LineDecoration, LineDecorationProvider,
};
use gpui_kit::component::label::Label;
use gpui_kit::component::{ActiveTheme, IconName, Selectable, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use super::debugging::Doing;
use super::{Ide, LeftTab, RightTab, Status};
use crate::assets;
use crate::breakpoints::Mark;
use crate::files::name_of;
use crate::menus::{
    CancelChange, ChangeValue, CloseRow, NextRow, OpenRow, PreviousRow, ShowVariables, ShowWatch, StopWatching,
    VALUE_BOX_CONTEXT, VALUES_CONTEXT, WatchName,
};
use crate::providers::in_string_or_comment;
use crate::values::{self, Place, Row, Target, Values};

/// What the margin of a file shows. The window puts it here before each frame.
#[derive(Default)]
pub struct Margin {
    marks: RefCell<Vec<Mark>>,
    /// The line that runs next, or else one that waits for a call to return; which of them it is.
    stop: Cell<Option<(u32, bool)>>,
}

impl LineDecorationProvider for Margin {
    /// The marks of the lines in view. A breakpoint on the next line hides its arrow, not its background.
    fn line_decorations(&self, rows: Range<usize>, cx: &App) -> Vec<LineDecoration> {
        let marks = self.marks.borrow();
        let theme = cx.theme();
        let icon = |mark: &Mark| {
            if mark.hollow {
                assets::HOLLOW_BREAKPOINT
            } else {
                assets::BREAKPOINT
            }
        };
        let decorations = marks
            .iter()
            .map(|mark| LineDecoration::new(mark.line as usize).with_gutter_icon(icon(mark), theme.danger));
        let mut decorations: Vec<_> = decorations.collect();
        if let Some((line, next)) = self.stop.get() {
            let (arrow, color) = if next {
                (assets::NEXT_LINE, theme.warning)
            } else {
                (assets::CALL_LINE, theme.muted_foreground)
            };
            let band = LineDecoration::new(line as usize).with_background(color.opacity(if next { 0.3 } else { 0.2 }));
            decorations.push(if marks.iter().any(|mark| mark.line == line) {
                band
            } else {
                band.with_gutter_icon(arrow, if next { theme.foreground } else { color })
            });
        }
        decorations.retain(|line| rows.contains(&line.row()));
        decorations
    }

    /// The column of the marks is always there, so that the code does not move when the first one is set.
    fn has_gutter_icons(&self) -> bool {
        true
    }
}

/// What the tabs Variables and Watch show, and what is done in them.
pub struct ValuePanel {
    values: Values,
    /// The values on their way from the debugger.
    reading: Option<Task<()>>,
    /// The keys are here while they are for the rows.
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    /// The key of the row that Enter is for.
    chosen: Option<String>,
    /// The value that is being changed.
    changing: Option<Changing>,
    /// The box for another name to watch.
    name: Entity<InputState>,
    _enter: Subscription,
}

/// A value that the user types anew.
struct Changing {
    /// The key of its row.
    key: String,
    target: Target,
    input: Entity<InputState>,
    /// Why the program did not take what was typed.
    refused: Option<String>,
    _events: Subscription,
}

impl ValuePanel {
    /// The panel of a new window.
    pub fn new(window: &mut Window, cx: &mut Context<Ide>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Watch a variable, such as total or a(2)"));
        let enter = cx.subscribe_in(&name, window, |this, input, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                let typed = input.read(cx).value().to_string();
                input.update(cx, |state, cx| state.set_value("", window, cx));
                this.watch(typed.trim(), cx);
            }
        });
        Self {
            values: Values::default(),
            reading: None,
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            chosen: None,
            changing: None,
            name,
            _enter: enter,
        }
    }
}

/// A row of the Breakpoints tab.
struct BreakpointRow {
    /// The file, the line and its text.
    label: String,
    path: PathBuf,
    line: u32,
}

impl Ide {
    /// What the margin of the file in front shows, for the window's tests: each line that has a mark, with the mark.
    #[cfg(test)]
    pub(crate) fn margin_shown(&self, cx: &App) -> String {
        let shown = self.tab().margin.line_decorations(0..usize::MAX, cx);
        let marks = shown.iter().map(|line| {
            let icon = line.gutter_icon().map_or("", |(icon, _)| icon.as_ref());
            let mark = match icon {
                assets::BREAKPOINT => "●",
                assets::HOLLOW_BREAKPOINT => "○",
                assets::NEXT_LINE => "→",
                assets::CALL_LINE => "↵",
                _ => "",
            };
            let band = if line.background().is_some() { "|" } else { "" };
            format!("{}{mark}{band}", line.row() + 1)
        });
        marks.collect::<Vec<_>>().join(" ")
    }

    /// Puts into the margin of the file in front what it shows now.
    pub(super) fn fill_margin(&self) {
        let tab = self.tab();
        *tab.margin.marks.borrow_mut() = self.breakpoints.of(&tab.path).to_vec();
        tab.margin.stop.set(self.marked_line(&tab.path));
        // The mouse over the code asks for values only while the program is stopped.
        let stopped = self.session().filter(|session| session.doing == Doing::Stopped);
        self.stopped.set(stopped.and_then(|session| {
            let frame = session.frames.get(session.chosen)?;
            Some((session.client(), frame.id))
        }));
    }

    /// A press of the mouse in the code or beside it. On the line numbers or the marks it sets a breakpoint or removes
    /// it, and the editor does not hear of it.
    pub(super) fn margin_pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left {
            return;
        }
        let Some(hit) = self.tab().editor.read(cx).hit_test(event.position) else {
            return;
        };
        let InputHitArea::Gutter { column, .. } = hit.area else {
            return;
        };
        let counts = matches!(column, Some(GutterColumn::LineNumbers | GutterColumn::Icons));
        if let Some(row) = hit.row.filter(|_| counts) {
            cx.stop_propagation();
            self.toggle_breakpoint_on(u32::try_from(row).unwrap_or(u32::MAX), window, cx);
        }
    }

    /// Reads the closed files that the Breakpoints tab shows lines of, once until the window is active again.
    pub(super) fn read_closed_files(&mut self) {
        let closed: Vec<PathBuf> = self
            .breakpoints
            .files()
            .map(|(path, _)| path.to_path_buf())
            .filter(|path| self.tab_of(path).is_none() && !self.closed_texts.contains_key(path))
            .collect();
        for path in closed {
            let text = self.text_of(&path);
            self.closed_texts.insert(path, text);
        }
    }

    /// The rows of the Breakpoints tab, by the names of the files and the lines.
    fn breakpoint_rows(&self) -> Vec<BreakpointRow> {
        let mut files: Vec<_> = self.breakpoints.files().collect();
        files.sort_by_cached_key(|(path, _)| (name_of(path).to_lowercase(), path.to_path_buf()));
        let mut rows = Vec::new();
        for (path, marks) in files {
            let tab = self.tab_of(path).map(|ix| &self.tabs[ix]);
            let name = tab.map_or_else(|| name_of(path), super::tabs::Tab::name);
            let text = match tab {
                Some(tab) => &*tab.seen,
                None => self.closed_texts.get(path).map_or("", String::as_str),
            };
            let lines: Vec<&str> = text.lines().collect();
            for mark in marks {
                let text = lines.get(mark.line as usize).map_or("", |line| line.trim());
                rows.push(BreakpointRow {
                    label: format!("{name}, line {}: {text}", mark.line + 1),
                    path: path.to_path_buf(),
                    line: mark.line,
                });
            }
        }
        rows
    }

    /// The list of breakpoints: each a button that goes to its line, with a ✕ that removes it.
    pub(super) fn render_breakpoints(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows = Rc::new(self.breakpoint_rows());
        if rows.is_empty() {
            return Label::new("No breakpoint. F9, or a click beside a line, sets one.")
                .p_2()
                .text_color(cx.theme().muted_foreground)
                .into_any_element();
        }
        uniform_list(
            "breakpoints",
            rows.len(),
            cx.processor(move |_, range: Range<usize>, _, cx| {
                range
                    .filter_map(|ix| Some((ix, rows.get(ix)?)))
                    .map(|(ix, row)| {
                        let (path, line) = (row.path.clone(), row.line);
                        let removed = path.clone();
                        h_flex()
                            .px_1()
                            .child(
                                Button::new(("remove-breakpoint", ix))
                                    .ghost()
                                    .xsmall()
                                    .label("✕")
                                    .tooltip("Remove this breakpoint")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.remove_breakpoint(&removed, line, window, cx);
                                    })),
                            )
                            .child(
                                Button::new(("breakpoint", ix))
                                    .ghost()
                                    .small()
                                    .label(row.label.clone())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.go_to_file(path.clone(), Some((line, 0)), window, cx);
                                    })),
                            )
                    })
                    .collect()
            }),
        )
        .size_full()
        .into_any_element()
    }

    // The call stack.

    /// Shows the line and the variables of the SUB at `ix` of the call stack.
    fn choose_frame(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session_mut().filter(|session| session.doing == Doing::Stopped) else {
            return;
        };
        session.chosen = ix;
        self.cancel_change(&CancelChange, window, cx);
        self.show_chosen_line(window, cx);
        self.read_values(cx);
        cx.notify();
    }

    /// What a tab of the debugger says while there is nothing to show.
    fn render_running(cx: &App) -> AnyElement {
        Label::new("The program runs.")
            .p_2()
            .text_color(cx.theme().muted_foreground)
            .into_any_element()
    }

    /// The call stack: what runs, the innermost first, each a button that shows its line.
    pub(super) fn render_call_stack(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.doing().is_none() {
            return Label::new("No program runs with the debugger.")
                .p_2()
                .text_color(cx.theme().muted_foreground)
                .into_any_element();
        }
        let Some(session) = self.session().filter(|session| session.shows_stop()) else {
            return Self::render_running(cx);
        };
        let (chosen, current) = (session.chosen, session.doing == Doing::Stopped);
        let labels = session.frames.iter().map(|frame| {
            let line = self.line_now(&frame.path, frame.line).line + 1;
            format!("{}, {} line {line}", frame.name, self.name_of_file(&frame.path))
        });
        let labels: Rc<Vec<String>> = Rc::new(labels.collect());
        uniform_list(
            "call-stack",
            labels.len(),
            cx.processor(move |_, range: Range<usize>, _, cx| {
                let muted = cx.theme().muted_foreground;
                range
                    .filter_map(|ix| Some((ix, labels.get(ix)?)))
                    .map(|(ix, label)| {
                        // As wide as the panel, which may be narrower than the text.
                        let text = Label::new(label.clone()).w_full().truncate();
                        h_flex().w_full().px_1().child(
                            Button::new(("frame", ix))
                                .ghost()
                                .small()
                                .w_full()
                                .accessibility_label(label.clone())
                                .tooltip(label.clone())
                                .selected(ix == chosen)
                                .child(text.when(!current, |text| text.text_color(muted)))
                                .on_click(cx.listener(move |this, _, window, cx| this.choose_frame(ix, window, cx))),
                        )
                    })
                    .collect()
            }),
        )
        .size_full()
        .into_any_element()
    }

    // The values.

    /// View, Variables: with the keys in the list, so that the arrows and Enter are for it.
    pub(super) fn show_variables(&mut self, _: &ShowVariables, window: &mut Window, cx: &mut Context<Self>) {
        self.open_right(RightTab::Variables, cx);
        self.give_keys(self.value_panel.focus.clone(), window, cx);
    }

    /// View, Watch: with the keys in its box.
    pub(super) fn show_watch(&mut self, _: &ShowWatch, window: &mut Window, cx: &mut Context<Self>) {
        self.open_right(RightTab::Watch, cx);
        self.give_keys(self.value_panel.name.focus_handle(cx), window, cx);
    }

    /// Asks the debugger for the values of the stop. They take the place of the old ones in one piece.
    pub(super) fn read_values(&mut self, cx: &mut Context<Self>) {
        let names = self.watched_names();
        let Some(session) = self.session().filter(|session| session.doing == Doing::Stopped) else {
            return;
        };
        let Some(frame) = session.frames.get(session.chosen) else {
            return;
        };
        let place = Place {
            frame: frame.id,
            owner: frame.name.clone(),
            depth: session.frames.len() - session.chosen,
        };
        let (client, stop) = (session.client(), session.moment());
        let open = self.value_panel.values.open.clone();
        self.value_panel.reading = Some(cx.spawn(async move |this, cx| {
            let Some(client) = client.upgrade() else { return };
            let read = values::read(&client, place, open, names).await;
            drop(client);
            let _ = this.update(cx, |this, cx| {
                this.value_panel.values.take(stop, read);
                cx.notify();
            });
        }));
    }

    /// The program goes on: what is shown is of the past.
    pub(super) fn values_are_past(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.value_panel.reading = None;
        self.value_panel.values.current = false;
        self.cancel_change(&CancelChange, window, cx);
    }

    /// The program is gone, and its values with it.
    pub(super) fn values_are_gone(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.value_panel.reading = None;
        self.value_panel.values.forget();
        self.value_panel.changing = None;
        // The lists are gone from the window too.
        let name = self.value_panel.name.focus_handle(cx);
        if self.value_panel.focus.contains_focused(window, cx) || name.is_focused(window) {
            self.give_keys(self.tab().editor.focus_handle(cx), window, cx);
        }
    }

    /// The program whose watched names are shown: the one that is debugged, else the one that Run runs.
    fn watched_program(&self) -> Option<PathBuf> {
        let debugged = self.debugged().map(|running| running.source.clone());
        debugged.or_else(|| self.program_to_run().ok())
    }

    /// The names that are watched in that program.
    fn watched_names(&self) -> Vec<String> {
        let program = self.watched_program();
        program.map_or_else(Vec::new, |path| self.run_options.get(&path, self.is_named(&path)).watch)
    }

    /// Changes the list of the watched names, and keeps it with the program.
    fn change_watched(&mut self, change: impl FnOnce(&mut Vec<String>), cx: &mut Context<Self>) {
        let Some(path) = self.watched_program() else { return };
        let named = self.is_named(&path);
        let mut options = self.run_options.get(&path, named);
        change(&mut options.watch);
        self.set_options(&path, named, options, cx);
        self.read_values(cx);
    }

    /// Watches another name.
    fn watch(&mut self, name: &str, cx: &mut Context<Self>) {
        if name.is_empty() {
            return;
        }
        self.change_watched(
            |names| {
                if !names.iter().any(|watched| watched.eq_ignore_ascii_case(name)) {
                    names.push(name.to_string());
                }
            },
            cx,
        );
    }

    /// Debug, Watch This Name: the variable, the element or the member at the cursor.
    pub(super) fn watch_name(&mut self, _: &WatchName, _: &mut Window, cx: &mut Context<Self>) {
        if !self.basic_in_front(cx) {
            return;
        }
        let (text, offset) = self.cursor_text(cx);
        let start = text[..offset].rfind('\n').map_or(0, |end| end + 1);
        let line = text[start..].lines().next().unwrap_or_default();
        let place = values::place_at(line, offset - start).filter(|_| !in_string_or_comment(&text[start..offset]));
        match (place, self.watched_program()) {
            (Some(name), Some(_)) => {
                self.watch(&name, cx);
                if self.before_stop.is_some() {
                    self.open_right(RightTab::Watch, cx);
                } else {
                    let says = format!("{name} is watched: its value is shown when the program stops");
                    self.say(Status::Note(says), cx);
                }
            }
            (None, _) => self.say(Status::Problem("There is no variable here to watch".into()), cx),
            (_, None) => self.say(Status::Problem("No program is known to include this file".into()), cx),
        }
    }

    /// Whether the Watch tab is in front, and not Variables.
    fn is_watching(&self) -> bool {
        self.right_tab == RightTab::Watch
    }

    /// The rows of the tab in front.
    fn value_rows(&self) -> Vec<Row> {
        let shown = self.session().is_some_and(super::debugging::Session::shows_stop);
        let values = &self.value_panel.values;
        match (self.is_watching(), shown) {
            (true, true) => values.watched(&self.watched_names()),
            // The names stay, without a value.
            (true, false) => Values::default().watched(&self.watched_names()),
            (false, true) => values.variables(),
            (false, false) => Vec::new(),
        }
    }

    /// The chosen row, with its index.
    fn chosen_row(&self) -> Option<(usize, Row)> {
        let chosen = self.value_panel.chosen.as_ref()?;
        let rows = self.value_rows().into_iter().enumerate();
        rows.into_iter().find(|(_, row)| row.key == *chosen)
    }

    /// Up and Down in the list: chooses the row `by` further.
    fn move_row(&mut self, by: isize, cx: &mut Context<Self>) {
        let rows = self.value_rows();
        let next = match self.chosen_row() {
            Some((ix, _)) => ix.saturating_add_signed(by).min(rows.len().saturating_sub(1)),
            None => 0,
        };
        if let Some(row) = rows.get(next) {
            self.value_panel.chosen = Some(row.key.clone());
            self.value_panel.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    /// Opens the row, or closes it, and asks for its parts.
    fn toggle_row(&mut self, key: &str, cx: &mut Context<Self>) {
        self.value_panel.values.toggle(key);
        self.read_values(cx);
        cx.notify();
    }

    /// Left and Right in the list: closes or opens the chosen row.
    fn open_row(&mut self, open: bool, cx: &mut Context<Self>) {
        if let Some((_, row)) = self.chosen_row()
            && row.open == Some(!open)
        {
            self.toggle_row(&row.key, cx);
        }
    }

    /// Enter on a row, or a double-click: lets the user type another value for it, or opens it when it has parts.
    fn change_row(&mut self, row: &Row, window: &mut Window, cx: &mut Context<Self>) {
        if self.doing() != Some(Doing::Stopped) {
            return;
        }
        if row.open.is_some() {
            self.toggle_row(&row.key, cx);
            return;
        }
        let Some(target) = row.target.clone() else { return };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(row.value.clone()));
        input.update(cx, |state, cx| state.select_all(window, cx));
        self.give_keys(input.focus_handle(cx), window, cx);
        let events = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.write_value(window, cx),
            InputEvent::Change => {
                if let Some(changing) = &mut this.value_panel.changing {
                    changing.refused = None;
                    cx.notify();
                }
            }
            _ => {}
        });
        self.value_panel.chosen = Some(row.key.clone());
        self.value_panel.changing = Some(Changing {
            key: row.key.clone(),
            target,
            input,
            refused: None,
            _events: events,
        });
        cx.notify();
    }

    /// Enter in the box: gives the program the value. A refused one stays in the box, with the reason under the list.
    fn write_value(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(changing) = &self.value_panel.changing else {
            return;
        };
        let Some(session) = self.session() else { return };
        let typed = changing.input.read(cx).value().to_string();
        let frame = session.frames.get(session.chosen).map_or(0, |frame| frame.id);
        let request = match &changing.target {
            Target::Listed(list, name) => (
                "setVariable",
                json!({ "variablesReference": list, "name": name, "value": typed }),
            ),
            Target::Named(name) => (
                "setExpression",
                json!({ "expression": name, "frameId": frame, "value": typed }),
            ),
        };
        let key = changing.key.clone();
        self.ask_debugger(request, true, window, cx, move |this, answered, window, cx| {
            match answered {
                Ok(_) => {
                    this.read_values(cx);
                    // Another value may be in the box by now.
                    if this
                        .value_panel
                        .changing
                        .as_ref()
                        .is_some_and(|changing| changing.key == key)
                    {
                        this.cancel_change(&CancelChange, window, cx);
                    }
                }
                Err(why) => {
                    if let Some(changing) = &mut this.value_panel.changing {
                        changing.refused = Some(why);
                    }
                }
            }
            cx.notify();
        });
    }

    /// Esc in the box: the value stays as it is, and the keys are for the list again.
    fn cancel_change(&mut self, _: &CancelChange, window: &mut Window, cx: &mut Context<Self>) {
        if self.value_panel.changing.take().is_some() {
            self.give_keys(self.value_panel.focus.clone(), window, cx);
            cx.notify();
        }
    }

    /// Takes the chosen name from the watched ones.
    fn stop_watching(&mut self, _: &StopWatching, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_watching()
            && let Some((_, row)) = self.chosen_row().filter(|(_, row)| row.depth == 0)
        {
            self.unwatch(&row.name, cx);
        }
    }

    /// Takes a name from the watched ones.
    fn unwatch(&mut self, name: &str, cx: &mut Context<Self>) {
        self.change_watched(|names| names.retain(|watched| watched != name), cx);
    }

    /// The tabs Variables and Watch: the rows, over Watch's box for another name and the reason a value was refused.
    pub(super) fn render_values(&self, cx: &mut Context<Self>) -> AnyElement {
        let panel = &self.value_panel;
        let watching = self.is_watching();
        let rows = Rc::new(self.value_rows());
        let muted = cx.theme().muted_foreground;
        let shown = self.shows_stop();
        let note = match (&panel.values.failed, shown, rows.is_empty()) {
            (_, false, _) => Some("The program runs.".to_string()),
            (Some(why), true, _) => Some(format!("The variables could not be read: {why}")),
            (None, true, true) if watching => {
                Some("Type a name, or choose Watch This Name in the Debug menu.".to_string())
            }
            _ => None,
        };
        let count = rows.len();
        let list = uniform_list(
            "values",
            count,
            cx.processor(move |this, range: Range<usize>, _, cx| {
                range
                    .filter_map(|ix| Some((ix, rows.get(ix)?)))
                    .map(|(ix, row)| this.render_value(ix, row, cx))
                    .collect()
            }),
        )
        .track_scroll(&panel.scroll)
        .size_full();
        let refused = panel.changing.as_ref().and_then(|changing| changing.refused.clone());
        let body = v_flex()
            .id("value-list")
            .track_focus(&panel.focus)
            // While a value is typed, the keys are the box's.
            .when(panel.changing.is_none(), |list| list.key_context(VALUES_CONTEXT))
            .on_action(cx.listener(|this, _: &PreviousRow, _, cx| this.move_row(-1, cx)))
            .on_action(cx.listener(|this, _: &NextRow, _, cx| this.move_row(1, cx)))
            .on_action(cx.listener(|this, _: &OpenRow, _, cx| this.open_row(true, cx)))
            .on_action(cx.listener(|this, _: &CloseRow, _, cx| this.open_row(false, cx)))
            .on_action(cx.listener(|this, _: &ChangeValue, window, cx| {
                if let Some((_, row)) = this.chosen_row() {
                    this.change_row(&row, window, cx);
                }
            }))
            .on_action(cx.listener(Self::stop_watching))
            .flex_1()
            .min_h_0()
            .py_1()
            .children(note.map(|note| {
                div()
                    .id("values-note")
                    .test_support()
                    .aria_label(note.clone())
                    .px_2()
                    .child(Label::new(note).text_color(muted))
            }))
            .child(div().flex_1().min_h_0().child(list));
        v_flex()
            .size_full()
            .when(watching, |tab| {
                tab.child(div().p_1().child(Input::new(&panel.name).small()))
            })
            .child(body)
            .children(refused.map(|why| {
                div()
                    .id("value-refused")
                    .test_support()
                    .aria_label(why.clone())
                    .px_2()
                    .py_1()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(Label::new(why).text_color(cx.theme().danger))
            }))
            .into_any_element()
    }

    /// A row of Variables or Watch.
    fn render_value(&self, ix: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, changed) = (theme.muted_foreground, theme.danger);
        let chosen = self.value_panel.chosen.as_ref() == Some(&row.key);
        let ink = if self.value_panel.values.current {
            theme.foreground
        } else {
            muted
        };
        let changing = self
            .value_panel
            .changing
            .as_ref()
            .filter(|changing| changing.key == row.key);
        let line = h_flex()
            .id(("value", ix))
            .test_support()
            .aria_label(row.says())
            .h(px(24.))
            .w_full()
            .gap_1()
            .pr_1()
            .pl(px(4. + 14. * row.depth as f32))
            .when(chosen, |line| line.bg(theme.accent));
        if row.heading {
            return line
                .child(Label::new(row.name.clone()).text_sm().text_color(muted))
                .into_any_element();
        }
        let arrow = row.open.map(|open| {
            let key = row.key.clone();
            let (icon, says) = if open {
                (IconName::ChevronDown, "Close")
            } else {
                (IconName::ChevronRight, "Open")
            };
            Button::new(("open-value", ix))
                .ghost()
                .xsmall()
                .icon(icon)
                .tooltip(says)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_row(&key, cx);
                }))
        });
        let value = match changing {
            Some(changing) => div()
                .flex_1()
                .key_context(VALUE_BOX_CONTEXT)
                .on_action(cx.listener(Self::cancel_change))
                .child(Input::new(&changing.input).xsmall())
                .into_any_element(),
            None => {
                let (text, color) = if row.note.is_empty() {
                    (row.value.clone(), if row.changed { changed } else { ink })
                } else {
                    (row.note.clone(), muted)
                };
                Label::new(text)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(color)
                    .when(row.changed, |label| label.font_weight(FontWeight::BOLD))
                    .into_any_element()
            }
        };
        let remove = (self.is_watching() && row.depth == 0).then(|| {
            let name = row.name.clone();
            Button::new(("unwatch", ix))
                .ghost()
                .xsmall()
                .label("✕")
                .tooltip("Do not watch this any more (Delete)")
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.unwatch(&name, cx);
                }))
        });
        let clicked = row.clone();
        line.child(div().w(px(20.)).flex_none().children(arrow))
            .child(
                Label::new(row.name.clone())
                    .flex_none()
                    .max_w(px(180.))
                    .truncate()
                    .text_color(ink),
            )
            .children((!row.kind.is_empty()).then(|| Label::new("=").text_color(muted)))
            .child(value)
            .child(Label::new(row.kind.clone()).flex_none().text_sm().text_color(muted))
            .children(remove)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if this
                    .value_panel
                    .changing
                    .as_ref()
                    .is_some_and(|changing| changing.key == clicked.key)
                {
                    return;
                }
                this.cancel_change(&CancelChange, window, cx);
                this.value_panel.chosen = Some(clicked.key.clone());
                this.give_keys(this.value_panel.focus.clone(), window, cx);
                if event.click_count() == 2 {
                    this.change_row(&clicked, window, cx);
                }
                cx.notify();
            }))
            .into_any_element()
    }

    // The panels.

    /// The first stop of a program opens Variables and Run and Debug, and remembers what was there (spec "The debugger's
    /// panels come and go with the stop").
    pub(super) fn open_stop_panels(&mut self, cx: &mut Context<Self>) {
        if self.before_stop.is_some() {
            return;
        }
        self.before_stop = Some(((self.left_open, self.left_tab), (self.right_open, self.right_tab)));
        self.open_left(LeftTab::Debug, cx);
        self.open_right(RightTab::Variables, cx);
    }

    /// The program is gone: a side panel with the debugger's in front is as it was before the first stop. One that
    /// the user closed stays closed.
    pub(super) fn close_stop_panels(&mut self, cx: &mut Context<Self>) {
        let Some((left, right)) = self.before_stop.take() else {
            return;
        };
        self.note_panel_sizes(cx);
        if self.left_tab == LeftTab::Debug {
            self.left_tab = left.1;
            self.left_open &= left.0;
            self.ask_subs_now(cx);
        }
        if self.right_tab.is_debuggers() {
            self.right_tab = right.1;
            self.right_open &= right.0;
            self.show_versions(cx);
        }
    }
}
