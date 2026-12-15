use crate::{config::ResolvedConfig, output::ReadBy};
use anyhow::{Context, Result, anyhow};
use globset::{Glob, GlobSet, GlobSetBuilder};
use ignore::WalkBuilder;
use ocomment_core::{
    DeclarativeProfile, Detection, Dialect, Language, TransformOptions, detect_language,
};
use rayon::prelude::*;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
enum Origin {
    File,
    Stdin(Option<PathBuf>),
}

#[derive(Clone, Debug)]
pub struct SourceFile {
    origin: Origin,
    pub path: PathBuf,
    pub source: Vec<u8>,
    pub language: Language,
    pub policy_language: Language,
    pub dialect: Dialect,
    pub options: TransformOptions,
    pub profile: Option<DeclarativeProfile>,
    pub plugin: Option<String>,
    pub detection: &'static str,
}

impl SourceFile {
    pub fn selection_path(&self) -> &Path {
        self.history_path().unwrap_or(&self.path)
    }

    pub fn history_path(&self) -> Option<&Path> {
        match &self.origin {
            Origin::File => Some(&self.path),
            Origin::Stdin(name) => name.as_deref(),
        }
    }

    fn has_reader(&self) -> bool {
        self.language != Language::Unknown || self.profile.is_some() || self.plugin.is_some()
    }

