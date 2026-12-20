//! The C API's registry (`mimi.xml` and the extensions' fragments), read
//! into the few things the wrappers are made of: structs, enums, commands
//! and the facts about node kinds. Read as any binding reads it: nothing
//! here knows the Rust source.

use std::fs;
use std::path::Path;

/// A C declaration: a struct member or a command parameter.
#[derive(Clone, Debug, Default)]
pub struct Decl {
    pub name: String,
    /// The whole C type, as `const char*` or `MimiNode`.
    pub ty: String,
    /// The type's name alone: `char`, `MimiNode`.
    pub base: String,
    /// `[MIMI_MAX_EXTENSION_NAME_SIZE]` for an array member, or empty.
    pub array: String,
    pub len: Option<String>,
    /// The `values` of a struct's `type` member: its `MimiStructureType`.
    pub values: Option<String>,
    /// The layout flag bit a `MimiLayoutInfo` member is masked by, where the
    /// registry says.
    pub mask: Option<String>,
    /// For a node parameter only one call makes: that call and its output,
    /// `mimiCreateTextAreaROP.column`.
    pub made: Option<String>,
    /// For a node parameter: the kinds it takes (`all`: any node).
    pub kinds: Option<Vec<String>>,
    /// For a node output that's always one kind: that kind.
    pub kind: Option<String>,
    /// A path, or paths: in the platform's own encoding (on Unix its bytes,
    /// on Windows WTF-8), not necessarily UTF-8.
    pub path: bool,
    /// It may be left out: NULL, zero.
    pub optional: bool,
    /// For a two-call count output: the buffer whose count it gives.
    pub count: Option<String>,
    /// Text in the platform's own encoding (`encoding="platform"`: on Unix its
    /// bytes, on Windows WTF-8) that isn't a path: a command line's arguments.
    pub platform_text: bool,
}

impl Decl {
    pub fn pointer(&self) -> bool {
        self.ty.contains('*')
    }

    /// A NUL-terminated string.
    pub fn string(&self) -> bool {
        self.base == "char" && self.pointer() && self.len.as_deref() == Some("null-terminated")
    }

    /// `ty name`, with the array suffix, as C is written: `const char *name`.
    pub fn declare(&self, name: &str) -> String {
        format!("{} {name}{}", self.ty, self.array).replace("* ", " *")
    }
}

#[derive(Clone, Debug)]
pub struct Struct {
    pub name: String,
    pub members: Vec<Decl>,
    pub structextends: Vec<String>,
    /// Written only by the library: an event, a two-call array's element.
    pub returned_only: bool,
    /// For a node event: the kinds that send it by themselves (`all`: any).
    pub kinds: Option<Vec<String>>,
    /// For a node event: the properties or commands that turn it on.
    pub enabled_by: Vec<String>,
    /// For an extension's node event that only the nodes one call makes
    /// send: that call and its output, `mimiCreateEditorBTV.editor`.
    pub made: Option<String>,
    /// From `mimi.xml`, not an extension's fragment (whose header declares it).
    pub core: bool,
}

impl Struct {
    /// Its `MimiStructureType`, if it has one.
    pub fn type_value(&self) -> Option<&str> {
        self.members.first().and_then(|m| m.values.as_deref())
    }

    pub fn member(&self, name: &str) -> Option<&Decl> {
        self.members.iter().find(|m| m.name == name)
    }
}

#[derive(Clone, Debug)]
pub struct Value {
    pub name: String,
    /// Its value as the registry writes it: `1000010001`, `0x4`, `-1000010001`.
    pub value: String,
    /// The node kinds a property applies to (`all`: every kind).
    pub kinds: Option<Vec<String>>,
    /// A node kind's create command (`extension`: an extension's).
    pub create: Option<String>,
    /// A node kind's text property, what its create info's `text` sets.
    pub text: Option<String>,
    /// An enum property's enum, where the registry says.
    pub value_enum: Option<String>,
    /// The extension that adds it to a core enum, whose header declares it.
    pub extension: Option<String>,
    /// For a text property: its text is a path (see `Decl::path`).
    pub path: bool,
    /// For a text property: its text is in the platform's encoding and not a
    /// path (see `Decl::platform_text`).
    pub platform_text: bool,
}

