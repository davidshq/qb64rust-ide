//! The drawing of the window: the menu bar, the toolbar, the code with its three panels around it, and the status
//! line (study 01 §5). It reads the window's state and changes none of it, but for the first size of a panel; the
//! commands are in `app.rs`.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::Diff;
use gpui_kit::component::input::{Editor, Escape, GoToDefinition, Input, Redo, Textarea, ToggleCodeActions, Undo};
use gpui_kit::component::label::Label;
use gpui_kit::component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme, Disableable as _, Selectable as _, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::debugging::Doing;
use super::saving::Row;
use super::tools::SubRow;
use super::{BottomTab, Goal, Ide, LeftTab, Panel, RightTab, Status, message_label};
use crate::compiler::Severity;
use crate::menus::{
    ARGUMENTS_CONTEXT, CloseArguments, CloseGoToLine, ClosePanel, CloseRename, GO_TO_LINE_CONTEXT, GoBack, GoForward,
    NewProgram, OpenProgram, PANEL_CONTEXT, PauseProgram, RENAME_CONTEXT, RunProgram, SNIPPET_CONTEXT, SaveProgram,
    ShowHelp, StepInto, StepOut, StepOver, StopProgram,
};

/// The sizes a panel opens at the first time.
const LEFT_WIDTH: f32 = 280.;
const RIGHT_WIDTH: f32 = 420.;
const BOTTOM_HEIGHT: f32 = 200.;

