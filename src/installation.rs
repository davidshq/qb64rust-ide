//! The pages of the Help menu about the IDE itself: About, Check the Installation and Check for a New Version. What the
//! last two find out is in `health.rs` and `new_version.rs`.

use gpui_kit::{AppContext as _, Context, Window};

use super::Ide;
use crate::compiler;
use crate::health::{self, Installation};
use crate::menus::{About, CheckInstallation, CheckNewVersion};
use crate::new_version::{self, Version};

/// The titles of the three pages.
const ABOUT: &str = "About";
const CHECK: &str = "Check the Installation";
const NEW_VERSION: &str = "New Version";

impl Ide {
    /// Help, About: the IDE's version and the compiler it uses, beside the code.
    pub(super) fn about(&mut self, _: &About, window: &mut Window, cx: &mut Context<Self>) {
        let compiler = match &self.setup.compiler {
            Some(path) => format!("The compiler is `{}`.", path.display()),
            None => format!(
                "No compiler was found: put `qb64rust` on PATH, or name it in the variable `{}`.",
                compiler::COMPILER_VARIABLE
            ),
        };
        let text = format!("# QB64Rust IDE\n\nVersion {}.\n\n{compiler}", Version::own());
        self.show_message(ABOUT, text.clone(), window, cx);
        let Some(compiler) = self.setup.compiler.clone() else {
            return;
        };
        let probes = self.setup.probes.clone();
        let version = cx.background_spawn(async move { probes.version(&compiler) });
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let version = match version.await {
                Ok(version) => format!("It is QB64Rust {version}."),
                Err(why) => format!("Its version is not known. {why}"),
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.update_message(ABOUT, format!("{text} {version}"), window, cx);
            });
        }));
    }

    /// Help, Check the Installation. The small build takes longest, so its result comes last.
    pub(super) fn check_installation(&mut self, _: &CheckInstallation, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(page) = &self.checking {
            // The one under way fills the page in.
            self.show_message(CHECK, page.clone(), window, cx);
            return;
        }
        let page = "Checking…".to_string();
        self.checking = Some(page.clone());
        self.show_message(CHECK, page, window, cx);
        let installation = Installation::of(&self.setup);
        let probes = self.setup.probes.clone();
        let first = {
            let (installation, probes) = (installation.clone(), probes.clone());
            cx.background_spawn(async move { installation.first_parts(&*probes) })
        };
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let mut parts = first.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let page = health::page(&parts);
                this.checking = Some(page.clone());
                this.update_message(CHECK, page, window, cx);
            });
            let last = cx.background_spawn(async move {
                installation.last_part(&mut parts, &*probes).await;
                parts
            });
            let parts = last.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.checking = None;
                this.update_message(CHECK, health::page(&parts), window, cx);
            });
        }));
    }

    /// Help, Check for a New Version: asks GitHub, now and at no other time.
    pub(super) fn check_new_version(&mut self, _: &CheckNewVersion, window: &mut Window, cx: &mut Context<Self>) {
        self.show_message(NEW_VERSION, "Asking GitHub…".into(), window, cx);
        let ask = self.setup.latest.clone();
        let latest = cx.background_spawn(async move { ask() });
        self._tasks.push(cx.spawn_in(window, async move |this, cx| {
            let text = new_version::page(Version::own(), &latest.await);
            let _ = this.update_in(cx, |this, window, cx| {
                this.update_message(NEW_VERSION, text, window, cx);
            });
        }));
    }
}
