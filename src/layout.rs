//! The drawing of the window: the menu bar, the toolbar, the code with its three panels around it, and the status
//! line (study 01 §5). It reads the window's state and changes none of it, but for the first size of a panel; the
//! commands are in `app.rs`.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Editor;
use gpui_kit::component::label::Label;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme, Disableable as _, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{BottomTab, Ide, Panel, Status, message_label};
use crate::compiler::Severity;
use crate::menus::{ClosePanel, NewProgram, OpenProgram, PANEL_CONTEXT, RunProgram, SaveProgram, ShowHelp};

/// The sizes a panel opens at the first time.
const LEFT_WIDTH: f32 = 240.;
const RIGHT_WIDTH: f32 = 420.;
const BOTTOM_HEIGHT: f32 = 200.;

impl Ide {
    /// The toolbar: the program's name, then the commands.
    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let building = self.status == Status::Building;
        h_flex()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("run")
                    .primary()
                    .label("Run  F5")
                    .loading(building)
                    .disabled(building || self.setup.compiler.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.run_program(&RunProgram, window, cx))),
            )
            .child(
                Button::new("new")
                    .ghost()
                    .label("New")
                    .on_click(cx.listener(|this, _, window, cx| this.new_program(&NewProgram, window, cx))),
            )
            .child(
                Button::new("open")
                    .ghost()
                    .label("Open")
                    .on_click(cx.listener(|this, _, window, cx| this.open_program(&OpenProgram, window, cx))),
            )
            .child(
                Button::new("save")
                    .ghost()
                    .label("Save")
                    .on_click(cx.listener(|this, _, window, cx| this.save_program(&SaveProgram, window, cx))),
            )
            .child(
                Button::new("help")
                    .ghost()
                    .label("Help  F1")
                    .on_click(cx.listener(|this, _, window, cx| this.show_help(&ShowHelp, window, cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("program-name")
                    .test_support()
                    .aria_label(self.program_name())
                    .child(Label::new(self.program_name()).text_color(cx.theme().muted_foreground)),
            )
    }

    /// A panel's frame: its header with a ✕ that closes it, and its body. Esc closes it while it has the keys.
    /// `label` names what it shows, for a screen reader and for the window's tests.
    fn render_panel(
        &self,
        panel: Panel,
        label: SharedString,
        header: impl IntoElement,
        body: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (id, close_id, focus) = match panel {
            Panel::Left => ("left-panel", "close-left", &self.left_focus),
            Panel::Right => ("help-panel", "close-help", &self.right_focus),
            Panel::Bottom => ("bottom-panel", "close-bottom", &self.bottom_focus),
        };
        v_flex()
            .id(id)
            .aria_label(label)
            .test_support()
            .key_context(PANEL_CONTEXT)
            .track_focus(focus)
            .size_full()
            .on_action(cx.listener(move |this, _: &ClosePanel, window, cx| this.close_panel(panel, window, cx)))
            .child(
                h_flex()
                    .px_2()
                    .py_1()
                    .gap_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(header)
                    .child(div().flex_1())
                    .child(
                        Button::new(close_id)
                            .ghost()
                            .xsmall()
                            .label("✕")
                            .tooltip("Close (Esc)")
                            .on_click(cx.listener(move |this, _, window, cx| this.close_panel(panel, window, cx))),
                    ),
            )
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    /// The right panel: the page of the reference, or About.
    fn render_right(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(help) = &self.help else {
            return div().into_any_element();
        };
        self.render_panel(
            Panel::Right,
            help.title.clone(),
            Label::new(help.title.clone()),
            div()
                .id("help-page")
                .size_full()
                .overflow_y_scroll()
                .px_3()
                .child(TextView::markdown("help-text", help.text.clone())),
            cx,
        )
    }

    /// The bottom panel: its tabs, and the chosen tab's list.
    fn render_bottom(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.bottom_open {
            return div().into_any_element();
        }
        let selected = BottomTab::ALL
            .iter()
            .position(|tab| *tab == self.bottom_tab)
            .unwrap_or(0);
        let tabs = TabBar::new("bottom-tabs")
            .small()
            .selected_index(selected)
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.bottom_tab = BottomTab::ALL[*ix];
                cx.notify();
            }))
            .children(BottomTab::ALL.map(|tab| Tab::new().label(tab.name())));
        let body = match self.bottom_tab {
            BottomTab::Problems => self.render_problems(cx).into_any_element(),
            BottomTab::Output => self.render_output(cx).into_any_element(),
        };
        let label = SharedString::from(self.bottom_tab.name());
        self.render_panel(Panel::Bottom, label, tabs, body, cx)
    }

    /// The left panel. Nothing opens it yet; the SUBs list comes in a later change.
    fn render_left(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.left_open {
            return div().into_any_element();
        }
        self.render_panel(Panel::Left, "Left".into(), Label::new(""), div(), cx)
    }

    /// The last build's messages, each a button that goes to its line.
    fn render_problems(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows = self.messages.iter().enumerate().map(|(ix, message)| {
            let label = message_label(message, &self.path);
            let message = message.clone();
            Button::new(("problem", ix))
                .ghost()
                .small()
                .label(label)
                .when(message.severity == Severity::Error, |b| b.text_color(cx.theme().danger))
                .on_click(cx.listener(move |this, _, window, cx| this.go_to(&message, window, cx)))
                .into_any_element()
        });
        v_flex()
            .id("problems")
            // Each row as wide as its text, from the left, not stretched and centered.
            .items_start()
            .size_full()
            .overflow_y_scroll()
            .px_2()
            .py_1()
            .children(rows)
            .when(self.messages.is_empty(), |list| {
                list.child(Label::new("No problems.").text_color(cx.theme().muted_foreground))
            })
    }

    /// Everything the last build printed.
    fn render_output(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let output = div().id("output").size_full().overflow_y_scroll().px_2().py_1();
        match &self.build_output {
            Some(text) => output
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(cx.theme().mono_font_size)
                .child(Label::new(text.clone()))
                .into_any_element(),
            None => output
                .child(Label::new("No build has run yet.").text_color(cx.theme().muted_foreground))
                .into_any_element(),
        }
    }

    /// Gives each panel that opens for the first time its own size, once this frame has laid it out. The library
    /// opens a panel that was hidden from its first frame at its smallest size; after this, a panel keeps the size
    /// it was last given.
    fn size_panels_opened_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panels = [
            (Panel::Left, self.columns.clone(), 0, LEFT_WIDTH),
            (Panel::Right, self.columns.clone(), 2, RIGHT_WIDTH),
            (Panel::Bottom, self.rows.clone(), 1, BOTTOM_HEIGHT),
        ];
        for (slot, (panel, group, ix, size)) in panels.into_iter().enumerate() {
            if self.sized[slot] || !self.is_open(panel) {
                continue;
            }
            self.sized[slot] = true;
            window.defer(cx, move |window, cx| {
                group.update(cx, |state, cx| state.resize_panel(ix, px(size), window, cx));
            });
        }
    }

    /// The one status line: "OK", the first error, or what is happening.
    fn render_status(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (text, color) = match &self.status {
            Status::Ready => (String::new(), cx.theme().muted_foreground),
            Status::Ok => ("OK".to_string(), cx.theme().success),
            Status::Building => ("Building…".to_string(), cx.theme().muted_foreground),
            Status::Running(name) => (format!("Running {name}"), cx.theme().success),
            Status::Ended(line) => (line.clone(), cx.theme().muted_foreground),
            Status::Error(line) => (line.clone(), cx.theme().danger),
            Status::Problem(line) => (line.clone(), cx.theme().danger),
        };
        h_flex()
            .id("status")
            .test_support()
            .aria_label(text.clone())
            .px_3()
            .py_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(Label::new(text).text_color(color))
    }
}