impl Ide {
    /// The toolbar: the commands, which are others while the debugger has stopped the program, and the program's name.
    fn render_toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let building = self.building;
        let stopped = self.shows_stop();
        let run = Button::new("run")
            .primary()
            .label("Run  F5")
            .loading(building)
            .disabled(building || self.setup.compiler.is_none())
            .on_click(cx.listener(|this, _, window, cx| this.run_program(&RunProgram, window, cx)));
        let go_on = [
            Button::new("continue")
                .primary()
                .label("Continue  F5")
                .tooltip("Run on to the next breakpoint or the end")
                .on_click(cx.listener(|this, _, window, cx| this.run_program(&RunProgram, window, cx))),
            Button::new("step")
                .label("Step  F10")
                .tooltip("Run this line and stop at the next one")
                .on_click(cx.listener(|this, _, window, cx| this.step_over(&StepOver, window, cx))),
            Button::new("into")
                .label("Into  F11")
                .tooltip("Go into the SUB or FUNCTION that this line calls")
                .on_click(cx.listener(|this, _, window, cx| this.step_into(&StepInto, window, cx))),
            Button::new("out")
                .label("Out")
                .tooltip("Run until this SUB or FUNCTION returns (Shift+F11)")
                .disabled(!self.can_step_out())
                .on_click(cx.listener(|this, _, window, cx| this.step_out(&StepOut, window, cx))),
        ];
        h_flex()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .map(|bar| if stopped { bar.children(go_on) } else { bar.child(run) })
            .when(!stopped && self.doing() == Some(Doing::Running), |bar| {
                bar.child(
                    Button::new("pause")
                        .label("Pause")
                        .tooltip("Stop the program at the line it is at")
                        .on_click(cx.listener(|this, _, window, cx| this.pause(&PauseProgram, window, cx))),
                )
            })
            .when(!self.programs.is_empty(), |bar| {
                bar.child(
                    Button::new("stop")
                        .label("Stop")
                        .tooltip("End the program (Shift+F5)")
                        .on_click(cx.listener(|this, _, window, cx| this.stop_program(&StopProgram, window, cx))),
                )
            })
            .when_some(self.run_target().filter(|_| !stopped), |bar, program| {
                bar.child(
                    div()
                        .id("run-target")
                        .test_support()
                        .aria_label(program.clone())
                        .child(Label::new(format!("runs {program}")).text_color(cx.theme().muted_foreground)),
                )
            })
            .when(!stopped, |bar| {
                bar.child(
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
            })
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
                    // In a narrow panel the tabs give way, not the ✕.
                    .child(div().flex_1().min_w_0().child(header))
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

    /// The right panel: its tabs, and the page of the reference or the history of the file in front.
    fn render_right(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.right_open {
            return div().into_any_element();
        }
        // The settings are not read beside the code day by day, so their tab is there only while it is in front. Those of
        // the debugger are there from its first stop on.
        let is_shown = |tab: &RightTab| match tab {
            RightTab::Help | RightTab::History => true,
            RightTab::Variables | RightTab::Watch => self.before_stop.is_some(),
            RightTab::Settings => self.right_tab == RightTab::Settings,
        };
        let shown: Vec<RightTab> = RightTab::ALL.into_iter().filter(is_shown).collect();
        let selected = shown.iter().position(|tab| *tab == self.right_tab).unwrap_or(0);
        let names = shown.clone().into_iter().map(|tab| Tab::new().label(tab.name()));
        let tabs = TabBar::new("right-tabs")
            .small()
            .selected_index(selected)
            .on_click(cx.listener(move |this, ix: &usize, window, cx| {
                this.open_right(shown[*ix], cx);
                if this.right_tab == RightTab::Help {
                    this.help_tab_chosen(window, cx);
                }
            }))
            .children(names);
        let (label, body) = match self.right_tab {
            RightTab::History => ("History".into(), self.render_history(cx)),
            RightTab::Help => (self.help.title(), self.render_help(cx)),
            RightTab::Variables => ("Variables".into(), self.render_values(cx)),
            RightTab::Watch => ("Watch".into(), self.render_values(cx)),
            RightTab::Settings => ("Settings".into(), self.render_settings(cx)),
        };
        let panel = self.render_panel(Panel::Right, label, tabs, body, cx);
        // While the Help tab has the keys, Go Back and Go Forward are for its pages.
        let help = self.right_tab == RightTab::Help;
        div()
            .size_full()
            .when(help, |around| {
                around
                    .capture_action(cx.listener(|this, _: &GoBack, window, cx| {
                        this.turn_help(false, window, cx);
                        cx.stop_propagation();
                    }))
                    .capture_action(cx.listener(|this, _: &GoForward, window, cx| {
                        this.turn_help(true, window, cx);
                        cx.stop_propagation();
                    }))
            })
            .child(panel)
            .into_any_element()
    }

    /// The history of the file in front: its versions, and under them what differs between the chosen one and the
    /// editor's text.
    fn render_history(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let Some(versions) = &self.versions else {
            return div().into_any_element();
        };
        let chosen = versions.chosen.as_ref().map(|(ix, _)| *ix);
        let rows = versions.rows.iter().enumerate().map(|(ix, row)| {
            let label = match row {
                Row::Disk(_) => "The file on disk".to_string(),
                Row::Version(version) => version.when(),
            };
            Button::new(("version", ix))
                .ghost()
                .small()
                .label(label)
                .selected(chosen == Some(ix))
                .on_click(cx.listener(move |this, _, _, cx| this.choose_version(ix, cx)))
        });
        let note = match (self.history.limits.off(), versions.rows.is_empty()) {
            (true, _) => Some("The history is turned off in Settings: a save adds no version."),
            (false, true) => Some("No version yet. Versions of a file are kept from its first save on."),
            (false, false) => None,
        };
        let list = v_flex()
            .id("versions")
            .items_start()
            .px_2()
            .py_1()
            .max_h(px(200.))
            .overflow_y_scroll()
            .children(note.map(|note| Label::new(note).text_color(muted)))
            .children(rows);
        let difference = match (&versions.difference, chosen) {
            (_, None) => None,
            (Some(difference), _) => Some(Diff::new(difference).header_visible(false).into_any_element()),
            (None, _) => Some(
                Label::new("It is the same as the text in the editor.")
                    .p_2()
                    .text_color(muted)
                    .into_any_element(),
            ),
        };
        v_flex()
            .id("history")
            .size_full()
            .child(list)
            .when_some(difference, |panel, difference| {
                panel
                    .child(
                        h_flex()
                            .px_2()
                            .py_1()
                            .gap_2()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child(
                                Button::new("restore")
                                    .xsmall()
                                    .label("Restore")
                                    .tooltip("Put this version in the editor; Undo takes it back")
                                    .on_click(cx.listener(|this, _, window, cx| this.restore_version(window, cx))),
                            )
                            .child(
                                Label::new("Red: only in this version. Green: only in the editor.")
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(muted),
                            ),
                    )
                    .child(
                        div()
                            .id("difference")
                            .test_support()
                            .flex_1()
                            .min_h_0()
                            .child(difference),
                    )
            })
            .into_any_element()
    }

    /// The row of tabs, while two or more files are open.
    fn render_tabs(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.tabs.len() < 2 {
            return None;
        }
        let tabs = self.tabs.iter().zip(self.tab_titles()).map(|(tab, title)| {
            let id = tab.id;
            let (label, says) = if tab.changed() {
                (format!("● {title}"), format!("{title}, unsaved"))
            } else {
                (title.clone(), title)
            };
            Tab::new().label(label).aria_label(says).suffix(
                Button::new(("close-tab", id))
                    .ghost()
                    .xsmall()
                    .label("✕")
                    .tooltip("Close")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.close_tab(id, window, cx);
                    })),
            )
        });
        let bar = TabBar::new("file-tabs")
            .small()
            .track_scroll(&self.tab_scroll)
            .selected_index(self.front)
            .on_click(cx.listener(|this, ix: &usize, window, cx| this.go_to_tab(*ix, window, cx)))
            .children(tabs);
        Some(div().id("tab-row").test_support().child(bar).into_any_element())
    }

    /// The question above the code when the file in front was changed here and by another program.
    fn render_conflict(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.tab().conflict.as_ref()?;
        let text = format!(
            "{} was changed here, and another program changed it on disk.",
            self.program_name()
        );
        let bar = h_flex()
            .id("disk-changed")
            .test_support()
            .aria_label(text.clone())
            .gap_2()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted)
            .child(Label::new(text).flex_1().min_w_0())
            .child(
                Button::new("keep-mine")
                    .xsmall()
                    .label("Keep mine")
                    .on_click(cx.listener(|this, _, window, cx| this.keep_mine(window, cx))),
            )
            .child(
                Button::new("load-disk")
                    .xsmall()
                    .label("Load the file")
                    .on_click(cx.listener(|this, _, window, cx| this.load_from_disk(window, cx))),
            )
            .child(
                Button::new("compare-disk")
                    .xsmall()
                    .label("Compare")
                    .on_click(cx.listener(|this, _, _, cx| this.compare_with_disk(cx))),
            );
        Some(bar.into_any_element())
    }

    /// The question for a line, above the code.
    fn render_line_question(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let question = self.go_to_line.as_ref()?;
        let says = if question.wrong {
            "Type a line number, such as 120"
        } else {
            "Go to line"
        };
        let bar = h_flex()
            .id("go-to-line")
            .test_support()
            .aria_label(says)
            .key_context(GO_TO_LINE_CONTEXT)
            .on_action(cx.listener(Self::close_line_question))
            .gap_2()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(Label::new(says).when(question.wrong, |label| label.text_color(cx.theme().danger)))
            .child(div().w(px(160.)).child(Input::new(&question.input).small()))
            .child(div().flex_1())
            .child(
                Button::new("close-go-to-line")
                    .ghost()
                    .xsmall()
                    .label("✕")
                    .tooltip("Close (Esc)")
                    .on_click(cx.listener(|this, _, window, cx| this.close_line_question(&CloseGoToLine, window, cx))),
            );
        Some(bar.into_any_element())
    }

    /// The question for the program's command line, above the code.
    fn render_arguments(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let question = self.arguments.as_ref()?;
        let says = format!("Command line of {}", question.name);
        let bar = h_flex()
            .id("command-line")
            .test_support()
            .aria_label(says.clone())
            .key_context(ARGUMENTS_CONTEXT)
            .on_action(cx.listener(Self::close_arguments))
            .gap_2()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(Label::new(says))
            .child(div().w(px(360.)).child(Input::new(&question.input).small()))
            .child(Label::new("The program reads it with COMMAND$.").text_color(cx.theme().muted_foreground))
            .child(div().flex_1())
            .child(
                Button::new("close-command-line")
                    .ghost()
                    .xsmall()
                    .label("✕")
                    .tooltip("Close (Esc)")
                    .on_click(cx.listener(|this, _, window, cx| this.close_arguments(&CloseArguments, window, cx))),
            );
        Some(bar.into_any_element())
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
            BottomTab::Output => self.render_output(cx),
            BottomTab::FindResults => self.render_uses(cx),
        };
        let label = SharedString::from(self.bottom_tab.name());
        self.render_panel(Panel::Bottom, label, tabs, body, cx)
    }

    /// The left panel: its tabs, and the chosen tab's list.
    fn render_left(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.left_open {
            return div().into_any_element();
        }
        // The call stack is the last tab, and is there from the first stop of a program on.
        let shown = LeftTab::ALL.len() - usize::from(self.before_stop.is_none());
        let tabs = &LeftTab::ALL[..shown];
        let bar = TabBar::new("left-tabs")
            .small()
            .selected_index(tabs.iter().position(|tab| *tab == self.left_tab).unwrap_or(0))
            .on_click(cx.listener(|this, ix: &usize, _, cx| this.open_left(LeftTab::ALL[*ix], cx)))
            .children(tabs.iter().map(|tab| Tab::new().label(tab.name())));
        let body = match self.left_tab {
            LeftTab::Files => self.render_files(cx),
            LeftTab::Subs => self.render_subs(cx),
            LeftTab::Breakpoints => self.render_breakpoints(cx),
            LeftTab::CallStack => self.render_call_stack(cx),
        };
        let label = SharedString::from(self.left_tab.name());
        self.render_panel(Panel::Left, label, bar, body, cx)
    }

    /// The SUBs list, under a box to find one by typing.
    fn render_subs(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.sub_rows(cx);
        let list = if rows.is_empty() {
            let why = if self.client.is_none() {
                "The list comes from the language server, which is not running."
            } else if self.subs.is_empty() {
                "No SUB or FUNCTION."
            } else {
                "No name contains this."
            };
            Label::new(why)
                .p_2()
                .text_color(cx.theme().muted_foreground)
                .into_any_element()
        } else {
            // Only the rows in view are drawn: a large program has hundreds.
            uniform_list(
                "subs",
                rows.len(),
                cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                    range
                        .filter_map(|ix| Some((ix, rows.get(ix)?)))
                        .map(|(ix, row)| match row {
                            SubRow::File(name) => div()
                                .id(("sub-file", ix))
                                .test_support()
                                .aria_label(name.clone())
                                .px_2()
                                .py_0p5()
                                .child(
                                    Label::new(name.clone())
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground),
                                )
                                .into_any_element(),
                            SubRow::Sub(sub) => {
                                let place = (sub.path.clone(), (sub.line, sub.column));
                                h_flex()
                                    .pl_3()
                                    .child(
                                        Button::new(("sub", ix))
                                            .ghost()
                                            .small()
                                            .label(sub.label.clone())
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.go_to_found(place.0.clone(), place.1, window, cx);
                                            })),
                                    )
                                    .into_any_element()
                            }
                        })
                        .collect()
                }),
            )
            .size_full()
            .into_any_element()
        };
        v_flex()
            .size_full()
            .child(div().p_1().child(Input::new(&self.sub_filter).small()))
            .child(div().flex_1().min_h_0().child(list))
            .into_any_element()
    }

    /// The uses of a name, each a button that goes to it.
    fn render_uses(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let Some(uses) = &self.uses else {
            return Label::new("Shift+F12 lists the uses of the name under the cursor.")
                .p_2()
                .text_color(muted)
                .into_any_element();
        };
        let rows = uses.rows.clone();
        let list = uniform_list(
            "uses",
            rows.len(),
            cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                range
                    .filter_map(|ix| Some((ix, rows.get(ix)?)))
                    .map(|(ix, found)| {
                        let place = (found.path.clone(), (found.line, found.column));
                        h_flex().child(
                            Button::new(("use", ix))
                                .ghost()
                                .small()
                                .label(found.label.clone())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.go_to_found(place.0.clone(), place.1, window, cx);
                                })),
                        )
                    })
                    .collect()
            }),
        );
        v_flex()
            .size_full()
            .px_2()
            .py_1()
            .child(Label::new(uses.title.clone()).text_color(muted))
            .child(div().flex_1().min_h_0().child(list.size_full()))
            .into_any_element()
    }

    /// The question for a new name, above the code, with the server's reason when it refused one.
    fn render_rename(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let question = self.rename.as_ref()?;
        let title = format!("Rename {} to", question.old);
        let says = question.refused.clone().unwrap_or_else(|| title.clone());
        let bar = h_flex()
            .id("rename")
            .test_support()
            .aria_label(says)
            .key_context(RENAME_CONTEXT)
            .on_action(cx.listener(Self::close_rename))
            .gap_2()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(Label::new(title))
            .child(div().w(px(240.)).child(Input::new(&question.input).small()))
            .child(
                Label::new(question.refused.clone().unwrap_or_default())
                    .flex_1()
                    .min_w_0()
                    .text_color(cx.theme().danger),
            )
            .child(
                Button::new("close-rename")
                    .ghost()
                    .xsmall()
                    .label("✕")
                    .tooltip("Close (Esc)")
                    .on_click(cx.listener(|this, _, window, cx| this.close_rename(&CloseRename, window, cx))),
            );
        Some(bar.into_any_element())
    }

    /// The form of the call at the cursor, above its line, with the current argument in bold.
    fn render_hint(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let hint = self.hint.as_ref()?;
        let caret = self.tab().editor.read(cx).prepaint_caret_geometry()?;
        let top = caret.cursor_bounds().origin.y + caret.scroll_offset().y;
        let code = caret.input_bounds();
        if top < code.top() || top > code.bottom() {
            return None;
        }
        let forms = hint.forms.iter().map(|form| {
            let bold = HighlightStyle {
                font_weight: Some(FontWeight::BOLD),
                color: Some(cx.theme().primary),
                ..Default::default()
            };
            let marked = form.argument.clone().map(|range| (range, bold));
            StyledText::new(form.label.clone()).with_highlights(marked)
        });
        let popup = v_flex()
            .id("parameter-hint")
            .test_support()
            .aria_label(hint.says())
            .max_w(px(560.))
            .px_2()
            .py_1()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .text_color(cx.theme().popover_foreground)
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .children(forms);
        let place = point(caret.cursor_bounds().origin.x, top - px(4.));
        Some(deferred(anchored().anchor(Anchor::BottomLeft).position(place).child(popup)).into_any_element())
    }

    /// The last build's messages, each a button that goes to its line.
    fn render_problems(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows = self.messages.iter().enumerate().map(|(ix, message)| {
            let label = message_label(message, self.is_in_front(message));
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

    /// Everything the last build printed, then what the program prints, and under it a box to type a line for the program.
    fn render_output(&self, cx: &mut Context<Self>) -> AnyElement {
        let text = Textarea::new(&self.output)
            .readonly(true)
            .bordered(false)
            .h_full()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size);
        let input = self.program_in_output().map(|name| {
            h_flex()
                .id("program-input")
                .test_support()
                .aria_label(name.clone())
                .gap_2()
                .px_2()
                .py_1()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(Label::new(name).text_color(cx.theme().muted_foreground))
                .child(div().flex_1().child(Input::new(&self.program_input).small()))
        });
        v_flex()
            .id("output")
            .test_support()
            .size_full()
            .child(div().flex_1().min_h_0().child(text))
            .children(input)
            .into_any_element()
    }

    /// Gives each panel that opens for the first time its own size, once this frame has laid it out. The library
    /// opens a panel that was hidden from its first frame at its smallest size; after this, a panel keeps the size
    /// it was last given. Left and right share a group, which counts from the last frame, so they take a frame each.
    fn size_panels_opened_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut columns_sized = false;
        let panels = [
            (Panel::Left, self.columns.clone(), 0, LEFT_WIDTH),
            (Panel::Right, self.columns.clone(), 2, RIGHT_WIDTH),
            (Panel::Bottom, self.rows.clone(), 1, BOTTOM_HEIGHT),
        ];
        for (slot, (panel, group, ix, size)) in panels.into_iter().enumerate() {
            if self.sized[slot] || !self.is_open(panel) {
                continue;
            }
            if panel != Panel::Bottom && std::mem::replace(&mut columns_sized, true) {
                cx.defer_in(window, |_, _, cx| cx.notify());
                continue;
            }
            self.sized[slot] = true;
            let size = self.panel_sizes[slot].unwrap_or(size);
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
            Status::Building => {
                let doing = if self.goal == Goal::Check {
                    "Checking…"
                } else {
                    "Building…"
                };
                (doing.to_string(), cx.theme().muted_foreground)
            }
            Status::Running(name) => (format!("Running {name}"), cx.theme().success),
            Status::Undebugged(name, why) => (
                format!("Running {name} without the debugger: {why}"),
                cx.theme().foreground,
            ),
            Status::Stopped(line) => (line.clone(), cx.theme().foreground),
            Status::Ended(line) => (line.clone(), cx.theme().muted_foreground),
            Status::Error(line) => (line.clone(), cx.theme().danger),
            Status::Note(line) => (line.clone(), cx.theme().foreground),
            Status::Problem(line) => (line.clone(), cx.theme().danger),
        };
        let encoding = self.encoding().name();
        h_flex()
            .px_3()
            .py_1()
            .gap_3()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .id("status")
                    .test_support()
                    .aria_label(text.clone())
                    .flex_1()
                    .min_w_0()
                    .child(Label::new(text).text_color(color)),
            )
            .child(
                div()
                    .id("encoding")
                    .test_support()
                    .aria_label(encoding)
                    .child(Label::new(encoding).text_color(cx.theme().muted_foreground)),
            )
    }
}

