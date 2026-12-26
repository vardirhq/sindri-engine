//! What each file declares for itself alone, so a script that names one of
//! them from another file can be told where it is.

use decay_semantic::Environment;

/// Every plain top-level `fn` and `const`, as `(name, keyword, file)`.
///
/// Not part of a project's key: these change what a message says, never what
/// a script compiles to.
#[derive(Clone, Debug, Default)]
pub(super) struct PrivateNames(Vec<(String, &'static str, String)>);

impl PrivateNames {
    /// Notes a name declared in the source `id`. It is told apart by its
    /// file's own name, because a host may use a whole path as the ID.
    pub(super) fn add(&mut self, name: String, keyword: &'static str, id: &str) {
        let file = id.rsplit(['/', '\\']).next().unwrap_or(id);
        self.0.push((name, keyword, file.to_owned()));
    }

    pub(super) fn describe(&self, environment: &mut Environment) {
        for (name, keyword, file) in &self.0 {
            environment.add_private_name(name.as_str(), *keyword, file.as_str());
        }
    }
}