#[derive(Clone, Debug)]
pub struct Enum {
    pub name: String,
    pub values: Vec<Value>,
    /// From `mimi.xml`, not an extension's fragment.
    pub core: bool,
}

#[derive(Clone, Debug)]
pub struct Command {
    pub name: String,
    /// What it returns: `MimiResult` for nearly every call.
    pub ret: String,
    /// For a call that makes a request: its answer event's structure type.
    pub answer: Option<String>,
    /// From `mimi.xml`, not an extension's fragment.
    pub core: bool,
    pub params: Vec<Decl>,
}

impl Command {
    /// Its two-call buffers (§8), as the registry marks them: for each,
    /// the positions of its capacity, its count and the buffer itself. A
    /// count output names its buffer (`count=`), and the buffer its
    /// capacity (`len=`).
    pub fn two_calls(&self) -> Vec<(usize, usize, usize)> {
        let at = |name: &str| {
            self.params
                .iter()
                .position(|p| p.name == name)
                .unwrap_or_else(|| panic!("{}: no parameter {name}", self.name))
        };
        self.params
            .iter()
            .enumerate()
            .filter_map(|(count, p)| p.count.as_deref().map(|buffer| (count, at(buffer))))
            .map(|(count, buffer)| {
                let capacity = self.params[buffer].len.as_deref().unwrap_or_else(|| {
                    panic!("{}: {} has no len", self.name, self.params[buffer].name)
                });
                (at(capacity), count, buffer)
            })
            .collect()
    }

    /// The one two-call buffer, when it's the last three parameters
    /// (capacity, count, buffer): the calls a helper or a method can
    /// return the buffer of.
    pub fn last_two_call(&self) -> Option<usize> {
        match self.two_calls()[..] {
            [(capacity, count, buffer)]
                if count == capacity + 1
                    && buffer == capacity + 2
                    && buffer + 1 == self.params.len() =>
            {
                Some(capacity)
            }
            _ => None,
        }
    }
}

/// A property's setter (`Registry::setters`).
#[derive(Clone, Debug)]
pub struct Setter {
    /// `mimiSetLabel`.
    pub name: String,
    /// The family's command: `mimiSetTextProperty`.
    pub command: Command,
    pub property: Value,
    /// `Text`, `Bool`, `Enum`…
    pub family: String,
    /// What it takes after the node: the command's, an enum property's
    /// typed as its enum.
    pub params: Vec<Decl>,
}

#[derive(Default, Debug)]
pub struct Registry {
    pub structs: Vec<Struct>,
    pub enums: Vec<Enum>,
    pub commands: Vec<Command>,
    /// Every name the C API declares: types, enum values, commands, macros.
    pub names: Vec<String>,
    /// The authors' tags (`ROP`), which end an extension's names.
    pub tags: Vec<String>,
    /// The extensions the fragments describe (the core's own list aside).
    pub extensions: Vec<Extension>,
    /// Each flags type and the enum of its bits (`bitvalues`):
    /// `MimiLayoutFlags`, `MimiLayoutFlagBits`.
    pub bitmasks: Vec<(String, String)>,
    /// The inline functions the header defines (`<helpers>`), which make a
    /// value: `mimiLengthPoints`.
    pub helpers: Vec<Helper>,
    /// The callbacks' types.
    pub funcpointers: Vec<FuncPointer>,
}

/// A function pointer type the registry declares (`category="funcpointer"`):
/// a callback the library calls.
#[derive(Clone, Debug)]
pub struct FuncPointer {
    /// `PFN_mimiGtkTweakCallbackROP`.
    pub name: String,
    /// What it returns: `void`.
    pub ret: String,
    /// Its parameters, in order: `MimiNode node, void* widget, void* userData`.
    pub params: Vec<Decl>,
}

/// A helper the registry defines: a function that makes a `returns` from
/// its parameters.
#[derive(Clone, Debug)]
pub struct Helper {
    /// `mimiLengthPoints`.
    pub name: String,
    /// `MimiLength`.
    pub returns: String,
    pub comment: String,
    pub params: Vec<Decl>,
    /// From `mimi.xml`, not an extension's fragment.
    pub core: bool,
}