impl Render for Ide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_window_title(&format!("{} - QB64Rust IDE", self.program_name()));
        self.refresh_menus(window, cx);
        if self.bottom_open && self.bottom_tab == BottomTab::Output {
            self.output_follows = None;
        }
        if let Some(handle) = self.keys_to.take() {
            handle.focus(window, cx);
        }
        self.fill_margin();
        self.refresh_files(cx);
        if self.left_open && self.left_tab == LeftTab::Breakpoints {
            self.read_closed_files();
        }
        let editor = Editor::new(&self.tab().editor)
            .bordered(false)
            .h_full()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size);
        let code = v_flex()
            .size_full()
            .children(self.render_tabs(cx))
            .children(self.render_conflict(cx))
            .children(self.render_line_question(cx))
            .children(self.render_rename(cx))
            .children(self.render_arguments(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    // Before the editor's own Esc, which is the completion list's while that is open.
                    .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                        let listing = this.tab().editor.read(cx).completion_menu_state().open;
                        if this.hint.is_some() && !listing {
                            this.close_hint(cx);
                            cx.stop_propagation();
                        } else if this.is_filling() && !listing {
                            this.stop_filling(cx);
                            cx.stop_propagation();
                        }
                    }))
                    // The editor does both by itself, and says nothing when it has nobody to ask.
                    .capture_action(cx.listener(|this, _: &GoToDefinition, _, cx| {
                        if !this.basic_in_front(cx) {
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &ToggleCodeActions, _, cx| {
                        if !this.basic_in_front(cx) {
                            cx.stop_propagation();
                        }
                    }))
                    .capture_any_mouse_down(cx.listener(Self::margin_pressed))
                    .capture_action(cx.listener(|this, _: &Undo, _, cx| this.before_undo(cx)))
                    .capture_action(cx.listener(|this, _: &Redo, _, cx| this.before_undo(cx)))
                    .when(self.is_filling(), |code| code.key_context(SNIPPET_CONTEXT))
                    .child(editor)
                    .children(self.render_hint(cx)),
            );
        self.size_panels_opened_first(window, cx);
        // Every panel is always in its group, hidden while closed, so that the group keeps the size it was given.
        let middle = v_resizable("rows")
            .with_state(&self.rows)
            .child(resizable_panel().child(code))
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
            .on_action(cx.listener(Self::run_plain))
            .on_action(cx.listener(Self::step_over))
            .on_action(cx.listener(Self::step_into))
            .on_action(cx.listener(Self::step_out))
            .on_action(cx.listener(Self::run_to_cursor))
            .on_action(cx.listener(Self::pause))
            .on_action(cx.listener(Self::toggle_error_stops))
            .on_action(cx.listener(Self::build_program))
            .on_action(cx.listener(Self::check_program))
            .on_action(cx.listener(Self::stop_program))
            .on_action(cx.listener(Self::ask_arguments))
            .on_action(cx.listener(Self::toggle_own_console))
            .on_action(cx.listener(Self::scratch_program))
            .on_action(cx.listener(Self::show_help))
            .on_action(cx.listener(Self::save_program))
            .on_action(cx.listener(Self::open_program))
            .on_action(cx.listener(Self::new_program))
            .on_action(cx.listener(Self::about))
            .on_action(cx.listener(Self::check_installation))
            .on_action(cx.listener(Self::check_new_version))
            .on_action(cx.listener(Self::show_contents))
            .on_action(cx.listener(Self::show_index))
            .on_action(cx.listener(Self::show_tutorial))
            .on_action(cx.listener(Self::show_cookbook))
            .on_action(cx.listener(Self::show_topics))
            .on_action(cx.listener(Self::search_help))
            .on_action(cx.listener(Self::save_program_as))
            .on_action(cx.listener(Self::exit))
            .on_action(cx.listener(Self::show_problems))
            .on_action(cx.listener(Self::show_output))
            .on_action(cx.listener(Self::save_all))
            .on_action(cx.listener(Self::open_recent))
            .on_action(cx.listener(Self::close_front))
            .on_action(cx.listener(Self::reopen_tab))
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::previous_tab))
            .on_action(cx.listener(Self::ask_line))
            .on_action(cx.listener(Self::go_back))
            .on_action(cx.listener(Self::go_forward))
            .on_action(cx.listener(Self::show_history))
            .on_action(cx.listener(Self::read_as_cp437))
            .on_action(cx.listener(Self::read_as_utf8))
            .on_action(cx.listener(Self::convert_to_utf8))
            .on_action(cx.listener(Self::convert_to_cp437))
            .on_action(cx.listener(Self::show_subs))
            .on_action(cx.listener(Self::show_files))
            .on_action(cx.listener(Self::open_folder))
            .on_action(cx.listener(Self::close_folder))
            .on_action(cx.listener(Self::show_breakpoints))
            .on_action(cx.listener(Self::show_call_stack))
            .on_action(cx.listener(Self::show_variables))
            .on_action(cx.listener(Self::show_watch))
            .on_action(cx.listener(Self::watch_name))
            .on_action(cx.listener(Self::toggle_breakpoint))
            .on_action(cx.listener(Self::remove_breakpoints))
            .on_action(cx.listener(Self::start_rename))
            .on_action(cx.listener(Self::find_uses))
            .on_action(cx.listener(Self::format_file))
            .on_action(cx.listener(Self::parameter_hint))
            .on_action(cx.listener(Self::toggle_comment))
            .on_action(cx.listener(Self::expand_selection))
            .on_action(cx.listener(Self::shrink_selection))
            .on_action(cx.listener(Self::show_settings))
            .on_action(cx.listener(Self::larger_text))
            .on_action(cx.listener(Self::smaller_text))
            .on_action(cx.listener(Self::normal_text))
            .on_action(cx.listener(Self::next_place))
            .on_action(cx.listener(Self::previous_place))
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