impl Render for Ide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_window_title(&format!("{} - QB64Rust IDE", self.program_name()));
        let editor = Editor::new(&self.editor)
            .bordered(false)
            .h_full()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size);
        self.size_panels_opened_first(window, cx);
        // Every panel is always in its group, hidden while closed, so that the group keeps the size it was given.
        let middle = v_resizable("rows")
            .with_state(&self.rows)
            .child(resizable_panel().child(editor))
            .child(
                resizable_panel()
                    .size(px(BOTTOM_HEIGHT))
                    .fixed()
                    .visible(self.is_open(Panel::Bottom))
                    .child(self.render_bottom(cx)),
            );
        let columns = h_resizable("columns")
            .with_state(&self.columns)
            .child(
                resizable_panel()
                    .size(px(LEFT_WIDTH))
                    .fixed()
                    .visible(self.is_open(Panel::Left))
                    .child(self.render_left(cx)),
            )
            .child(resizable_panel().child(middle))
            .child(
                resizable_panel()
                    .size(px(RIGHT_WIDTH))
                    .fixed()
                    .visible(self.is_open(Panel::Right))
                    .child(self.render_right(cx)),
            );
        v_flex()
            .id("ide")
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(Self::run_program))
            .on_action(cx.listener(Self::show_help))
            .on_action(cx.listener(Self::save_program))
            .on_action(cx.listener(Self::open_program))
            .on_action(cx.listener(Self::new_program))
            .on_action(cx.listener(Self::about))
            .on_action(cx.listener(Self::save_program_as))
            .on_action(cx.listener(Self::exit))
            .on_action(cx.listener(Self::show_problems))
            .on_action(cx.listener(Self::show_output))
            .child(
                div()
                    .h(px(30.))
                    .px_1()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(self.menu_bar.clone()),
            )
            .child(self.render_toolbar(cx))
            .child(div().flex_1().min_h_0().child(columns))
            .child(self.render_status(cx))
    }
}