    pub fn read_by(&self) -> ReadBy {
        match (&self.profile, &self.plugin) {
            (Some(profile), _) => ReadBy::Profile(profile.name.clone()),
            (None, Some(plugin)) => ReadBy::Plugin(plugin.clone()),
            (None, None) => ReadBy::Language,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SkippedFile {
    pub path: PathBuf,
    pub reason: String,
    pub error: bool,
    pub explicit: bool,
}

#[derive(Default)]
pub struct Discovery {
    pub files: Vec<SourceFile>,
    pub skipped: Vec<SkippedFile>,
    fatal: Option<anyhow::Error>,
}

impl Discovery {
    fn absorb(&mut self, looked: Looked) {
        match looked {
            Looked::Nothing => {}
            Looked::Found(file) => self.files.push(*file),
            Looked::Passed(skipped) => self.skipped.push(skipped),
            Looked::Fatal(error) => {
                if self.fatal.is_none() {
                    self.fatal = Some(error);
                }
            }
        }
    }
}

pub const STDIN_PATH: &str = "<stdin>";

pub const STDIN_LANGUAGE_HELP: &str = "cannot detect the language of standard input; \
pass --language <LANGUAGE> or --stdin-filename <PATH> (see `ocomment languages`)";

pub const NO_LANGUAGE: &str =
    "no built-in language for this file (see `ocomment languages`; use --language to force)";

fn missing_path_reason() -> String {
    env::current_dir().map_or_else(
        |_| "path does not exist".to_owned(),
        |cwd| {
            format!(
                "path does not exist (checked relative to {})",
                cwd.display()
            )
        },
    )
}

#[derive(Clone, Copy)]
pub enum StdinUse {
    Report,
    Strip,
}

pub fn stdin_source(
    bytes: Vec<u8>,
    resolved: &ResolvedConfig,
    filename: Option<&Path>,
    purpose: StdinUse,
) -> Result<SourceFile, SkippedFile> {
    let skipped = |reason: &str, error: bool| SkippedFile {
        path: PathBuf::from(STDIN_PATH),
        reason: reason.to_owned(),
        error,
        explicit: true,
    };
    let filter = matches!(purpose, StdinUse::Report);
    if filter && bytes.iter().take(8192).any(|byte| *byte == 0) {
        return Err(skipped("binary file (NUL byte)", false));
    }
    let detection = resolved
        .cli_overrides
        .language
        .map(|language| Detection {
            language,
            dialect: resolved.cli_overrides.dialect.unwrap_or(Dialect::Standard),
            reason: "command-line",
        })
        .or_else(|| match filename {
            Some(path) => detect_for_path(path, &bytes, resolved),
            None => detect_language(None, &bytes),
        });
    if filename.is_none() && detection.is_none() {
        return Err(skipped(STDIN_LANGUAGE_HELP, true));
    }
    let path = filename.unwrap_or_else(|| Path::new(STDIN_PATH));
    let mut file = route_source(path, bytes, resolved, detection)
        .map_err(|error| skipped(&format!("{error:#}"), true))?;
    if !file.has_reader() {
        return Err(skipped(STDIN_LANGUAGE_HELP, true));
    }
    if (filter || filename.is_some()) && !resolved.language_is_enabled(file.language) {
        return Err(skipped("language disabled by configuration", false));
    }
    file.origin = Origin::Stdin(filename.map(Path::to_path_buf));
    file.path = PathBuf::from(STDIN_PATH);
    Ok(file)
}

pub const DEFAULT_TARGET: &str = ".";

const GIT_DIRECTORY: &str = ".git";

pub fn discover(
    paths: &[PathBuf],
    resolved: &ResolvedConfig,
    forced_language: Option<Language>,
    forced_dialect: Option<Dialect>,
) -> Result<Discovery> {
    let implicit = [PathBuf::from(DEFAULT_TARGET)];
    let (paths, explicit) = if paths.is_empty() {
        (&implicit[..], false)
    } else {
        (paths, true)
    };
    discover_with_scope(paths, resolved, forced_language, forced_dialect, explicit)
}

pub fn discover_workspace(paths: &[PathBuf], resolved: &ResolvedConfig) -> Result<Discovery> {
    discover_with_scope(paths, resolved, None, None, false)
}

pub fn discover_workspace_with(
    paths: &[PathBuf],
    resolved: &ResolvedConfig,
    forced_language: Option<Language>,
    forced_dialect: Option<Dialect>,
) -> Result<Discovery> {
    discover_with_scope(paths, resolved, forced_language, forced_dialect, false)
}

pub fn proposed_source(
    path: &Path,
    bytes: Vec<u8>,
    resolved: &ResolvedConfig,
    forced_language: Option<Language>,
    forced_dialect: Option<Dialect>,
) -> Result<Discovery> {
    let include = compile_globs(&resolved.config.files.include)?;
    let exclude = compile_globs(&resolved.config.files.exclude)?;
    let generated = crate::generated::Generated::load()?;
    let context = LoadContext {
        resolved,
        forced_language,
        forced_dialect,
        include: &include,
        exclude: &exclude,
        generated: &generated,
    };
    let mut discovery = Discovery::default();
    let path = reported_path(path);
    let relative = resolved.relative_to_root(&path);
    if (!include.is_empty() && !include.is_match(&relative)) || exclude.is_match(&relative) {
        return Ok(discovery);
    }
    match classify(&path, bytes, true, &context) {
        Looked::Fatal(error) => return Err(error),
        looked @ Looked::Nothing | looked @ Looked::Found(_) | looked @ Looked::Passed(_) => {
            discovery.absorb(looked)
        }
    }
    Ok(discovery)
}

fn discover_with_scope(
    paths: &[PathBuf],
    resolved: &ResolvedConfig,
    forced_language: Option<Language>,
    forced_dialect: Option<Dialect>,
    explicit_arguments: bool,
) -> Result<Discovery> {
    let include = compile_globs(&resolved.config.files.include)?;
    let exclude = compile_globs(&resolved.config.files.exclude)?;
    let generated = crate::generated::Generated::load()?;
    let loader = LoadContext {
        resolved,
        forced_language,
        forced_dialect,
        include: &include,
        exclude: &exclude,
        generated: &generated,
    };
    let mut discovery = Discovery::default();
    let targets: Vec<_> = if paths.is_empty() {
        vec![(resolved.root.clone(), false)]
    } else {
        paths
            .iter()
            .cloned()
            .map(|path| (path, explicit_arguments))
            .collect()
    };
    let mut candidates: Vec<(PathBuf, bool, bool)> = Vec::new();
    for (path, explicit_scope) in targets {
        if path.is_file()
            || path
                .symlink_metadata()
                .is_ok_and(|metadata| metadata.file_type().is_symlink())
        {
            candidates.push((path, explicit_scope, explicit_scope));
        } else if path.is_dir() {
            let mut builder = WalkBuilder::new(&path);
            let ignore = resolved.config.files.ignore;
            builder
                .follow_links(resolved.config.files.follow_symlinks)
                .standard_filters(ignore)
                .hidden(!explicit_scope && !resolved.config.files.hidden)
                .git_ignore(ignore)
                .git_global(ignore)
                .git_exclude(ignore)
                .ignore(ignore)
                .parents(ignore);
            if ignore {
                builder.add_custom_ignore_filename(".ocommentignore");
            }
            builder.filter_entry(|entry| entry.file_name() != GIT_DIRECTORY);
            builder.threads(rayon::current_num_threads());
            let found = std::sync::Mutex::new(Vec::new());
            let failed = std::sync::Mutex::new(Vec::new());
            builder.build_parallel().run(|| {
                let found = &found;
                let failed = &failed;
                let root = path.clone();
                Box::new(move |entry| {
                    match entry {
                        Ok(entry) if entry.file_type().is_some_and(|kind| kind.is_file()) => {
                            found
                                .lock()
                                .expect("the walk's collector is not poisoned")
                                .push(entry.into_path());
                        }
                        Ok(_) => {}
                        Err(error) => failed
                            .lock()
                            .expect("the walk's collector is not poisoned")
                            .push(SkippedFile {
                                path: root.clone(),
                                reason: error.to_string(),
                                error: true,
                                explicit: explicit_scope,
                            }),
                    }
                    ignore::WalkState::Continue
                })
            });
            let mut found = found.into_inner().expect("the walk finished");
            found.sort_unstable();
            candidates.extend(found.into_iter().map(|path| (path, explicit_scope, false)));
            discovery
                .skipped
                .extend(failed.into_inner().expect("the walk finished"));
        } else {
            discovery.skipped.push(SkippedFile {
                path,
                reason: missing_path_reason(),
                error: true,
                explicit: explicit_scope,
            });
        }
    }
    for looked in candidates
        .par_iter()
        .map(|(path, explicit_scope, explicit_path)| {
            load_one(path, *explicit_scope, *explicit_path, &loader)
        })
        .collect::<Vec<_>>()
    {
        discovery.absorb(looked);
    }
    if let Some(error) = discovery.fatal.take() {
        return Err(error);
    }
    discovery
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    discovery
        .files
        .dedup_by(|left, right| left.path == right.path);
    discovery.skipped.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(right.error.cmp(&left.error))
            .then(right.explicit.cmp(&left.explicit))
    });
    discovery
        .skipped
        .dedup_by(|left, right| left.path == right.path);
    Ok(discovery)
}

fn reported_path(path: &Path) -> PathBuf {
    match path.strip_prefix(DEFAULT_TARGET) {
        Ok(stripped) if !stripped.as_os_str().is_empty() => stripped.to_path_buf(),
        _ => path.to_path_buf(),
    }
}

struct LoadContext<'a> {
    resolved: &'a ResolvedConfig,
    forced_language: Option<Language>,
    forced_dialect: Option<Dialect>,
    include: &'a GlobSet,
    exclude: &'a GlobSet,
    generated: &'a crate::generated::Generated,
}

