//! What each file declares for itself alone, so a script that names one of
//! them from another file can be told where it is.

use decay_semantic::Environment;
use decay_syntax::Item;

/// Every plain top-level `fn` and `const`, as `(name, keyword, file)`.
///
/// Not part of a project's key: these change what a message says, never what
/// a script compiles to.
#[derive(Clone, Debug, Default)]
pub(super) struct PrivateNames(Vec<(String, &'static str, String)>);

impl PrivateNames {
    /// Notes an item the source `id` keeps to itself, and hands back one that
    /// is the project's. The file is told apart by its own name, because a
    /// host may use a whole path as the ID.
    pub(super) fn keep(&mut self, item: Item, id: &str) -> Option<Item> {
        let (name, keyword) = match item {
            Item::Function(function) if !function.shared => (function.name, "fn"),
            Item::Const(constant) if !constant.shared => (constant.name, "const"),
            item => return Some(item),
        };
        let file = id.rsplit(['/', '\\']).next().unwrap_or(id);
        self.0.push((name, keyword, file.to_owned()));
        None
    }

    pub(super) fn describe(&self, environment: &mut Environment) {
        for (name, keyword, file) in &self.0 {
            environment.add_private_name(name.as_str(), *keyword, file.as_str());
        }
    }
}
