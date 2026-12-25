//! Project generation: validating inputs and writing files safely.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::{
    request::{CreateError, NewProject},
    template,
};

/// Generates the application for `request`.
///
/// Returns a human-readable summary of the created files.
///
/// # Errors
///
/// Returns [`CreateError::InvalidName`] for a name outside the package
/// grammar, [`CreateError::InvalidTemplate`] or [`CreateError::InvalidPart`]
/// for unknown template options, [`CreateError::TargetOccupied`] when the
/// target exists and is not an empty directory,
/// [`CreateError::InvalidFacadePath`] when a local facade path is not a
/// Cargo package, and [`CreateError::Io`] for filesystem failures.
pub fn create(request: &NewProject<'_>) -> Result<String, CreateError> {
    render(request)?.write()
}

/// A validated, rendered project file set that has not been written.
#[must_use = "rendering does not write; call write()"]
pub struct Rendered {
    root: PathBuf,
    files: Vec<(PathBuf, String)>,
}

impl Rendered {
    /// Human-readable summary of the files this set would create.
    pub fn summary(&self) -> String {
        describe(&self.root, &self.files, "Would create")
    }

    /// Writes the file set and returns its summary.
    ///
    /// The file set is staged in a sibling temporary directory and moved into
    /// place only once every file is written, so a failure leaves no partial
    /// project behind.
    ///
    /// # Errors
    ///
    /// Returns [`CreateError::Io`] for filesystem failures.
    pub fn write(self) -> Result<String, CreateError> {
        let mut summary = describe(&self.root, &self.files, "Created");
        let parent = self.root.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent).map_err(|source| CreateError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
        let staging = staging_path(&self.root);
        fs::create_dir(&staging).map_err(|source| CreateError::Io {
            path: staging.clone(),
            source,
        })?;
        if let Err(error) = self
            .stage(&staging)
            .and_then(|()| install(&staging, &self.root))
        {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }

        summary.push_str(&format!(
            "\nNext: cd {} && cargo run -- --help",
            self.root.display()
        ));
        Ok(summary)
    }

    /// Writes every file under the staging directory.
    fn stage(&self, staging: &Path) -> Result<(), CreateError> {
        for (relative, contents) in &self.files {
            let path = staging.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|source| CreateError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
            write_new(&path, contents.as_bytes())?;
        }
        Ok(())
    }
}

/// The sibling directory a rendered set is staged in before the rename.
fn staging_path(root: &Path) -> PathBuf {
    let name = root.file_name().unwrap_or_default().to_string_lossy();
    root.with_file_name(format!(".{name}.tmp-{}", std::process::id()))
}

/// Moves the staged tree into place.
///
/// The preflight only allowed a missing or empty target; an existing empty
/// directory is removed first because Windows cannot rename over it.
fn install(staging: &Path, root: &Path) -> Result<(), CreateError> {
    if root.is_dir() {
        fs::remove_dir(root).map_err(|source| CreateError::Io {
            path: root.to_path_buf(),
            source,
        })?;
    }
    fs::rename(staging, root).map_err(|source| CreateError::Io {
        path: root.to_path_buf(),
        source,
    })
}

/// Validates `request` and renders its file set without writing anything.
///
/// # Errors
///
/// Same validation and filesystem-inspection failures as [`create`].
pub fn render(request: &NewProject<'_>) -> Result<Rendered, CreateError> {
    validate_name(request.name)?;
    let facade = resolve_facade(request.facade_path)?;
    let files = template::files(request, facade.as_deref())?;
    let root = Path::new(request.directory).join(request.name);

    preflight(&root)?;
    Ok(Rendered {
        root,
        files: files
            .into_iter()
            .map(|(path, contents)| (PathBuf::from(path), contents))
            .collect(),
    })
}
pub(crate) fn validate_name(name: &str) -> Result<(), CreateError> {
    let valid = !name.is_empty()
        && name.len() <= 64
        && name.starts_with(|character: char| character.is_ascii_lowercase())
        && name.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '-'
                || character == '_'
        });
    if valid {
        Ok(())
    } else {
        Err(CreateError::InvalidName {
            name: name.to_owned(),
        })
    }
}

