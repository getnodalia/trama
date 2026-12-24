//! The AI assistant in the window: the suite's shared chat (`nodalia-assistant`, from
//! nodalia-design `packages/assistant`) working through the layer tools of Trama's MCP server
//! (`trama-mcp`), on the document that is on screen.
//!
//! The component draws the title bar's button, the panel and the Preferences page, keeps the
//! person's provider, model and key, and runs the loop with the model. The same tools answer the
//! person's own agents over `trama --mcp` when they allowed it in Preferences.
//!
//! What the model may do is narrower than what the MCP server offers: it edits the open design and
//! looks at it, and never reads or writes files, reaches the network, runs plugins or changes the
//! person's preferences. Every call that changes the document is one undo step.
//!
//! Desktop only: a browser build has no keychain and no sockets.

use std::sync::Arc;

use egui::Context;
use nodalia_assistant::{Assistant, Host, Image, Lang, ToolOutput, ToolSpec};
use serde_json::{Value, json};
use trama_engine::file_access::{self, Roots};
use trama_mcp::Backend;

use crate::FigApp;
use crate::theme::Tokens;

/// The Preferences page that holds the assistant's choices.
pub const PAGE: &str = "assistant";

/// The MCP server's tools that only read or edit the open design.
const SHARED_TOOLS: &[&str] = &["list_commands", "run_command", "batch", "create_node", "set_properties", "inspect_document", "get_node", "select"];

/// Command families that leave the document: files, plugins, the network, the person's own
/// preferences, and the history (the window's Undo is the person's).
const REFUSED: &[&str] = &[
    "file.",
    "plugin.",
    "plugins.",
    "widget.",
    "live.",
    "collab.",
    "branch.",
    "version.",
    "library.",
    "libraries.",
    "export.",
    "pref.",
    "help.",
    "app.",
];
const REFUSED_COMMANDS: &[&str] = &[
    "edit.undo",
    "edit.redo",
    "edit.cut",
    "edit.copy",
    "edit.copyProperties",
    "edit.paste",
    "edit.pasteOver",
    "edit.pasteReplace",
    "edit.pasteProperties",
];
/// The one command of a refused family the assistant needs: a new design to draw in.
const ALLOWED_COMMANDS: &[&str] = &["file.new"];

/// How deep `command.batch` steps are checked; deeper ones are refused.
const MAX_BATCH_DEPTH: usize = 4;

/// The longest side of the picture the model is shown, in pixels.
const VIEW_SIDE: f64 = 1280.0;

const GUIDE: &str = "You design in Trama, a vector interface and prototyping design app. Work in frames with auto layout, \
reuse components and styles, give layers meaningful names, and keep a consistent spacing and type scale. \
If no design is open, start one with run_command {\"command\":\"file.new\"}. Build with create_node and set_properties, \
use batch for related changes so they are one undo step, find commands with list_commands (components, variables, \
styles, prototyping, alignment), and check your work with view_design before you say it is done. \
You cannot open, save or export files; the person does that.";

/// The window's assistant. It is made on the first frame after [`FigApp::enable_assistant`]:
/// making one reads the person's saved choices and asks the keychain, which tests, snapshots and
/// other hosts must not do.
#[derive(Default)]
pub struct Runtime {
    wanted: bool,
    assistant: Option<Assistant>,
}

/// The assistant's hands: the app as the control channel drives it.
pub struct Hands<'a> {
    app: &'a mut FigApp,
    ctx: Context,
    lang: Lang,
}

impl Backend for Hands<'_> {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        // Sealed roots: no command reaches a file or the network, whatever it is called.
        let sealed = Arc::new(Roots::new(&[], &[])?);
        let (app, ctx) = (&mut *self.app, &self.ctx);
        file_access::confined(Some(&sealed), || crate::control::handle(app, ctx, method, &params))
    }

    fn has_ui(&self) -> bool {
        true
    }

    fn describe(&self) -> String {
        "the Trama window".into()
    }
}

