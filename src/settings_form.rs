//! The settings in the window: the Settings tab beside the code, the commands for the size of the text, and what a change
//! does at once (the OpenSpec change `look-and-settings`). The file is `settings.rs`'s, the colors are `look.rs`'s.

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::label::Label;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use super::{Ide, RightTab, Status};
use crate::look;
use crate::menus::{LargerText, NormalText, ShowSettings, SmallerText, ToggleToolbar};
use crate::settings::{Colors, SETTINGS_FILE, Settings, TEXT_SIZES};

/// A number of the history's: its id, what stands after it, and the least it may be.
struct Number {
    id: &'static str,
    after: &'static str,
    least: u64,
}

/// The numbers of the history, in the order of the form.
const NUMBERS: [Number; 4] = [
    Number {
        id: "set-every-version",
        after: "days with every version kept",
        least: 0,
    },
    Number {
        id: "set-days",
        after: "days in all, the rest one version a day",
        least: 0,
    },
    Number {
        id: "set-versions",
        after: "versions at most (empty: no limit)",
        least: 1,
    },
    Number {
        id: "set-megabytes",
        after: "MB at most",
        least: 1,
    },
];

/// The Settings tab.
pub struct SettingsForm {
    numbers: [Entity<InputState>; 4],
    /// What is wrong with a number that was typed.
    wrong: Option<String>,
    _typed: Vec<Subscription>,
}

impl SettingsForm {
    /// The form, with the numbers of the settings.
    pub fn new(settings: &Settings, window: &mut Window, cx: &mut Context<Ide>) -> Self {
        let shown = numbers_of(settings);
        let numbers: [Entity<InputState>; 4] =
            std::array::from_fn(|ix| cx.new(|cx| InputState::new(window, cx).default_value(shown[ix].clone())));
        let typed = numbers.iter().enumerate().map(|(ix, input)| {
            cx.subscribe_in(input, window, move |ide, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    ide.number_typed(ix, cx);
                }
            })
        });
        Self {
            _typed: typed.collect(),
            numbers,
            wrong: None,
        }
    }
}

/// The numbers of the history as the form shows them.
fn numbers_of(settings: &Settings) -> [String; 4] {
    let history = &settings.history;
    [
        history.every_version_days.to_string(),
        history.days.to_string(),
        history.versions.map(|n| n.to_string()).unwrap_or_default(),
        history.megabytes.to_string(),
    ]
}

impl Ide {
    /// File, Settings.
    pub(super) fn show_settings(&mut self, _: &ShowSettings, window: &mut Window, cx: &mut Context<Self>) {
        self.fill_in_numbers(window, cx);
        self.open_right(RightTab::Settings, cx);
        let keys = self.right_focus.clone();
        self.give_keys(keys, window, cx);
    }

