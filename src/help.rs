//! The Help tab: the page of a word, the contents, the index and the search, going back, and the examples that run or go
//! into the program (the OpenSpec change `help-and-learning`). What the pages say and where links lead is in `book.rs`.

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState, RopeExt as _};
use gpui_kit::component::label::Label;
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use serde_json::Value;

use super::tabs::Jump;
use super::{Goal, Ide, RightTab, Status};
use crate::book::{self, Book, CONTENTS, Example, INDEX, Page, Searched, Target, Use};
use crate::compiler;
use crate::edits::Applied;
use crate::menus::{SearchHelp, ShowContents, ShowCookbook, ShowHelp, ShowIndex, ShowTopics, ShowTutorial};

/// The most pages kept to go back to.
const MOST_KEPT: usize = 50;

/// What the search looks through: every word with its page, and the text of every page.
type Texts = Arc<(Vec<(String, String)>, Vec<Searched>)>;

/// Where a page is shown from, once it is laid out.
enum Start {
    /// The heading at these bytes of its text.
    Heading(Range<usize>),
    /// The place it was scrolled to when the user left it.
    Offset(Point<Pixels>),
}

/// The page shown.
struct Shown {
    page: Page,
    view: Entity<TextViewState>,
    _parsed: Subscription,
}

/// The Help tab.
pub struct Help {
    book: Book,
    shown: Option<Shown>,
    /// The pages left, the last one at the end, each with where it was scrolled to.
    back: Vec<(Page, Point<Pixels>)>,
    /// The pages gone back from.
    forward: Vec<(Page, Point<Pixels>)>,
    start: Option<Start>,
    scroll: ScrollHandle,
    search: Entity<InputState>,
    texts: Option<Texts>,
    /// The reading of the texts, or the search under way.
    working: Option<Task<()>>,
    /// Whether Enter was pressed before the search was done: its first page is then opened.
    open_first: bool,
    _typed: Subscription,
}

impl Help {
    /// The tab, with no page yet.
    pub fn new(book: Book, window: &mut Window, cx: &mut Context<Ide>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search the help"));
        let typed = cx.subscribe_in(&search, window, |ide, _, event: &InputEvent, window, cx| match event {
            InputEvent::Change => ide.search_help_for_typed(window, cx),
            InputEvent::PressEnter { .. } if ide.help.working.is_some() => ide.help.open_first = true,
            InputEvent::PressEnter { .. } => ide.open_first_found(window, cx),
            _ => {}
        });
        Self {
            book,
            shown: None,
            back: Vec::new(),
            forward: Vec::new(),
            start: None,
            scroll: ScrollHandle::new(),
            search,
            texts: None,
            working: None,
            open_first: false,
            _typed: typed,
        }
    }

    /// The name of what the tab shows, for a screen reader.
    pub fn title(&self) -> SharedString {
        self.shown
            .as_ref()
            .map_or("Help".into(), |shown| shown.page.title.clone().into())
    }

    /// Whether the page shown lists what a search found.
    fn shows_search(&self) -> bool {
        self.shown
            .as_ref()
            .is_some_and(|shown| is_message(&shown.page, "Search"))
    }
}

/// A page with a message instead of one of the book's.
fn message(title: impl Into<String>, text: String) -> Page {
    Page {
        address: String::new(),
        title: title.into(),
        text,
        examples: Vec::new(),
    }
}

/// Whether a page is the message with this title, and none of the book's.
fn is_message(page: &Page, title: &str) -> bool {
    page.address.is_empty() && page.title == title
}

impl Ide {
    /// Opens the Help tab on a message. One with the title of the message shown takes its place.
    pub(super) fn show_message(&mut self, title: &str, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.show_page(message(title, text), None, window, cx);
    }

    /// Gives the message with this title another text, where it is: on the page shown, or among those to go back to. It
    /// takes no other page away.
    pub(super) fn update_message(&mut self, title: &str, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let page = message(title, text);
        if self
            .help
            .shown
            .as_ref()
            .is_some_and(|shown| is_message(&shown.page, title))
        {
            let offset = self.help.scroll.offset();
            self.lay_out(page, Some(Start::Offset(offset)), window, cx);
            return;
        }
        let left = self.help.back.iter_mut().chain(&mut self.help.forward);
        for (old, _) in left.filter(|(old, _)| is_message(old, title)) {
            *old = page.clone();
        }
    }

