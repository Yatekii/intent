//! `intent`: ask a human for the intent behind a PR before Claude opens it.
//!
//! ```text
//! printf '%s' "$CLAUDE_SUMMARY" | intent --title "suggested title" [-- <extra gh pr create args>]
//! ```
//!
//! Approve runs `gh pr create --title <human title> --body <human intent + Claude summary> <extra>`
//! and exits with gh's status. Cancel or closing the window exits 1 without creating anything.

use std::io::Read as _;
use std::process::{Command, exit};

use gpui::{
    App, Bounds, Context, Entity, IntoElement, ParentElement, Render, Styled, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Root, Theme, ThemeRegistry,
    button::{Button, ButtonVariants as _},
    input::{Input, InputState, Textarea, TextareaState},
    text::TextView,
};

fn pr_body(intent: &str, summary: &str) -> String {
    format!(
        "## Human intent\n\n{}\n\n## Claude's summary\n\n{}\n",
        intent.trim(),
        summary.trim()
    )
}

struct Prompt {
    summary: String,
    gh_args: Vec<String>,
    title: Entity<InputState>,
    intent: Entity<TextareaState>,
    creating: bool,
}

impl Prompt {
    fn approve(&mut self, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value().trim().to_string();
        let intent = self.intent.read(cx).value().to_string();
        if self.creating || title.is_empty() || intent.trim().is_empty() {
            return;
        }
        self.creating = true;
        cx.notify();
        let mut gh = Command::new("gh");
        gh.args(["pr", "create", "--title", &title, "--body", &pr_body(&intent, &self.summary)])
            .args(&self.gh_args);
        // Off the UI thread, so the window keeps painting while gh talks to GitHub.
        std::thread::spawn(move || match gh.status() {
            Ok(s) => exit(s.code().unwrap_or(1)),
            Err(e) => {
                eprintln!("intent: failed to run gh: {e}");
                exit(1)
            }
        });
    }
}

impl Render for Prompt {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ready = !self.title.read(cx).value().trim().is_empty()
            && !self.intent.read(cx).value().trim().is_empty();
        let label = |text: &'static str| div().text_sm().text_color(cx.theme().muted_foreground).child(text);

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(cx.theme().background)
            .child(label("PR title"))
            .child(Input::new(&self.title))
            .child(label("Your intent: why does this change exist?"))
            .child(Textarea::new(&self.intent).h(px(140.)))
            .child(label("Claude's summary"))
            .child(
                div()
                    .id("summary")
                    .flex_1()
                    .overflow_y_scroll()
                    .p_2()
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded_md()
                    .child(TextView::markdown("summary-md", self.summary.clone())),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(Button::new("cancel").label("Cancel").disabled(self.creating).on_click(|_, _, _| exit(1)))
                    .child(
                        Button::new("approve")
                            .label(if self.creating { "Creating PR…" } else { "Approve & create PR" })
                            .primary()
                            .loading(self.creating)
                            .disabled(!ready || self.creating)
                            .on_click(cx.listener(|this, _, _, cx| this.approve(cx))),
                    ),
            )
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut suggested_title = String::new();
    let mut gh_args = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--title" => suggested_title = args.next().unwrap_or_default(),
            "--" => gh_args.extend(args.by_ref()),
            other => {
                eprintln!("intent: unknown argument {other:?}\nusage: intent [--title T] [-- gh args...] < summary.md");
                exit(2)
            }
        }
    }
    let mut summary = String::new();
    std::io::stdin().read_to_string(&mut summary).expect("read summary from stdin");

    gpui_platform::application().run(move |cx: &mut App| {
        gpui_component::init(cx);
        let registry = ThemeRegistry::global_mut(cx);
        registry.load_themes_from_str(include_str!("horizon.json")).expect("valid Horizon theme");
        let horizon = registry.themes()["Horizon"].clone();
        Theme::update(cx, |theme| theme.apply_config(&horizon));
        cx.on_window_closed(|_, _| exit(1)).detach();

        let bounds = Bounds::centered(None, size(px(760.), px(720.)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Maximized(bounds)), ..Default::default() },
            move |window, cx| {
                let title = cx.new(|cx| InputState::new(window, cx).default_value(suggested_title));
                let intent = cx.new(|cx| {
                    TextareaState::new(window, cx).placeholder("What were you trying to achieve, and why?")
                });
                intent.update(cx, |s, cx| s.focus(window, cx));
                let prompt = cx.new(|cx| {
                    // Re-render so Approve enables/disables as the human types.
                    cx.observe(&title, |_, _, cx| cx.notify()).detach();
                    cx.observe(&intent, |_, _, cx| cx.notify()).detach();
                    Prompt { summary, gh_args, title, intent, creating: false }
                });
                cx.new(|cx| Root::new(prompt, window, cx))
            },
        )
        .unwrap();
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn body_has_intent_before_summary() {
        let body = super::pr_body("  fix the thing \n", "did stuff");
        assert_eq!(body, "## Human intent\n\nfix the thing\n\n## Claude's summary\n\ndid stuff\n");
    }
}
