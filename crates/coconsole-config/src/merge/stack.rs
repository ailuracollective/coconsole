//! The layered source selection.

use crate::document::SourceDocument;

use super::layers::{MergeError, MergedConfiguration, merge_layers};

/// The precedence stack, lowest to highest: defaults,
/// user, project, environment, explicit overrides — with the
/// `--config` sole-source rule encoded at loader level.
///
/// When a sole source is set it replaces the user, project, and
/// environment layers entirely (they are ignored, not merged under
/// it); compiled defaults still fill absent keys and explicit
/// overrides still merge above the sole file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerStack {
    defaults: Option<SourceDocument>,
    user: Option<SourceDocument>,
    project: Option<SourceDocument>,
    environment: Option<SourceDocument>,
    overrides: Option<SourceDocument>,
    sole_source: Option<SourceDocument>,
}

impl LayerStack {
    /// An empty stack: merging it yields an empty configuration.
    pub fn new() -> Self {
        Self::default()
    }

    /// The lowest-precedence layer: compiled-in defaults.
    pub fn defaults(mut self, document: SourceDocument) -> Self {
        self.defaults = Some(document);
        self
    }

    /// The user-settings layer; ignored under a sole source.
    pub fn user(mut self, document: SourceDocument) -> Self {
        self.user = Some(document);
        self
    }

    /// The project-settings layer; ignored under a sole source.
    pub fn project(mut self, document: SourceDocument) -> Self {
        self.project = Some(document);
        self
    }

    /// The environment layer; ignored under a sole source.
    pub fn environment(mut self, document: SourceDocument) -> Self {
        self.environment = Some(document);
        self
    }

    /// The highest-precedence layer: explicit per-field overrides
    ///. Merges above even a sole source.
    pub fn overrides(mut self, document: SourceDocument) -> Self {
        self.overrides = Some(document);
        self
    }

    /// The explicit `--config` file: when set, the only
    /// file-or-environment source in the merge.
    pub fn sole_source(mut self, document: SourceDocument) -> Self {
        self.sole_source = Some(document);
        self
    }

    /// The documents this stack actually merges, lowest precedence
    /// first (sole-source rule applied).
    fn documents(self) -> Vec<SourceDocument> {
        let mut documents = Vec::with_capacity(5);
        if let Some(defaults) = self.defaults {
            documents.push(defaults);
        }
        if let Some(sole) = self.sole_source {
            documents.push(sole);
        } else {
            for document in [self.user, self.project, self.environment]
                .into_iter()
                .flatten()
            {
                documents.push(document);
            }
        }
        if let Some(overrides) = self.overrides {
            documents.push(overrides);
        }
        documents
    }

    /// Merges the stack (see [`merge_layers`]).
    ///
    /// # Errors
    ///
    /// Returns [`MergeError::Rejected`] on the same terms as
    /// [`merge_layers`].
    pub fn merge(self) -> Result<MergedConfiguration, MergeError> {
        let documents = self.documents();
        merge_layers(&documents)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::origin::SourceOrigin;
    use crate::value::Value;

    fn document(label: &str) -> SourceDocument {
        SourceDocument::new(
            SourceOrigin::new(label),
            BTreeMap::from([(label.to_owned(), Value::Int(1))]),
        )
    }

    #[test]
    fn layer_stack_documents_should_apply_the_sole_source_rule() {
        let stack = LayerStack::new()
            .defaults(document("defaults"))
            .user(document("user"))
            .project(document("project"))
            .environment(document("environment"))
            .overrides(document("overrides"));
        let documents = stack.clone().documents();
        let labels: Vec<&str> = documents.iter().map(|d| d.origin().label()).collect();
        assert_eq!(
            labels,
            ["defaults", "user", "project", "environment", "overrides"]
        );

        let documents = stack.sole_source(document("sole")).documents();
        let labels: Vec<&str> = documents.iter().map(|d| d.origin().label()).collect();
        assert_eq!(labels, ["defaults", "sole", "overrides"]);
    }
}