enum Looked {
    Nothing,
    Found(Box<SourceFile>),
    Passed(SkippedFile),
    Fatal(anyhow::Error),
}

fn load_one(
    path: &Path,
    explicit_scope: bool,
    explicit_path: bool,
    context: &LoadContext<'_>,
) -> Looked {
    let LoadContext {
        resolved,
        include,
        exclude,
        ..
    } = context;
    let path = &reported_path(path);
    let relative = resolved.relative_to_root(path);
    if (!include.is_empty() && !include.is_match(&relative)) || exclude.is_match(&relative) {
        return Looked::Nothing;
    }
    let link_metadata = match path.symlink_metadata() {
        Ok(value) => value,
        Err(error) => {
            return Looked::Passed(skip(path, explicit_path, error));
        }
    };
    let metadata = if link_metadata.file_type().is_symlink() {
        if !resolved.config.files.follow_symlinks {
            return Looked::Passed(SkippedFile {
                path: path.to_path_buf(),
                reason: "symbolic link".into(),
                error: false,
                explicit: explicit_path,
            });
        }
        match path.metadata() {
            Ok(metadata) if metadata.is_file() => metadata,
            Ok(_) => return Looked::Nothing,
            Err(error) => {
                return Looked::Passed(skip(path, explicit_path, error));
            }
        }
    } else {
        link_metadata
    };
    if !explicit_scope && metadata.len() > resolved.config.files.max_size {
        return Looked::Passed(SkippedFile {
            path: path.to_path_buf(),
            reason: format!("larger than {} bytes", resolved.config.files.max_size),
            error: false,
            explicit: explicit_path,
        });
    }
    let source = match fs::read(path) {
        Ok(value) => value,
        Err(error) => {
            return Looked::Passed(skip(path, explicit_path, error));
        }
    };
    classify(path, source, explicit_path, context)
}