/// Resolves an optional local facade path to its canonical UTF-8 form.
fn resolve_facade(facade_path: Option<&str>) -> Result<Option<String>, CreateError> {
    let Some(path) = facade_path else {
        return Ok(None);
    };
    let path = fs::canonicalize(path).map_err(|source| CreateError::Io {
        path: PathBuf::from(path),
        source,
    })?;
    if !path.join("Cargo.toml").is_file() {
        return Err(CreateError::InvalidFacadePath { path });
    }
    let Some(path) = path.to_str() else {
        return Err(CreateError::Io {
            path,
            source: io::Error::new(io::ErrorKind::InvalidData, "path is not valid UTF-8"),
        });
    };
    Ok(Some(manifest_facade_path(path)))
}

/// Normalizes a canonical facade path for a Cargo manifest dependency.
///
/// `fs::canonicalize` produces verbatim `\\?\` paths on Windows, which Cargo
/// cannot resolve as written; forward slashes are portable in TOML strings.
fn manifest_facade_path(path: &str) -> String {
    let path = if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(path).to_owned()
    };
    path.replace('\\', "/")
}

/// Refuses an occupied target before anything is written.
fn preflight(root: &Path) -> Result<(), CreateError> {
    match fs::metadata(root) {
        Ok(metadata) if metadata.is_dir() => {
            let mut entries = fs::read_dir(root).map_err(|source| CreateError::Io {
                path: root.to_path_buf(),
                source,
            })?;
            match entries.next() {
                Some(entry) => {
                    entry.map_err(|source| CreateError::Io {
                        path: root.to_path_buf(),
                        source,
                    })?;
                    Err(CreateError::TargetOccupied {
                        path: root.to_path_buf(),
                    })
                }
                None => Ok(()),
            }
        }
        Ok(_) => Err(CreateError::TargetOccupied {
            path: root.to_path_buf(),
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(CreateError::Io {
            path: root.to_path_buf(),
            source,
        }),
    }
}

/// Writes one new file, never replacing an existing one.
fn write_new(path: &Path, contents: &[u8]) -> Result<(), CreateError> {
    use std::io::Write as _;

    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|source| CreateError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    file.write_all(contents).map_err(|source| CreateError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn describe(root: &Path, files: &[(PathBuf, String)], verb: &str) -> String {
    let mut summary = format!(
        "{verb} {} at {}",
        root.file_name().unwrap_or_default().to_string_lossy(),
        root.display()
    );
    for (relative, _) in files {
        summary.push_str("\n  ");
        summary.push_str(&relative.display().to_string());
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn project<'a>(name: &'a str, directory: &'a str) -> NewProject<'a> {
        NewProject {
            name,
            directory,
            template: "minimal",
            parts: &[],
            facade_path: None,
        }
    }

    fn read(directory: &Path, relative: &str) -> String {
        fs::read_to_string(directory.join(relative)).unwrap()
    }

    #[test]
    fn rejects_names_outside_the_package_grammar() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        for name in ["", "1app", "-app", "MyApp", "my app", "münchen"] {
            let error = create(&project(name, directory)).expect_err("invalid name");
            assert!(matches!(error, CreateError::InvalidName { .. }), "{name}");
        }
    }

    #[test]
    fn render_reports_without_writing() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        let rendered = render(&project("dry-run", directory)).expect("rendered project");

        let root = Path::new(directory).join("dry-run");
        assert!(!root.exists(), "render must not write");
        assert!(rendered.summary().contains("dry-run"));

        let output = rendered.write().expect("written project");
        assert!(root.join("Cargo.toml").is_file());
        assert!(output.contains("Created dry-run"));
    }

    #[test]
    fn creates_the_layered_minimal_project() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        let output = create(&project("hello-world", directory)).expect("generated project");

        let root = Path::new(directory).join("hello-world");
        for relative in [
            "Cargo.toml",
            ".gitignore",
            "README.md",
            "src/main.rs",
            "src/commands/mod.rs",
            "src/commands/surface.rs",
            "src/services/mod.rs",
            "src/services/surface.rs",
            "src/hooks/mod.rs",
            "src/hooks/surface.rs",
        ] {
            assert!(root.join(relative).is_file(), "{relative}");
        }
        assert!(!root.join("src/tests.rs").exists());
        assert!(!root.join("AGENTS.md").exists());
        assert!(output.contains("Created hello-world"));

        let manifest = read(&root, "Cargo.toml");
        assert!(manifest.contains("name = \"hello-world\""));
        assert!(manifest.contains(&format!("version = \"{}\"", env!("CARGO_PKG_VERSION"))));
        let main = read(&root, "src/main.rs");
        assert!(main.contains("commands: [crate::commands::commands]"));
        assert!(!main.contains("mod tests;"));
        let barrel = read(&root, "src/commands/mod.rs");
        assert!(barrel.contains("pub use surface::commands;"));
        assert!(!barrel.contains("#[coconsole::commands]"));
        let commands = read(&root, "src/commands/surface.rs");
        assert!(commands.contains("pub fn greet("));
        assert!(commands.contains("coconsole:generated-commands:begin"));
        let services = read(&root, "src/services/surface.rs");
        assert!(!services.contains("use coconsole::prelude::*;"));
        assert!(services.contains("coconsole:generated-services:end"));
    }

    #[test]
    fn standard_adds_a_group_and_a_service() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        create(&NewProject {
            template: "standard",
            ..project("tasks", directory)
        })
        .expect("generated standard project");

        let root = Path::new(directory).join("tasks");
        let commands = read(&root, "src/commands/surface.rs");
        assert!(commands.contains("pub mod task {"));
        assert!(commands.contains("formatter: crate::services::services::Formatter"));
        let services = read(&root, "src/services/surface.rs");
        assert!(services.contains("pub struct Formatter;"));
        assert!(!services.contains("pub struct Store;"));
        assert!(!read(&root, "src/hooks/surface.rs").contains("pub fn setup"));
    }

    #[test]
    fn advanced_uses_every_area_and_ships_test_and_agents() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        create(&NewProject {
            template: "advanced",
            ..project("full", directory)
        })
        .expect("generated advanced project");

        let root = Path::new(directory).join("full");
        assert!(root.join("src/tests.rs").is_file());
        assert!(root.join("AGENTS.md").is_file());
        assert!(read(&root, "src/main.rs").contains("#[cfg(test)]\nmod tests;"));
        let services = read(&root, "src/services/surface.rs");
        assert!(services.contains("pub struct Formatter;"));
        assert!(services.contains("pub struct Store {"));
        assert!(read(&root, "src/hooks/surface.rs").contains("pub fn setup"));
    }

    #[test]
    fn custom_composes_only_requested_parts() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        let parts = ["hook".to_owned(), "hook".to_owned(), "service".to_owned()];
        create(&NewProject {
            template: "custom",
            parts: &parts,
            ..project("bare", directory)
        })
        .expect("generated custom project");

        let root = Path::new(directory).join("bare");
        let commands = read(&root, "src/commands/surface.rs");
        assert!(!commands.contains("fn greet("));
        assert!(commands.contains("formatter: crate::services::services::Formatter"));
        assert_eq!(
            read(&root, "src/hooks/surface.rs")
                .matches("pub fn setup")
                .count(),
            1
        );
        assert!(!root.join("src/tests.rs").exists());
        assert!(!root.join("AGENTS.md").exists());
    }

    #[test]
    fn config_and_json_parts_wire_features_and_examples() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        let parts = ["json".to_owned(), "config".to_owned()];
        create(&NewProject {
            template: "custom",
            parts: &parts,
            ..project("cap", directory)
        })
        .expect("generated project with capabilities");

        let root = Path::new(directory).join("cap");
        let manifest = read(&root, "Cargo.toml");
        assert!(manifest.contains("features = [\"config\", \"json\"]"));
        assert!(manifest.contains("serde = { version = \"1\""));
        assert!(root.join("src/config/mod.rs").is_file());
        assert!(root.join("coconsole.toml").is_file());
        let main = read(&root, "src/main.rs");
        assert!(main.contains("mod config;"));
        let commands = read(&root, "src/commands/surface.rs");
        assert!(commands.contains("pub fn settings("));
        assert!(commands.contains("pub fn status("));
    }

    #[test]
    fn rejects_unknown_templates_and_parts() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        let error = create(&NewProject {
            template: "fancy",
            ..project("demo", directory)
        })
        .expect_err("unknown template");
        assert!(matches!(error, CreateError::InvalidTemplate { .. }));

        let parts = ["teleporter".to_owned()];
        let error = create(&NewProject {
            template: "custom",
            parts: &parts,
            ..project("demo", directory)
        })
        .expect_err("unknown part");
        assert!(matches!(error, CreateError::InvalidPart { .. }));
    }

    #[test]
    fn refuses_an_occupied_target_without_touching_it() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        create(&project("demo", directory)).expect("first generation");
        let manifest = Path::new(directory).join("demo/Cargo.toml");
        let original = fs::read_to_string(&manifest).unwrap();

        let error = create(&project("demo", directory)).expect_err("occupied target");
        assert!(matches!(error, CreateError::TargetOccupied { .. }));
        assert_eq!(fs::read_to_string(&manifest).unwrap(), original);
    }

    #[test]
    fn accepts_an_existing_empty_directory() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        fs::create_dir(Path::new(directory).join("demo")).unwrap();
        create(&project("demo", directory)).expect("empty target");
    }

    #[test]
    fn local_facade_path_is_canonicalized_and_escaped() {
        let directory = TempDir::new();
        let facade = directory.path().join("facade");
        fs::create_dir_all(&facade).unwrap();
        fs::write(facade.join("Cargo.toml"), "[package]\n").unwrap();
        let directory_text = directory.path().to_str().unwrap();
        let facade_text = facade.to_str().unwrap();
        let canonical = facade.canonicalize().unwrap();
        let expected = manifest_facade_path(canonical.to_str().unwrap());

        let request = NewProject {
            facade_path: Some(facade_text),
            ..project("demo", directory_text)
        };
        create(&request).expect("generated project");
        let manifest =
            fs::read_to_string(Path::new(directory_text).join("demo/Cargo.toml")).unwrap();
        assert!(
            manifest.contains(&format!("path = \"{expected}\"")),
            "{manifest}"
        );
    }

    #[test]
    fn canonical_facade_paths_are_written_as_portable_manifest_paths() {
        assert_eq!(
            manifest_facade_path(r"\\?\C:\repo\facade"),
            "C:/repo/facade"
        );
        assert_eq!(
            manifest_facade_path(r"\\?\UNC\host\share\facade"),
            "//host/share/facade"
        );
        assert_eq!(
            manifest_facade_path("/private/var/facade"),
            "/private/var/facade"
        );
    }

    #[test]
    fn rejects_a_facade_path_without_a_manifest() {
        let directory = TempDir::new();
        let directory = directory.path().to_str().unwrap();
        let request = NewProject {
            facade_path: Some(directory),
            ..project("demo", directory)
        };
        let error = create(&request).expect_err("not a Cargo package");
        assert!(matches!(error, CreateError::InvalidFacadePath { .. }));
    }
}