/// An extension a fragment describes.
#[derive(Clone, Debug)]
pub struct Extension {
    /// `MIMI_ROP_extras`.
    pub name: String,
    /// Its commands, in the fragment's order.
    pub commands: Vec<String>,
    /// Its types (its structs among them).
    pub types: Vec<String>,
}

impl Extension {
    /// Its header's name without `.h`: `mitsuami_rop_extras`.
    pub fn header(&self) -> String {
        format!(
            "mitsuami_{}",
            self.name
                .strip_prefix("MIMI_")
                .expect("MIMI_…")
                .to_ascii_lowercase()
        )
    }
}

impl Registry {
    /// `mimi.xml` and then the fragments, merged: an extension's values that
    /// extend a core enum are added to it.
    pub fn read(files: &[&Path]) -> Registry {
        let mut registry = Registry::default();
        for (i, file) in files.iter().enumerate() {
            let text =
                fs::read_to_string(file).unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
            let doc = roxmltree::Document::parse(&text)
                .unwrap_or_else(|e| panic!("parse {}: {e}", file.display()));
            registry.add(doc.root_element(), i == 0);
        }
        registry
    }

    fn add(&mut self, root: roxmltree::Node, core: bool) {
        for tags in children(root, "tags") {
            self.tags.extend(
                children(tags, "tag")
                    .filter_map(|t| t.attribute("name"))
                    .map(str::to_string),
            );
        }
        for types in children(root, "types") {
            for ty in children(types, "type") {
                if let Some(name) = ty.attribute("name").or_else(|| child_text(ty, "name")) {
                    self.names.push(name.to_string());
                }
                if ty.attribute("category") == Some("bitmask")
                    && let (Some(flags), Some(bits)) =
                        (child_text(ty, "name"), ty.attribute("bitvalues"))
                {
                    self.bitmasks.push((flags.to_string(), bits.to_string()));
                }
                if ty.attribute("category") == Some("funcpointer") {
                    self.funcpointers.push(funcpointer(ty));
                }
                if ty.attribute("category") == Some("struct") {
                    self.structs.push(Struct {
                        name: ty.attribute("name").expect("a struct's name").to_string(),
                        members: children(ty, "member").map(decl).collect(),
                        structextends: list(ty.attribute("structextends")),
                        returned_only: ty.attribute("returnedonly") == Some("true"),
                        kinds: ty.attribute("kinds").map(|k| list(Some(k))),
                        enabled_by: list(ty.attribute("enabledby")),
                        made: ty.attribute("made").map(str::to_string),
                        core,
                    });
                }
            }
        }
        for enums in children(root, "enums") {
            let name = enums.attribute("name").expect("an enums' name").to_string();
            let values: Vec<Value> = children(enums, "enum").map(value).collect();
            self.names.extend(values.iter().map(|v| v.name.clone()));
            if enums.attribute("type").is_some() {
                self.enums.push(Enum { name, values, core });
            }
        }
        for commands in children(root, "commands") {
            for command in children(commands, "command") {
                let proto = children(command, "proto")
                    .next()
                    .expect("a command's proto");
                let name = child_text(proto, "name")
                    .expect("a command's name")
                    .to_string();
                self.names.push(name.clone());
                self.commands.push(Command {
                    name,
                    ret: child_text(proto, "type").unwrap_or_default().to_string(),
                    answer: command.attribute("answer").map(str::to_string),
                    core,
                    params: children(command, "param").map(decl).collect(),
                });
            }
        }
        for helpers in children(root, "helpers") {
            for helper in children(helpers, "helper") {
                self.helpers.push(Helper {
                    name: helper
                        .attribute("name")
                        .expect("a helper's name")
                        .to_string(),
                    returns: helper
                        .attribute("returns")
                        .expect("a helper's returns")
                        .to_string(),
                    comment: helper.attribute("comment").unwrap_or_default().to_string(),
                    params: children(helper, "param").map(decl).collect(),
                    core,
                });
            }
        }
        // An extension's values for the core's enums.
        for extensions in children(root, "extensions") {
            for extension in children(extensions, "extension") {
                if !core {
                    self.extensions.push(Extension {
                        name: extension
                            .attribute("name")
                            .expect("an extension's name")
                            .to_string(),
                        commands: children(extension, "require")
                            .flat_map(|r| children(r, "command"))
                            .filter_map(|c| c.attribute("name"))
                            .map(str::to_string)
                            .collect(),
                        types: children(extension, "require")
                            .flat_map(|r| children(r, "type"))
                            .filter_map(|c| c.attribute("name"))
                            .map(str::to_string)
                            .collect(),
                    });
                }
                for require in children(extension, "require") {
                    for e in children(require, "enum") {
                        let mut v = value(e);
                        v.extension = extension.attribute("name").map(str::to_string);
                        self.names.push(v.name.clone());
                        if let Some(target) = e.attribute("extends")
                            && let Some(en) = self.enums.iter_mut().find(|en| en.name == target)
                        {
                            en.values.push(v);
                        }
                    }
                }
            }
        }
    }