fn classify(
    path: &Path,
    source: Vec<u8>,
    explicit_path: bool,
    context: &LoadContext<'_>,
) -> Looked {
    let LoadContext {
        resolved,
        forced_language,
        forced_dialect,
        generated,
        ..
    } = context;
    if source.iter().take(8192).any(|byte| *byte == 0) {
        return Looked::Passed(SkippedFile {
            path: path.to_path_buf(),
            reason: "binary file (NUL byte)".into(),
            error: false,
            explicit: explicit_path,
        });
    }
    if !resolved.config.files.include_generated && generated.claims(path, &source) {
        return Looked::Passed(SkippedFile {
            path: path.to_path_buf(),
            reason: crate::generated::REASON.into(),
            error: false,
            explicit: explicit_path,
        });
    }
    let built_in = (*forced_language)
        .map(|language| Detection {
            language,
            dialect: forced_dialect.unwrap_or(Dialect::Standard),
            reason: "command-line",
        })
        .or_else(|| detect_for_path(path, &source, resolved));
    let file = match route_source(path, source, resolved, built_in) {
        Ok(value) => value,
        Err(error) => return Looked::Fatal(error),
    };
    let reason = if !resolved.language_is_enabled(file.language) {
        "language disabled by configuration"
    } else if !file.has_reader() {
        NO_LANGUAGE
    } else {
        return Looked::Found(Box::new(file));
    };
    Looked::Passed(SkippedFile {
        path: path.to_path_buf(),
        reason: reason.into(),
        error: false,
        explicit: explicit_path,
    })
}

pub fn route_source(
    path: &Path,
    source: Vec<u8>,
    resolved: &ResolvedConfig,
    built_in: Option<Detection>,
) -> Result<SourceFile> {
    let Detection {
        language: detected_language,
        dialect: detected_dialect,
        reason: detection_reason,
    } = built_in.unwrap_or(Detection {
        language: Language::Unknown,
        dialect: Dialect::Standard,
        reason: "configuration-routing",
    });
    let (language, options) = resolved.for_path(path, detected_language, detected_dialect)?;
    let profile = if language == Language::Unknown {
        profile_for_path(path, resolved)
    } else {
        None
    };
    let plugin = if language == Language::Unknown && profile.is_none() {
        plugin_for_path(path, resolved)
    } else {
        None
    };
    let (policy_language, options) = if plugin.is_some()
        && let Some(found) = detect_language(Some(path), &source)
    {
        resolved.for_path(path, found.language, found.dialect)?
    } else {
        (language, options)
    };
    Ok(SourceFile {
        path: path.to_path_buf(),
        origin: Origin::File,
        source,
        language,
        policy_language,
        dialect: options.scan.dialect,
        options,
        profile,
        plugin,
        detection: detection_reason,
    })
}

pub fn plugin_for_path(path: &Path, resolved: &ResolvedConfig) -> Option<String> {
    plugin_route(path, resolved).map(str::to_owned)
}

fn plugin_route<'a>(path: &Path, resolved: &'a ResolvedConfig) -> Option<&'a str> {
    if resolved.config.plugins.routes.is_empty() {
        return None;
    }
    let extension = path.extension()?.to_str()?.trim_start_matches('.');
    resolved
        .config
        .plugins
        .routes
        .get(&extension.to_ascii_lowercase())
        .map(String::as_str)
}

pub fn detect_for_path(path: &Path, source: &[u8], resolved: &ResolvedConfig) -> Option<Detection> {
    detect_language(Some(path), source).filter(|found| {
        let profile = profile_claim(path, resolved).is_some_and(|(name, _)| {
            resolved.configured_profiles.contains(name) || found.from_markup_markers()
        });
        !profile
            && (plugin_route(path, resolved).is_none()
                || !resolved.language_is_enabled(found.language))
    })
}

pub fn profile_for_path(path: &Path, resolved: &ResolvedConfig) -> Option<DeclarativeProfile> {
    profile_claim(path, resolved)
        .filter(|(name, _)| {
            resolved.configured_profiles.contains(*name) || plugin_route(path, resolved).is_none()
        })
        .map(|(_, profile)| profile.clone())
}

pub fn has_configured_reader(path: &Path, resolved: &ResolvedConfig) -> bool {
    plugin_route(path, resolved).is_some()
        || profile_claim(path, resolved)
            .is_some_and(|(name, _)| resolved.configured_profiles.contains(name))
}