    /// Shows the numbers that hold.
    fn fill_in_numbers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form.wrong = None;
        for (input, number) in self.form.numbers.iter().zip(numbers_of(&self.settings)) {
            input.update(cx, |input, cx| input.set_value(number, window, cx));
        }
    }

    /// Makes new settings hold at once, and keeps them.
    fn set(&mut self, new: Settings, window: &mut Window, cx: &mut Context<Self>) {
        self.change_settings(new, cx);
        look::apply(&self.settings, window.appearance(), cx);
    }

    /// [`Ide::set`] for what does not change the look.
    pub(super) fn change_settings(&mut self, new: Settings, cx: &mut Context<Self>) {
        let old = std::mem::replace(&mut self.settings, new);
        self.history.limits = new.history;
        if old != new
            && let Err(why) = new.keep(&old, &self.setup.data)
        {
            self.say(Status::Problem(why), cx);
        }
        cx.notify();
    }

    /// Back to the First Settings.
    fn reset_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings = Settings::default();
        self.history.limits = self.settings.history;
        if let Err(why) = Settings::reset(&self.setup.data) {
            self.say(Status::Problem(why), cx);
        }
        look::apply(&self.settings, window.appearance(), cx);
        self.fill_in_numbers(window, cx);
        cx.notify();
    }

    /// The system went from light to dark or back.
    pub(super) fn system_look_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        look::apply(&self.settings, window.appearance(), cx);
    }

    /// View, Larger Text.
    pub(super) fn larger_text(&mut self, _: &LargerText, window: &mut Window, cx: &mut Context<Self>) {
        self.set_text_size(self.settings.text_size + 1, window, cx);
    }

    /// View, Smaller Text.
    pub(super) fn smaller_text(&mut self, _: &SmallerText, window: &mut Window, cx: &mut Context<Self>) {
        self.set_text_size(self.settings.text_size - 1, window, cx);
    }

    /// View, Normal Text Size.
    pub(super) fn normal_text(&mut self, _: &NormalText, window: &mut Window, cx: &mut Context<Self>) {
        self.set_text_size(Settings::default().text_size, window, cx);
    }

    /// View, Toolbar: hides the toolbar, or shows it again.
    pub(super) fn toggle_toolbar(&mut self, _: &ToggleToolbar, _: &mut Window, cx: &mut Context<Self>) {
        let new = Settings {
            toolbar: !self.settings.toolbar,
            ..self.settings
        };
        self.change_settings(new, cx);
    }

    /// Sets the size of the text, inside its limits.
    fn set_text_size(&mut self, size: u64, window: &mut Window, cx: &mut Context<Self>) {
        let new = Settings {
            text_size: size.clamp(*TEXT_SIZES.start(), *TEXT_SIZES.end()),
            ..self.settings
        };
        self.set(new, window, cx);
    }

    /// Takes a number of the history once it is typed: after Enter, or when the user goes on to something else. The
    /// history is thinned out by it at a file's next save.
    fn number_typed(&mut self, ix: usize, cx: &mut Context<Self>) {
        let typed = self.form.numbers[ix].read(cx).value().trim().to_string();
        let number = typed.parse::<u64>().ok().filter(|n| *n >= NUMBERS[ix].least);
        let mut new = self.settings;
        let history = &mut new.history;
        match (ix, number) {
            (0, Some(n)) => history.every_version_days = n,
            (1, Some(n)) => history.days = n,
            (2, None) if typed.is_empty() => history.versions = None,
            (2, Some(n)) => history.versions = Some(n),
            (3, Some(n)) => history.megabytes = n,
            _ => {
                let kept = &numbers_of(&self.settings)[ix];
                let kept = if kept.is_empty() { "no limit" } else { kept };
                let least = NUMBERS[ix].least;
                self.form.wrong = Some(format!(
                    "“{typed}” is no whole number from {least}. {kept} still holds."
                ));
                cx.notify();
                return;
            }
        }
        self.form.wrong = None;
        self.change_settings(new, cx);
    }

    /// The Settings tab.
    pub(super) fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let settings = self.settings;
        let group = |name: &'static str| {
            v_flex()
                .gap_2()
                .child(Label::new(name).font_weight(FontWeight::SEMIBOLD))
        };
        let note = |text: &'static str| Label::new(text).text_sm().text_color(muted);

        let chosen = Colors::ALL.iter().position(|colors| *colors == settings.colors);
        let colors = group("Colors").child(
            RadioGroup::vertical("set-colors")
                .children(Colors::ALL.map(|colors| Radio::new(colors.id()).label(colors.name())))
                .selected_index(chosen)
                .on_change(cx.listener(|this, ix: &usize, window, cx| {
                    let new = Settings {
                        colors: Colors::ALL[*ix],
                        ..this.settings
                    };
                    this.set(new, window, cx);
                })),
        );

        let size = settings.text_size;
        let text_size = group("Size of the text")
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("set-smaller")
                            .small()
                            .label("−")
                            .tooltip("Smaller Text")
                            .disabled(size <= *TEXT_SIZES.start())
                            .on_click(cx.listener(|this, _, window, cx| this.smaller_text(&SmallerText, window, cx))),
                    )
                    .child(
                        div()
                            .id("text-size")
                            .test_support()
                            .aria_label(size.to_string())
                            .child(Label::new(size.to_string())),
                    )
                    .child(
                        Button::new("set-larger")
                            .small()
                            .label("+")
                            .tooltip("Larger Text")
                            .disabled(size >= *TEXT_SIZES.end())
                            .on_click(cx.listener(|this, _, window, cx| this.larger_text(&LargerText, window, cx))),
                    ),
            )
            .child(note(
                "Of the code, the output and the help. Menus and buttons follow the system's own scale.",
            ));

        let toolbar = group("Window").child(
            Switch::new("set-toolbar")
                .label("Show the toolbar")
                .checked(settings.toolbar)
                .on_change(cx.listener(|this, _: &bool, window, cx| this.toggle_toolbar(&ToggleToolbar, window, cx))),
        );

        let typing = group("Typing")
            .child(
                Switch::new("set-tidy")
                    .label("Tidy each line")
                    .checked(settings.tidy_lines)
                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                        let new = Settings {
                            tidy_lines: *on,
                            ..this.settings
                        };
                        this.change_settings(new, cx);
                    })),
            )
            .child(note(
                "Lays a line out as Format This File does, once the cursor has left it.",
            ));

        let renaming = group("Renaming a file")
            .child(
                Switch::new("set-include-lines")
                    .label("Change the lines that include it without asking")
                    .checked(settings.include_lines)
                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                        let new = Settings {
                            include_lines: *on,
                            ..this.settings
                        };
                        this.change_settings(new, cx);
                    })),
            )
            .child(note(
                "They are looked for in the folder that Files shows, and saved with the change.",
            ));

        let numbers = NUMBERS.iter().zip(&self.form.numbers).map(|(number, input)| {
            h_flex()
                .gap_2()
                .child(
                    div()
                        .w(px(72.))
                        .flex_none()
                        .child(Input::new(input).id(number.id).small()),
                )
                .child(Label::new(number.after))
        });
        let history = group("History of each file")
            .children(numbers)
            .children(self.form.wrong.clone().map(|wrong| {
                div()
                    .id("settings-wrong")
                    .test_support()
                    .aria_label(wrong.clone())
                    .child(Label::new(wrong).text_color(cx.theme().danger))
            }))
            .child(note(
                "Only days with a save count. 0 in the first two turns the history off. A smaller number removes older versions at a file's next save.",
            ));

        let file = self.setup.data.join(SETTINGS_FILE);
        div()
            .id("settings")
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .child(
                v_flex()
                    .gap_5()
                    .child(colors)
                    .child(text_size)
                    .child(toolbar)
                    .child(typing)
                    .child(renaming)
                    .child(history)
                    .child(
                        h_flex().child(
                            Button::new("set-defaults")
                                .small()
                                .label("Back to the First Settings")
                                .on_click(cx.listener(|this, _, window, cx| this.reset_settings(window, cx))),
                        ),
                    )
                    .child(
                        Label::new(format!("A change holds at once. It is kept in {}", file.display()))
                            .text_sm()
                            .text_color(muted),
                    ),
            )
            .into_any_element()
    }
}