    pub fn enumeration(&self, name: &str) -> Option<&Enum> {
        self.enums.iter().find(|e| e.name == name)
    }

    pub fn structure(&self, name: &str) -> Option<&Struct> {
        self.structs.iter().find(|s| s.name == name)
    }

    pub fn funcpointer(&self, name: &str) -> Option<&FuncPointer> {
        self.funcpointers.iter().find(|f| f.name == name)
    }

    pub fn command(&self, name: &str) -> Option<&Command> {
        self.commands.iter().find(|c| c.name == name)
    }

    /// A setter per property: `mimiSetLabel` for `MIMI_TEXT_PROPERTY_LABEL`,
    /// for every family a `mimiSet*Property` command sets. Where two
    /// families have a property of one name, the first keeps it and the
    /// others take their family's: `mimiSetValue`, `mimiSetValueNumber`.
    pub fn setters(&self) -> Vec<Setter> {
        let families: Vec<(&Command, &Enum)> = self
            .commands
            .iter()
            .filter(|c| c.core && c.name.starts_with("mimiSet") && c.name.ends_with("Property"))
            .filter_map(|c| {
                c.params
                    .get(1)
                    .and_then(|p| self.enumeration(&p.base))
                    .map(|e| (c, e))
            })
            .filter(|(_, e)| e.name.ends_with("Property"))
            .collect();
        let mut setters: Vec<Setter> = Vec::new();
        for (command, family) in families {
            let prefix = format!(
                "MIMI_{}_",
                screaming(family.name.strip_prefix("Mimi").expect("Mimi…"))
            );
            let word = family
                .name
                .strip_prefix("Mimi")
                .and_then(|f| f.strip_suffix("Property"))
                .expect("Mimi…Property");
            for value in &family.values {
                let short = camel(
                    value
                        .name
                        .strip_prefix(&prefix)
                        .unwrap_or_else(|| panic!("{} isn't {prefix}*", value.name)),
                );
                let mut name = format!("mimiSet{short}");
                if setters.iter().any(|s| s.name == name) || self.declares(&name) {
                    name = format!("mimiSet{short}{word}");
                }
                // An enum property's value is of the enum the registry names.
                let mut params: Vec<Decl> = command.params[2..].to_vec();
                if word == "Enum" {
                    let en = value
                        .value_enum
                        .clone()
                        .unwrap_or_else(|| panic!("{} names no enum in the registry", value.name));
                    assert!(
                        self.enumeration(&en).is_some(),
                        "{}'s enum {en} isn't in the registry",
                        value.name
                    );
                    params[0].ty = en.clone();
                    params[0].base = en;
                }
                setters.push(Setter {
                    name,
                    command: command.clone(),
                    property: value.clone(),
                    family: word.to_string(),
                    params,
                });
            }
        }
        setters
    }

    /// The enum of a flags type's bits.
    pub fn bits_of(&self, flags: &str) -> Option<&Enum> {
        let bits = self
            .bitmasks
            .iter()
            .find(|(f, _)| f == flags)
            .map(|(_, b)| b.as_str())?;
        self.enumeration(bits)
    }

    pub fn declares(&self, name: &str) -> bool {
        self.names.iter().any(|n| n == name)
    }
}

fn children<'a, 'i>(
    node: roxmltree::Node<'a, 'i>,
    tag: &'static str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> {
    node.children().filter(move |c| c.has_tag_name(tag))
}

fn child_text<'a>(node: roxmltree::Node<'a, '_>, tag: &'static str) -> Option<&'a str> {
    children(node, tag).next().and_then(|c| c.text())
}