/// Why `command` (and, for a batch, every step of it) may not run, if it may not.
fn refusal(command: &str, params: &Value, depth: usize) -> Option<String> {
    if command == "command.batch" {
        if depth >= MAX_BATCH_DEPTH {
            return Some("batches may not nest this deeply".into());
        }
        let steps = params.get("commands").and_then(Value::as_array)?;
        return steps.iter().find_map(|s| {
            let command = s.get("command").and_then(Value::as_str)?;
            refusal(command, s.get("params").unwrap_or(&Value::Null), depth + 1)
        });
    }
    let refused = !ALLOWED_COMMANDS.contains(&command) && (REFUSED_COMMANDS.contains(&command) || REFUSED.iter().any(|p| command.starts_with(p)));
    refused.then(|| format!("`{command}` is not available to the assistant: it works on the open design only"))
}

/// Why this tool call may not run, if it may not.
fn refused_call(tool: &str, input: &Value) -> Option<String> {
    match tool {
        "run_command" => {
            let command = input.get("command").and_then(Value::as_str)?;
            refusal(command, input.get("params").unwrap_or(&Value::Null), 0)
        }
        "batch" => refusal("command.batch", input, 0),
        _ => None,
    }
}

/// The MCP server's definitions of the shared tools, in the assistant's shape.
fn shared_specs() -> Vec<ToolSpec> {
    trama_mcp::tool_definitions()
        .into_iter()
        .filter_map(|t| {
            let name = t.get("name").and_then(Value::as_str)?;
            if !SHARED_TOOLS.contains(&name) {
                return None;
            }
            let mut schema = t.get("inputSchema")?.clone();
            // One document at a time: the one in front.
            if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
                properties.remove("document");
            }
            let description = t.get("description").and_then(Value::as_str)?.replace(", file.export", "");
            let read_only = t.pointer("/annotations/readOnlyHint").and_then(Value::as_bool).unwrap_or(false);
            Some(ToolSpec { name: name.into(), description, schema, read_only, visual: false })
        })
        .collect()
}

fn view_spec() -> ToolSpec {
    ToolSpec {
        name: "view_design".into(),
        description: "Look at the design: a picture of the given layers, or of the whole current page. Look after \
                      every few changes and fix what reads badly."
            .into(),
        schema: json!({"type": "object", "properties": {
            "ids": {"type": "array", "items": {"type": "integer"}, "description": "Layers to show (default: the page)"}
        }}),
        read_only: true,
        visual: true,
    }
}

impl Hands<'_> {
    /// The scale that fits the layers' union in [`VIEW_SIDE`].
    fn fit_scale(&mut self, ids: &[u64]) -> f64 {
        let ids = if ids.is_empty() { trama_mcp::page_children(self).unwrap_or_default() } else { ids.to_vec() };
        let mut bounds: Option<(f64, f64, f64, f64)> = None;
        for id in ids.iter().take(500) {
            let Ok(node) = Backend::call(self, "node.get", json!({"id": id, "depth": 0})) else { continue };
            let side = |k: &str| node.pointer(&format!("/absoluteBounds/{k}")).and_then(Value::as_f64);
            let (Some(x), Some(y), Some(w), Some(h)) = (side("x"), side("y"), side("width"), side("height")) else { continue };
            let b = bounds.unwrap_or((x, y, x + w, y + h));
            bounds = Some((b.0.min(x), b.1.min(y), b.2.max(x + w), b.3.max(y + h)));
        }
        let longest = bounds.map_or(0.0, |(x0, y0, x1, y1)| (x1 - x0).max(y1 - y0));
        if longest.is_finite() && longest > 1.0 { (VIEW_SIDE / longest).clamp(0.01, 2.0) } else { 1.0 }
    }

    fn picture(&mut self, input: &Value) -> Result<ToolOutput, String> {
        let ids: Vec<u64> = input
            .get("ids")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| trama_engine::params::id_of(v).map(|i| i.0)).collect())
            .unwrap_or_default();
        let scale = self.fit_scale(&ids);
        let png = self.render_png(&ids, scale)?;
        let mut out = ToolOutput::from(json!({"shown": if ids.is_empty() { "the current page" } else { "the layers" }}));
        out.images.push(Image::png(&png));
        Ok(out)
    }

    /// Runs one of the MCP server's tools.
    fn shared(&mut self, tool: &str, input: &Value) -> Result<Value, String> {
        if !SHARED_TOOLS.contains(&tool) {
            return Err(format!("there is no tool called `{tool}`"));
        }
        if let Some(why) = refused_call(tool, input) {
            return Err(why);
        }
        let result = trama_mcp::call_tool(self, tool, input);
        // A tool that made or changed a design is shown, not left behind the Home screen.
        if !result.is_error && !matches!(tool, "list_commands" | "inspect_document" | "get_node") && self.app.has_files() {
            self.app.ui.home = false;
        }
        let text = result.first_text();
        if result.is_error {
            return Err(text.into());
        }
        Ok(serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.into())))
    }
}