fn profile_claim<'a>(
    path: &Path,
    resolved: &'a ResolvedConfig,
) -> Option<(&'a String, &'a DeclarativeProfile)> {
    let path = crate::config::lexical(&resolved.cwd.join(path));
    let extension = path.extension().and_then(|value| value.to_str());
    resolved
        .config
        .profiles
        .iter()
        .filter_map(|(key, profile)| {
            let depth = profile
                .filenames
                .iter()
                .filter(|candidate| {
                    (!cfg!(windows) || !candidate.contains('\\'))
                        && !candidate
                            .split('/')
                            .any(|part| matches!(part, "" | "." | ".."))
                        && path.ends_with(candidate)
                })
                .map(|candidate| candidate.split('/').count())
                .max()
                .unwrap_or_default();
            let matches = depth > 0
                || extension.is_some_and(|extension| {
                    profile.extensions.iter().any(|candidate| {
                        candidate
                            .trim_start_matches('.')
                            .eq_ignore_ascii_case(extension)
                    })
                });
            matches.then(|| {
                (
                    (
                        !resolved.configured_profiles.contains(key),
                        std::cmp::Reverse(depth),
                    ),
                    (key, profile),
                )
            })
        })
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, claim)| claim)
}

pub(crate) fn compile_globs(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = Glob::new(pattern).map_err(|error| {
            anyhow!(
                "invalid file glob `{}`: {}",
                crate::output::sanitize_path(pattern),
                crate::output::sanitize_message(&error.to_string())
            )
        })?;
        builder.add(glob);
    }
    builder.build().context("cannot compile file globs")
}

fn skip(path: &Path, explicit: bool, error: impl std::fmt::Display) -> SkippedFile {
    SkippedFile {
        path: path.to_path_buf(),
        reason: error.to_string(),
        error: true,
        explicit,
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum NotWalked {
    Hidden,
    Configured,
    TooLarge,
}

impl NotWalked {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Hidden => "hidden file or directory ([files] hidden = false)",
            Self::Configured => "excluded by configuration ([files] include/exclude)",
            Self::TooLarge => "larger than the size limit ([files] max_size)",
        }
    }
}

pub fn not_walked(
    paths: &[PathBuf],
    resolved: &ResolvedConfig,
    reached: &[PathBuf],
) -> Result<Vec<(PathBuf, NotWalked)>> {
    let include = compile_globs(&resolved.config.files.include)?;
    let exclude = compile_globs(&resolved.config.files.exclude)?;
    let implicit = [PathBuf::from(DEFAULT_TARGET)];
    let targets = if paths.is_empty() {
        &implicit[..]
    } else {
        paths
    };
    let reached: std::collections::HashSet<&Path> = reached.iter().map(PathBuf::as_path).collect();
    let mut missed = Vec::new();
    for target in targets {
        if !target.is_dir() {
            continue;
        }
        let ignore = resolved.config.files.ignore;
        let mut builder = WalkBuilder::new(target);
        builder
            .standard_filters(ignore)
            .hidden(false)
            .follow_links(resolved.config.files.follow_symlinks);
        if ignore {
            builder.add_custom_ignore_filename(".ocommentignore");
        }
        builder.filter_entry(|entry| entry.file_name() != GIT_DIRECTORY);
        for entry in builder.build().flatten() {
            if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                continue;
            }
            let path = reported_path(entry.path());
            if reached.contains(path.as_path()) {
                continue;
            }
            if let Some(reason) = kept_out(&path, resolved, &include, &exclude) {
                missed.push((path, reason));
            }
        }
    }
    missed.sort();
    missed.dedup();
    Ok(missed)
}

fn kept_out(
    path: &Path,
    resolved: &ResolvedConfig,
    include: &GlobSet,
    exclude: &GlobSet,
) -> Option<NotWalked> {
    if !resolved.config.files.hidden
        && path
            .components()
            .any(|component| component.as_os_str().to_string_lossy().starts_with('.'))
    {
        return Some(NotWalked::Hidden);
    }
    let relative = resolved.relative_to_root(path);
    if (!include.is_empty() && !include.is_match(&relative)) || exclude.is_match(&relative) {
        return Some(NotWalked::Configured);
    }
    if path
        .metadata()
        .is_ok_and(|metadata| metadata.len() > resolved.config.files.max_size)
    {
        return Some(NotWalked::TooLarge);
    }
    None
}
