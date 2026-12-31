//! Finds the GIR files of libraries, and of the libraries those use.

use std::io;
use std::path::PathBuf;

use super::Repository;
use super::parse::parse;

#[derive(Debug)]
pub enum LoadError {
    /// None of the folders has the file of a library that was asked for.
    NotFound {
        file: String,
    },
    /// Two versions of one library are needed.
    VersionConflict {
        library: String,
        versions: [String; 2],
    },
    Unreadable {
        path: PathBuf,
        error: io::Error,
    },
    Invalid {
        path: PathBuf,
        error: quick_xml::Error,
    },
}

/// The folders that can have GIR files, in the order they are searched:
/// `GI_GIR_PATH`, then those of `XDG_DATA_DIRS`, then the usual ones.
pub fn search_path() -> Vec<PathBuf> {
    let folders = |name| {
        let value = std::env::var_os(name).unwrap_or_default();
        std::env::split_paths(&value)
            .filter(|path| !path.as_os_str().is_empty())
            .collect::<Vec<_>>()
    };
    let mut path = folders("GI_GIR_PATH");
    // the last one is where Homebrew installs on a Mac
    let usual = ["/usr/local/share", "/usr/share", "/opt/homebrew/share"].map(PathBuf::from);
    let data = folders("XDG_DATA_DIRS").into_iter().chain(usual);
    for folder in data.map(|folder| folder.join("gir-1.0")) {
        if !path.contains(&folder) {
            path.push(folder);
        }
    }
    path
}

impl Repository {
    /// Loads `libraries`, each a name and a version like `4.0`, and those they
    /// include. A library that is only included may be missing.
    pub fn load(libraries: &[(&str, &str)], path: &[PathBuf]) -> Result<Repository, LoadError> {
        let mut repository = Repository::default();
        let mut included = Vec::new();
        for (name, version) in libraries {
            if !repository.add(name, version, path, &mut included)? {
                let file = file_name(name, version);
                return Err(LoadError::NotFound { file });
            }
        }
        while let Some((name, version)) = included.pop() {
            if !repository.add(&name, &version, path, &mut included)? {
                repository.missing.insert(name);
            }
        }
        Ok(repository)
    }

    /// Adds one library, and what it includes to `included`. Returns whether
    /// there is a file for it.
    fn add(
        &mut self,
        name: &str,
        version: &str,
        path: &[PathBuf],
        included: &mut Vec<(String, String)>,
    ) -> Result<bool, LoadError> {
        if let Some(loaded) = self.versions.get(name) {
            if loaded == version {
                return Ok(true);
            }
            return Err(LoadError::VersionConflict {
                library: name.to_string(),
                versions: [loaded.clone(), version.to_string()],
            });
        }
        let Some((file, text)) = find(&file_name(name, version), path)? else {
            return Ok(false);
        };
        let library = parse(&text).map_err(|error| LoadError::Invalid { path: file, error })?;
        self.versions.insert(name.to_string(), version.to_string());
        let types = library.types.into_iter();
        self.types.extend(types.map(|t| (t.name.clone(), t)));
        let choices = library.choices.into_iter();
        self.choices.extend(choices.map(|c| (c.name.clone(), c)));
        included.extend(library.includes);
        Ok(true)
    }
}

fn file_name(library: &str, version: &str) -> String {
    format!("{library}-{version}.gir")
}

/// The first file called `name` in `path`, with its text.
fn find(name: &str, path: &[PathBuf]) -> Result<Option<(PathBuf, String)>, LoadError> {
    for file in path.iter().map(|folder| folder.join(name)) {
        match std::fs::read_to_string(&file) {
            Ok(text) => return Ok(Some((file, text))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(LoadError::Unreadable { path: file, error }),
        }
    }
    Ok(None)
}
