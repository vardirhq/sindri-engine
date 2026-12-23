//! Android's binary resource format, as much of it as a game's package needs:
//! compiled XML, and a table of the pictures its icon is made of.
//!
//! Every piece is a chunk: a kind, the size of its header, the size of the
//! whole, all little-endian. `aapt2` writes the same from source files; here
//! there is one manifest and one icon, so nothing else is modelled. The
//! layout is `ResourceTypes.h` in the Android sources.

const STRING_POOL: u16 = 0x0001;
const TABLE: u16 = 0x0002;
const XML: u16 = 0x0003;
const XML_START_NAMESPACE: u16 = 0x0100;
const XML_END_NAMESPACE: u16 = 0x0101;
const XML_START_ELEMENT: u16 = 0x0102;
const XML_END_ELEMENT: u16 = 0x0103;
const XML_RESOURCE_MAP: u16 = 0x0180;
const PACKAGE: u16 = 0x0200;
const TYPE: u16 = 0x0201;
const TYPE_SPEC: u16 = 0x0202;

/// "None", wherever a string or a comment could be named.
const NONE: u32 = u32::MAX;
const ANDROID: &str = "http://schemas.android.com/apk/res/android";

/// Where an application's own resources are numbered from.
const OWN_PACKAGE: u32 = 0x7f;

/// What an attribute holds.
#[derive(Clone, Debug)]
pub(super) enum Value {
    Text(String),
    Number(u32),
    Flags(u32),
    Bool(bool),
    Reference(u32),
    Color(u32),
}

/// An attribute: its name, its number in the framework (none for the few that
/// are not the framework's, `package` among them), and its value.
pub(super) type Attribute = (&'static str, Option<u32>, Value);

/// An element of a compiled XML file.
#[derive(Clone, Debug)]
pub(super) struct Element {
    pub(super) name: &'static str,
    pub(super) attributes: Vec<Attribute>,
    pub(super) children: Vec<Element>,
}

impl Element {
    pub(super) fn new(name: &'static str, attributes: Vec<Attribute>) -> Self {
        Self {
            name,
            attributes,
            children: Vec::new(),
        }
    }

    pub(super) fn holding(mut self, children: Vec<Element>) -> Self {
        self.children = children;
        self
    }

    fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Self)) {
        visit(self);
        for child in &self.children {
            child.walk(visit);
        }
    }
}

