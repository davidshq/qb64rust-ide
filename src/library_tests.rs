//! Tests of what the window takes from gpui-kit on trust: that its menu bar and its tab bar work in a headless test,
//! as the window's own tests need them to. They guard an update of the library.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::Root;
use gpui_kit::component::GlobalState;
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::test::TestWindowExt;
// Named, not `gpui_kit::*`: that would bring in gpui's own `test` macro in place of Rust's.
use gpui_kit::{
    AppContext, Context, Entity, FocusHandle, InteractiveElement, IntoElement, KeyBinding, Menu, MenuItem,
    ParentElement, Render, Styled, TestAppContext, Window, WindowHandle, actions, div, px, size,
};

actions!(library_test, [Probe]);

/// A view with the menu bar, a tab bar of two tabs, and a place to focus.
struct Probed {
    menu_bar: Entity<AppMenuBar>,
    focus: FocusHandle,
    probed: Rc<Cell<usize>>,
    tab: Rc<Cell<usize>>,
}

impl Render for Probed {
    /// The menu bar above a tab bar.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let probed = self.probed.clone();
        let tab = self.tab.clone();
        div()
            .id("probed")
            .track_focus(&self.focus)
            .size_full()
            .on_action(move |_: &Probe, _, _| probed.set(probed.get() + 1))
            .child(div().h(px(32.)).child(self.menu_bar.clone()))
            .child(
                TabBar::new("tabs")
                    .selected_index(self.tab.get())
                    .on_click(cx.listener(move |_, ix: &usize, _, cx| {
                        tab.set(*ix);
                        cx.notify();
                    }))
                    .child(Tab::new().label("Problems"))
                    .child(Tab::new().label("Output")),
            )
    }
}

/// Opens the probe window with one menu, "File", holding "Probe" on F9.
fn open(cx: &mut TestAppContext) -> (WindowHandle<Root>, Rc<Cell<usize>>, Rc<Cell<usize>>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.bind_keys([KeyBinding::new("f9", Probe, None)]);
        let menus = vec![Menu {
            name: "File".into(),
            items: vec![MenuItem::action("Probe", Probe)],
            disabled: false,
        }];
        GlobalState::global_mut(cx).set_app_menus(menus.into_iter().map(Menu::owned).collect());
    });
    let probed = Rc::new(Cell::new(0));
    let tab = Rc::new(Cell::new(0));
    let (p, t) = (probed.clone(), tab.clone());
    let window = cx.open_window(size(px(640.), px(480.)), |window, cx| {
        let view = cx.new(|cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            Probed {
                menu_bar: AppMenuBar::new(cx),
                focus,
                probed: p,
                tab: t,
            }
        });
        Root::new(view, window, cx)
    });
    (window, probed, tab)
}

#[gpui_kit::test]
fn the_menu_bar_runs_an_action_headless(cx: &mut TestAppContext) {
    let (window, probed, _) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.within("app-menu-bar").within(0usize).click("menu", cx);
        assert_eq!(window.within("popup-menu").find(0usize).label(), Some("Probe"));
        window.within("popup-menu").click(0usize, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(probed.get(), 1);
}

#[gpui_kit::test]
fn the_tab_bar_chooses_a_tab_headless(cx: &mut TestAppContext) {
    let (window, _, tab) = open(cx);
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        // The bar's own elements are named `tabs` and `tabs-inner` whatever its id; the tabs are numbered inside
        // `tabs-inner`.
        window.within("tabs-inner").click(1usize, cx);
    })
    .unwrap();
    assert_eq!(tab.get(), 1);
}
