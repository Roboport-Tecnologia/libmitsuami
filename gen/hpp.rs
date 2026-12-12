//! `mitsuami/mitsuami.hpp`: C++ over the C API, as Vulkan-Hpp is to Vulkan
//! (mitsuami-ffi's `DESIGN.md` §12b), generated from the registry alone.
//! Enums as `enum class`, flags as typed masks, create infos that fill
//! their own `type`, a layout builder, a class per kind of node with that
//! kind's setters and events, and an `App` that owns the instance and
//! keeps the handlers.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::registry::{Decl, Enum, Registry, Setter, Struct, camel};

pub fn generate(registry: &Registry) -> String {
    let mut g = Gen {
        r: registry,
        out: String::new(),
        names: BTreeSet::new(),
    };
    g.out.push_str(PREAMBLE);
    g.enums();
    g.out.push_str(RESULT);
    g.structs();
    g.events();
    g.layout();
    g.out.push_str(NODE_HEAD);
    g.kinds();
    g.out.push_str(APP);
    g.out.push_str("} // namespace mimi\n\n#endif\n");
    g.out
}

struct Gen<'r> {
    r: &'r Registry,
    out: String,
    /// The names declared in `mimi::`, which mustn't meet.
    names: BTreeSet<String>,
}

/// What the fixed parts of the header declare.
const FIXED: [&str; 12] = [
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

    fn is_bits(e: &Enum) -> bool {
        e.name.ends_with("FlagBits")
    }

    /// The C++ type for a C one: an enum's `enum class`, a mask's `Flags`.
    fn cpp_type(&self, decl: &Decl) -> String {
        if decl.pointer() || !decl.array.is_empty() {
            return decl.ty.clone();
        }
        if let Some(e) = self.r.enumeration(&decl.base)
            && !Self::is_bits(e)
        {
            return Self::short(&e.name).to_string();
        }
        let bits = decl
            .base
            .strip_suffix("Flags")
            .map(|b| format!("{b}FlagBits"));
        if bits.is_some_and(|b| self.r.enumeration(&b).is_some()) {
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
            let own = format!(
                "MIMI_{}_",
                crate::registry::screaming(Self::short(&e.name).trim_end_matches("FlagBits"))
            );
            if n.starts_with(&own) {
                prefix = own;
            }
        }
        e.values
            .iter()
            .map(|v| {
                let mut rest = v.name.strip_prefix(&prefix).unwrap_or(&v.name).to_string();
                if Self::is_bits(e) {
                    rest = rest.strip_suffix("_BIT").unwrap_or(&rest).to_string();
                }
                let mut tag = String::new();
                for t in &self.r.tags {
                    if let Some(r) = rest.strip_suffix(&format!("_{t}")) {
                        tag = t.clone();
                        rest = r.to_string();
                    }
                }
                // `e` first, as Vulkan-Hpp has it: a platform's macros
                // (X11's `Success` and `None`, Windows' `ERROR`) can't meet
                // a value, and one starting with a digit is a name.
                (format!("e{}{tag}", camel(&rest)), v.name.clone())
            })
            .collect()
    }

    fn enums(&mut self) {
        self.line("// Enums, as `enum class`; masks as `Flags` of their bits.\n");
        // The core's values: an extension's are in its own header.
        let enums: Vec<Enum> = self
            .r
            .enums
            .iter()
            .filter(|e| e.name != "MimiResult")
            .map(|e| Enum {
                values: e
                    .values
                    .iter()
                    .filter(|v| v.extension.is_none())
                    .cloned()
                    .collect(),
                ..e.clone()
            })
            .collect();
        for e in &enums {
            let values = self.value_names(e);
            let mut seen = BTreeSet::new();
            if Self::is_bits(e) {
                let flags = e.name.replace("FlagBits", "Flags");
                let name = self.name(Self::short(&e.name));
                let flags_name = self.name(Self::short(&flags));
                self.line(format!("enum class {name} : MimiFlags64 {{"));
                for (n, c) in &values {
                    if seen.insert(n.clone()) {
                        self.line(format!("    {n} = {c},"));
                    }
                }
                self.line("};");
                self.line(format!("template <> struct FlagTraits<{name}> {{ static constexpr bool isBitmask = true; }};"));
                self.line(format!("using {flags_name} = Flags<{name}>;\n"));
            } else {
                let name = self.name(Self::short(&e.name));
                self.line(format!(
                    "enum class {name} : std::underlying_type_t<{}> {{",
                    e.name
                ));
                for (n, c) in &values {
                    if seen.insert(n.clone()) {
                        self.line(format!("    {n} = {c},"));
                    }
                }
                self.line("};\n");
            }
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
            "/** What a call did: `Result::eSuccess` and the positive codes succeeded. */\nenum class Result : std::underlying_type_t<MimiResult> {{\n{body}}};\n\n"
        ));
        self.names.insert("Result".into());
    }

    /// Structs: those without a `type` are the C ones; those the app fills
    /// are aggregates that fill their own `type`, with setters for C++17.
    fn structs(&mut self) {
        self.line("// Structs. Those the app fills set their own `type`, so designated initialisers (C++20)");
        self.line("// need only the fields; in C++17, chained setters. Each converts to the C struct it is");
        self.line("// laid out as.\n");
        let structs: Vec<Struct> = self.r.structs.clone();
        for s in structs
            .iter()
            .filter(|s| s.core && !s.name.starts_with("MimiEventData"))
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
            for m in s.members.iter().filter(|m| m.name != "type") {
                let ty = self.cpp_type(m);
                let setter = format!("set{}{}", m.name[..1].to_ascii_uppercase(), &m.name[1..]);
                if m.array.is_empty() {
                    let param = Decl { ty, ..m.clone() }.declare("value");
                    self.line(format!(
                        "    {name} &{setter}({param}) {{ {} = value; return *this; }}",
                        m.name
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
        for m in layout
            .members
            .iter()
            .filter(|m| !["type", "next", "mask"].contains(&m.name.as_str()))
        {
            if counts.contains(&m.name) {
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
                self.line(format!(
                    "    Layout &{name}(const std::vector<{elem}> &values) {{ return {name}(values.data(), static_cast<uint32_t>(values.size())); }}"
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
        self.out
            .push_str(&format!("{NODE_CLASS_HEAD}{node}{NODE_CLASS_TAIL}"));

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
                "    /** What `{}` made with it. */\n    Node {1}() const {{ return Node(app(), {1}_); }}",
                command.name, o.name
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
           auto column = window.add<mimi::Container>(mimi::Layout{}.gap(mimi::Spacing::eMd));
           auto label = column.add<mimi::Text>("Not clicked yet");
           column.add<mimi::Button>("Click me").onClicked([&clicks, label] {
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
#include <functional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <unordered_map>
#include <utility>
#include <vector>

#include <mitsuami/mitsuami.h>

#if !(__cplusplus >= 201703L || (defined(_MSVC_LANG) && _MSVC_LANG >= 201703L))
#error "mitsuami.hpp needs C++17"
#endif

namespace mimi {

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
        char text[MIMI_MAX_RESULT_STRING_SIZE];
        mimiResultToString(static_cast<MimiResult>(result), text);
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

namespace detail {
using Handler = std::function<void(const MimiEventDataBaseHeader *)>;
inline MimiInstance instanceOf(const Node &node);
inline MimiInstance appInstance(const App &app);
inline MimiNode createNode(const Node &parent, MimiNodeKind kind, const char *text, const Layout &layout);
/** `f` as a handler for `E`: called with the event if it takes one, else with nothing. */
template <class E, class F> Handler handler(F f)
{
    return [f = std::move(f)](const MimiEventDataBaseHeader *event) mutable {
        if constexpr (std::is_invocable_v<F &, const E &>)
            f(*reinterpret_cast<const E *>(event));
        else
            f();
    };
}
} // namespace detail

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
        : onMessage_(std::move(onMessage))
    {
        if (info.apiVersion == 0)
            info.apiVersion = MIMI_CURRENT_API_VERSION;
        MimiDebugMessengerCreateInfo messenger{};
        messenger.type = MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO;
        messenger.pfnUserCallback = &App::messageCallback;
        messenger.userData = this;
        MimiInstanceCreateInfo create{};
        create.type = MIMI_TYPE_INSTANCE_CREATE_INFO;
        create.next = onMessage_ ? &messenger : nullptr;
        create.applicationInfo = info;
        create.enabledExtensionCount = static_cast<uint32_t>(extensions.size());
        create.enabledExtensionNames = extensions.data();
        create.pfnEventCallback = &App::eventCallback;
        create.userData = this;
        detail::check(mimiCreateInstance(&create, &instance_), "mimiCreateInstance");
    }
    ~App() { mimiDestroyInstance(instance_); }
    App(const App &) = delete;
    App &operator=(const App &) = delete;

    MimiInstance handle() const noexcept { return instance_; }
    explicit operator bool() const noexcept { return instance_ != MIMI_NULL_HANDLE; }

    /** Calls `f` once the instance is ready for windows. */
    template <class F> App &onReady(F f) { return on<MimiEventDataInstanceReady>(std::move(f)); }
    /** Calls `f` on every `E`, whatever it's about, after the handlers of its node. */
    template <class E, class F> App &on(F f)
    {
        handlers_[EventTraits<E>::type] = detail::handler<E>(std::move(f));
        return *this;
    }

    /** Makes a window. */
    Window window(const WindowCreateInfo &info = {}) { return Window::create(*this, info); }

    /** Calls `f` after `intervalMilliseconds`, and each interval after with REPEAT; it stops
        with the Timer it gives. */
    template <class F> Timer timer(uint32_t intervalMilliseconds, F f, TimerCreateFlags flags = {});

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

private:
    friend class Node;
    friend class Timer;

    static void eventCallback(const MimiEventDataBaseHeader *event, void *userData)
    {
        App &app = *static_cast<App *>(userData);
#if !defined(MIMI_HPP_NO_EXCEPTIONS)
        // An exception can't unwind through the library: it ends the loop and run() throws it.
        try {
            app.dispatch(event);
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

    void dispatch(const MimiEventDataBaseHeader *event)
    {
        MimiEventDataNodeHeader header{};
        if (MIMI_SUCCEEDED(mimiGetEventNode(event, &header)) && header.node != MIMI_NULL_HANDLE) {
            auto node = nodes_.find(header.node);
            if (node != nodes_.end()) {
                auto found = node->second.find(event->type);
                if (found != node->second.end()) {
                    detail::Handler handler = found->second;
                    handler(event);
                }
            }
            if (event->type == MIMI_TYPE_EVENT_DATA_NODE_DESTROYED)
                nodes_.erase(header.node);
        }
        if (event->type == MIMI_TYPE_EVENT_DATA_TIMER_FIRED) {
            auto found = timers_.find(reinterpret_cast<const MimiEventDataTimerFired *>(event)->timer);
            if (found != timers_.end()) {
                std::function<void()> handler = found->second;
                handler();
            }
        }
        auto found = handlers_.find(event->type);
        if (found != handlers_.end()) {
            detail::Handler handler = found->second;
            handler(event);
        }
    }

    MimiInstance instance_ = MIMI_NULL_HANDLE;
    bool ended_ = false;
    MessageCallback onMessage_;
#if !defined(MIMI_HPP_NO_EXCEPTIONS)
    std::exception_ptr pending_;
#endif
    std::unordered_map<MimiNode, std::unordered_map<std::underlying_type_t<MimiStructureType>, detail::Handler>> nodes_;
    std::unordered_map<std::underlying_type_t<MimiStructureType>, detail::Handler> handlers_;
    std::unordered_map<MimiTimer, std::function<void()>> timers_;
};

/** A timer, which stops when it's destroyed. Moved, not copied; it mustn't outlive its App. */
class Timer {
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
    timers_[timer] = std::function<void()>(std::move(f));
    return Timer(*this, timer);
}

template <class E, class F> void Node::listen(F f) const
{
    app_->nodes_[node_][EventTraits<E>::type] = detail::handler<E>(std::move(f));
}

namespace detail {
inline MimiInstance instanceOf(const Node &node) { return node.app().handle(); }
inline MimiInstance appInstance(const App &app) { return app.handle(); }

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
