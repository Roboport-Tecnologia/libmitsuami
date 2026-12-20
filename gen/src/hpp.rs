//! `mitsuami/mitsuami.hpp`: C++ over the C API, as Vulkan-Hpp is to Vulkan
//! (mitsuami-ffi's `DESIGN.md` §12b), generated from the registry alone.
//! Enums as `enum class`, flags as typed masks, create infos that fill
//! their own `type`, a layout builder, a class per kind of node with that
//! kind's setters and events, and an `App` that owns the instance and
//! keeps the handlers.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::registry::{Decl, Enum, Registry, Setter, Struct, camel};

/// `mitsuami.hpp`, and a `mitsuami_<extension>.hpp` for each extension
/// that makes nodes, as (file name, text).
pub fn generate_all(registry: &Registry) -> Vec<(String, String)> {
    // Platform text the app writes (a call's input or a property) has no C++ form
    // yet: given as UTF-8 text it would be a guess. One that has the fact gets
    // its form then.
    for c in &registry.commands {
        if let Some(p) = c
            .params
            .iter()
            .find(|p| p.platform_text && p.ty.starts_with("const"))
        {
            panic!(
                "{}'s {} is encoding=\"platform\", which mitsuami.hpp can't take yet",
                c.name, p.name
            );
        }
    }
    for e in &registry.enums {
        if let Some(v) = e.values.iter().find(|v| v.platform_text) {
            panic!(
                "{} is encoding=\"platform\", which mitsuami.hpp can't set yet",
                v.name
            );
        }
    }
    let mut g = Gen {
        r: registry,
        out: String::new(),
        names: BTreeSet::new(),
        adders: (Vec::new(), String::new()),
        made_in_parent: Vec::new(),
    };
    let mut files = vec![("mitsuami.hpp".to_string(), g.core())];
    for extension in &registry.extensions {
        if let Some(text) = g.extension(extension) {
            files.push((format!("{}.hpp", extension.header()), text));
        }
    }
    files
}