/// A length or a count as the format holds one. Everything counted here is a
/// handful of names, or a chunk far below the 4 GB an archive can hold.
pub(super) fn size(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

fn chunk(kind: u16, header: &[u8], body: &[u8]) -> Vec<u8> {
    let header_size = u16::try_from(header.len() + 8).unwrap_or(u16::MAX);
    let mut out = Vec::with_capacity(header.len() + body.len() + 8);
    out.extend(kind.to_le_bytes());
    out.extend(header_size.to_le_bytes());
    out.extend(size(header.len() + body.len() + 8).to_le_bytes());
    out.extend(header);
    out.extend(body);
    out
}

fn words(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// The strings a file refers to by number.
#[derive(Default)]
struct Strings(Vec<String>);

impl Strings {
    fn of(&mut self, text: &str) -> u32 {
        let at = self
            .0
            .iter()
            .position(|known| known == text)
            .unwrap_or_else(|| {
                self.0.push(text.to_owned());
                self.0.len() - 1
            });
        size(at)
    }

    fn chunk(&self) -> Vec<u8> {
        let mut offsets = Vec::new();
        let mut text = Vec::new();
        for string in &self.0 {
            offsets.push(size(text.len()));
            // Two bytes hold the length up to 32767, past any name here.
            let units: Vec<u16> = string.encode_utf16().take(0x7fff).collect();
            text.extend(u16::try_from(units.len()).unwrap_or(0x7fff).to_le_bytes());
            text.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
            text.extend([0, 0]);
        }
        text.resize(text.len().next_multiple_of(4), 0);
        let start = size(28 + offsets.len() * 4);
        let header = words(&[size(self.0.len()), 0, 0, start, 0]);
        let mut body = words(&offsets);
        body.extend(text);
        chunk(STRING_POOL, &header, &body)
    }
}

/// `root` as Android reads an XML file.
pub(super) fn xml(root: &Element) -> Vec<u8> {
    // The framework's attributes are found by number, so their names come
    // first in the strings, in the order of a list of those numbers.
    let mut framework = Vec::new();
    root.walk(&mut |element| {
        for (name, number, _) in &element.attributes {
            if let Some(number) = number {
                framework.push((*number, *name));
            }
        }
    });
    framework.sort_unstable();
    framework.dedup();
    let numbers: Vec<u32> = framework.iter().map(|(number, _)| *number).collect();
    let mut strings = Strings(
        framework
            .iter()
            .map(|(_, name)| (*name).to_owned())
            .collect(),
    );
    let namespace = [strings.of("android"), strings.of(ANDROID)];
    let mut nodes = chunk(XML_START_NAMESPACE, &words(&[1, NONE]), &words(&namespace));
    element(root, &mut strings, namespace[1], &mut nodes);
    nodes.extend(chunk(
        XML_END_NAMESPACE,
        &words(&[1, NONE]),
        &words(&namespace),
    ));

    let mut body = strings.chunk();
    body.extend(chunk(XML_RESOURCE_MAP, &[], &words(&numbers)));
    body.extend(nodes);
    chunk(XML, &[], &body)
}

fn element(element: &Element, strings: &mut Strings, android: u32, out: &mut Vec<u8>) {
    let name = strings.of(element.name);
    let mut attributes: Vec<&Attribute> = element.attributes.iter().collect();
    // A reader walks both lists at once and expects this order.
    attributes.sort_by_key(|(_, number, _)| number.unwrap_or(u32::MAX));

    let mut body = words(&[NONE, name]);
    // Where the attributes start, how big each is, how many there are, and
    // that none is an id, a class or a style.
    let count = u16::try_from(attributes.len()).unwrap_or(u16::MAX);
    for half in [20, 20, count, 0, 0, 0] {
        body.extend(half.to_le_bytes());
    }
    for (name, number, value) in attributes {
        let space = if number.is_some() { android } else { NONE };
        let (kind, data) = match value {
            Value::Reference(id) => (0x01, *id),
            Value::Text(text) => (0x03, strings.of(text)),
            Value::Number(number) => (0x10, *number),
            Value::Flags(flags) => (0x11, *flags),
            Value::Bool(yes) => (0x12, if *yes { u32::MAX } else { 0 }),
            Value::Color(color) => (0x1c, *color),
        };
        let raw = if kind == 0x03 { data } else { NONE };
        body.extend(words(&[space, strings.of(name), raw]));
        body.extend(typed(kind, data));
    }
    out.extend(chunk(XML_START_ELEMENT, &words(&[1, NONE]), &body));
    for child in &element.children {
        self::element(child, strings, android, out);
    }
    out.extend(chunk(
        XML_END_ELEMENT,
        &words(&[1, NONE]),
        &words(&[NONE, name]),
    ));
}

/// A value and what it is, as both XML and tables hold one.
fn typed(kind: u8, data: u32) -> Vec<u8> {
    let mut out = vec![8, 0, 0, kind];
    out.extend(data.to_le_bytes());
    out
}

/// The number an application calls entry 0 of its `index`th type by.
pub(super) const fn resource(index: u32) -> u32 {
    (OWN_PACKAGE << 24) | ((index + 1) << 16)
}

/// A table of files, each the only one of its type: `(type, name, path)`.
/// The first is [`resource`]`(0)`, and so on.
pub(super) fn table(package: &str, files: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut paths = Strings::default();
    let mut types = Strings::default();
    let mut names = Strings::default();
    let mut chunks = Vec::new();
    for (index, (kind, name, path)) in files.iter().enumerate() {
        types.of(kind);
        let id = size(index + 1);
        chunks.extend(chunk(TYPE_SPEC, &words(&[id, 1]), &words(&[0])));
        // One entry, right after its offset, for every kind of screen: a
        // configuration of 64 bytes with only its own size filled in.
        let entry_at = 8 + 12 + 64 + 4;
        let mut header = words(&[id, 1, entry_at, 64]);
        header.resize(12 + 64, 0);
        let mut body = words(&[0]);
        body.extend([8, 0, 0, 0]);
        body.extend(names.of(name).to_le_bytes());
        body.extend(typed(0x03, paths.of(path)));
        chunks.extend(chunk(TYPE, &header, &body));
    }

    let (types, names) = (types.chunk(), names.chunk());
    let mut header = words(&[OWN_PACKAGE]);
    // A name of up to 127 characters in a fixed place.
    let mut name: Vec<u16> = package.encode_utf16().take(127).collect();
    name.resize(128, 0);
    header.extend(name.iter().flat_map(|unit| unit.to_le_bytes()));
    let start = 8 + 4 + 256 + 20;
    header.extend(words(&[start, 0, start + size(types.len()), 0, 0]));
    let package = chunk(PACKAGE, &header, &[types, names, chunks].concat());
    chunk(TABLE, &words(&[1]), &[paths.chunk(), package].concat())
}
