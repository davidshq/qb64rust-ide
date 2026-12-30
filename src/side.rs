//! The left side of the window: the column of icons, and the view that they choose, which is Files with its Outline,
//! Search, or Run and Debug (design D1 to D4 of the OpenSpec change `window-and-files`).

use gpui_kit::component::badge::Badge;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::label::Label;
use gpui_kit::component::resizable::{resizable_panel, v_resizable};
use gpui_kit::component::{ActiveTheme, Icon, IconName, Placement, Selectable as _, Sizable, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::tools::SubRow;
use super::{Ide, LeftTab, Panel};
use crate::menus::{FindInFiles, PANEL_CONTEXT, ShowDebug, ShowFiles, ShowHelp, ShowSearch, ShowSettings};

/// The width of the column of icons.
const ICONS_WIDTH: f32 = 44.;

/// The height that the Outline opens at the first time.
const OUTLINE_HEIGHT: f32 = 240.;

/// One of the library's pictures, by the name of its file.
pub(super) fn picture(name: &'static str) -> Icon {
    let path = format!("icons/{name}.svg");
    // A picture that is not in the program is an empty place in the window, and nothing says so.
    #[cfg(test)]
    assert!(
        matches!(crate::assets::Assets.load(&path), Ok(Some(_))),
        "{path} is not in the program: add it to `Extra` in assets.rs"
    );
    Icon::empty().path(path)
}

impl Ide {
    /// The icon of a view at the left.
    fn render_view_icon(&self, tab: LeftTab, cx: &mut Context<Self>) -> Button {
        let (id, icon, action): (_, _, &dyn Action) = match tab {
            LeftTab::Files => ("icon-files", "files", &ShowFiles),
            LeftTab::Search => ("icon-search", "search", &FindInFiles),
            LeftTab::Debug => ("icon-debug", "bug-play", &ShowDebug),
        };
        Button::new(id)
            .ghost()
            .accessibility_label(tab.name())
            .selected(self.left_open && self.left_tab == tab)
            .aria_selected(self.left_open && self.left_tab == tab)
            .child(picture(icon))
            .tooltip_with_action(tab.name(), action, None)
            .tooltip_placement(Placement::Right)
            .on_click(cx.listener(move |this, _, window, cx| this.icon_clicked(tab, window, cx)))
    }

    /// A click on the icon of a view opens it, and closes the panel when it is the one shown.
    fn icon_clicked(&mut self, tab: LeftTab, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open(Panel::Left) && self.left_tab == tab {
            self.close_panel(Panel::Left, window, cx);
            return;
        }
        match tab {
            LeftTab::Files => self.show_files(&ShowFiles, window, cx),
            LeftTab::Search => self.show_search(&ShowSearch, window, cx),
            LeftTab::Debug => self.show_debug(&ShowDebug, window, cx),
        }
    }

    /// The column of icons at the left edge.
    pub(super) fn render_icons(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let unsaved = self.tabs.iter().filter(|tab| tab.changed()).count();
        let files = self.render_view_icon(LeftTab::Files, cx).when(unsaved > 0, |icon| {
            icon.accessibility_label(format!("Files, {unsaved} unsaved"))
        });
        v_flex()
            .id("icons")
            .test_support()
            .w(px(ICONS_WIDTH))
            .flex_none()
            .h_full()
            .py_2()
            .gap_2()
            .items_center()
            .border_r_1()
            .border_color(cx.theme().border)
            .child(Badge::new().small().count(unsaved).child(files))
            .child(self.render_view_icon(LeftTab::Search, cx))
            .child(self.render_view_icon(LeftTab::Debug, cx))
            .child(div().flex_1())
            .child(
                Button::new("icon-help")
                    .ghost()
                    .accessibility_label("Help")
                    .child(picture("circle-question-mark"))
                    .tooltip_with_action("Help", &ShowHelp, None)
                    .tooltip_placement(Placement::Right)
                    .on_click(cx.listener(|this, _, window, cx| this.show_help(&ShowHelp, window, cx))),
            )
            .child(
                Button::new("icon-settings")
                    .ghost()
                    .accessibility_label("Settings")
                    .child(picture("settings"))
                    .tooltip_with_action("Settings", &ShowSettings, None)
                    .tooltip_placement(Placement::Right)
                    .on_click(cx.listener(|this, _, window, cx| this.show_settings(&ShowSettings, window, cx))),
            )
    }

    /// The left panel, with the view that its icon chose. Esc closes it while it has the keys.
    pub(super) fn render_left(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.left_open {
            return div().into_any_element();
        }
        let view = match self.left_tab {
            LeftTab::Files => self.render_files_and_outline(cx),
            LeftTab::Search => self.render_find(cx),
            LeftTab::Debug => self.render_debug(cx),
        };
        v_flex()
            .id("left-panel")
            .aria_label(self.left_tab.name())
            .test_support()
            .key_context(PANEL_CONTEXT)
            .track_focus(&self.left_focus)
            .size_full()
            .on_action(cx.listener(|this, _: &crate::menus::ClosePanel, window, cx| {
                this.close_panel(Panel::Left, window, cx);
            }))
            .child(
                Label::new(self.left_tab.name().to_uppercase())
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(div().flex_1().min_h_0().child(view))
            .into_any_element()
    }

    /// The Files view: the tree, and below it the Outline or only its heading.
    fn render_files_and_outline(&self, cx: &mut Context<Self>) -> AnyElement {
        let open = self.outline_open;
        let heading = h_flex().w_full().border_t_1().border_color(cx.theme().border).child(
            Button::new("outline-heading")
                .ghost()
                .xsmall()
                .w_full()
                .accessibility_label("OUTLINE")
                .aria_expanded(open)
                .child(
                    h_flex()
                        .w_full()
                        .gap_1()
                        .child(Icon::new(if open {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        }))
                        .child(Label::new("OUTLINE")),
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.outline_open = !this.outline_open;
                    this.ask_subs_now(cx);
                    this.keep_soon(cx);
                    cx.notify();
                })),
        );
        if !open {
            return v_flex()
                .size_full()
                .child(div().flex_1().min_h_0().child(self.render_files(cx)))
                .child(heading)
                .into_any_element();
        }
        let outline = v_flex()
            .id("outline")
            .test_support()
            .size_full()
            .child(heading)
            .child(div().flex_1().min_h_0().child(self.render_subs(cx)));
        v_resizable("files-and-outline")
            .with_state(&self.outline_rows)
            .child(resizable_panel().child(self.render_files(cx)))
            .child(resizable_panel().size(px(OUTLINE_HEIGHT)).fixed().child(outline))
            .into_any_element()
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

    /// The Run and Debug view: the call stack of the stopped program, and the breakpoints of all files.
    fn render_debug(&self, cx: &mut Context<Self>) -> AnyElement {
        let heading = |text: &'static str| {
            Label::new(text)
                .px_2()
                .py_1()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
        };
        let (stack, points) = (heading("CALL STACK"), heading("BREAKPOINTS"));
        v_flex()
            .size_full()
            .child(stack)
            .child(div().flex_1().min_h_0().child(self.render_call_stack(cx)))
            .child(
                div()
                    .w_full()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(points),
            )
            .child(div().flex_1().min_h_0().child(self.render_breakpoints(cx)))
            .into_any_element()
    }
}