fn list(attr: Option<&str>) -> Vec<String> {
    attr.map(|a| {
        a.split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    })
    .unwrap_or_default()
}

fn value(e: roxmltree::Node) -> Value {
    Value {
        name: e.attribute("name").expect("an enum's name").to_string(),
        value: e.attribute("value").unwrap_or_default().to_string(),
        kinds: e.attribute("kinds").map(|k| list(Some(k))),
        create: e.attribute("create").map(str::to_string),
        text: e.attribute("text").map(str::to_string),
        value_enum: e.attribute("enum").map(str::to_string),
        path: e.attribute("path") == Some("true"),
        platform_text: e.attribute("encoding") == Some("platform"),
        extension: None,
    }
}

/// A member or parameter: its text up to `<name>` is the type, what follows
/// it (but a comment) an array's size.
fn decl(node: roxmltree::Node) -> Decl {
    let (mut ty, mut array, mut name, mut base) =
        (String::new(), String::new(), None, String::new());
    for c in node.children() {
        match c.tag_name().name() {
            "comment" => {}
            "name" => name = c.text().map(str::to_string),
            "type" if name.is_none() => {
                base = c.text().unwrap_or_default().to_string();
                ty.push_str(&base);
            }
            _ => {
                let text = if c.is_text() {
                    c.text().unwrap_or_default().to_string()
                } else {
                    all_text(c)
                };
                if name.is_none() {
                    ty.push_str(&text)
                } else {
                    array.push_str(&text)
                }
            }
        }
    }
    Decl {
        name: name.expect("a declaration's name"),
        ty: ty.split_whitespace().collect::<Vec<_>>().join(" "),
        base,
        array: array.trim().to_string(),
        len: node.attribute("len").map(str::to_string),
        values: node.attribute("values").map(str::to_string),
        mask: node.attribute("mask").map(str::to_string),
        made: node.attribute("made").map(str::to_string),
        kinds: node.attribute("kinds").map(|k| list(Some(k))),
        kind: node.attribute("kind").map(str::to_string),
        path: node.attribute("path") == Some("true"),
        optional: node.attribute("optional") == Some("true"),
        count: node.attribute("count").map(str::to_string),
        platform_text: node.attribute("encoding") == Some("platform"),
    }
}

/// `typedef <type>void</type> (*<name>PFN_…</name>)(<type>MimiNode</type>
/// <name>node</name>, <type>void</type>* <name>userData</name>);`: its
/// return type before the name, then a parameter per `<name>`, whose type is
/// the text since the one before, the punctuation between them aside.
fn funcpointer(node: roxmltree::Node) -> FuncPointer {
    let (mut name, mut ret, mut params) = (None, String::new(), Vec::new());
    let (mut ty, mut base) = (String::new(), String::new());
    for c in node.children() {
        match c.tag_name().name() {
            "comment" => {}
            "type" => {
                base = c.text().unwrap_or_default().to_string();
                if name.is_none() {
                    ret = base.clone();
                } else {
                    ty.push_str(&base);
                }
            }
            "name" if name.is_none() => name = c.text().map(str::to_string),
            "name" => params.push(Decl {
                name: c.text().expect("a parameter's name").to_string(),
                ty: std::mem::take(&mut ty)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
                base: std::mem::take(&mut base),
                ..Decl::default()
            }),
            _ if name.is_some() && c.is_text() => ty.extend(
                c.text()
                    .unwrap_or_default()
                    .chars()
                    .filter(|ch| !"(),;".contains(*ch)),
            ),
            _ => {}
        }
    }
    FuncPointer {
        name: name.expect("a function pointer's name"),
        ret,
        params,
    }
}

fn all_text(node: roxmltree::Node) -> String {
    node.descendants()
        .filter(|d| d.is_text())
        .filter_map(|d| d.text())
        .collect()
}

/// `TOGGLE_BUTTON` as `ToggleButton`.
pub fn camel(screaming: &str) -> String {
    screaming
        .split('_')
        .map(|w| {
            let w = w.to_ascii_lowercase();
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// `rowGap` as `ROW_GAP`.
pub fn screaming(camel: &str) -> String {
    let mut out = String::new();
    for (i, c) in camel.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}