impl Host for Hands<'_> {
    fn app_name(&self) -> &str {
        "Trama"
    }

    fn guide(&self) -> String {
        GUIDE.into()
    }

    fn context(&mut self) -> Result<Value, String> {
        if !self.app.has_files() {
            return Ok(json!({"document": "no design is open: run_command file.new starts one"}));
        }
        let doc = self.shared("inspect_document", &json!({"depth": 3, "outline": true, "maxBytes": 65_536}))?;
        Ok(json!({"document": doc}))
    }

    fn tools(&self) -> Vec<ToolSpec> {
        let mut all = shared_specs();
        all.push(view_spec());
        all
    }

    fn call(&mut self, tool: &str, input: &Value) -> Result<Value, String> {
        self.shared(tool, input)
    }

    fn call_rich(&mut self, tool: &str, input: &Value) -> Result<ToolOutput, String> {
        if tool == "view_design" {
            return self.picture(input);
        }
        Host::call(self, tool, input).map(ToolOutput::from)
    }

    fn describe(&self, tool: &str, input: &Value) -> Option<String> {
        let es = self.lang == Lang::Spanish;
        let command = input.get("command").and_then(Value::as_str).unwrap_or("");
        Some(match tool {
            "create_node" => if es { "Crear una capa" } else { "Create a layer" }.into(),
            "set_properties" => if es { "Cambiar propiedades" } else { "Change properties" }.into(),
            "batch" => if es { "Hacer varios cambios" } else { "Make several changes" }.into(),
            "run_command" if es => format!("Ejecutar {command}"),
            "run_command" => format!("Run {command}"),
            "inspect_document" | "get_node" => if es { "Leer el diseño" } else { "Read the design" }.into(),
            "view_design" => if es { "Mirar el diseño" } else { "Look at the design" }.into(),
            "list_commands" => if es { "Buscar órdenes" } else { "Look up commands" }.into(),
            "select" => if es { "Seleccionar capas" } else { "Select layers" }.into(),
            _ => return None,
        })
    }

    fn suggestions(&self, lang: Lang) -> Vec<String> {
        let all: [&str; 4] = match lang {
            Lang::Spanish => [
                "Diseña la pantalla de inicio de una app de recetas",
                "Haz una página de aterrizaje para un estudio de cerámica",
                "Crea un botón, un campo de texto y una tarjeta como componentes",
                "Revisa este diseño y arregla la alineación y los espacios",
            ],
            Lang::English => [
                "Design the home screen of a recipe app",
                "Make a landing page for a ceramics studio",
                "Create a button, a text field and a card as components",
                "Check this design and fix its alignment and spacing",
            ],
        };
        all.iter().map(ToString::to_string).collect()
    }

    fn undo_depth(&mut self) -> usize {
        self.app.session.ds().map_or(0, |d| d.history.undo.len())
    }

    fn undo(&mut self, steps: usize) -> Result<(), String> {
        for _ in 0..steps {
            if self.undo_depth() == 0 {
                return Err("the undo history does not go back that far".into());
            }
            self.app.session.execute("edit.undo", &json!({})).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

impl FigApp {
    /// Turn on the assistant (the desktop host does).
    pub fn enable_assistant(&mut self) {
        self.assistant_rt.wanted = true;
    }

    /// Use this assistant instead of one with the person's saved choices.
    pub fn set_assistant(&mut self, assistant: Assistant) {
        self.assistant_rt.assistant = Some(assistant);
    }

    /// Whether the window offers the chat: the person did not turn it off.
    pub(crate) fn assistant_offered(&self) -> bool {
        self.assistant_rt.assistant.as_ref().is_some_and(|a| a.settings.enabled)
    }

    fn assistant_lang(&self) -> Lang {
        Lang::from_code(crate::i18n::current().map_or("en", |l| l.code))
    }

    /// Runs `f` with the assistant and its hands on the app. The assistant lives in the app and its
    /// host borrows the app, so it is taken out for the duration.
    fn with_assistant<R>(&mut self, ctx: &Context, f: impl FnOnce(&mut Assistant, &mut Hands) -> R) -> Option<R> {
        let mut assistant = self.assistant_rt.assistant.take()?;
        let lang = self.assistant_lang();
        assistant.lang = lang;
        let mut hands = Hands { app: self, ctx: ctx.clone(), lang };
        let result = f(&mut assistant, &mut hands);
        self.assistant_rt.assistant = Some(assistant);
        Some(result)
    }

    /// Once a frame, also while the window is hidden: makes the assistant when it is wanted, runs
    /// the model's pending tool calls, moves its answer along and answers the person's own agents.
    /// It waits while a dialog or a drag is changing the document, so a tool call never lands in
    /// the middle of the person's own edit.
    pub(crate) fn tick_assistant(&mut self, ctx: &Context) {
        if self.assistant_rt.wanted && self.assistant_rt.assistant.is_none() {
            let wake = {
                let ctx = ctx.clone();
                Arc::new(move || {
                    ctx.request_repaint();
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
                })
            };
            self.assistant_rt.assistant = Some(Assistant::for_app("trama", wake).reachable_as("trama", env!("CARGO_PKG_VERSION")));
        }
        let busy = ctx.input(|i| i.pointer.any_down());
        if !busy && self.with_assistant(ctx, |a, hands| a.poll(hands)).unwrap_or(false) {
            ctx.request_repaint();
        }
    }

    /// The tab bar's button, which opens and closes the chat.
    pub(crate) fn assistant_button(&mut self, ui: &mut egui::Ui, side: f32) {
        if !self.assistant_offered() {
            return;
        }
        let look = look(ui.ctx());
        let lang = self.assistant_lang();
        let Some(a) = self.assistant_rt.assistant.as_mut() else { return };
        a.lang = lang;
        let label = a.lang.t("Assistant");
        nodalia_assistant::ui::button_sized(ui, &look, a, side).on_hover_text(label);
    }

    /// The chat, docked at the window's right edge, outside the panels.
    pub(crate) fn assistant_panel(&mut self, ui: &mut egui::Ui) {
        if !self.assistant_offered() || !self.assistant_rt.assistant.as_ref().is_some_and(|a| a.open) {
            return;
        }
        let look = look(ui.ctx());
        // The window's colour shows around the chat's card.
        let behind = Tokens::get(ui.ctx()).bg;
        let ctx = ui.ctx().clone();
        let width = nodalia_assistant::ui::PANEL_WIDTH.min((ui.available_width() * 0.45).max(280.0));
        let panel =
            egui::Panel::right("assistant-panel").resizable(false).exact_size(width).show_separator_line(false).frame(egui::Frame::NONE.fill(behind));
        let outcome = panel.show(ui, |ui| self.with_assistant(&ctx, |a, hands| nodalia_assistant::ui::panel(ui, &look, a, hands))).inner;
        if outcome.is_some_and(|o| o.open_preferences) {
            crate::preferences::open(self, Some(PAGE));
        }
    }

    /// The Assistant page of Preferences. Its choices are the suite's, kept as they are made.
    pub(crate) fn assistant_preferences(&mut self, ui: &mut egui::Ui) {
        let look = look(ui.ctx());
        let lang = self.assistant_lang();
        if let Some(a) = self.assistant_rt.assistant.as_mut() {
            a.lang = lang;
            nodalia_assistant::ui::preferences_page(ui, &look, a, "Trama");
        }
    }

    /// Opens or closes the chat; turned off in Preferences, shows the page that turns it on.
    pub(crate) fn toggle_assistant(&mut self) {
        let Some(a) = self.assistant_rt.assistant.as_mut() else { return };
        if !a.settings.enabled {
            crate::preferences::open(self, Some(PAGE));
            return;
        }
        a.open = !a.open;
    }
}

/// Trama's colours and faces, in the shape the suite's components take.
fn look(ctx: &Context) -> nodalia_theme::office::Look {
    let suite = Tokens::get(ctx).creator();
    nodalia_theme::office::Look::new(suite.palette).with_bold(suite.strong)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> (FigApp, Context) {
        let mut app = FigApp::new(trama_engine::Session::empty(), Box::new(crate::services::NoServices));
        app.set_assistant(Assistant::with_settings(Default::default(), Arc::new(|| {})));
        (app, Context::default())
    }

    #[test]
    fn a_tool_starts_a_design_draws_in_it_and_shows_it() {
        let (mut app, ctx) = app();
        let made = app.with_assistant(&ctx, |_, hands| {
            Host::call(hands, "run_command", &json!({"command": "file.new"}))?;
            Host::call(hands, "create_node", &json!({"type": "frame", "width": 400, "height": 300, "props": {"fill": "#FF8800"}}))?;
            hands.call_rich("view_design", &json!({}))
        });
        let shown = made.expect("an assistant").expect("the tools run");
        assert_eq!(shown.images.len(), 1);
        assert!(!app.ui.home);
    }

    #[test]
    fn each_change_is_one_undo_step() {
        let (mut app, ctx) = app();
        app.with_assistant(&ctx, |_, hands| {
            Host::call(hands, "run_command", &json!({"command": "file.new"})).expect("a design");
            let before = hands.undo_depth();
            Host::call(hands, "create_node", &json!({"type": "rectangle", "props": {"fill": "#000000"}})).expect("a layer");
            assert_eq!(hands.undo_depth(), before + 1);
            let ids = Host::call(
                hands,
                "batch",
                &json!({"commands": [
                    {"command": "node.create", "params": {"type": "ellipse"}},
                    {"command": "node.create", "params": {"type": "star"}},
                ]}),
            );
            assert!(ids.is_ok(), "{ids:?}");
            assert_eq!(hands.undo_depth(), before + 2);
            hands.undo(2).expect("both steps");
            assert_eq!(hands.undo_depth(), before);
        });
    }

    #[test]
    fn files_the_network_plugins_and_preferences_are_refused() {
        let (mut app, ctx) = app();
        app.with_assistant(&ctx, |_, hands| {
            Host::call(hands, "run_command", &json!({"command": "file.new"})).expect("a design");
            let dir = std::env::temp_dir();
            let path = dir.join("trama-assistant-should-not-exist.svg");
            let _ = std::fs::remove_file(&path);
            for call in [
                json!({"command": "file.open", "params": {"path": path}}),
                json!({"command": "export.run", "params": {"path": path}}),
                json!({"command": "plugin.list"}),
                json!({"command": "pref.language", "params": {"language": "de"}}),
                json!({"command": "edit.undo"}),
                json!({"command": "command.batch", "params": {"commands": [{"command": "file.save"}]}}),
            ] {
                let got = Host::call(hands, "run_command", &call);
                assert!(got.as_ref().is_err_and(|e| e.contains("not available")), "{call}: {got:?}");
            }
            let nested = json!({"commands": [{"command": "command.batch", "params": {"commands": [{"command": "file.open"}]}}]});
            assert!(Host::call(hands, "batch", &nested).is_err());
            // Commands that reach a file or the network some other way are stopped by the sealed roots.
            let read = Host::call(hands, "run_command", &json!({"command": "image.import", "params": {"path": "/etc/hostname"}}));
            assert!(read.is_err(), "{read:?}");
            for tool in ["open_file", "save_file", "export", "pointer", "key"] {
                assert!(Host::call(hands, tool, &json!({})).is_err(), "{tool}");
            }
            assert!(!path.exists());
        });
    }

    #[test]
    fn the_tools_offered_are_the_editing_ones() {
        let (mut app, ctx) = app();
        let names: Vec<String> = app.with_assistant(&ctx, |_, hands| hands.tools().into_iter().map(|t| t.name).collect()).expect("tools");
        assert_eq!(names.len(), SHARED_TOOLS.len() + 1);
        assert!(!names.iter().any(|n| n == "export" || n == "open_file"));
    }
}