impl Gen<'_> {
    fn core(&mut self) -> String {
        let g = self;
        g.out.push_str(PREAMBLE);
        g.enums();
        g.out.push_str(RESULT);
        g.globals();
        g.helpers();
        g.line("// Structs. Those the app fills set their own `type`, so designated initialisers (C++20)");
        g.line("// need only the fields; in C++17, chained setters. Each converts to the C struct it is");
        g.line("// laid out as.\n");
        g.structs(|s| s.core);
        g.events();
        g.layout();
        g.canvas();
        g.out.push_str(NODE_HEAD);
        g.kinds();
        let (app_requests, definitions) = g.requests();
        let app_methods = g.app_methods();
        g.out.push_str(
            &APP.replace("/*@APP_METHODS@*/\n", &app_methods)
                .replace("/*@APP_REQUESTS@*/\n", &app_requests)
                .replace("/*@REQUEST_DEFINITIONS@*/\n", &definitions),
        );
        g.out.push_str("} // namespace mimi\n\n#endif\n");
        std::mem::take(&mut g.out)
    }

    /// The core's calls that take nothing (`mimiGetToolkit`), as functions
    /// of the namespace without their prefix (`mimi::getToolkit()`), as
    /// Vulkan-Hpp's `vk::enumerateInstanceVersion()`: an enum they give as
    /// its `enum class`, anything else as it is. Those that give a
    /// `MimiResult` aren't among them: they'd have a result to check.
    fn globals(&mut self) {
        let calls: Vec<(String, String, Option<String>, String)> = self
            .r
            .commands
            .iter()
            .filter(|c| c.core && c.params.is_empty() && c.ret != "MimiResult" && c.ret != "void")
            .map(|c| {
                let short = c
                    .name
                    .strip_prefix("mimi")
                    .expect("a core command's prefix");
                let method = format!("{}{}", short[..1].to_lowercase(), &short[1..]);
                let enumeration = self.r.enumeration(&c.ret).filter(|e| !self.is_bits(e));
                (
                    c.name.clone(),
                    method,
                    enumeration.map(|e| Self::short(&e.name).to_string()),
                    c.ret.clone(),
                )
            })
            .collect();
        if calls.is_empty() {
            return;
        }
        self.line("// The calls that take nothing, not even an instance.\n");
        for (name, method, enum_class, ret) in calls {
            self.line(match enum_class {
                Some(ty) => format!(
                    "inline {ty} {method}() noexcept {{ return static_cast<{ty}>({name}()); }}"
                ),
                None => format!("inline {ret} {method}() noexcept {{ return {name}(); }}"),
            });
        }
        self.line("");
    }

    /// The registry's helpers (`<helpers>`), as functions of the namespace
    /// without their prefix (`mimi::lengthPercent(50)`), taking an enum as
    /// its `enum class`.
    fn helpers(&mut self) {
        let helpers: Vec<crate::registry::Helper> =
            self.r.helpers.iter().filter(|h| h.core).cloned().collect();
        if helpers.is_empty() {
            return;
        }
        self.line("// The values the C API's helpers make.\n");
        for h in helpers {
            let short = h.name.strip_prefix("mimi").expect("a helper's prefix");
            let name = self.name(&format!("{}{}", short[..1].to_lowercase(), &short[1..]));
            let (decls, args) = self.cpp_params(&h.params);
            self.line(format!(
                "/** {comment} (`{c}`). */\ninline {ret} {name}({decls}) noexcept {{ return {c}({args}); }}",
                comment = h.comment.trim_end_matches('.'),
                c = h.name,
                ret = h.returns,
                decls = decls.join(", "),
                args = args.join(", ")
            ));
        }
        self.line("");
    }

    /// An extension's classes: one per call of its that makes a node, with
    /// the calls the registry says take that node (`made`) as methods. Each
    /// call comes from `mimiGetInstanceProcAddr`, so an app built with them
    /// loads against a library without the extension.
    fn extension(&mut self, extension: &crate::registry::Extension) -> Option<String> {
        let commands: Vec<crate::registry::Command> = extension
            .commands
            .iter()
            .filter_map(|c| self.r.command(c))
            .cloned()
            .collect();
        let creates: Vec<&crate::registry::Command> = commands
            .iter()
            .filter(|c| {
                c.name.starts_with("mimiCreate")
                    && c.params.len() >= 3
                    && self.r.structure(&c.params[1].base).is_some()
                    && c.params[2].base == "MimiNode"
                    && c.params[2].pointer()
            })
            .collect();
        // Its own enums (a flags type's bits among them), and its events.
        let enums: Vec<Enum> = self
            .r
            .enums
            .iter()
            .filter(|e| {
                !e.core
                    && (extension.types.contains(&e.name)
                        || self
                            .r
                            .bitmasks
                            .iter()
                            .any(|(f, b)| *b == e.name && extension.types.contains(f)))
            })
            .cloned()
            .collect();
        let events: Vec<Struct> = self
            .r
            .structs
            .iter()
            .filter(|s| {
                extension.types.contains(&s.name)
                    && s.name.starts_with("MimiEventData")
                    && s.type_value().is_some()
            })
            .cloned()
            .collect();
        let setters: Vec<(&crate::registry::Command, crate::registry::FuncPointer)> = commands
            .iter()
            .filter_map(|c| self.node_callback(c).map(|f| (c, f)))
            .collect();
        if creates.is_empty() && events.is_empty() && enums.is_empty() && setters.is_empty() {
            return None;
        }
        let header = extension.header();
        let guard = header.to_ascii_uppercase() + "_HPP";
        let _ = write!(
            self.out,
            "/* C++ over the {name} extension to mitsuami's C API: its enums and events, and a class
   per call that makes a node, with the calls that take that node as methods, and a type per call that sets
   a callback on any node (`node.set<T>(f)`). Generated by libmitsuami from the registry: don't edit.

   Each call comes from mimiGetInstanceProcAddr, so an app built with them loads against a
   library without {name}: there a call fails with Result::eErrorFunctionUnsupported
   (thrown, unless MIMI_HPP_NO_EXCEPTIONS). Enable {name} when the App is made. */

#ifndef {guard}
#define {guard}

#include <mitsuami/mitsuami.hpp>
#include <mitsuami/{header}.h>

namespace mimi {{

",
            name = extension.name
        );
        for e in &enums {
            self.enum_class(e);
        }
        self.structs(|s| extension.types.contains(&s.name));
        self.line("");
        if !events.is_empty() {
            self.line(
                "// Its events: `node.on<E>(f)` and `app.on<E>(f)` take them, as the core's.",
            );
            for s in &events {
                let short = s.name.strip_prefix("MimiEventData").expect("checked");
                let name = self.name(&format!("{short}Event"));
                self.line(format!("using {name} = {};", s.name));
                self.line(format!(
                    "template <> struct EventTraits<{}> {{ static constexpr MimiStructureType type = {}; }};",
                    s.name,
                    s.type_value().expect("checked")
                ));
            }
            self.line("");
            self.path_helpers(&events);
        }
        for create in creates {
            self.extension_class(create, &commands);
        }
        for (command, callback) in setters {
            self.node_callback_setter(command, &callback);
        }
        self.out.push_str("} // namespace mimi\n\n#endif\n");
        Some(std::mem::take(&mut self.out))
    }

    /// Whether a call sets a callback on a node, as the registry declares it:
    /// it returns a result and takes a node (`kinds=`), then a callback whose
    /// type takes that node first and its `userData` last, then that
    /// `userData`, and nothing else (`mimiSetGtkTweakROP`). Its callback's
    /// type, if so.
    fn node_callback(&self, c: &crate::registry::Command) -> Option<crate::registry::FuncPointer> {
        let [node, pfn, user] = c.params.as_slice() else {
            return None;
        };
        let f = self.r.funcpointer(&pfn.base)?;
        let user_data = |d: &Decl| d.name == "userData" && d.ty == "void*";
        let takes_node = f
            .params
            .first()
            .is_some_and(|p| p.base == "MimiNode" && !p.pointer());
        (c.ret == "MimiResult"
            && node.base == "MimiNode"
            && !node.pointer()
            && node.kinds.is_some()
            && !pfn.pointer()
            && user_data(user)
            && f.ret == "void"
            && takes_node
            && f.params.len() >= 2
            && f.params.last().is_some_and(user_data))
        .then(|| f.clone())
    }

    /// A call that sets a callback on a node (`node_callback`), as a type
    /// whose `set` the node's `set<T>` calls: `node.set<GtkTweakROP>(f)`
    /// with `f` taking the `Node` and what else the callback gives, kept
    /// until the node is destroyed (as a row builder is) or replaced;
    /// `node.set<GtkTweakROP>()` takes it away. The call comes from
    /// `mimiGetInstanceProcAddr`.
    fn node_callback_setter(
        &mut self,
        command: &crate::registry::Command,
        callback: &crate::registry::FuncPointer,
    ) {
        let short = command.name.strip_prefix("mimi").expect("mimi…");
        let name = self.name(short.strip_prefix("Set").unwrap_or(short));
        let rest = &callback.params[1..callback.params.len() - 1];
        let types: Vec<&str> = rest.iter().map(|p| p.ty.as_str()).collect();
        let takes: Vec<String> = std::iter::once("Node node".to_string())
            .chain(rest.iter().map(|p| p.declare(&p.name)))
            .collect();
        let holder = format!("detail::NodeCallback<{}>", types.join(", "));
        let invocable = std::iter::once("F &, Node")
            .chain(types.iter().copied())
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            self.out,
            "/** `{cmd}` on a node, as `node.set<{name}>(f)`: `f({takes})` runs as `{pfn}` does, kept
    by the App until the node is destroyed. A later set replaces it and frees the one before;
    `node.set<{name}>()` takes it away. */
struct {name} {{
    template <class F, std::enable_if_t<std::is_invocable_v<{invocable}>, int> = 0>
    static Result set(const Node &node, F f)
    {{
        PFN_{cmd} call = nullptr;
        MimiResult found = detail::proc(detail::instanceOf(node), \"{cmd}\", call);
        if (MIMI_FAILED(found))
            return static_cast<Result>(found);
        auto callback = std::make_unique<{holder}>();
        callback->app = &node.app();
        callback->f = std::move(f);
        MimiResult result = call(node.handle(), &{holder}::run, callback.get());
        if (MIMI_SUCCEEDED(result))
            detail::keep(node.app(), node.handle(), \"{pfn}\", std::move(callback));
        return detail::check(result, \"{cmd}\");
    }}
    static Result set(const Node &node, std::nullptr_t = nullptr)
    {{
        PFN_{cmd} call = nullptr;
        MimiResult found = detail::proc(detail::instanceOf(node), \"{cmd}\", call);
        if (MIMI_FAILED(found))
            return static_cast<Result>(found);
        MimiResult result = call(node.handle(), nullptr, nullptr);
        if (MIMI_SUCCEEDED(result))
            detail::forget(node.app(), node.handle(), \"{pfn}\");
        return detail::check(result, \"{cmd}\");
    }}
}};
",
            cmd = command.name,
            pfn = callback.name,
            takes = takes.join(", "),
        );
    }

    /// A request an extension's call makes on its node: a handler for its
    /// one answer, giving a `Request`, and in C++20 an awaitable, as the
    /// core's requests are. The call comes from `mimiGetInstanceProcAddr`.
    fn extension_request(
        &self,
        out: &mut String,
        c: &crate::registry::Command,
        method: &str,
        answer: &str,
    ) {
        let event = self
            .r
            .structs
            .iter()
            .find(|s| s.type_value() == Some(answer))
            .unwrap_or_else(|| panic!("{}'s answer {answer} is no event", c.name))
            .name
            .clone();
        let mut params = Vec::new();
        let mut args = Vec::new();
        for p in &c.params[1..] {
            if p.base == "MimiRequest" && p.pointer() {
                args.push("{request}".to_string());
            } else if p.name == "userData" && p.base == "void" {
                args.push("nullptr".to_string());
            } else {
                params.push((p.declare(&p.name), p.name.clone()));
                args.push(p.name.clone());
            }
        }
        let decls: Vec<&str> = params.iter().map(|(d, _)| d.as_str()).collect();
        let with_f = decls
            .iter()
            .copied()
            .chain(["F f"])
            .collect::<Vec<_>>()
            .join(", ");
        let call_args = args.join(", ").replace("{request}", "&request_");
        let await_args = args.join(", ").replace("{request}", "request_");
        let captures: Vec<String> = ["call_".to_string(), "self_ = handle()".to_string()]
            .into_iter()
            .chain(params.iter().map(|(_, n)| n.clone()))
            .collect();
        let _ = writeln!(
            out,
            "    /** `{cmd}`: calls `f` with its answer (`const {event} &`) or with nothing, once.
        Awaited without `f` (C++20), it gives the answer. */
    template <class F> Request {method}({with_f}) const
    {{
        PFN_{cmd} call_ = nullptr;
        MimiResult found_ = detail::proc(detail::instanceOf(*this), \"{cmd}\", call_);
        if (MIMI_FAILED(found_))
            return Request();
        MimiRequest request_ = MIMI_NULL_HANDLE;
        MimiResult result_ = call_(handle(), {call_args});
        return detail::request<{event}>(app(), result_, request_, \"{cmd}\", std::move(f));
    }}
#if MIMI_HPP_COROUTINES
    detail::Answer<{event}> {method}({decls}) const
    {{
        PFN_{cmd} call_ = nullptr;
        detail::proc(detail::instanceOf(*this), \"{cmd}\", call_);
        return detail::Answer<{event}>(app(), [{caps}](MimiRequest *request_) {{
            return call_ ? call_(self_, {await_args}) : MIMI_ERROR_FUNCTION_UNSUPPORTED;
        }}, \"{cmd}\");
    }}
#endif",
            cmd = c.name,
            decls = decls.join(", "),
            caps = captures.join(", ")
        );
    }

    fn extension_class(
        &mut self,
        command: &crate::registry::Command,
        commands: &[crate::registry::Command],
    ) {
        let made = command.name.strip_prefix("mimiCreate").expect("checked");
        let class = self.name(made);
        let info = self
            .r
            .structure(&command.params[1].base)
            .expect("checked")
            .clone();
        let info_class = Self::short(&info.name).to_string();
        let outs = &command.params[3..];
        let pfn = format!("PFN_{}", command.name);
        // The class of the kind it makes, where the registry says (`kind=`):
        // the node takes that kind's calls too.
        let base = kind_class(&command.params[2]);
        let mut body = String::new();
        let _ = writeln!(
            body,
            "    {class}() = default;\n    {class}(App &app, MimiNode node) : {base}(app, node) {{}}"
        );
        let mut extra_decl = String::new();
        let mut extra_args = String::new();
        let mut keep = String::new();
        for o in outs {
            let _ = writeln!(
                extra_decl,
                "        MimiNode {0} = MIMI_NULL_HANDLE;",
                o.name
            );
            let _ = write!(extra_args, ", &{}", o.name);
            let _ = writeln!(keep, "        made.{0}_ = {0};", o.name);
            let _ = writeln!(
                body,
                "    /** What `{}` made with it. */\n    {2} {1}() const {{ return {2}(app(), {1}_); }}",
                command.name,
                o.name,
                kind_class(o)
            );
        }
        let (signature, instance, app, parent_line, layout_line) = if info
            .member("parent")
            .is_some()
        {
            (
                format!(
                    "const Node &parent, {info_class} info = {{}}, const Layout &layout = Layout()"
                ),
                "detail::instanceOf(parent)",
                "parent.app()",
                "        info.parent = parent.handle();\n",
                "        if (!layout.empty())\n            made.setLayout(layout);\n",
            )
        } else {
            (
                format!("App &app, const {info_class} &info = {{}}"),
                "detail::appInstance(app)",
                "app",
                "",
                "",
            )
        };
        let _ = writeln!(
            body,
            "    static {class} create({signature})
    {{
{parent_line}        {pfn} create = nullptr;
        if (MIMI_FAILED(detail::proc({instance}, \"{cmd}\", create)))
            return {class}();
        MimiNode node = MIMI_NULL_HANDLE;
{extra_decl}        MimiResult result = create({instance}, info.c(), &node{extra_args});
        detail::check(result, \"{cmd}\");
        if (MIMI_FAILED(result))
            return {class}();
        {class} made({app}, node);
{keep}{layout_line}        return made;
    }}",
            cmd = command.name
        );
        // The calls that take the node this call makes first.
        let own = format!("{}.{}", command.name, command.params[2].name);
        for c in commands {
            let Some(first) = c.params.first() else {
                continue;
            };
            if first.made.as_deref() != Some(own.as_str()) {
                continue;
            }
            // Only calls that return a result are wrapped as methods.
            if c.ret != "MimiResult" {
                continue;
            }
            let mut method = c.name.strip_prefix("mimi").expect("mimi…").to_string();
            for tag in &self.r.tags {
                if let Some(m) = method.strip_suffix(tag.as_str()) {
                    method = m.to_string();
                }
            }
            let method = method[..1].to_ascii_lowercase() + &method[1..];
            if let Some(answer) = &c.answer {
                self.extension_request(&mut body, c, &method, answer);
                continue;
            }
            let rest = &c.params[1..];
            let decls: Vec<String> = rest.iter().map(|d| d.declare(&d.name)).collect();
            let names: Vec<String> = rest.iter().map(|d| d.name.clone()).collect();
            let args = if names.is_empty() {
                String::new()
            } else {
                format!(", {}", names.join(", "))
            };
            let _ = writeln!(
                body,
                "    /** `{cmd}`. */
    Result {method}({decls}) const
    {{
        PFN_{cmd} call = nullptr;
        MimiResult found = detail::proc(detail::instanceOf(*this), \"{cmd}\", call);
        if (MIMI_FAILED(found))
            return static_cast<Result>(found);
        return detail::check(call(handle(){args}), \"{cmd}\");
    }}",
                cmd = c.name,
                decls = decls.join(", ")
            );
            if rest.len() == 1 && rest[0].string() {
                // A path as a std::filesystem::path, other text as a std::string.
                let (ty, arg) = if rest[0].path {
                    ("std::filesystem::path", "toApiPath({0}).c_str()")
                } else {
                    ("std::string", "{0}.c_str()")
                };
                let arg = arg.replace("{0}", &rest[0].name);
                let _ = writeln!(
                    body,
                    "    Result {method}(const {ty} &{0}) const {{ return {method}({arg}); }}",
                    rest[0].name
                );
            }
        }
        // The events only the nodes this call makes send (`made=` on the event):
        // a named handler each, as the core's kinds have, its tag dropped as
        // the methods' are: onEditorExited(f).
        for s in self
            .r
            .structs
            .iter()
            .filter(|s| s.made.as_deref() == Some(own.as_str()))
        {
            let mut short = s
                .name
                .strip_prefix("MimiEventData")
                .expect("an event")
                .to_string();
            for tag in &self.r.tags {
                if let Some(m) = short.strip_suffix(tag.as_str()) {
                    short = m.to_string();
                }
            }
            let _ = writeln!(
                body,
                "    /** Calls `f` on `{0}` from this node, with the event or with nothing; replaces the one before. */\n    template <class F> const {class} &on{short}(F f) const {{ listen<{0}>(std::move(f)); return *this; }}",
                s.name
            );
        }
        // A call that takes a node another output of this one is: not yet.
        for c in commands {
            for p in &c.params {
                if let Some(m) = &p.made {
                    assert!(
                        !m.starts_with(&format!("{}.", command.name)) || *m == own,
                        "{} takes {m}, which isn't the node {} gives: libmitsuami has no class for it yet",
                        c.name,
                        command.name
                    );
                }
            }
        }
        if !outs.is_empty() {
            body.push_str("\nprivate:\n");
            for o in outs {
                let _ = writeln!(body, "    MimiNode {}_ = MIMI_NULL_HANDLE;", o.name);
            }
        }
        self.line(format!(
            "/** What `{}` makes. */\nclass {class} : public {base} {{\npublic:\n{body}}};\n",
            command.name
        ));
    }
}

struct Gen<'r> {
    r: &'r Registry,
    out: String,
    /// The names declared in `mimi::`, which mustn't meet.
    names: BTreeSet<String>,
    /// The kinds that hold children, and the methods that make a child in
    /// one (`addButton`), for their classes.
    adders: (Vec<String>, String),
    /// The classes of the kinds made in a parent (what `addButton` makes).
    made_in_parent: Vec<String>,
}

/// What the fixed parts of the header declare.
const FIXED: &[&str] = &[
    "Flags",
    "Error",
    "Node",
    "App",
    "Timer",
    "Layout",
    "EventTraits",
    "Handler",
    "detail",
    "check",
    "Result",
    "instanceOf",
    "Request",
    "Task",
    "Answer",
];

impl Gen<'_> {
    fn name(&mut self, name: &str) -> String {
        assert!(
            !FIXED.contains(&name) || name == "Result",
            "mimi::{name} is the header's own"
        );
        assert!(
            self.names.insert(name.to_string()),
            "two things are called mimi::{name}"
        );
        name.to_string()
    }

    fn line(&mut self, line: impl AsRef<str>) {
        self.out.push_str(line.as_ref());
        self.out.push('\n');
    }

    /// `MimiButtonRole` as `ButtonRole`.
    fn short(name: &str) -> &str {
        name.strip_prefix("Mimi").unwrap_or(name)
    }

    /// Whether `e` is a flags type's bits, as the registry pairs them
    /// (`bitvalues=`): `MimiLayoutFlagBits`, `MimiEditorCreateFlagBitsBTV`.
    fn is_bits(&self, e: &Enum) -> bool {
        self.r.bitmasks.iter().any(|(_, bits)| *bits == e.name)
    }

    /// The C++ type for a C one: an enum's `enum class`, a mask's `Flags`.
    fn cpp_type(&self, decl: &Decl) -> String {
        if decl.pointer() || !decl.array.is_empty() {
            return decl.ty.clone();
        }
        if let Some(e) = self.r.enumeration(&decl.base)
            && !self.is_bits(e)
        {
            return Self::short(&e.name).to_string();
        }
        // A flags type the registry pairs with its bits (`bitvalues`).
        if self.r.bits_of(&decl.base).is_some() {
            return Self::short(&decl.base).to_string();
        }
        decl.ty.clone()
    }

    /// An enum's values' names without their common prefix (and a mask
    /// bit's `_BIT`), in camel case after an `e`, a tag kept upper case:
    /// `eFitContentHeight`.
    fn value_names(&self, e: &Enum) -> Vec<(String, String)> {
        let names: Vec<&str> = e.values.iter().map(|v| v.name.as_str()).collect();
        let mut prefix = String::from("MIMI_");
        if names.len() > 1 {
            let first = names[0];
            let mut end = 0;
            for (i, c) in first.char_indices() {
                if c == '_' && names.iter().all(|n| n.len() > i && n[..=i] == first[..=i]) {
                    end = i + 1;
                }
            }
            prefix = first[..end].to_string();
        } else if let Some(n) = names.first() {
            // The type's name without its tag and its FlagBits:
            // MimiRowsCreateFlagBits, MimiFooCreateFlagBitsACME → MIMI_FOO_CREATE_.
            let mut base = Self::short(&e.name);
            for tag in &self.r.tags {
                base = base.strip_suffix(tag.as_str()).unwrap_or(base);
            }
            let own = format!(
                "MIMI_{}_",
                crate::registry::screaming(base.trim_end_matches("FlagBits"))
            );
            if n.starts_with(&own) {
                prefix = own;
            }
        }
        e.values
            .iter()
            .map(|v| {
                let mut rest = v.name.strip_prefix(&prefix).unwrap_or(&v.name).to_string();
                let mut tag = String::new();
                for t in &self.r.tags {
                    if let Some(r) = rest.strip_suffix(&format!("_{t}")) {
                        tag = t.clone();
                        rest = r.to_string();
                    }
                }
                if self.is_bits(e) {
                    rest = rest.strip_suffix("_BIT").unwrap_or(&rest).to_string();
                }
                // An extension's value in a core enum is written as its
                // number: its macro is in the extension's header, which the
                // core's doesn't include.
                let value = if v.extension.is_some() {
                    v.value.clone()
                } else {
                    v.name.clone()
                };
                // `e` first, as Vulkan-Hpp has it: a platform's macros
                // (X11's `Success` and `None`, Windows' `ERROR`) can't meet
                // a value, and one starting with a digit is a name.
                (format!("e{}{tag}", camel(&rest)), value)
            })
            .collect()
    }

    /// An enum as an `enum class`, or a mask's bits with their `Flags`.
    fn enum_class(&mut self, e: &Enum) {
        let values = self.value_names(e);
        let mut seen = BTreeSet::new();
        let mut body = String::new();
        for (n, c) in &values {
            if seen.insert(n.clone()) {
                let _ = writeln!(body, "    {n} = {c},");
            }
        }
        if self.is_bits(e) {
            let name = self.name(Self::short(&e.name));
            self.line(format!("enum class {name} : MimiFlags64 {{\n{body}}};"));
            self.line(format!("template <> struct FlagTraits<{name}> {{ static constexpr bool isBitmask = true; }};"));
            // Its flags type, as the registry pairs them (`bitvalues`).
            for (flags, _) in self.r.bitmasks.clone().iter().filter(|(_, b)| *b == e.name) {
                let flags_name = self.name(Self::short(flags));
                self.line(format!("using {flags_name} = Flags<{name}>;"));
            }
            self.line("");
        } else {
            let name = self.name(Self::short(&e.name));
            self.line(format!(
                "enum class {name} : detail::IntegerOf<{}> {{\n{body}}};\n",
                e.name
            ));
        }
    }

    fn enums(&mut self) {
        self.line(
            "// Enums, as `enum class`; masks as `Flags` of their bits. The extensions' values in",
        );
        self.line("// the core's enums are here too; enums of their own are in their headers.\n");
        let enums: Vec<Enum> = self
            .r
            .enums
            .iter()
            .filter(|e| e.core && e.name != "MimiResult")
            .cloned()
            .collect();
        for e in &enums {
            self.enum_class(e);
        }
        // MimiResult is written with Error, below.
        let result = self
            .r
            .enumeration("MimiResult")
            .expect("MimiResult")
            .clone();
        let mut body = String::new();
        for (n, c) in self.value_names(&result) {
            let _ = writeln!(body, "    {n} = {c},");
        }
        self.out.push_str(&format!(
            "/** What a call did: `Result::eSuccess` and the positive codes succeeded. */\nenum class Result : detail::IntegerOf<MimiResult> {{\n{body}}};\n\n"
        ));
        self.names.insert("Result".into());
    }

    /// Structs: those without a `type` are the C ones; those the app fills
    /// are aggregates that fill their own `type`, with setters for C++17.
    /// A struct whose members carry `mask=`: the member of its flags type
    /// (`bitvalues=`) that holds them, and each bit as (C++ name, C name):
    /// `NumberFormatFlagBits::eStyle`, `MIMI_NUMBER_FORMAT_STYLE_BIT`.
    fn mask_of(&self, s: &Struct) -> Option<(String, Vec<(String, String)>)> {
        let first = s.members.iter().find_map(|m| m.mask.as_deref())?;
        s.members.iter().find_map(|m| {
            let (_, bits) = self.r.bitmasks.iter().find(|(flags, _)| *flags == m.base)?;
            let e = self.r.enumeration(bits)?;
            e.values.iter().any(|v| v.name == first).then(|| {
                let short = Self::short(&e.name);
                let names = self
                    .value_names(e)
                    .into_iter()
                    .map(|(cpp, c)| (format!("{short}::{cpp}"), c))
                    .collect();
                (m.name.clone(), names)
            })
        })
    }

    fn structs(&mut self, which: impl Fn(&Struct) -> bool) {
        let structs: Vec<Struct> = self.r.structs.clone();
        for s in structs
            .iter()
            .filter(|s| which(s) && !s.name.starts_with("MimiEventData"))
        {
            let short = Self::short(&s.name).to_string();
            // An info the app fills is an aggregate whose fields start zero, so a
            // designated initialiser names only some; values (MimiLength) stay C's.
            let info = s.type_value().is_some() || s.name.ends_with("Info");
            if !info || s.returned_only {
                let name = self.name(&short);
                self.line(format!("using {name} = {};", s.name));
                continue;
            }
            let name = self.name(&short);
            if let Some((field, _)) = self.mask_of(s) {
                self.line(format!(
                    "/** Its setters name each field they set in `{field}`. A designated initialiser\n    doesn't: it names the fields' bits in `.{field}` itself. */"
                ));
            }
            self.line(format!("struct {name} {{"));
            for m in &s.members {
                let ty = if m.name == "type" {
                    m.ty.clone()
                } else {
                    self.cpp_type(m)
                };
                let init = match m.name.as_str() {
                    "type" => format!(" = {}", m.values.as_deref().expect("a type's value")),
                    "next" => " = nullptr".to_string(),
                    // The API the app is written against: this header's.
                    "apiVersion" => " = MIMI_CURRENT_API_VERSION".to_string(),
                    _ => "{}".to_string(),
                };
                let decl = Decl { ty, ..m.clone() }.declare(&m.name);
                self.line(format!("    {decl}{init};"));
            }
            // A masked struct (`mask=` on its members): the member that holds
            // the bits, and each bit's C++ name, so a setter names its field.
            let masked = self.mask_of(s);
            for m in s.members.iter().filter(|m| m.name != "type") {
                let ty = self.cpp_type(m);
                let setter = format!("set{}{}", m.name[..1].to_ascii_uppercase(), &m.name[1..]);
                if m.array.is_empty() {
                    // `<member>_`, as Vulkan-Hpp names it: a parameter named
                    // after another member hides it, which MSVC warns about.
                    let arg = format!("{}_", m.name);
                    let param = Decl { ty, ..m.clone() }.declare(&arg);
                    let names = m.mask.as_deref().and_then(|bit| {
                        let (field, bits) = masked.as_ref()?;
                        bits.iter()
                            .find(|(_, c)| c == bit)
                            .map(|(cpp, _)| format!(" this->{field} |= {cpp};"))
                    });
                    self.line(format!(
                        "    {name} &{setter}({param}) {{ this->{} = {arg};{} return *this; }}",
                        m.name,
                        names.unwrap_or_default()
                    ));
                }
            }
            self.line(format!(
                "    operator const {0} &() const {{ return *reinterpret_cast<const {0} *>(this); }}\n    const {0} *c() const {{ return reinterpret_cast<const {0} *>(this); }}",
                s.name
            ));
            self.line("};");
            self.line(format!(
                "static_assert(sizeof({name}) == sizeof({}), \"{name} is laid out as {}\");",
                s.name, s.name
            ));
            for m in &s.members {
                self.line(format!(
                    "static_assert(offsetof({name}, {0}) == offsetof({1}, {0}), \"{name}::{0}\");",
                    m.name, s.name
                ));
            }
            self.line("");
        }
    }

    /// The events: an alias each, and their types for `on<E>`.
    fn events(&mut self) {
        self.line(
            "// Events: `ClickedEvent` is `MimiEventDataClicked`; EventTraits gives its type.\n",
        );
        let events: Vec<Struct> = self
            .r
            .structs
            .iter()
            .filter(|s| s.core && s.name.starts_with("MimiEventData") && s.type_value().is_some())
            .cloned()
            .collect();
        for s in &events {
            let short = s.name.strip_prefix("MimiEventData").expect("checked");
            let name = self.name(&format!("{short}Event"));
            self.line(format!("using {name} = {};", s.name));
            self.line(format!(
                "template <> struct EventTraits<{}> {{ static constexpr MimiStructureType type = {}; }};",
                s.name,
                s.type_value().expect("checked")
            ));
        }
        self.line("");
        self.path_helpers(&events);
    }

    /// An event's paths as `std::filesystem::path`: a function per field the
    /// registry marks a path (or paths), named after it and overloaded by
    /// event: `mimi::paths(dropped)`. Text in the platform's encoding that
    /// isn't a path (`encoding="platform"`) is the platform's native string,
    /// converted as a path is, so nothing reads it as a path:
    /// `mimi::arguments(reopened)`.
    fn path_helpers(&mut self, events: &[Struct]) {
        let mut out = String::new();
        for s in events {
            for m in s.members.iter().filter(|m| m.path || m.platform_text) {
                let (ty, what, convert) = if m.path {
                    ("std::filesystem::path", "a path", "fromApiPath({})")
                } else {
                    (
                        "std::filesystem::path::string_type",
                        "the platform's text",
                        "fromApiPath({}).native()",
                    )
                };
                let convert = |e: &str| convert.replace("{}", e);
                // The function's name, once: each event overloads it.
                if !self.names.contains(&m.name) {
                    self.name(&m.name);
                }
                let n = &m.name;
                if let Some(count) = m.len.as_deref().filter(|l| s.member(l).is_some()) {
                    let _ = writeln!(
                        out,
                        "/** `{n}` of a `{0}`, each as {what}. */\ninline std::vector<{ty}> {n}(const {0} &event)\n{{\n    std::vector<{ty}> out_;\n    out_.reserve(event.{count});\n    for (uint32_t i = 0; i < event.{count}; ++i)\n        out_.push_back({1});\n    return out_;\n}}",
                        s.name,
                        convert(&format!("event.{n}[i]"))
                    );
                } else if m.string() {
                    let _ = writeln!(
                        out,
                        "/** `{n}` of a `{0}`, as {what}. */\ninline {ty} {n}(const {0} &event) {{ return {1}; }}",
                        s.name,
                        convert(&format!("event.{n}"))
                    );
                }
            }
        }
        if !out.is_empty() {
            self.line("// The paths events carry, as std::filesystem::path.");
            self.line(out);
        }
    }

    fn layout(&mut self) {
        let layout = self
            .r
            .structure("MimiLayoutInfo")
            .expect("MimiLayoutInfo")
            .clone();
        let bits = self
            .r
            .enumeration("MimiLayoutFlagBits")
            .expect("MimiLayoutFlagBits")
            .clone();
        self.line("/** A node's layout, built field by field: each setter names its field in the mask, so a");
        self.line("    Layout is exact for a change as for a new node.");
        self.line("        mimi::Layout{}.gap(mimi::Spacing::eMd).padding(mimi::Spacing::eLg) */");
        self.line("class Layout {\npublic:");
        self.line("    Layout() { info_.type = MIMI_TYPE_LAYOUT_INFO; }");
        // A member counted by another is set with it.
        let counts: Vec<String> = layout
            .members
            .iter()
            .filter_map(|m| m.len.clone())
            .collect();
        let fields: Vec<&Decl> = layout
            .members
            .iter()
            .filter(|m| !["type", "next", "mask"].contains(&m.name.as_str()))
            .filter(|m| !counts.contains(&m.name))
            .collect();
        // Fields that share a bit (position and inset) are one change: a setter for one would
        // send the others as zero. One setter takes them all, named for the first.
        let sharing = |m: &Decl| -> Vec<&Decl> {
            let bit = crate::helpers::mask_bit(m, &bits);
            fields
                .iter()
                .copied()
                .filter(|o| crate::helpers::mask_bit(o, &bits) == bit)
                .collect()
        };
        for m in fields.iter().copied() {
            let group = sharing(m);
            if group.len() > 1 {
                if group[0].name != m.name {
                    continue;
                }
                let bit = crate::helpers::mask_bit(m, &bits);
                let (mut decls, mut sets) = (Vec::new(), Vec::new());
                for f in &group {
                    let ty = self.cpp_type(f);
                    let value = if ty != f.ty {
                        format!("static_cast<{}>({})", f.ty, f.name)
                    } else {
                        f.name.clone()
                    };
                    decls.push(format!("{ty} {}", f.name));
                    sets.push(format!("info_.{} = {value};", f.name));
                }
                self.line(format!(
                    "    Layout &{}({}) {{ {} info_.mask |= {bit}; return *this; }}",
                    m.name,
                    decls.join(", "),
                    sets.join(" ")
                ));
                continue;
            }
            let bit = crate::helpers::mask_bit(m, &bits);
            let set = |value: &str| {
                format!(
                    "{{ info_.{} = {value}; info_.mask |= {bit}; return *this; }}",
                    m.name
                )
            };
            let name = &m.name;
            if let Some(count) = &m.len {
                let elem = m.base.clone();
                self.line(format!(
                    "    Layout &{name}(const {elem} *values, uint32_t count) {{ info_.{name} = values; info_.{count} = count; info_.mask |= {bit}; return *this; }}"
                ));
                // The Layout keeps the pointer, not the elements, so the vector must outlive it:
                // a temporary would leave it pointing at freed memory.
                self.line(format!(
                    "    Layout &{name}(const std::vector<{elem}> &values) {{ return {name}(values.data(), static_cast<uint32_t>(values.size())); }}\n    Layout &{name}(std::vector<{elem}> &&) = delete;"
                ));
                continue;
            }
            match m.base.as_str() {
                "MimiBool32" => self.line(format!(
                    "    Layout &{name}(bool value) {}",
                    set("value ? MIMI_TRUE : MIMI_FALSE")
                )),
                "MimiLength" => {
                    self.line(format!(
                        "    Layout &{name}(MimiLength value) {}",
                        set("value")
                    ));
                    self.line(format!("    Layout &{name}(Spacing value) {{ return {name}(mimiLengthSpacing(static_cast<MimiSpacing>(value))); }}"));
                    self.line(format!("    Layout &{name}(float points) {{ return {name}(mimiLengthPoints(points)); }}"));
                }
                "MimiEdges" => {
                    self.line(format!(
                        "    Layout &{name}(MimiEdges value) {}",
                        set("value")
                    ));
                    self.line(format!(
                        "    Layout &{name}(MimiLength all) {{ return {name}(mimiEdgesAll(all)); }}"
                    ));
                    self.line(format!("    Layout &{name}(Spacing all) {{ return {name}(mimiLengthSpacing(static_cast<MimiSpacing>(all))); }}"));
                }
                _ => {
                    let ty = self.cpp_type(m);
                    let value = if ty != m.ty {
                        format!("static_cast<{}>(value)", m.ty)
                    } else {
                        "value".to_string()
                    };
                    self.line(format!("    Layout &{name}({ty} value) {}", set(&value)));
                }
            }
        }
        self.line("    const MimiLayoutInfo &info() const { return info_; }");
        self.line("    bool empty() const { return info_.mask == 0; }");
        self.line("\nprivate:\n    MimiLayoutInfo info_{};\n};\n");
    }

    fn kinds(&mut self) {
        let setters = self.r.setters();
        let kinds = self
            .r
            .enumeration("MimiNodeKind")
            .expect("MimiNodeKind")
            .values
            .clone();
        let events: Vec<Struct> = self
            .r
            .structs
            .iter()
            .filter(|s| {
                s.core
                    && s.name.starts_with("MimiEventData")
                    && s.type_value().is_some()
                    && s.kinds.is_some()
            })
            .cloned()
            .collect();

        // What every node takes: the properties and events of all kinds.
        let mut node = String::new();
        for s in setters.iter().filter(|s| applies_all(&s.property.kinds)) {
            self.setter(&mut node, s, "Node");
        }
        for e in events.iter().filter(|e| self.event_for_all(e)) {
            self.event_method(&mut node, e, "Node");
        }
        node.push_str(&self.node_requests("all"));
        node.push_str(&self.node_methods("all"));
        self.out
            .push_str(&format!("{NODE_CLASS_HEAD}{node}{NODE_CLASS_TAIL}"));

        // Every kind's class, declared before any is defined: a class that holds
        // children makes the others (addButton).
        let class_of = |k: &str| camel(k.strip_prefix("MIMI_NODE_KIND_").expect("MIMI_NODE_KIND_"));
        for kind in &kinds {
            self.line(format!("class {};", class_of(&kind.name)));
        }
        self.line("");
        // The kinds that hold children: what the `parent` of the calls that put
        // a node in another takes (kinds=, from the core's own table).
        let mut holders: Vec<String> = Vec::new();
        for c in self.r.commands.iter().filter(|c| c.core) {
            for p in c
                .params
                .iter()
                .filter(|p| p.name == "parent" && p.base == "MimiNode" && !p.pointer())
            {
                for k in p.kinds.iter().flatten().filter(|k| *k != "all") {
                    if !holders.contains(k) {
                        holders.push(k.clone());
                    }
                }
            }
        }
        // The kinds a node is made of in its parent: by mimiCreateNode, or by a
        // create call whose create info has a parent.
        let made_in_parent: Vec<String> = kinds
            .iter()
            .filter(|k| match k.create.as_deref() {
                Some("mimiCreateNode") => true,
                Some(c) if c != "extension" => self
                    .r
                    .command(c)
                    .and_then(|c| c.params.get(1))
                    .and_then(|p| self.r.structure(&p.base))
                    .is_some_and(|s| s.member("parent").is_some()),
                _ => false,
            })
            .map(|k| class_of(&k.name))
            .collect();
        let mut adders = String::new();
        for class in &made_in_parent {
            let _ = writeln!(
                adders,
                "    /** Makes a `{class}` last in this node: `add<{class}>(...)`. */\n    template <class... Args> {class} add{class}(Args &&...args) const;"
            );
        }
        adders.push_str(
            "    /** Makes a container laid out as a row, last in this node. */\n    Container addRow(Layout layout = Layout()) const;\n    /** Makes a container laid out as a column (a container's default), last in this node. */\n    Container addColumn(const Layout &layout = Layout()) const;\n",
        );
        self.adders = (holders, adders);
        self.made_in_parent = made_in_parent;

        for kind in &kinds {
            let class = self.name(&camel(
                kind.name
                    .strip_prefix("MIMI_NODE_KIND_")
                    .expect("MIMI_NODE_KIND_"),
            ));
            let mut body = String::new();
            let _ = writeln!(
                body,
                "    static constexpr MimiNodeKind kind = {};",
                kind.name
            );
            let _ = writeln!(
                body,
                "    {class}() = default;\n    {class}(App &app, MimiNode node) : Node(app, node) {{}}"
            );
            self.create(&mut body, kind, &class);
            if self.adders.0.contains(&kind.name) {
                body.push_str(&self.adders.1);
            }
            body.push_str(&self.node_requests(&kind.name));
            body.push_str(&self.node_methods(&kind.name));
            for s in setters
                .iter()
                .filter(|s| applies_to(&s.property.kinds, &kind.name))
            {
                self.setter(&mut body, s, &class);
            }
            for e in events
                .iter()
                .filter(|e| !self.event_for_all(e) && self.sent_by(e, &kind.name))
            {
                self.event_method(&mut body, e, &class);
            }
            self.line(format!(
                "/** A node of kind `{}`. */\nclass {class} : public Node {{\npublic:\n{body}}};\n",
                kind.name
            ));
        }
        // A row and a column, once Container is complete.
        for holder in self.adders.0.clone() {
            let class = camel(
                holder
                    .strip_prefix("MIMI_NODE_KIND_")
                    .expect("MIMI_NODE_KIND_"),
            );
            self.line(format!(
                "inline Container {class}::addRow(Layout layout) const {{ return add<Container>(layout.direction(LayoutDirection::eRow)); }}\ninline Container {class}::addColumn(const Layout &layout) const {{ return add<Container>(layout); }}"
            ));
            for made in self.made_in_parent.clone() {
                self.line(format!(
                    "template <class... Args> {made} {class}::add{made}(Args &&...args) const {{ return add<{made}>(std::forward<Args>(args)...); }}"
                ));
            }
        }
        self.line("");
    }

    /// The calls that take a node first, as methods of the classes of the
    /// kinds its `kinds=` names (`all`: `mimi::Node`'s). A getter, whose one
    /// output is last, gives it; node parameters take a `mimi::Node`, arrays
    /// a vector too, and a string a `std::string` too.
    fn node_methods(&self, kind: &str) -> String {
        // Called as the header's own methods, or another way: the families
        // of property setters, the create calls, requests, the canvas.
        const OWN: [&str; 4] = [
            "mimiSetLayout",
            "mimiDestroyNode",
            "mimiGetNodeInstance",
            "mimiSetNodeDebugName",
        ];
        let mut out = String::new();
        for c in self
            .r
            .commands
            .iter()
            .filter(|c| c.core && c.answer.is_none() && !OWN.contains(&c.name.as_str()))
        {
            let Some(node) = c
                .params
                .first()
                .filter(|p| p.base == "MimiNode" && !p.pointer())
            else {
                continue;
            };
            let Some(kinds) = &node.kinds else { continue };
            if c.name.ends_with("Property") || c.name.starts_with("mimiCreate") {
                continue;
            }
            let all = kinds.iter().any(|k| k == "all");
            if (kind == "all") != all || (!all && !kinds.iter().any(|k| k == kind)) {
                continue;
            }
            self.node_method(&mut out, c);
        }
        self.target_methods(&mut out, kind);
        out
    }

    /// The instance's calls as the App's methods (`app.setLanguage("pt")`,
    /// `app.instanceTime()`), made as a node's are. Not those the App has
    /// by hand (its template names them), those that make something (as a
    /// window, through its class), those that ask (its requests), and those
    /// that take a callback: the App owns the instance's, and its handlers
    /// hear what a listener would.
    fn app_methods(&self) -> String {
        let mut out = String::new();
        for c in self.r.commands.iter().filter(|c| {
            c.core
                && c.answer.is_none()
                && !c.name.starts_with("mimiCreate")
                && !APP.contains(&format!("{}(", c.name))
                && !c.params.iter().any(|p| p.base.starts_with("PFN_"))
                && c.params
                    .first()
                    .is_some_and(|p| p.base == "MimiInstance" && !p.pointer())
        }) {
            self.method(&mut out, c, "instance_", "const_cast<App &>(*this)");
        }
        out
    }

    /// A call whose node is followed by an enum whose values say the kinds
    /// that take each (`mimiSetMenu`'s `MimiMenuTarget`): a method per value,
    /// on the classes of its kinds, named for its verb and the value
    /// (`setContextMenu` on every node, `setButtonMenu` on a menu button's
    /// and a split button's) and taking the call's other parameters. A
    /// value no kind takes (`kinds=""`) has none.
    fn target_methods(&self, out: &mut String, kind: &str) {
        for c in self
            .r
            .commands
            .iter()
            // The property families have a setter per property already.
            .filter(|c| {
                c.core
                    && c.answer.is_none()
                    && c.ret == "MimiResult"
                    && !c.name.ends_with("Property")
            })
        {
            let [node, target, rest @ ..] = c.params.as_slice() else {
                continue;
            };
            if node.base != "MimiNode" || node.pointer() || target.pointer() {
                continue;
            }
            let Some(e) = self
                .r
                .enumeration(&target.base)
                .filter(|e| !self.is_bits(e))
            else {
                continue;
            };
            if e.values.iter().all(|v| v.kinds.is_none()) {
                continue;
            }
            let name = c.name.strip_prefix("mimi").expect("mimi…");
            let verb_end = name[1..]
                .find(char::is_uppercase)
                .map_or(name.len(), |i| i + 1);
            let verb = name[..verb_end].to_ascii_lowercase();
            for (value, (cpp_name, c_name)) in e.values.iter().zip(self.value_names(e)) {
                let Some(kinds) = &value.kinds else { continue };
                let all = kinds.iter().any(|k| k == "all");
                if (kind == "all") != all || (!all && !kinds.iter().any(|k| k == kind)) {
                    continue;
                }
                let method = format!("{verb}{}", cpp_name.strip_prefix('e').unwrap_or(&cpp_name));
                let (decls, args) = self.cpp_params(rest);
                let args = ["handle()".to_string(), c_name.clone()]
                    .into_iter()
                    .chain(args)
                    .collect::<Vec<_>>();
                let _ = writeln!(
                    out,
                    "    /** `{cmd}` with `{c_name}`. */\n    Result {method}({decls}) const {{ return detail::check({cmd}({args}), \"{cmd}\"); }}",
                    cmd = c.name,
                    decls = decls.join(", "),
                    args = args.join(", ")
                );
                self.overloads(out, &method, rest);
            }
        }
    }

    fn node_method(&self, out: &mut String, c: &crate::registry::Command) {
        self.method(out, c, "handle()", "app()");
    }

    /// A method for call `c`, on the class whose handle `this` is (a
    /// node's `handle()`, the App's `instance_`), `app` its App.
    fn method(&self, out: &mut String, c: &crate::registry::Command, this: &str, app: &str) {
        let rest = &c.params[1..];
        let name = c.name.strip_prefix("mimi").expect("mimi…");
        // A call that answers yes or no (mimiIsNodeValid): a bool method. One
        // that returns some other value isn't wrapped: only results are
        // checked and thrown.
        if c.ret == "MimiBool32" && rest.is_empty() {
            let method = name[..1].to_ascii_lowercase() + &name[1..];
            let _ = writeln!(
                out,
                "    /** `{0}`. */\n    bool {method}() const {{ return {0}({this}) != MIMI_FALSE; }}",
                c.name
            );
            return;
        }
        if c.ret != "MimiResult" {
            return;
        }
        // The two-call idiom: the array, as a vector. Only one, last; a call
        // with more after it, or two buffers, isn't wrapped.
        if !c.two_calls().is_empty() {
            let Some(cap) = c.last_two_call().map(|cap| cap - 1) else {
                return;
            };
            let array = &rest[cap + 2];
            let (before, ins) = self.cpp_params(&rest[..cap]);
            let method = name
                .strip_prefix("Enumerate")
                .or_else(|| name.strip_prefix("Get"))
                .unwrap_or(name);
            let method = method[..1].to_ascii_lowercase() + &method[1..];
            let pre = if ins.is_empty() {
                String::new()
            } else {
                format!("{}, ", ins.join(", "))
            };
            let (ret, elem, convert) = match array.base.as_str() {
                "char" => (
                    "std::string".to_string(),
                    "char".to_string(),
                    "std::string(items_.data(), count_ ? count_ - 1 : 0)".to_string(),
                ),
                "MimiNode" => (
                    "std::vector<Node>".to_string(),
                    "MimiNode".to_string(),
                    format!(
                        "[&] {{ std::vector<Node> nodes_; for (MimiNode handle_ : items_) nodes_.emplace_back({app}, handle_); return nodes_; }}()"
                    ),
                ),
                other => (
                    format!("std::vector<{other}>"),
                    other.to_string(),
                    "items_".to_string(),
                ),
            };
            let init = self
                .r
                .structure(&elem)
                .and_then(Struct::type_value)
                .map(|ty| {
                    format!("        for (auto &item_ : items_)\n            item_.type = {ty};\n")
                })
                .unwrap_or_default();
            // Both calls are checked: a second that fails gives nothing, as
            // the first does. A string is filled in place, one allocation.
            let (buffer, fill, done) = if array.base == "char" {
                (
                    "std::string items_;".to_string(),
                    "items_.resize(count_);".to_string(),
                    "items_.resize(count_ ? count_ - 1 : 0);\n            return items_;"
                        .to_string(),
                )
            } else {
                (
                    format!("std::vector<{elem}> items_;"),
                    format!("items_.assign(count_, {elem}{{}});"),
                    format!("items_.resize(count_);\n            return {convert};"),
                )
            };
            let _ = writeln!(
                out,
                "    /** `{cmd}`, both calls. */
    {ret} {method}({before}) const
    {{
        uint32_t count_ = 0;
        {buffer}
        for (;;) {{
            MimiResult result_ = {cmd}({this}, {pre}0, &count_, nullptr);
            detail::check(result_, \"{cmd}\");
            if (MIMI_FAILED(result_))
                return {{}};
            {fill}
{init}            result_ = {cmd}({this}, {pre}count_, &count_, items_.data());
            if (result_ == MIMI_ERROR_SIZE_INSUFFICIENT)
                continue;
            detail::check(result_, \"{cmd}\");
            if (MIMI_FAILED(result_))
                return {{}};
            {done}
        }}
    }}",
                cmd = c.name,
                before = before.join(", ")
            );
            return;
        }
        // A getter: its one output, last.
        let getter = rest.last().filter(|p| {
            p.pointer()
                && !p.ty.starts_with("const")
                && p.len.is_none()
                && p.base != "char"
                && p.base != "void"
        });
        let (inputs, output) = match getter {
            Some(o)
                if rest[..rest.len() - 1]
                    .iter()
                    .all(|p| !p.pointer() || p.ty.starts_with("const")) =>
            {
                (&rest[..rest.len() - 1], Some(o))
            }
            _ => (rest, None),
        };
        if output.is_none()
            && rest
                .iter()
                .any(|p| p.pointer() && !p.ty.starts_with("const"))
        {
            return; // outputs it can't give back: the C call stays the way
        }
        let (decls, args) = self.cpp_params(inputs);
        let args = std::iter::once(this.to_string())
            .chain(args)
            .collect::<Vec<_>>();
        if let Some(o) = output {
            let method = name.strip_prefix("Get").unwrap_or(name);
            let method = method[..1].to_ascii_lowercase() + &method[1..];
            // The output, given back: its value in a local of its own name
            // with `_` after, which hides no member or global.
            let value = crate::registry::Decl {
                ty: o.base.clone(),
                ..o.clone()
            };
            let ty = self.cpp_type(&value);
            let (ret, wrap) = if o.base == "MimiNode" {
                ("Node".to_string(), format!("Node({app}, out_)"))
            } else if o.base == "MimiBool32" {
                ("bool".to_string(), "out_ != MIMI_FALSE".to_string())
            } else if ty != o.base {
                (ty.clone(), format!("static_cast<{ty}>(out_)"))
            } else {
                (ty, "out_".to_string())
            };
            // A struct the library fills says which it is, as the app's do.
            let typed = self
                .r
                .structure(&o.base)
                .and_then(Struct::type_value)
                .map(|ty| format!("\n        out_.type = {ty};"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "    /** `{cmd}`. */\n    {ret} {method}({decls}) const\n    {{\n        {base} out_{{}};{typed}\n        detail::check({cmd}({args}, &out_), \"{cmd}\");\n        return {wrap};\n    }}",
                cmd = c.name,
                decls = decls.join(", "),
                base = o.base,
                args = args.join(", ")
            );
        } else {
            let method = name[..1].to_ascii_lowercase() + &name[1..];
            let _ = writeln!(
                out,
                "    /** `{cmd}`. */\n    Result {method}({decls}) const {{ return detail::check({cmd}({args}), \"{cmd}\"); }}",
                cmd = c.name,
                decls = decls.join(", "),
                args = args.join(", ")
            );
            // An array as a vector too, and a string as a std::string.
            self.overloads(out, &method, inputs);
        }
    }

    /// C++ parameters for C ones, and what to pass for each: a node as a
    /// `mimi::Node`, a flag as a `bool`, an enum as its `enum class`, one
    /// struct by reference.
    fn cpp_params(&self, params: &[Decl]) -> (Vec<String>, Vec<String>) {
        let (mut decls, mut args) = (Vec::new(), Vec::new());
        for p in params {
            if p.base == "MimiNode" && !p.pointer() {
                decls.push(format!("const Node &{}", p.name));
                args.push(format!("{}.handle()", p.name));
            } else if p.base == "MimiBool32" && !p.pointer() {
                decls.push(format!("bool {}", p.name));
                args.push(format!("{} ? MIMI_TRUE : MIMI_FALSE", p.name));
            } else if p.pointer()
                && p.len.is_none()
                && p.ty.starts_with("const ")
                && self.r.structure(&p.base).is_some()
            {
                decls.push(format!("const {} &{}", p.base, p.name));
                args.push(format!("&{}", p.name));
            } else {
                let ty = self.cpp_type(p);
                if ty != p.ty && !p.pointer() {
                    decls.push(format!("{ty} {}", p.name));
                    args.push(format!("static_cast<{}>({})", p.ty, p.name));
                } else {
                    decls.push(p.declare(&p.name));
                    args.push(p.name.clone());
                }
            }
        }
        (decls, args)
    }

    /// The C++-typed form of a method on `inputs`, where it takes arrays or
    /// strings: an array and its count as a vector (of `mimi::Node`,
    /// `std::string` or `std::filesystem::path` where it holds those; arrays
    /// that share a count must be the same size), a string as a
    /// `std::string`, a path as a `std::filesystem::path`.
    fn overloads(&self, out: &mut String, method: &str, inputs: &[Decl]) {
        let is_array = |p: &Decl| {
            p.pointer()
                && p.len
                    .as_deref()
                    .is_some_and(|l| inputs.iter().any(|c| c.name == l))
        };
        let counts: Vec<&str> = inputs
            .iter()
            .filter(|p| is_array(p))
            .filter_map(|p| p.len.as_deref())
            .collect();
        if !inputs.iter().any(|p| is_array(p) || p.string()) {
            return;
        }
        let (raw_decls, _) = self.cpp_params(inputs);
        let (mut decls, mut call, mut prep) = (Vec::new(), Vec::new(), String::new());
        for (j, p) in inputs.iter().enumerate() {
            if counts.contains(&p.name.as_str()) {
                // The size of the first array it counts; the others must match.
                let arrays: Vec<&Decl> = inputs
                    .iter()
                    .filter(|a| is_array(a) && a.len.as_deref() == Some(p.name.as_str()))
                    .collect();
                for other in &arrays[1..] {
                    let _ = writeln!(
                        prep,
                        "        if ({0}.size() != {1}.size())\n            return detail::check(MIMI_ERROR_VALIDATION_FAILURE, \"{method}\");",
                        other.name, arrays[0].name
                    );
                }
                call.push(format!("static_cast<uint32_t>({}.size())", arrays[0].name));
            } else if is_array(p) {
                let n = &p.name;
                match p.base.as_str() {
                    "MimiNode" => {
                        decls.push(format!("const std::vector<Node> &{n}"));
                        let _ = writeln!(
                            prep,
                            "        std::vector<MimiNode> {n}_;\n        for (const Node &each_ : {n})\n            {n}_.push_back(each_.handle());"
                        );
                        call.push(format!("{n}_.data()"));
                    }
                    "char" if p.path => {
                        decls.push(format!("const std::vector<std::filesystem::path> &{n}"));
                        let _ = writeln!(
                            prep,
                            "        std::vector<std::string> {n}Api_;\n        std::vector<const char *> {n}_;\n        for (const std::filesystem::path &each_ : {n})\n            {n}Api_.push_back(toApiPath(each_));\n        for (const std::string &each_ : {n}Api_)\n            {n}_.push_back(each_.c_str());"
                        );
                        call.push(format!("{n}_.data()"));
                    }
                    "char" => {
                        decls.push(format!("const std::vector<std::string> &{n}"));
                        let _ = writeln!(
                            prep,
                            "        std::vector<const char *> {n}_;\n        for (const std::string &each_ : {n})\n            {n}_.push_back(each_.c_str());"
                        );
                        call.push(format!("{n}_.data()"));
                    }
                    elem => {
                        decls.push(format!("const std::vector<{elem}> &{n}"));
                        call.push(format!("{n}.data()"));
                    }
                }
            } else if p.string() && p.path {
                decls.push(format!("const std::filesystem::path &{}", p.name));
                call.push(format!("toApiPath({}).c_str()", p.name));
            } else if p.string() {
                decls.push(format!("const std::string &{}", p.name));
                call.push(format!("{}.c_str()", p.name));
            } else {
                decls.push(raw_decls[j].clone());
                call.push(p.name.clone());
            }
        }
        let _ = writeln!(
            out,
            "    Result {method}({}) const\n    {{\n{prep}        return {method}({});\n    }}",
            decls.join(", "),
            call.join(", ")
        );
    }

    /// The core's calls that make a request, as (method, answer event,
    /// whether it's on a node, C++ parameters, call arguments with `{self}`
    /// for the instance or node).
    fn request_calls(&self) -> Vec<RequestCall> {
        let mut calls = Vec::new();
        for c in self
            .r
            .commands
            .iter()
            .filter(|c| c.core && c.answer.is_some())
        {
            let answer = c.answer.as_deref().expect("checked");
            let event = self
                .r
                .structs
                .iter()
                .find(|s| s.type_value() == Some(answer))
                .unwrap_or_else(|| panic!("{}'s answer {answer} is no event", c.name))
                .name
                .clone();
            let on_node = match c.params[0].base.as_str() {
                "MimiInstance" => false,
                "MimiNode" => true,
                other => panic!("{} makes a request from a {other}", c.name),
            };
            let mut params = Vec::new();
            let mut args = vec!["{self}".to_string()];
            for p in &c.params[1..] {
                if p.base == "MimiRequest" && p.pointer() {
                    args.push("{request}".into());
                } else if p.name == "userData" && p.base == "void" {
                    args.push("nullptr".into());
                } else if let Some(s) = self
                    .r
                    .structure(&p.base)
                    .filter(|s| p.pointer() && s.core && self.wrapped(s))
                {
                    params.push((
                        format!("const {} &{}", Self::short(&s.name), p.name),
                        p.name.clone(),
                    ));
                    args.push(format!("{}.c()", p.name));
                } else {
                    params.push((p.declare(&p.name), p.name.clone()));
                    args.push(p.name.clone());
                }
            }
            let method = c.name.strip_prefix("mimi").expect("mimi…");
            let call = RequestCall {
                command: c.name.clone(),
                method: method[..1].to_ascii_lowercase() + &method[1..],
                event,
                on_node,
                kinds: c.params[0].kinds.clone(),
                params,
                args,
                paths: Vec::new(),
            };
            // A form that takes its paths as std::filesystem::path too.
            let paths: Vec<String> = c.params[1..]
                .iter()
                .filter(|p| p.path && p.string())
                .map(|p| p.name.clone())
                .collect();
            if !paths.is_empty() {
                let mut pathed = call.clone();
                for (decl, name) in &mut pathed.params {
                    if paths.contains(name) {
                        *decl = format!("const std::filesystem::path &{name}");
                    }
                }
                pathed.paths = paths;
                calls.push(call);
                calls.push(pathed);
            } else {
                calls.push(call);
            }
        }
        calls
    }

    /// A struct the header wraps (and so has `.c()`).
    fn wrapped(&self, s: &Struct) -> bool {
        (s.type_value().is_some() || s.name.ends_with("Info"))
            && !s.returned_only
            && !s.name.starts_with("MimiEventData")
    }

    /// The App's request methods (in its class) and the definitions after
    /// it: the awaitables, and the node's methods.
    fn requests(&self) -> (String, String) {
        let mut app = String::new();
        let mut defs = String::new();
        for call in self.request_calls() {
            let RequestCall {
                command,
                method,
                event,
                on_node,
                params,
                args,
                paths,
                ..
            } = &call;
            // A path goes in as the API's encoding: converted for the call, and
            // kept by an awaitable until it makes it.
            let args_now: Vec<String> = args
                .iter()
                .map(|a| {
                    if paths.contains(a) {
                        format!("toApiPath({a}).c_str()")
                    } else {
                        a.clone()
                    }
                })
                .collect();
            let args_later: Vec<String> = args
                .iter()
                .map(|a| {
                    if paths.contains(a) {
                        format!("{a}_.c_str()")
                    } else {
                        a.clone()
                    }
                })
                .collect();
            let decls: Vec<&str> = params.iter().map(|(d, _)| d.as_str()).collect();
            let with_f = decls
                .iter()
                .copied()
                .chain(["F f"])
                .collect::<Vec<_>>()
                .join(", ");
            let decls = decls.join(", ");
            let (this, inst) = if *on_node {
                ("handle()", "app().")
            } else {
                ("instance_", "this->")
            };
            // Defined on each class that has it: Node's, or its kinds'.
            let owners: Vec<String> = if !*on_node {
                vec!["App".to_string()]
            } else if applies_all(&call.kinds) {
                vec!["Node".to_string()]
            } else {
                call.kinds
                    .iter()
                    .flatten()
                    .map(|k| camel(k.strip_prefix("MIMI_NODE_KIND_").expect("MIMI_NODE_KIND_")))
                    .collect()
            };
            let call_args = args_now
                .join(", ")
                .replace("{self}", this)
                .replace("{request}", "&request");
            // The callback form. A node's goes through detail::request, as App's
            // request<E> is App's own.
            let deliver = if *on_node {
                format!("detail::request<{event}>(app(), ")
            } else {
                format!("{inst}request<{event}>(")
            };
            let callback = format!(
                "    MimiRequest request = MIMI_NULL_HANDLE;\n    MimiResult result = {command}({call_args});\n    return {deliver}result, request, \"{command}\", std::move(f));\n"
            );
            // The awaitable: what it's called with, copied, as the call is
            // made when it's awaited.
            let captures: Vec<String> = std::iter::once(format!("self = {this}"))
                .chain(params.iter().map(|(_, n)| {
                    if paths.contains(n) {
                        format!("{n}_ = toApiPath({n})")
                    } else {
                        n.clone()
                    }
                }))
                .collect();
            let await_args = args_later
                .join(", ")
                .replace("{self}", "self")
                .replace("{request}", "request");
            let app_ref = if *on_node { "app()" } else { "*this" };
            let awaitable = format!(
                "    return detail::Answer<{event}>({app_ref}, [{caps}](MimiRequest *request) {{ return {command}({await_args}); }}, \"{command}\");\n",
                caps = captures.join(", ")
            );
            let doc = format!(
                "    /** `{command}`: calls `f` with its answer (`const {event} &`) or with nothing, once.\n        Awaited without `f` (C++20), it gives the answer. */\n"
            );
            let konst = if *on_node { " const" } else { "" };
            if *on_node {
                // Declared in its classes, defined once App is complete.
                for owner in &owners {
                    let _ = write!(
                        defs,
                        "template <class F> Request {owner}::{method}({with_f}) const\n{{\n{callback}}}\n"
                    );
                }
            } else {
                let _ = write!(
                    app,
                    "{doc}    template <class F> Request {method}({with_f})\n    {{\n{}    }}\n",
                    callback
                        .replace("\n    ", "\n        ")
                        .replacen("    ", "        ", 1)
                );
                let _ = writeln!(
                    app,
                    "#if MIMI_HPP_COROUTINES\n    detail::Answer<{event}> {method}({decls});\n#endif"
                );
            }
            for owner in &owners {
                let _ = write!(
                    defs,
                    "#if MIMI_HPP_COROUTINES\ninline detail::Answer<{event}> {owner}::{method}({decls}){konst}\n{{\n{awaitable}}}\n#endif\n"
                );
            }
        }
        (app, defs)
    }

    /// The request methods of a kind's class (`all`: Node's), declared in it, as `kinds=`
    /// says: `captureWindow` on a window's.
    fn node_requests(&self, kind: &str) -> String {
        let mut out = String::new();
        for call in self
            .request_calls()
            .into_iter()
            .filter(|c| c.on_node && kinds_take(&c.kinds, kind))
        {
            let decls: Vec<&str> = call.params.iter().map(|(d, _)| d.as_str()).collect();
            let with_f = decls
                .iter()
                .copied()
                .chain(["F f"])
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(
                out,
                "    /** `{0}`: calls `f` with its answer (`const {1} &`) or with nothing, once.\n        Awaited without `f` (C++20), it gives the answer. */\n    template <class F> Request {2}({with_f}) const;\n#if MIMI_HPP_COROUTINES\n    detail::Answer<{1}> {2}({3}) const;\n#endif",
                call.command,
                call.event,
                call.method,
                decls.join(", ")
            );
        }
        out
    }

    /// `mimi::Canvas`: the calls that take a `MimiCanvas` first, as its
    /// methods, valid while a draw callback runs.
    fn canvas(&mut self) {
        let name = self.name("Canvas");
        let mut body = String::new();
        for c in self
            .r
            .commands
            .iter()
            .filter(|c| c.core && c.params.first().is_some_and(|p| p.base == "MimiCanvas"))
        {
            let method = c.name.strip_prefix("mimiCanvas").expect("mimiCanvas…");
            let method = method[..1].to_ascii_lowercase() + &method[1..];
            let rest = &c.params[1..];
            // A single struct by pointer is a reference in C++.
            let by_ref = |d: &Decl| {
                d.pointer()
                    && d.len.is_none()
                    && d.ty.starts_with("const ")
                    && self.r.structure(&d.base).is_some()
            };
            let decls: Vec<String> = rest
                .iter()
                .map(|d| {
                    if by_ref(d) {
                        format!("const {} &{}", d.base, d.name)
                    } else {
                        d.declare(&d.name)
                    }
                })
                .collect();
            let names: Vec<String> = std::iter::once("canvas_".to_string())
                .chain(rest.iter().map(|d| {
                    if by_ref(d) {
                        format!("&{}", d.name)
                    } else {
                        d.name.clone()
                    }
                }))
                .collect();
            let _ = writeln!(
                body,
                "    /** `{0}`. */\n    Result {method}({1}) const {{ return detail::check({0}({2}), \"{0}\"); }}",
                c.name,
                decls.join(", "),
                names.join(", ")
            );
            // An array and its count as a vector too.
            if rest.len() >= 2 && rest[1].len.as_deref() == Some(rest[0].name.as_str()) {
                let elem = &rest[1].base;
                let others = &rest[2..];
                let decls: Vec<String> =
                    std::iter::once(format!("const std::vector<{elem}> &{}", rest[1].name))
                        .chain(others.iter().map(|d| d.declare(&d.name)))
                        .collect();
                let args: Vec<String> = [format!(
                    "static_cast<uint32_t>({0}.size()), {0}.data()",
                    rest[1].name
                )]
                .into_iter()
                .chain(others.iter().map(|d| d.name.clone()))
                .collect();
                let _ = writeln!(
                    body,
                    "    Result {method}({}) const {{ return {method}({}); }}",
                    decls.join(", "),
                    args.join(", ")
                );
            }
        }
        self.line(format!(
            "/** A drawn widget's canvas while its draw callback runs: a handle, gone when it returns. */\nclass {name} {{\npublic:\n    explicit {name}(MimiCanvas canvas) : canvas_(canvas) {{}}\n    MimiCanvas handle() const noexcept {{ return canvas_; }}\n{body}\nprivate:\n    MimiCanvas canvas_;\n}};\n"
        ));
    }

    /// An event any node can send: of every kind, or turned on by a call or
    /// a property every node takes.
    fn event_for_all(&self, e: &Struct) -> bool {
        applies_all(&e.kinds)
            || e.enabled_by.iter().any(|by| {
                by.starts_with("mimi") || self.property(by).is_some_and(|p| applies_all(&p.kinds))
            })
    }

    fn sent_by(&self, e: &Struct, kind: &str) -> bool {
        applies_to(&e.kinds, kind)
            || e.enabled_by.iter().any(|by| {
                self.property(by)
                    .is_some_and(|p| applies_to(&p.kinds, kind))
            })
    }

    fn property(&self, name: &str) -> Option<crate::registry::Value> {
        self.r
            .enums
            .iter()
            .filter(|e| e.name.ends_with("Property"))
            .flat_map(|e| e.values.iter())
            .find(|v| v.name == name)
            .cloned()
    }

    fn setter(&self, out: &mut String, s: &Setter, class: &str) {
        let method = format!("set{}", s.name.strip_prefix("mimiSet").expect("mimiSet…"));
        let p = &s.params;
        let call = |args: &str| {
            format!(
                "detail::check({0}(handle(), {1}, {args}), \"{0}\")",
                s.command.name, s.property.name
            )
        };
        let _ = writeln!(out, "    /** `{}`. */", s.property.name);
        if p.len() == 1 && p[0].string() {
            let _ = writeln!(
                out,
                "    Result {method}(const char *value) const {{ return {}; }}",
                call("value")
            );
            let _ = writeln!(
                out,
                "    Result {method}(const std::string &value) const {{ return {method}(value.c_str()); }}"
            );
            // A path property: as a std::filesystem::path too.
            if s.property.path {
                let _ = writeln!(
                    out,
                    "    Result {method}(const std::filesystem::path &value) const {{ return {method}(toApiPath(value).c_str()); }}"
                );
            }
        } else if p.len() == 1 && p[0].base == "MimiBool32" {
            let _ = writeln!(
                out,
                "    Result {method}(bool value) const {{ return {}; }}",
                call("value ? MIMI_TRUE : MIMI_FALSE")
            );
        } else if p.len() == 1 && s.family == "Enum" {
            let en = Self::short(&p[0].base);
            let _ = writeln!(
                out,
                "    Result {method}({en} value) const {{ return {}; }}",
                call("static_cast<int32_t>(value)")
            );
        } else if p.len() == 2
            && p[1].len.as_deref() == Some(p[0].name.as_str())
            && p[1].base == "char"
        {
            let _ = writeln!(
                out,
                "    Result {method}(uint32_t count, const char *const *values) const {{ return {}; }}",
                call("count, values")
            );
            let _ = writeln!(
                out,
                "    Result {method}(const std::vector<std::string> &values) const\n    {{\n        std::vector<const char *> c;\n        c.reserve(values.size());\n        for (const std::string &v : values)\n            c.push_back(v.c_str());\n        return {method}(static_cast<uint32_t>(c.size()), c.data());\n    }}"
            );
        } else {
            let decls: Vec<String> = p.iter().map(|d| d.declare(&d.name)).collect();
            let names: Vec<String> = p.iter().map(|d| d.name.clone()).collect();
            let _ = writeln!(
                out,
                "    Result {method}({}) const {{ return {}; }}",
                decls.join(", "),
                call(&names.join(", "))
            );
        }
        let _ = class;
    }

    fn event_method(&self, out: &mut String, e: &Struct, class: &str) {
        let short = e.name.strip_prefix("MimiEventData").expect("checked");
        let _ = writeln!(
            out,
            "    /** Calls `f` on `{0}` from this node, with the event or with nothing; replaces the one before. */\n    template <class F> const {class} &on{short}(F f) const {{ listen<{0}>(std::move(f)); return *this; }}",
            e.name
        );
    }

    fn create(&self, out: &mut String, kind: &crate::registry::Value, class: &str) {
        let Some(create) = kind.create.as_deref() else {
            return;
        };
        if create == "extension" {
            return;
        }
        let command = self
            .r
            .command(create)
            .unwrap_or_else(|| panic!("{create}"))
            .clone();
        let info = self
            .r
            .structure(&command.params[1].base)
            .expect("a create info")
            .clone();
        let outs = &command.params[3..];
        if create == "mimiCreateNode" {
            if kind.text.is_some() {
                let _ = writeln!(
                    out,
                    "    static {class} create(const Node &parent, const char *text = nullptr, const Layout &layout = Layout())\n    {{\n        return {class}(parent.app(), detail::createNode(parent, kind, text, layout));\n    }}\n    static {class} create(const Node &parent, const std::string &text, const Layout &layout = Layout())\n    {{\n        return create(parent, text.c_str(), layout);\n    }}"
                );
            } else {
                let _ = writeln!(
                    out,
                    "    static {class} create(const Node &parent, const Layout &layout = Layout())\n    {{\n        return {class}(parent.app(), detail::createNode(parent, kind, nullptr, layout));\n    }}"
                );
            }
            return;
        }
        let info_class = Self::short(&info.name);
        // Out parameters after the first: kept, with an accessor each.
        let mut extra_decl = String::new();
        let mut extra_args = String::new();
        let mut keep = String::new();
        for o in outs {
            let _ = writeln!(
                extra_decl,
                "        MimiNode {0} = MIMI_NULL_HANDLE;",
                o.name
            );
            let _ = write!(extra_args, ", &{}", o.name);
            let _ = writeln!(keep, "        made.{0}_ = {0};", o.name);
            let _ = writeln!(
                out,
                "    /** What `{}` made with it. */\n    {2} {1}() const {{ return {2}(app(), {1}_); }}",
                command.name,
                o.name,
                kind_class(o)
            );
        }
        if info.member("parent").is_some() {
            let _ = writeln!(
                out,
                "    static {class} create(const Node &parent, {info_class} info = {{}}, const Layout &layout = Layout())
    {{
        info.parent = parent.handle();
        MimiNode node = MIMI_NULL_HANDLE;
{extra_decl}        MimiResult result = {cmd}(detail::instanceOf(parent), info.c(), &node{extra_args});
        detail::check(result, \"{cmd}\");
        if (MIMI_FAILED(result))
            return {class}();
        {class} made(parent.app(), node);
{keep}        if (!layout.empty())
            made.setLayout(layout);
        return made;
    }}",
                cmd = command.name
            );
            // A callback the create info takes, as a C++ callable.
            for m in &info.members {
                let Some((holder, trampoline, field, takes, doc)) = callback_adapter(&m.base)
                else {
                    continue;
                };
                let _ = writeln!(
                    out,
                    "    /** Made with `{f}` as its `{member}`: {doc}. It's kept until the node is destroyed,
        and takes the create info's `userData`. */
    template <class F, std::enable_if_t<std::is_invocable_v<F &, {takes}>, int> = 0>
    static {class} create(const Node &parent, F {f}, {info_class} info = {{}}, const Layout &layout = Layout())
    {{
        auto callback = std::make_unique<detail::{holder}>();
        callback->app = &parent.app();
        callback->{field} = std::move({f});
        info.{member} = &detail::{trampoline};
        info.userData = callback.get();
        // Kept before the layout is set, which can throw: the node points to
        // the callback from the moment it's made.
        {class} made = create(parent, info);
        if (made) {{
            detail::keep(parent.app(), made.handle(), \"{pfn}\", std::move(callback));
            if (!layout.empty())
                made.setLayout(layout);
        }}
        return made;
    }}",
                    f = field,
                    member = m.name,
                    pfn = m.base
                );
            }
        } else {
            let _ = writeln!(
                out,
                "    static {class} create(App &app, const {info_class} &info = {{}})
    {{
        MimiNode node = MIMI_NULL_HANDLE;
{extra_decl}        MimiResult result = {cmd}(detail::appInstance(app), info.c(), &node{extra_args});
        detail::check(result, \"{cmd}\");
        if (MIMI_FAILED(result))
            return {class}();
        {class} made(app, node);
{keep}        return made;
    }}",
                cmd = command.name
            );
        }
        if !outs.is_empty() {
            out.push_str("private:\n");
            for o in outs {
                let _ = writeln!(out, "    MimiNode {}_ = MIMI_NULL_HANDLE;", o.name);
            }
            out.push_str("public:\n");
        }
    }
}

/// The class of a node output: its kind's, where the registry says it's
/// always one (`kind=`), else `Node`.
fn kind_class(output: &Decl) -> String {
    output
        .kind
        .as_deref()
        .and_then(|k| k.strip_prefix("MIMI_NODE_KIND_"))
        .map(camel)
        .unwrap_or_else(|| "Node".to_string())
}

/// The C++ form of a callback a create info takes: (its holder in
/// `detail`, the trampoline, the holder's field, what the callable takes,
/// what it does).
fn callback_adapter(
    pfn: &str,
) -> Option<(
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
)> {
    match pfn {
        "PFN_mimiBuildRowCallback" => Some((
            "RowCallback",
            "buildRow",
            "build",
            "Node, MimiRowKey",
            "it builds each row, given the row's container and key",
        )),
        "PFN_mimiBuildCellCallback" => Some((
            "CellCallback",
            "buildCell",
            "build",
            "Node, MimiRowKey, uint32_t",
            "it builds each cell, given the cell's container, its row's key and its column",
        )),
        "PFN_mimiDrawCallback" => Some((
            "DrawCallback",
            "draw",
            "draw",
            "Canvas, MimiExtent2Df",
            "it draws the widget on the canvas, at its size",
        )),
        _ => None,
    }
}

/// A call that makes a request (`Gen::request_calls`).
#[derive(Clone)]
struct RequestCall {
    command: String,
    method: String,
    event: String,
    on_node: bool,
    /// For a node's: the kinds its node takes (`kinds=`), whose classes have it.
    kinds: Option<Vec<String>>,
    params: Vec<(String, String)>,
    args: Vec<String>,
    /// The parameters this form takes as `std::filesystem::path`.
    paths: Vec<String>,
}

/// Whether a class has what `kinds` names: Node's (`all`) has what every kind takes, a
/// kind's what names it.
fn kinds_take(kinds: &Option<Vec<String>>, kind: &str) -> bool {
    if kind == "all" {
        applies_all(kinds)
    } else {
        !applies_all(kinds) && applies_to(kinds, kind)
    }
}

fn applies_all(kinds: &Option<Vec<String>>) -> bool {
    kinds.as_ref().is_some_and(|k| k.iter().any(|k| k == "all"))
}

fn applies_to(kinds: &Option<Vec<String>>, kind: &str) -> bool {
    kinds.as_ref().is_some_and(|k| k.iter().any(|k| k == kind))
}

const PREAMBLE: &str = r#"/* C++ over mitsuami's C API, as Vulkan-Hpp is to Vulkan: header-only, C++17 (designated
   initialisers with C++20). Generated by libmitsuami from the registry: don't edit.

       mimi::App app{{.id = "com.example.Counter", .name = "Counter"}};
       app.onReady([&] {
           auto window = app.window({.title = "Counter", .size = {320, 0}});
           auto column = window.addColumn(mimi::Layout{}.gap(mimi::Spacing::eMd));
           auto label = column.addText("Not clicked yet");
           column.addButton("Click me").onClicked([&clicks, label] {
               label.setText("Clicked " + std::to_string(++clicks) + " times");
           });
       });
       return app.run();

   Node handles own nothing and are copied freely: the tree owns its nodes. The App owns the
   instance and its event callback, and keeps each node's handlers until NODE_DESTROYED.
   A failed call throws mimi::Error; with MIMI_HPP_NO_EXCEPTIONS defined, its Result is
   returned instead (and a failed create gives a null node), and the debug messenger says why. */

#ifndef MITSUAMI_HPP
#define MITSUAMI_HPP

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <filesystem>
#include <functional>
#include <chrono>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <unordered_map>
#include <utility>
#include <vector>

#include <mitsuami/mitsuami.h>

// Requests are awaitable where the compiler has coroutines (C++20).
#if !defined(MIMI_HPP_COROUTINES)
#if defined(__cpp_impl_coroutine) && defined(__has_include)
#if __has_include(<coroutine>)
#define MIMI_HPP_COROUTINES 1
#endif
#endif
#endif
#if MIMI_HPP_COROUTINES
#include <coroutine>
#endif

#if !(__cplusplus >= 201703L || (defined(_MSVC_LANG) && _MSVC_LANG >= 201703L))
#error "mitsuami.hpp needs C++17"
#endif

namespace mimi {

/** A path as the C API takes it, in the platform's own encoding: on Unix its bytes, on Windows
    WTF-8 (UTF-8 that keeps a lone surrogate of UTF-16). For a create info's path fields, whose
    string must live as long as the struct. */
inline std::string toApiPath(const std::filesystem::path &path)
{
#if defined(_WIN32)
    const std::wstring &utf16 = path.native();
    std::string out;
    out.reserve(utf16.size());
    for (std::size_t i = 0; i < utf16.size(); ++i) {
        std::uint32_t c = static_cast<std::uint16_t>(utf16[i]);
        if (c >= 0xD800 && c <= 0xDBFF && i + 1 < utf16.size()) {
            std::uint32_t low = static_cast<std::uint16_t>(utf16[i + 1]);
            if (low >= 0xDC00 && low <= 0xDFFF) {
                c = 0x10000 + ((c - 0xD800) << 10) + (low - 0xDC00);
                ++i;
            }
        }
        if (c < 0x80) {
            out += static_cast<char>(c);
        } else if (c < 0x800) {
            out += static_cast<char>(0xC0 | (c >> 6));
            out += static_cast<char>(0x80 | (c & 0x3F));
        } else if (c < 0x10000) {
            out += static_cast<char>(0xE0 | (c >> 12));
            out += static_cast<char>(0x80 | ((c >> 6) & 0x3F));
            out += static_cast<char>(0x80 | (c & 0x3F));
        } else {
            out += static_cast<char>(0xF0 | (c >> 18));
            out += static_cast<char>(0x80 | ((c >> 12) & 0x3F));
            out += static_cast<char>(0x80 | ((c >> 6) & 0x3F));
            out += static_cast<char>(0x80 | (c & 0x3F));
        }
    }
    return out;
#else
    return path.native();
#endif
}

/** A path the C API gave, in the platform's own encoding (see toApiPath); NULL: empty. */
inline std::filesystem::path fromApiPath(const char *path)
{
    if (!path)
        return {};
#if defined(_WIN32)
    std::wstring utf16;
    const unsigned char *s = reinterpret_cast<const unsigned char *>(path);
    while (*s) {
        std::uint32_t c = *s++;
        int more = c >= 0xF0 ? 3 : c >= 0xE0 ? 2 : c >= 0xC0 ? 1 : 0;
        c = more == 3 ? c & 0x07 : more == 2 ? c & 0x0F : more == 1 ? c & 0x1F : c;
        for (; more > 0 && (*s & 0xC0) == 0x80; --more)
            c = (c << 6) | (*s++ & 0x3F);
        if (more > 0)
            c = 0xFFFD;
        if (c >= 0x10000) {
            c -= 0x10000;
            utf16 += static_cast<wchar_t>(0xD800 + (c >> 10));
            utf16 += static_cast<wchar_t>(0xDC00 + (c & 0x3FF));
        } else {
            utf16 += static_cast<wchar_t>(c);
        }
    }
    return std::filesystem::path(utf16);
#else
    return std::filesystem::path(std::string(path));
#endif
}

namespace detail {
/** The integer type of a C API enum, whether its header declares it an enum or, with its
    values apart, an integer type (`typedef int32_t MimiNodeKind`). */
template <class T, bool = std::is_enum_v<T>> struct Integer {
    using type = std::underlying_type_t<T>;
};
template <class T> struct Integer<T, false> {
    using type = T;
};
template <class T> using IntegerOf = typename Integer<T>::type;
} // namespace detail

template <class Bits> struct FlagTraits {
    static constexpr bool isBitmask = false;
};

/** A mask of `Bits`, laid out as the C API's 64-bit flags. */
template <class Bits> class Flags {
public:
    constexpr Flags() noexcept = default;
    constexpr Flags(Bits bit) noexcept : mask_(static_cast<MimiFlags64>(bit)) {}
    constexpr explicit Flags(MimiFlags64 mask) noexcept : mask_(mask) {}
    constexpr explicit operator bool() const noexcept { return mask_ != 0; }
    constexpr operator MimiFlags64() const noexcept { return mask_; }
    constexpr Flags operator|(Flags o) const noexcept { return Flags(mask_ | o.mask_); }
    constexpr Flags operator&(Flags o) const noexcept { return Flags(mask_ & o.mask_); }
    constexpr Flags operator^(Flags o) const noexcept { return Flags(mask_ ^ o.mask_); }
    constexpr Flags &operator|=(Flags o) noexcept { mask_ |= o.mask_; return *this; }
    constexpr Flags &operator&=(Flags o) noexcept { mask_ &= o.mask_; return *this; }
    constexpr bool operator==(Flags o) const noexcept { return mask_ == o.mask_; }
    constexpr bool operator!=(Flags o) const noexcept { return mask_ != o.mask_; }

private:
    MimiFlags64 mask_ = 0;
};

template <class Bits, std::enable_if_t<FlagTraits<Bits>::isBitmask, int> = 0>
constexpr Flags<Bits> operator|(Bits a, Bits b) noexcept { return Flags<Bits>(a) | b; }
template <class Bits, std::enable_if_t<FlagTraits<Bits>::isBitmask, int> = 0>
constexpr Flags<Bits> operator&(Bits a, Bits b) noexcept { return Flags<Bits>(a) & b; }

/** An event's `MimiStructureType`, for `on<E>`. */
template <class E> struct EventTraits;

"#;

const RESULT: &str = r#"/** A failed call: its result, and the function that returned it. */
class Error : public std::runtime_error {
public:
    Error(Result result, const char *function)
        : std::runtime_error(std::string(function) + ": " + name(result)), result_(result)
    {
    }
    Result result() const noexcept { return result_; }

    static std::string name(Result result)
    {
        char text[MIMI_MAX_RESULT_STRING_SIZE] = {};
        if (MIMI_FAILED(mimiResultToString(static_cast<MimiResult>(result), text)))
            return "MimiResult " + std::to_string(static_cast<int>(result));
        return text;
    }

private:
    Result result_;
};

namespace detail {
/** `result`, after throwing it if it failed (unless MIMI_HPP_NO_EXCEPTIONS). */
inline Result check(MimiResult result, const char *function)
{
#if !defined(MIMI_HPP_NO_EXCEPTIONS)
    if (MIMI_FAILED(result))
        throw Error(static_cast<Result>(result), function);
#else
    (void)function;
#endif
    return static_cast<Result>(result);
}
} // namespace detail

"#;

const NODE_HEAD: &str = r#"class App;
class Node;
class Request;

namespace detail {
using Handler = std::function<void(const MimiEventDataBaseHeader *)>;
/** A handler as the App keeps it: shared, so an event holds it while it runs (it may replace
    or remove itself) for a count, not a copy of what it captured. */
using Kept = std::shared_ptr<const Handler>;
inline MimiInstance instanceOf(const Node &node);
inline MimiInstance appInstance(const App &app);
inline MimiNode createNode(const Node &parent, MimiNodeKind kind, const char *text, const Layout &layout);

/** A node's callback in C++, kept by its App until the node is destroyed: the C callback's
    `userData` points to it. */
struct Callback {
    App *app = nullptr;
    virtual ~Callback() = default;
};
struct RowCallback : Callback {
    std::function<void(Node row, MimiRowKey key)> build;
};
struct CellCallback : Callback {
    std::function<void(Node cell, MimiRowKey key, uint32_t column)> build;
};
struct DrawCallback : Callback {
    std::function<void(Canvas canvas, MimiExtent2Df size)> draw;
};
/** A callback the library calls on a node as `(MimiNode, A..., void *userData)`, as a callable
    taking the `Node` and the rest: what an extension's `set` keeps (`node.set<T>(f)`). */
template <class... A> struct NodeCallback : Callback {
    std::function<void(Node node, A... args)> f;
    static void run(MimiNode node, A... args, void *userData);
};
inline void buildRow(MimiNode list, MimiNode row, MimiRowKey key, void *userData);
inline void buildCell(MimiNode table, MimiNode cell, MimiRowKey key, uint32_t column, void *userData);
inline void draw(MimiNode node, MimiCanvas canvas, MimiExtent2Df size, void *userData);
/** Keeps a node's callback of one type (`slot`, its C type's name) until the node is
    destroyed, freeing the one it replaces; `forget` frees it now. */
inline void keep(App &app, MimiNode node, const char *slot, std::unique_ptr<Callback> callback);
inline void forget(App &app, MimiNode node, const char *slot);
template <class F> void guarded(App &app, F &&f) noexcept;
/** `f` as a handler for `E`: called with the event if it takes one, else with nothing. (MSVC
    calls the event unused when it's discarded.) */
template <class E, class F> Handler handler(F f)
{
    return [f = std::move(f)]([[maybe_unused]] const MimiEventDataBaseHeader *event) mutable {
        if constexpr (std::is_invocable_v<F &, const E &>) {
            // Read as E only when it is one: an answer of another type isn't.
            if (event->type == EventTraits<E>::type)
                f(*reinterpret_cast<const E *>(event));
        } else {
            f();
        }
    };
}

#if MIMI_HPP_COROUTINES
/** Where an exception escaping a mimi::Task waits for the App to rethrow it. */
inline std::exception_ptr &taskException()
{
    thread_local std::exception_ptr escaped;
    return escaped;
}

/** A request, awaited: `co_await app.showAlert(info)` makes it and resumes with its answer. */
template <class E> class Answer;
/** What a co_await on an Answer waits with: the call is made as it suspends. */
template <class E> class Awaiter {
public:
    bool await_ready() const noexcept { return false; }
    bool await_suspend(std::coroutine_handle<> resume);
    E await_resume();

private:
    friend class Answer<E>;
    Awaiter(App &app, std::function<MimiResult(MimiRequest *)> start, const char *function)
        : app_(&app), start_(std::move(start)), function_(function)
    {
    }
    App *app_;
    std::function<MimiResult(MimiRequest *)> start_;
    const char *function_;
    MimiResult result_ = MIMI_SUCCESS;
    E answer_{};
    Request *request_ = nullptr;
};
/** A request to await where it's made: `co_await app.showAlert(info)`. Its call is made as
    the coroutine suspends, with what it was given, so it isn't kept to await later (what
    it points to may be gone by then): an Answer in a variable doesn't co_await. */
template <class E> class [[nodiscard]] Answer {
public:
    Answer(App &app, std::function<MimiResult(MimiRequest *)> start, const char *function)
        : awaiter_(app, std::move(start), function)
    {
    }
    /** Writes the request's handle to `request` as it's made, so code elsewhere (a timer,
        another handler) can cancel it while this awaits; empty again once the answer
        comes. `request` must outlive the co_await:
            mimi::Request alert;
            auto answer = co_await app.showAlert(info).withRequest(alert); */
    Answer &&withRequest(Request &request) &&
    {
        awaiter_.request_ = &request;
        return std::move(*this);
    }
    Awaiter<E> operator co_await() && { return std::move(awaiter_); }

private:
    Awaiter<E> awaiter_;
};
#endif
} // namespace detail

/** A request while it waits for its answer: a handle that owns nothing. Its handler (or the
    coroutine awaiting it) has the one answer, which ends it. */
class Request {
public:
    Request() = default;
    explicit Request(MimiRequest request) : request_(request) {}
    MimiRequest handle() const noexcept { return request_; }
    explicit operator bool() const noexcept { return request_ != MIMI_NULL_HANDLE; }
    /** Hurries its answer, as cancelled (and takes down what it shows). */
    Result cancel() const { return detail::check(mimiCancelRequest(request_), "mimiCancelRequest"); }

private:
    MimiRequest request_ = MIMI_NULL_HANDLE;
};

namespace detail {
/** Keeps `f` as the handler of a request's one answer, `E`: what an extension's request
    calls, as the core's do. */
template <class E, class F> Request request(App &app, MimiResult result, MimiRequest made, const char *function, F f);
} // namespace detail

#if MIMI_HPP_COROUTINES
/** A coroutine that starts at once and that nothing waits for: a handler can be one, to await
    requests. An exception escaping it ends the loop, and App::run() throws it. */
struct Task {
    struct promise_type {
        Task get_return_object() noexcept { return {}; }
        std::suspend_never initial_suspend() noexcept { return {}; }
        std::suspend_never final_suspend() noexcept { return {}; }
        void return_void() noexcept {}
        void unhandled_exception() noexcept
        {
#if !defined(MIMI_HPP_NO_EXCEPTIONS)
            detail::taskException() = std::current_exception();
#endif
        }
    };
};
#endif

"#;

const NODE_CLASS_HEAD: &str = r#"/** A node: a handle that owns nothing, copied freely, as `vk::Device` is. The tree owns the
    node, and its App the handlers set on it, until it's destroyed. Every kind's class is one,
    with that kind's setters and events; this one has what every kind takes. */
class Node {
public:
    Node() = default;
    Node(App &app, MimiNode node) : app_(&app), node_(node) {}

    MimiNode handle() const noexcept { return node_; }
    App &app() const noexcept { return *app_; }
    explicit operator bool() const noexcept { return node_ != MIMI_NULL_HANDLE; }
    bool operator==(const Node &o) const noexcept { return node_ == o.node_; }
    bool operator!=(const Node &o) const noexcept { return node_ != o.node_; }

    /** Makes a `T` last in this node: `column.add<mimi::Button>("Save")`. */
    template <class T, class... Args> T add(Args &&...args) const { return T::create(*this, std::forward<Args>(args)...); }

    Result setLayout(const Layout &layout) const { return detail::check(mimiSetLayout(node_, &layout.info()), "mimiSetLayout"); }
    /** Destroys the node and what's in it; each sends NODE_DESTROYED. */
    Result destroy() const { return detail::check(mimiDestroyNode(node_), "mimiDestroyNode"); }

    /** Calls `f` on `E` from this node, with the event or with nothing; replaces the one before. */
    template <class E, class F> const Node &on(F f) const { listen<E>(std::move(f)); return *this; }
    /** Sets an extension's `T` on this node, as its `T::set(node, args...)` says: a platform's
        tweak, `node.set<T>(f)`, kept until the node is destroyed. */
    template <class T, class... Args> Result set(Args &&...args) const { return T::set(*this, std::forward<Args>(args)...); }

"#;

const NODE_CLASS_TAIL: &str = r#"
protected:
    template <class E, class F> void listen(F f) const;

private:
    App *app_ = nullptr;
    MimiNode node_ = MIMI_NULL_HANDLE;
};

"#;

const APP: &str = r#"class Timer;

/** The app: owns the instance, its event callback and the handlers. Neither copied nor moved,
    as the instance calls back into it. */
class App {
public:
    using MessageCallback = std::function<void(DebugMessageSeverityFlags, const MimiDebugMessengerCallbackData &)>;

    /** Prints the library's warnings and errors to stderr: the default messenger. */
    static void printMessage(DebugMessageSeverityFlags, const MimiDebugMessengerCallbackData &data)
    {
        std::fprintf(stderr, "mitsuami: %s: %s\n", data.functionName ? data.functionName : "", data.message);
    }

    /** Makes the instance, with `info.apiVersion` this header's if it's 0, and the extensions
        named enabled. */
    explicit App(ApplicationInfo info, MessageCallback onMessage = printMessage,
                 const std::vector<const char *> &extensions = {})
        : App(InstanceCreateInfo()
                  .setApplicationInfo(info)
                  .setEnabledExtensionCount(static_cast<uint32_t>(extensions.size()))
                  .setEnabledExtensionNames(extensions.data()),
              std::move(onMessage))
    {
    }

    /** Makes the instance from all of its create info: its flags (`eEmbedded`, for a host
        that owns the loop, with `eRunsWithoutWindows` if it has no window when the instance
        is ready, as an embedded instance without one ends then), icon and extensions. The event callback and its `userData` are
        the App's, whatever `info` says, and `applicationInfo.apiVersion` is this header's if
        it's 0. */
    explicit App(const InstanceCreateInfo &info, MessageCallback onMessage = printMessage)
        : onMessage_(std::move(onMessage))
    {
        MimiDebugMessengerCreateInfo messenger{};
        messenger.type = MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO;
        messenger.next = info.next;
        messenger.pfnUserCallback = &App::messageCallback;
        messenger.userData = this;
        MimiInstanceCreateInfo create = info;
        create.next = onMessage_ ? &messenger : info.next;
        if (create.applicationInfo.apiVersion == 0)
            create.applicationInfo.apiVersion = MIMI_CURRENT_API_VERSION;
        create.pfnEventCallback = &App::eventCallback;
        create.userData = this;
        embedded_ = (create.flags & MIMI_INSTANCE_CREATE_EMBEDDED_BIT) != 0;
        detail::check(mimiCreateInstance(&create, &instance_), "mimiCreateInstance");
    }
    /** Destroys the instance. If its run hasn't ended, the requests still waiting get their
        answer then, cancelled, and their handlers run (an awaiting coroutine resumes): the
        App is whole until this returns. An exception a handler throws here is lost, as
        there's no run() left to throw it from. */
    ~App()
    {
        mimiDestroyInstance(instance_);
        // What the handlers hold (a Timer they captured, say) goes now, with the App whole,
        // and finds it ended: it touches neither the library nor a map being destroyed.
        ended_ = true;
        timers_.clear();
        requests_.clear();
        handlers_.clear();
        nodes_.clear();
        callbacks_.clear();
    }
    App(const App &) = delete;
    App &operator=(const App &) = delete;

    MimiInstance handle() const noexcept { return instance_; }
    explicit operator bool() const noexcept { return instance_ != MIMI_NULL_HANDLE; }

    /** Calls `f` once the instance is ready for windows. */
    template <class F> App &onReady(F f) { return on<MimiEventDataInstanceReady>(std::move(f)); }
    /** Calls `f` on every `E`, whatever it's about, after the handlers of its node. */
    template <class E, class F> App &on(F f)
    {
        handlers_[EventTraits<E>::type] = std::make_shared<const detail::Handler>(detail::handler<E>(std::move(f)));
        return *this;
    }

    /** Makes a window. */
    Window window(const WindowCreateInfo &info = {}) { return Window::create(*this, info); }

    /** Calls `f` after `intervalMilliseconds`, and each interval after with REPEAT; it stops
        with the Timer it gives. */
    template <class F> Timer timer(uint32_t intervalMilliseconds, F f, TimerCreateFlags flags = {});

/*@APP_METHODS@*/
/*@APP_REQUESTS@*/
    /** Runs the loop until the app exits: 0, or 1 if it failed (with MIMI_HPP_NO_EXCEPTIONS;
        else that throws, as does a handler's exception, rethrown here). */
    int run()
    {
        MimiResult result = mimiRunInstance(instance_);
        // Its timers ended with it.
        ended_ = true;
        timers_.clear();
#if !defined(MIMI_HPP_NO_EXCEPTIONS)
        if (pending_) {
            std::exception_ptr pending = pending_;
            pending_ = nullptr;
            std::rethrow_exception(pending);
        }
#endif
        detail::check(result, "mimiRunInstance");
        return MIMI_FAILED(result) ? 1 : 0;
    }
    Result requestExit() const { return detail::check(mimiRequestExit(instance_), "mimiRequestExit"); }

    /** Waits forever, as a timeout of pumpEvents. */
    static constexpr std::chrono::nanoseconds waitForever{-1};

    /** An embedded instance's loop, turned from the host's: what's ready, after waiting up to
        `timeout` for something to be (zero: not at all; waitForever: as long as it takes;
        else whole milliseconds, rounded up), calling the handlers from inside. Result::eTimeoutExpired if nothing came. A handler's
        exception ends the app, as in run(), and is thrown here. A host that runs the
        platform's own loop (a GTK, Qt or AppKit app) calls nothing: the handlers are called
        as it turns. */
    Result pumpEvents(std::chrono::nanoseconds timeout = std::chrono::nanoseconds::zero())
    {
        MimiResult result = mimiPumpEvents(instance_, static_cast<int64_t>(timeout.count()));
#if !defined(MIMI_HPP_NO_EXCEPTIONS)
        if (pending_) {
            std::exception_ptr pending = pending_;
            pending_ = nullptr;
            std::rethrow_exception(pending);
        }
#endif
        return detail::check(result, "mimiPumpEvents");
    }

    /** Whether the app has ended: run() returned, or an embedded instance's last event,
        INSTANCE_ENDED, came (its last window closed, or requestExit). A host's loop ends
        then, and destroys the App once pumpEvents() has returned, never from a handler. */
    bool ended() const noexcept { return ended_; }
    bool embedded() const noexcept { return embedded_; }

#if !defined(MIMI_HPP_NO_EXCEPTIONS)
    /** The exception a handler threw, which ended the app, until run() or pumpEvents()
        throws it: for a host that runs the platform's own loop and calls neither. */
    std::exception_ptr exception() const noexcept { return pending_; }
#endif

private:
    friend class Node;
    friend class Timer;
#if MIMI_HPP_COROUTINES
    template <class E> friend class detail::Awaiter;
#endif

    static void eventCallback(const MimiEventDataBaseHeader *event, void *userData)
    {
        App &app = *static_cast<App *>(userData);
#if !defined(MIMI_HPP_NO_EXCEPTIONS)
        // An exception can't unwind through the library: it ends the loop and run() throws it.
        try {
            app.dispatch(event);
#if MIMI_HPP_COROUTINES
            // A mimi::Task resumed by the event that ended with an exception.
            if (std::exception_ptr escaped = std::exchange(detail::taskException(), nullptr))
                std::rethrow_exception(escaped);
#endif
        } catch (...) {
            if (!app.pending_)
                app.pending_ = std::current_exception();
            mimiRequestExit(app.instance_);
        }
#else
        app.dispatch(event);
#endif
    }

    static void messageCallback(MimiDebugMessageSeverityFlags severity, const MimiDebugMessengerCallbackData *data,
                                void *userData)
    {
        App &app = *static_cast<App *>(userData);
#if !defined(MIMI_HPP_NO_EXCEPTIONS)
        try {
            app.onMessage_(DebugMessageSeverityFlags(severity), *data);
        } catch (...) {
        }
#else
        app.onMessage_(DebugMessageSeverityFlags(severity), *data);
#endif
    }

    template <class E, class F> Request request(MimiResult result, MimiRequest request, const char *function, F f);
    template <class E, class F>
    friend Request detail::request(App &app, MimiResult result, MimiRequest made, const char *function, F f);

    friend void detail::keep(App &, MimiNode, const char *, std::unique_ptr<detail::Callback>);
    friend void detail::forget(App &, MimiNode, const char *);
    template <class F> friend void detail::guarded(App &, F &&) noexcept;

    void dispatch(const MimiEventDataBaseHeader *event)
    {
        // An answer ends its request: its handler goes with it.
        MimiEventDataRequestHeader answer{};
        if (MIMI_SUCCEEDED(mimiGetEventRequest(event, &answer)) && answer.request != MIMI_NULL_HANDLE) {
            auto found = requests_.find(answer.request);
            if (found != requests_.end()) {
                detail::Handler handler = std::move(found->second);
                requests_.erase(found);
                handler(event);
            }
        }
        MimiEventDataNodeHeader header{};
        if (MIMI_SUCCEEDED(mimiGetEventNode(event, &header)) && header.node != MIMI_NULL_HANDLE) {
            auto node = nodes_.find(header.node);
            if (event->type == MIMI_TYPE_EVENT_DATA_NODE_DESTROYED) {
                // Its handlers and callbacks leave the App before the last handler runs, which
                // may throw, and live until it has.
                decltype(nodes_)::mapped_type handlers;
                if (node != nodes_.end()) {
                    handlers = std::move(node->second);
                    nodes_.erase(node);
                }
                decltype(callbacks_)::mapped_type callback;
                auto kept = callbacks_.find(header.node);
                if (kept != callbacks_.end()) {
                    callback = std::move(kept->second);
                    callbacks_.erase(kept);
                }
                auto found = handlers.find(event->type);
                if (found != handlers.end())
                    (*found->second)(event);
            } else if (node != nodes_.end()) {
                auto found = node->second.find(event->type);
                if (found != node->second.end()) {
                    detail::Kept handler = found->second;
                    (*handler)(event);
                }
            }
        }
        if (event->type == MIMI_TYPE_EVENT_DATA_TIMER_FIRED) {
            auto found = timers_.find(reinterpret_cast<const MimiEventDataTimerFired *>(event)->timer);
            if (found != timers_.end()) {
                std::shared_ptr<const std::function<void()>> handler = found->second;
                (*handler)();
            }
        }
        auto found = handlers_.find(event->type);
        if (found != handlers_.end()) {
            detail::Kept handler = found->second;
            (*handler)(event);
        }
        // An embedded instance's last event: its timers ended with it.
        if (event->type == MIMI_TYPE_EVENT_DATA_INSTANCE_ENDED) {
            ended_ = true;
            timers_.clear();
        }
    }

    MimiInstance instance_ = MIMI_NULL_HANDLE;
    bool ended_ = false;
    bool embedded_ = false;
    MessageCallback onMessage_;
#if !defined(MIMI_HPP_NO_EXCEPTIONS)
    std::exception_ptr pending_;
#endif
    std::unordered_map<MimiNode, std::unordered_map<detail::IntegerOf<MimiStructureType>, detail::Kept>> nodes_;
    std::unordered_map<detail::IntegerOf<MimiStructureType>, detail::Kept> handlers_;
    std::unordered_map<MimiTimer, std::shared_ptr<const std::function<void()>>> timers_;
    std::unordered_map<MimiRequest, detail::Handler> requests_;
    /** Each node's callbacks, by their C type's name. */
    std::unordered_map<MimiNode, std::unordered_map<std::string, std::unique_ptr<detail::Callback>>> callbacks_;
};

/** A timer, which stops when it's destroyed (so one discarded at once never fires). Moved,
    not copied; it mustn't outlive its App. */
class [[nodiscard]] Timer {
public:
    Timer() = default;
    Timer(App &app, MimiTimer timer) : app_(&app), timer_(timer) {}
    Timer(Timer &&o) noexcept : app_(o.app_), timer_(std::exchange(o.timer_, MIMI_NULL_HANDLE)) {}
    Timer &operator=(Timer &&o) noexcept
    {
        if (this != &o) {
            stop();
            app_ = o.app_;
            timer_ = std::exchange(o.timer_, MIMI_NULL_HANDLE);
        }
        return *this;
    }
    Timer(const Timer &) = delete;
    Timer &operator=(const Timer &) = delete;
    ~Timer() { stop(); }

    MimiTimer handle() const noexcept { return timer_; }
    explicit operator bool() const noexcept { return timer_ != MIMI_NULL_HANDLE; }
    /** Stops it and forgets its handler. */
    void stop() noexcept
    {
        if (timer_ == MIMI_NULL_HANDLE)
            return;
        if (!app_->ended_) {
            mimiDestroyTimer(timer_);
            app_->timers_.erase(timer_);
        }
        timer_ = MIMI_NULL_HANDLE;
    }

private:
    App *app_ = nullptr;
    MimiTimer timer_ = MIMI_NULL_HANDLE;
};

template <class F> Timer App::timer(uint32_t intervalMilliseconds, F f, TimerCreateFlags flags)
{
    TimerCreateInfo info;
    info.flags = flags;
    info.intervalMilliseconds = intervalMilliseconds;
    MimiTimer timer = MIMI_NULL_HANDLE;
    MimiResult result = mimiCreateTimer(instance_, info.c(), &timer);
    detail::check(result, "mimiCreateTimer");
    if (MIMI_FAILED(result))
        return Timer();
    timers_[timer] = std::make_shared<const std::function<void()>>(std::move(f));
    return Timer(*this, timer);
}

template <class E, class F> void Node::listen(F f) const
{
    app_->nodes_[node_][EventTraits<E>::type] = std::make_shared<const detail::Handler>(detail::handler<E>(std::move(f)));
}

template <class E, class F> Request detail::request(App &app, MimiResult result, MimiRequest made, const char *function, F f)
{
    return app.request<E>(result, made, function, std::move(f));
}

template <class E, class F> Request App::request(MimiResult result, MimiRequest request, const char *function, F f)
{
    detail::check(result, function);
    if (MIMI_FAILED(result))
        return Request();
    requests_[request] = detail::handler<E>(std::move(f));
    return Request(request);
}

#if MIMI_HPP_COROUTINES
namespace detail {
template <class E> bool Awaiter<E>::await_suspend(std::coroutine_handle<> resume)
{
    MimiRequest request = MIMI_NULL_HANDLE;
    result_ = start_(&request);
    if (MIMI_FAILED(result_))
        return false;
    // Resumed by the answer, while its event is valid: what it points to is the app's until
    // the coroutine next suspends.
    app_->requests_[request] = [this, resume](const MimiEventDataBaseHeader *event) {
        if (event->type == EventTraits<E>::type)
            answer_ = *reinterpret_cast<const E *>(event);
        // Answered: the handle is gone, so it's empty again.
        if (request_)
            *request_ = Request();
        resume.resume();
    };
    if (request_)
        *request_ = Request(request);
    return true;
}

template <class E> E Awaiter<E>::await_resume()
{
    if (MIMI_FAILED(result_)) {
        check(result_, function_);
        // Not `failed`, a name apps use for globals, which MSVC warns this would hide.
        E failedAnswer{};
        failedAnswer.type = EventTraits<E>::type;
        failedAnswer.outcome = MIMI_REQUEST_OUTCOME_FAILED;
        return failedAnswer;
    }
    return answer_;
}
} // namespace detail
#endif
/*@REQUEST_DEFINITIONS@*/

namespace detail {
inline MimiInstance instanceOf(const Node &node) { return node.app().handle(); }
inline MimiInstance appInstance(const App &app) { return app.handle(); }

/** An extension's call, from mimiGetInstanceProcAddr, as `function`: what that gave, after
    throwing it if it failed (unless MIMI_HPP_NO_EXCEPTIONS). */
template <class PFN> MimiResult proc(MimiInstance instance, const char *name, PFN &function)
{
    PFN_mimiVoidFunction found = nullptr;
    MimiResult result = mimiGetInstanceProcAddr(instance, name, &found);
    check(result, "mimiGetInstanceProcAddr");
    function = MIMI_SUCCEEDED(result) ? reinterpret_cast<PFN>(found) : nullptr;
    return result;
}

inline void keep(App &app, MimiNode node, const char *slot, std::unique_ptr<Callback> callback)
{
    // The one it replaces is freed as `callback` goes, once the map has the new one.
    app.callbacks_[node][slot].swap(callback);
}

inline void forget(App &app, MimiNode node, const char *slot)
{
    auto kept = app.callbacks_.find(node);
    if (kept == app.callbacks_.end())
        return;
    auto found = kept->second.find(slot);
    if (found == kept->second.end())
        return;
    std::unique_ptr<Callback> old = std::move(found->second);
    kept->second.erase(found);
    if (kept->second.empty())
        app.callbacks_.erase(kept);
}

/** Runs a callback the library calls: an exception can't unwind through it, so it ends the
    loop and App::run() throws it. */
template <class F> void guarded(App &app, F &&f) noexcept
{
#if !defined(MIMI_HPP_NO_EXCEPTIONS)
    try {
        f();
    } catch (...) {
        if (!app.pending_)
            app.pending_ = std::current_exception();
        mimiRequestExit(app.instance_);
    }
#else
    (void)app;
    f();
#endif
}

inline void buildRow(MimiNode, MimiNode row, MimiRowKey key, void *userData)
{
    RowCallback &callback = *static_cast<RowCallback *>(userData);
    guarded(*callback.app, [&] { callback.build(Node(*callback.app, row), key); });
}

inline void buildCell(MimiNode, MimiNode cell, MimiRowKey key, uint32_t column, void *userData)
{
    CellCallback &callback = *static_cast<CellCallback *>(userData);
    guarded(*callback.app, [&] { callback.build(Node(*callback.app, cell), key, column); });
}

inline void draw(MimiNode, MimiCanvas canvas, MimiExtent2Df size, void *userData)
{
    DrawCallback &callback = *static_cast<DrawCallback *>(userData);
    guarded(*callback.app, [&] { callback.draw(Canvas(canvas), size); });
}

template <class... A> void NodeCallback<A...>::run(MimiNode node, A... args, void *userData)
{
    NodeCallback &callback = *static_cast<NodeCallback *>(userData);
    guarded(*callback.app, [&] { callback.f(Node(*callback.app, node), args...); });
}

inline MimiNode createNode(const Node &parent, MimiNodeKind kind, const char *text, const Layout &layout)
{
    MimiNodeCreateInfo info{};
    info.type = MIMI_TYPE_NODE_CREATE_INFO;
    info.next = layout.empty() ? nullptr : &layout.info();
    info.kind = kind;
    info.parent = parent.handle();
    info.text = text;
    MimiNode node = MIMI_NULL_HANDLE;
    check(mimiCreateNode(instanceOf(parent), &info, &node), "mimiCreateNode");
    return node;
}
} // namespace detail

"#;