    /// F1: the reference page of the word under the cursor, beside the code.
    pub(super) fn show_help(&mut self, _: &ShowHelp, window: &mut Window, cx: &mut Context<Self>) {
        self.open_right(RightTab::Help, cx);
        if !self.tab().is_basic() {
            // No word of plain text has a page.
            self.go_to_page(CONTENTS, None, window, cx);
            return;
        }
        let Some(document) = self.tab().document.clone() else {
            // The server names the page of a word; without it, say why there is no page rather than nothing.
            let why = match &self.setup.compiler {
                None => format!(
                    "qb64rust was not found: put it on PATH, or name it in the variable `{}`.",
                    compiler::COMPILER_VARIABLE
                ),
                Some(_) => "The language server did not start; the status line says why.".to_string(),
            };
            let text = format!(
                "Help finds a word's page through QB64Rust's language server. {why}\n\nThe [contents]({CONTENTS}) and \
                 the [index]({INDEX}) of the help need no server."
            );
            self.show_page(message("Help", text), None, window, cx);
            return;
        };
        let (text, offset) = {
            let state = self.tab().editor.read(cx);
            (state.text().clone(), state.cursor())
        };
        let word = text.word_at(offset);
        let answer = document.ask("qb64rust/helpPage", &text, offset);
        let book = self.help.book.clone();
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let url = match answer.recv().await {
                Ok(Ok(value)) => value.get("url").and_then(Value::as_str).map(str::to_string),
                _ => None,
            };
            let page = match url {
                None if word.trim().is_empty() => {
                    let _ = this.update_in(cx, |this, window, cx| this.go_to_page(CONTENTS, None, window, cx));
                    return;
                }
                Some(url) => book
                    .page_of_word(&url)
                    .unwrap_or_else(|| message(word.to_uppercase(), format!("See {url}"))),
                None => message(
                    word.to_uppercase(),
                    format!("No page of the reference is about `{word}`.\n\n[Contents]({CONTENTS})"),
                ),
            };
            let _ = this.update_in(cx, |this, window, cx| this.show_page(page, None, window, cx));
        }));
    }

    /// Help, Contents.
    pub(super) fn show_contents(&mut self, _: &ShowContents, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_page(CONTENTS, None, window, cx);
    }

    /// Help, Every Word.
    pub(super) fn show_index(&mut self, _: &ShowIndex, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_page(INDEX, None, window, cx);
    }

    /// Help, Tutorial: its chapters in the contents.
    pub(super) fn show_tutorial(&mut self, _: &ShowTutorial, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_page(CONTENTS, Some("the-tutorial"), window, cx);
    }

    /// Help, Cookbook: its recipes in the contents.
    pub(super) fn show_cookbook(&mut self, _: &ShowCookbook, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_page(CONTENTS, Some("the-cookbook"), window, cx);
    }

    /// Help, Topic Guides: the guides in the contents.
    pub(super) fn show_topics(&mut self, _: &ShowTopics, window: &mut Window, cx: &mut Context<Self>) {
        self.go_to_page(CONTENTS, Some("topic-guides"), window, cx);
    }

    /// The Help tab was chosen by hand: with no page yet it shows the contents.
    pub(super) fn help_tab_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.help.shown.is_none() {
            self.go_to_page(CONTENTS, None, window, cx);
        }
    }

    /// Shows the page at an address of the book.
    fn go_to_page(&mut self, address: &str, heading: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        match self.help.book.page(address) {
            Some(page) => self.show_page(page, heading, window, cx),
            None => self.say(Status::Problem(format!("The page {address} was not found")), cx),
        }
    }

    /// Opens the Help tab on a page, from its heading `heading` on. The page left can be gone back to.
    fn show_page(&mut self, page: Page, heading: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_right(RightTab::Help, cx);
        let start = heading
            .and_then(|name| book::heading_at(&page.text, name))
            .map(Start::Heading);
        if let Some(shown) = &self.help.shown {
            let same = shown.page == page;
            // What a search found while its words are typed is one page, and so is a check before and after its end.
            let one = page.address.is_empty() && is_message(&shown.page, &page.title);
            if !same && !one {
                let left = (shown.page.clone(), self.help.scroll.offset());
                self.help.back.push(left);
                if self.help.back.len() > MOST_KEPT {
                    self.help.back.remove(0);
                }
                self.help.forward.clear();
            }
        }
        self.lay_out(page, start, window, cx);
    }

    /// Gives the page to the view. Where it starts is set once the view has read it.
    fn lay_out(&mut self, page: Page, start: Option<Start>, window: &mut Window, cx: &mut Context<Self>) {
        self.help.scroll.set_offset(Point::default());
        self.help.start = start;
        let view = cx.new(|cx| TextViewState::markdown(&page.text, cx).selectable(true));
        let parsed = cx.observe(&view, |this, _, cx| this.start_page(cx));
        self.help.shown = Some(Shown {
            page,
            view,
            _parsed: parsed,
        });
        cx.defer_in(window, |this, _, cx| this.start_page(cx));
        cx.notify();
    }

    /// Scrolls the page to where it starts, if it was read by now.
    fn start_page(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.help.shown.as_ref().map(|shown| shown.view.clone()) else {
            return;
        };
        if view.read(cx).is_parsing() {
            return;
        }
        match self.help.start.take() {
            Some(Start::Offset(offset)) => self.help.scroll.set_offset(offset),
            Some(Start::Heading(range)) => {
                let shown = view.read(cx).rendered_text().range_for_source(range);
                if let Some(range) = shown {
                    let _ = view.update(cx, |view, cx| view.reveal_range(range.start..range.start, cx));
                }
            }
            None => return,
        }
        cx.notify();
    }

    /// ◂ and ▸, and Go Back and Go Forward while the panel has the keys: the page before, or the one gone back from,
    /// where it was scrolled to.
    pub(super) fn turn_help(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let help = &mut self.help;
        let from = if forward { &mut help.forward } else { &mut help.back };
        let Some((page, offset)) = from.pop() else { return };
        if let Some(shown) = &help.shown {
            let left = (shown.page.clone(), help.scroll.offset());
            let to = if forward { &mut help.back } else { &mut help.forward };
            to.push(left);
        }
        self.lay_out(page, Some(Start::Offset(offset)), window, cx);
    }

    /// Follows a link of the page shown.
    pub(crate) fn follow_link(&mut self, link: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = &self.help.shown else { return };
        match self.help.book.target(&shown.page.address, link) {
            Target::Page(address, heading) if address == shown.page.address => {
                let heading = heading.and_then(|name| book::heading_at(&shown.page.text, &name));
                self.help.start = heading.map(Start::Heading);
                self.start_page(cx);
            }
            Target::Page(address, heading) => self.go_to_page(&address, heading.as_deref(), window, cx),
            Target::Web(url) => cx.open_url(&url),
            Target::Example(what, number) => {
                let Some(example) = shown.page.examples.get(number).cloned() else {
                    return;
                };
                let page = shown.page.address.rsplit('/').next().unwrap_or("");
                let name = format!("{}-{}", page.trim_end_matches(".md"), number + 1);
                match what {
                    Use::Run => self.run_example(&example, &name, window, cx),
                    Use::Open => self.open_example(&example, window, cx),
                    Use::Put => self.put_example(&example, window, cx),
                }
            }
        }
    }

    // The examples.

    /// Builds an example in a folder of its own under the temporary one, and starts it. No tab opens, and no file of the
    /// user changes.
    fn run_example(&mut self, example: &Example, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.building {
            return;
        }
        let folder = self.setup.untitled_folder.join("examples").join(name);
        let source = folder.join(format!("{name}.bas"));
        let project = folder.join("qb64rust.toml");
        let written = std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&source, &example.code))
            .and_then(|()| {
                if example.next {
                    std::fs::write(&project, "[project]\nedition = \"next\"\n")
                } else {
                    Ok(())
                }
            });
        match written {
            Ok(()) => self.build_source(Goal::Run, source, window, cx),
            Err(error) => self.say(
                Status::Problem(format!("The example could not be written: {error}")),
                cx,
            ),
        }
    }

    /// Shows an example as a new program.
    fn open_example(&mut self, example: &Example, window: &mut Window, cx: &mut Context<Self>) {
        let from = self.here(cx);
        let tab = self.new_tab(&example.code, false, window, cx);
        let ix = self.add_tab(tab);
        self.arrive(ix, Jump::leaving(from), window, cx);
        self.say_example("The example is a new program", example, cx);
    }

    /// Puts an example into the program in front, as one step of Undo: in the line of the cursor when that is empty, else
    /// under it.
    fn put_example(&mut self, example: &Example, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.tab().id;
        self.text_changed(id, window, cx);
        let text = self.tab().seen.to_string();
        let cursor = self.tab().editor.read(cx).cursor().min(text.len());
        let start = text[..cursor].rfind('\n').map_or(0, |at| at + 1);
        let end = text[cursor..].find('\n').map_or(text.len(), |at| cursor + at);
        let code = example.code.trim_end_matches('\n');
        let empty = text[start..end].trim().is_empty();
        let (new, cursor) = if empty {
            (format!("{}{code}{}", &text[..start], &text[end..]), start)
        } else {
            (format!("{}\n{code}{}", &text[..end], &text[end..]), end + 1)
        };
        self.put_text(id, &Applied { text: new, cursor }, window, cx);
        let editor = self.tab().editor.focus_handle(cx);
        self.give_keys(editor, window, cx);
        let done = format!("The example was put into {}; Undo takes it out", self.tab().name());
        self.say_example(&done, example, cx);
    }

    /// Says what was done with an example, and what it needs.
    fn say_example(&mut self, done: &str, example: &Example, cx: &mut Context<Self>) {
        let needs = if example.next {
            ". It is written for the edition next: a qb64rust.toml beside the program has to say edition = \"next\""
        } else {
            ""
        };
        self.say(Status::Note(format!("{done}{needs}")), cx);
    }

    // The search.

    /// Help, Search: the keys go to the search box.
    pub(super) fn search_help(&mut self, _: &SearchHelp, window: &mut Window, cx: &mut Context<Self>) {
        self.open_right(RightTab::Help, cx);
        self.help_tab_chosen(window, cx);
        self.help.search.update(cx, |state, cx| state.set_value("", window, cx));
        self.give_keys(self.help.search.focus_handle(cx), window, cx);
        self.read_texts(window, cx);
    }

    /// Reads what the search looks through, once.
    fn read_texts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.help.texts.is_some() || self.help.working.is_some() {
            return;
        }
        let book = self.help.book.clone();
        let read = cx.background_spawn(async move { Arc::new((book.words(), book.searched())) });
        self.help.working = Some(cx.spawn_in(window, async move |this, cx| {
            let texts = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.help.texts = Some(texts);
                this.help.working = None;
                this.search_help_for_typed(window, cx);
            });
        }));
    }

    /// Shows what the help has of the typed words.
    fn search_help_for_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.help.search.read(cx).value().trim().to_string();
        let Some(texts) = self.help.texts.clone() else {
            self.read_texts(window, cx);
            return;
        };
        if typed.is_empty() {
            self.help.working = None;
            self.help.open_first = false;
            return;
        }
        let search = cx.background_spawn(async move { book::found(&typed, &texts.0, &texts.1) });
        self.help.working = Some(cx.spawn_in(window, async move |this, cx| {
            let page = search.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.help.working = None;
                this.show_page(page, None, window, cx);
                if std::mem::take(&mut this.help.open_first) {
                    this.open_first_found(window, cx);
                }
            });
        }));
    }

    /// Enter in the search box: opens the first page of the list.
    fn open_first_found(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.help.shows_search() {
            return;
        }
        let page = self.help.shown.as_ref().map(|shown| &shown.page);
        if let Some(address) = page.and_then(book::first_link).map(str::to_string) {
            self.go_to_page(&address, None, window, cx);
        }
    }

    // The drawing.

    /// The Help tab: its buttons, the search box and the page.
    pub(super) fn render_help(&self, cx: &mut Context<Self>) -> AnyElement {
        let help = &self.help;
        let bar = h_flex()
            .px_2()
            .py_1()
            .gap_1()
            .child(
                Button::new("help-back")
                    .ghost()
                    .small()
                    .label("◂")
                    .tooltip("The page before (Alt+Left)")
                    .disabled(help.back.is_empty())
                    .on_click(cx.listener(|this, _, window, cx| this.turn_help(false, window, cx))),
            )
            .child(
                Button::new("help-forward")
                    .ghost()
                    .small()
                    .label("▸")
                    .tooltip("The next page (Alt+Right)")
                    .disabled(help.forward.is_empty())
                    .on_click(cx.listener(|this, _, window, cx| this.turn_help(true, window, cx))),
            )
            .child(
                Button::new("help-contents")
                    .ghost()
                    .small()
                    .label("Contents")
                    .on_click(cx.listener(|this, _, window, cx| this.show_contents(&ShowContents, window, cx))),
            )
            .child(
                Button::new("help-index")
                    .ghost()
                    .small()
                    .label("Index")
                    .on_click(cx.listener(|this, _, window, cx| this.show_index(&ShowIndex, window, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&help.search).id("help-search").small().cleanable(true)),
            );
        let body = match &help.shown {
            None => Label::new("F1 shows the page of the word under the cursor.")
                .p_3()
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
            Some(shown) => {
                let ide = cx.weak_entity();
                let (book, address) = (help.book.clone(), shown.page.address.clone());
                let scroll = help.scroll.clone();
                let view = TextView::new(&shown.view)
                    .on_link_click(move |link, _, window, cx| {
                        let _ = ide.update(cx, |ide, cx| ide.follow_link(link, window, cx));
                    })
                    .image_source(move |link| {
                        // A picture that is not there is not asked for on the web.
                        let file = book.picture(&address, link);
                        file.unwrap_or_else(|| link.to_string().into()).into()
                    })
                    .on_reveal(move |line, window, _| {
                        let down = line.top() - scroll.bounds().top();
                        scroll.set_offset(scroll.offset() - point(px(0.), down));
                        window.refresh();
                    });
                div()
                    .id("help-page")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&help.scroll)
                    .px_3()
                    .pb_3()
                    .text_size(crate::look::prose_size(cx))
                    .child(view)
                    .into_any_element()
            }
        };
        v_flex()
            .size_full()
            .child(bar)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
