use anyhow::{Context, Result, anyhow, bail, ensure};
use globset::{Glob, GlobMatcher};
use ocomment_core::{
    AllowRules, CommentKind, DeclarativeProfile, Dialect, DispositionExplanation, Language, Layout,
    Policy, ProtectedPattern, ScanOptions, StyleRule, StyleRules, TransformOptions,
    validate_profile,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Component, Path, PathBuf},
};

pub const CONFIG_FILE: &str = ".ocomment.toml";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub version: Option<u32>,
    pub files: FilesConfig,
    pub policy: PolicyConfig,
    #[serde(default)]
    pub style: StyleRules,
    pub git: GitConfig,
    pub ratchet: RatchetConfig,
    pub lsp: LspConfig,
    pub languages: BTreeMap<String, LanguageConfig>,
    pub profiles: BTreeMap<String, DeclarativeProfile>,
    pub plugins: PluginsConfig,
    pub overrides: Vec<PathOverride>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FilesConfig {
    pub max_size: u64,
    pub hidden: bool,
    pub follow_symlinks: bool,
    pub ignore: bool,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub include_generated: bool,
}

impl Default for FilesConfig {
    fn default() -> Self {
        Self {
            max_size: 32 * 1024 * 1024,
            hidden: false,
            follow_symlinks: false,
            ignore: true,
            include: Vec::new(),
            exclude: Vec::new(),
            include_generated: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PolicyConfig {
    pub mode: Policy,
    pub layout: Layout,
    pub keep_kind: Vec<CommentKind>,
    pub remove_kind: Vec<CommentKind>,
    pub keep_regex: Vec<String>,
    pub remove_regex: Vec<String>,
    pub force_invalid: bool,
    pub force_protected: bool,
    #[serde(default)]
    pub allow: AllowRules,
    #[serde(default)]
    pub protected: Vec<ProtectedPattern>,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            mode: Policy::default(),
            layout: Layout::Lines,
            keep_kind: Vec::new(),
            remove_kind: Vec::new(),
            keep_regex: Vec::new(),
            remove_regex: Vec::new(),
            force_invalid: false,
            force_protected: false,
            allow: AllowRules::default(),
            protected: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RatchetConfig {
    pub ledger: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GitConfig {
    pub staged: bool,
    pub index_only: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LspConfig {
    pub on_save: bool,
    pub diagnostics: bool,
    pub code_lens: bool,
}

impl Default for LspConfig {
    fn default() -> Self {
        Self {
            on_save: false,
            diagnostics: true,
            code_lens: true,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LanguageConfig {
    pub enabled: Option<bool>,
    pub dialect: Option<Dialect>,
    pub policy: Option<Policy>,
    pub layout: Option<Layout>,
    pub keep_kind: Vec<CommentKind>,
    pub remove_kind: Vec<CommentKind>,
    pub keep_regex: Vec<String>,
    pub remove_regex: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PluginsConfig {
    pub enabled: Vec<String>,
    pub routes: BTreeMap<String, String>,
    pub memory_mib: Option<u32>,
    pub instances: Option<u32>,
    pub fuel_per_byte: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PathOverride {
    pub paths: Vec<String>,
    pub language: Option<Language>,
    pub dialect: Option<Dialect>,
    pub policy: Option<Policy>,
    pub layout: Option<Layout>,
    pub keep_kind: Vec<CommentKind>,
    pub remove_kind: Vec<CommentKind>,
    pub keep_regex: Vec<String>,
    pub remove_regex: Vec<String>,
    pub allow: Option<AllowRules>,
    pub style: Option<StyleRules>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Source {
    #[default]
    Global,
    Language(String),
    Override {
        index: usize,
        paths: Vec<String>,
    },
    Cli {
        flag: &'static str,
    },
}

impl Source {
    fn describe(&self, key: &str, origin: Option<&Path>) -> String {
        match self {
            Self::Global => match origin {
                Some(path) => format!(
                    "{} in {}",
                    policy_table(key),
                    crate::output::sanitize_path(&path.display().to_string())
                ),
                None => "built-in defaults".to_owned(),
            },
            Self::Language(name) => format!("[languages.{name}]"),
            Self::Override { index, paths } => crate::output::sanitize_message(&format!(
                "[[overrides]] #{index}, paths = {paths:?}"
            )),
            Self::Cli { flag } => format!("{flag} on the command line"),
        }
    }
}

const POLICY_KEYS: [&str; 6] = [
    "mode",
    "layout",
    "keep_kind",
    "remove_kind",
    "keep_regex",
    "remove_regex",
];

const ALLOW_KEYS: [&str; 4] = ["tags", "max_lines", "max_doc_lines", "trailing"];

fn style_key(rule: StyleRule) -> &'static str {
    match rule {
        StyleRule::Wrap => "wrap",
        StyleRule::SpaceAfterMarker => "space_after_marker",
        StyleRule::TrailingWhitespace => "trailing_whitespace",
    }
}

fn policy_table(key: &str) -> &'static str {
    match key {
        "expiry" => "[policy.allow.expiry]",
        key if ALLOW_KEYS.contains(&key) => "[policy.allow]",
        key if StyleRule::ALL.map(style_key).contains(&key) => "[style]",
        _ => "[policy]",
    }
}

#[derive(Clone, Debug, Default)]
struct PolicyOrigins {
    fields: BTreeMap<&'static str, PathBuf>,
    expiry: BTreeMap<String, PathBuf>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CliOverrides {
    pub language: Option<Language>,
    pub dialect: Option<Dialect>,
    pub policy: bool,
    pub layout: bool,
    pub keep_kind_from: Option<usize>,
    pub remove_kind_from: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct PolicyTrace {
    pub policy: Source,
    pub keep_kind: Vec<Source>,
    pub remove_kind: Vec<Source>,
    pub keep_regex: Vec<Source>,
    pub remove_regex: Vec<Source>,
    pub allow: Source,
    pub style: Source,
    origins: PolicyOrigins,
}

impl PolicyTrace {
    pub fn origin_of(
        &self,
        explanation: &DispositionExplanation,
        options: &ScanOptions,
        kind: CommentKind,
    ) -> Option<String> {
        let position = |kinds: &[CommentKind], kind: &CommentKind| {
            kinds.iter().position(|value| value == kind)
        };
        let (source, key) = match explanation {
            DispositionExplanation::KeptByKind(kind) => (
                self.keep_kind.get(position(&options.keep_kinds, kind)?)?,
                "keep_kind",
            ),
            DispositionExplanation::RemovedByKind(kind) => (
                self.remove_kind
                    .get(position(&options.remove_kinds, kind)?)?,
                "remove_kind",
            ),
            DispositionExplanation::KeptByRegex { index, .. } => {
                (self.keep_regex.get(*index)?, "keep_regex")
            }
            DispositionExplanation::RemovedByRegex { index, .. } => {
                (self.remove_regex.get(*index)?, "remove_regex")
            }
            DispositionExplanation::RemovedByPolicy { .. }
            | DispositionExplanation::RemovedByDefault { .. }
            | DispositionExplanation::KeptByPolicy { .. }
            | DispositionExplanation::KeptDocumentation { .. }
            | DispositionExplanation::KeptLicense { .. } => (&self.policy, "mode"),
            DispositionExplanation::KeptByTag { tag } if options.allow.tags.contains(tag) => {
                (&self.allow, "tags")
            }
            DispositionExplanation::KeptByTag { tag }
            | DispositionExplanation::RemovedAsExpired { tag, .. } => {
                let path = self.origins.expiry.get(tag).map(PathBuf::as_path);
                return Some(self.allow.describe("expiry", path));
            }
            DispositionExplanation::RemovedAsTrailing => (&self.allow, "trailing"),
            DispositionExplanation::RemovedByLength { .. } => {
                let key = if matches!(kind, CommentKind::DocLine | CommentKind::DocBlock) {
                    "max_doc_lines"
                } else {
                    "max_lines"
                };
                (&self.allow, key)
            }
            DispositionExplanation::RewrittenByStyle { rule } => (&self.style, style_key(*rule)),
            DispositionExplanation::ProtectedPreamble
            | DispositionExplanation::KeptLoadBearing { .. }
            | DispositionExplanation::KeptHtml
            | DispositionExplanation::KeptDirective { .. }
            | DispositionExplanation::KeptStructural { .. } => return None,
        };
        Some(source.describe(key, self.origins.fields.get(key).map(PathBuf::as_path)))
    }

    pub fn origin_at(&self, key: &str, index: usize) -> Option<String> {
        let source = match key {
            "keep_kind" => self.keep_kind.get(index),
            "remove_kind" => self.remove_kind.get(index),
            "keep_regex" => self.keep_regex.get(index),
            "remove_regex" => self.remove_regex.get(index),
            _ => None,
        }?;
        Some(source.describe(key, self.origins.fields.get(key).map(PathBuf::as_path)))
    }
}

struct TracedLayer<'a> {
    source: Source,
    policy: Option<Policy>,
    keep_kind: &'a [CommentKind],
    remove_kind: &'a [CommentKind],
    keep_regex: &'a [String],
    remove_regex: &'a [String],
}

fn attribute<T: Clone + Eq>(
    global: &[T],
    cli_from: Option<usize>,
    flag: &'static str,
    layers: &[(&Source, &[T])],
) -> Vec<Source> {
    let cli_from = cli_from.unwrap_or(usize::MAX);
    let mut sources: Vec<Source> = (0..global.len())
        .map(|index| {
            if index >= cli_from {
                Source::Cli { flag }
            } else {
                Source::Global
            }
        })
        .collect();
    let mut seen = global.to_vec();
    for (source, values) in layers {
        for value in *values {
            if !seen.contains(value) {
                seen.push(value.clone());
                sources.push((*source).clone());
            }
        }
    }
    sources
}

fn scalar_source(overridden: bool, flag: &'static str) -> Source {
    if overridden {
        Source::Cli { flag }
    } else {
        Source::Global
    }
}

struct CompiledOverride {
    matchers: Vec<GlobMatcher>,
    value: PathOverride,
}

#[derive(Clone, Debug, Default)]
pub struct ConfigTrace {
    pub user: Option<PathBuf>,
    pub project: Option<PathBuf>,
    pub explicit: Option<PathBuf>,
}

pub struct ResolvedConfig {
    pub config: Config,
    pub configured_profiles: BTreeSet<String>,
    pub trace: ConfigTrace,
    pub settings_file: PathBuf,
    pub root: PathBuf,
    pub cwd: PathBuf,
    pub cli_overrides: CliOverrides,
    overrides: Vec<CompiledOverride>,
    origins: PolicyOrigins,
}

impl ResolvedConfig {
    pub fn relative_to_root(&self, path: &Path) -> String {
        if path.as_os_str() == crate::files::STDIN_PATH {
            return crate::files::STDIN_PATH.to_owned();
        }
        let joined = self.cwd.join(path);
        let absolute = lexical(&std::path::absolute(&joined).unwrap_or(joined));
        let relative = absolute.strip_prefix(&self.root).unwrap_or(&absolute);
        relative.to_string_lossy().replace('\\', "/")
    }

    pub fn unused_overrides<'a>(
        &'a self,
        paths: impl IntoIterator<Item = &'a Path>,
    ) -> Vec<(usize, &'a [String])> {
        let mut used = vec![false; self.overrides.len()];
        for path in paths {
            let normalized = self.relative_to_root(path);
            for (index, override_) in self.overrides.iter().enumerate() {
                if !used[index]
                    && override_
                        .matchers
                        .iter()
                        .any(|matcher| matcher.is_match(&normalized))
                {
                    used[index] = true;
                }
            }
        }
        self.overrides
            .iter()
            .enumerate()
            .filter(|(index, _)| !used[*index])
            .map(|(index, override_)| (index, override_.value.paths.as_slice()))
            .collect()
    }

    pub fn has_language_override(&self, path: &Path) -> bool {
        let normalized = self.relative_to_root(path);
        self.cli_overrides.language.is_some()
            || self.overrides.iter().any(|rule| {
                rule.value.language.is_some()
                    && rule
                        .matchers
                        .iter()
                        .any(|matcher| matcher.is_match(&normalized))
            })
    }

    pub fn language_is_enabled(&self, path: &Path, language: Language) -> bool {
        if self.cli_overrides.language.is_some() {
            return true;
        }
        let enabled = |key: Language| {
            self.config
                .languages
                .get(key.as_str())
                .and_then(|item| item.enabled)
        };
        if let Some(value) = enabled(language) {
            return value;
        }
        let names = if language == Language::Dockerfile {
            ["Dockerfile", "Containerfile"]
        } else if language == Language::Makefile {
            ["Makefile", "GNUmakefile"]
        } else {
            return true;
        };
        enabled(Language::Shell) != Some(false)
            || !path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| names.iter().any(|former| name.eq_ignore_ascii_case(former)))
    }

    pub fn for_path(
        &self,
        path: &Path,
        language: Language,
        dialect: Dialect,
    ) -> Result<(Language, TransformOptions)> {
        let normalized = self.relative_to_root(path);
        let mut chosen_language = language;
        let mut chosen_dialect = dialect;
        for override_ in &self.overrides {
            if override_
                .matchers
                .iter()
                .any(|matcher| matcher.is_match(&normalized))
                && let Some(value) = override_.value.language
                && value != chosen_language
            {
                chosen_language = value;
                chosen_dialect = Dialect::Standard;
            }
        }
        if let Some(value) = self.cli_overrides.language
            && value != chosen_language
        {
            chosen_language = value;
            chosen_dialect = Dialect::Standard;
        }
        if matches!(
            chosen_language,
            Language::Haskell | Language::Agda | Language::Idris | Language::Cryptol
        ) && chosen_dialect == Dialect::Standard
            && let Some(found) = ocomment_core::detect_language(Some(path), &[])
            && found.language == chosen_language
        {
            chosen_dialect = found.dialect;
        }
        let mut policy = self.config.policy.mode;
        let mut layout = self.config.policy.layout;
        let mut keep = self.config.policy.keep_kind.clone();
        let mut remove = self.config.policy.remove_kind.clone();
        let mut keep_regex = self.config.policy.keep_regex.clone();
        let mut remove_regex = self.config.policy.remove_regex.clone();
        let mut allow = self.config.policy.allow.clone();
        let mut style = self.config.style.clone();

        if let Some(language_config) = self.config.languages.get(chosen_language.as_str()) {
            if let Some(value) = language_config.dialect {
                chosen_dialect = value;
            }
            if let Some(value) = language_config.policy {
                policy = value;
            }
            if let Some(value) = language_config.layout {
                layout = value;
            }
            extend_unique(&mut keep, &language_config.keep_kind);
            extend_unique(&mut remove, &language_config.remove_kind);
            extend_unique(&mut keep_regex, &language_config.keep_regex);
            extend_unique(&mut remove_regex, &language_config.remove_regex);
        }
        for override_ in &self.overrides {
            if override_
                .matchers
                .iter()
                .any(|matcher| matcher.is_match(&normalized))
            {
                if let Some(value) = override_.value.dialect {
                    chosen_dialect = value;
                }
                if let Some(value) = override_.value.policy {
                    policy = value;
                }
                if let Some(value) = override_.value.layout {
                    layout = value;
                }
                extend_unique(&mut keep, &override_.value.keep_kind);
                extend_unique(&mut remove, &override_.value.remove_kind);
                extend_unique(&mut keep_regex, &override_.value.keep_regex);
                extend_unique(&mut remove_regex, &override_.value.remove_regex);
                if let Some(value) = &override_.value.allow {
                    allow = value.clone();
                }
                if let Some(value) = &override_.value.style {
                    style = value.clone();
                }
            }
        }
        if self.cli_overrides.policy {
            policy = self.config.policy.mode;
        }
        if self.cli_overrides.layout {
            layout = self.config.policy.layout;
        }
        if let Some(value) = self.cli_overrides.dialect {
            chosen_dialect = value;
        }
        validate_dialect(chosen_language, chosen_dialect)
            .context("invalid effective language/dialect selection")?;
        let scan = ScanOptions {
            policy,
            dialect: chosen_dialect,
            force_invalid: self.config.policy.force_invalid,
            force_protected: self.config.policy.force_protected,
            keep_kinds: keep,
            remove_kinds: remove,
            keep_regex,
            remove_regex,
            allow,
            style,
            protected: self.config.policy.protected.clone(),
        };
        Ok((chosen_language, TransformOptions { scan, layout }))
    }

    pub fn for_path_traced(
        &self,
        path: &Path,
        language: Language,
        dialect: Dialect,
    ) -> Result<(Language, TransformOptions, PolicyTrace)> {
        let (chosen_language, options) = self.for_path(path, language, dialect)?;
        let normalized = self.relative_to_root(path);
        let mut layers = Vec::new();
        let mut allow = Source::Global;
        let mut style = Source::Global;
        if let Some(config) = self.config.languages.get(chosen_language.as_str()) {
            layers.push(TracedLayer {
                source: Source::Language(chosen_language.as_str().to_owned()),
                policy: config.policy,
                keep_kind: &config.keep_kind,
                remove_kind: &config.remove_kind,
                keep_regex: &config.keep_regex,
                remove_regex: &config.remove_regex,
            });
        }
        for (index, compiled) in self.overrides.iter().enumerate() {
            if !compiled
                .matchers
                .iter()
                .any(|matcher| matcher.is_match(&normalized))
            {
                continue;
            }
            let value = &compiled.value;
            let source = Source::Override {
                index,
                paths: value.paths.clone(),
            };
            if value.allow.is_some() {
                allow = source.clone();
            }
            if value.style.is_some() {
                style = source.clone();
            }
            layers.push(TracedLayer {
                source,
                policy: value.policy,
                keep_kind: &value.keep_kind,
                remove_kind: &value.remove_kind,
                keep_regex: &value.keep_regex,
                remove_regex: &value.remove_regex,
            });
        }
        let cli = self.cli_overrides;
        let keep_kinds: Vec<_> = layers
            .iter()
            .map(|layer| (&layer.source, layer.keep_kind))
            .collect();
        let remove_kinds: Vec<_> = layers
            .iter()
            .map(|layer| (&layer.source, layer.remove_kind))
            .collect();
        let keep_patterns: Vec<_> = layers
            .iter()
            .map(|layer| (&layer.source, layer.keep_regex))
            .collect();
        let remove_patterns: Vec<_> = layers
            .iter()
            .map(|layer| (&layer.source, layer.remove_regex))
            .collect();
        let mut trace = PolicyTrace {
            policy: scalar_source(cli.policy, "--policy"),
            keep_kind: attribute(
                &self.config.policy.keep_kind,
                cli.keep_kind_from,
                "--keep-kind",
                &keep_kinds,
            ),
            remove_kind: attribute(
                &self.config.policy.remove_kind,
                cli.remove_kind_from,
                "--remove-kind",
                &remove_kinds,
            ),
            keep_regex: attribute(&self.config.policy.keep_regex, None, "", &keep_patterns),
            remove_regex: attribute(&self.config.policy.remove_regex, None, "", &remove_patterns),
            allow,
            style,
            origins: self.origins.clone(),
        };
        for layer in &layers {
            if layer.policy.is_some() {
                trace.policy = layer.source.clone();
            }
        }
        if cli.policy {
            trace.policy = Source::Cli { flag: "--policy" };
        }
        Ok((chosen_language, options, trace))
    }
}

pub fn load(explicit: Option<&Path>) -> Result<ResolvedConfig> {
    let cwd = env::current_dir().context("cannot determine current directory")?;
    load_from(&cwd, explicit)
}

pub fn load_from(cwd: &Path, explicit: Option<&Path>) -> Result<ResolvedConfig> {
    let cwd = if cwd.is_absolute() {
        lexical(cwd)
    } else {
        lexical(&env::current_dir()?.join(cwd))
    };
    let explicit_path = explicit.map(|path| {
        let joined = if path.is_absolute() {
            path.to_path_buf()
        } else {
            cwd.join(path)
        };
        lexical(&joined)
    });
    let project_path = explicit_path
        .is_none()
        .then(|| locate_project(&cwd))
        .flatten();
    let user_path = explicit_path
        .is_none()
        .then(user_config_path)
        .flatten()
        .filter(|path| path.is_file());
    let root = explicit_path
        .as_deref()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .or_else(|| {
            project_path
                .as_deref()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        })
        .or_else(|| locate_repository(&cwd))
        .unwrap_or_else(|| cwd.clone());
    let mut merged: toml::Value = toml::from_str(&toml::to_string(&Config::default())?)?;
    let mut trace = ConfigTrace::default();
    let mut origins = PolicyOrigins::default();
    if let Some(path) = &user_path {
        merge_layer(
            &mut merged,
            &mut origins,
            parse_layer(path, false)?,
            path,
            &cwd,
        );
        trace.user = Some(path.clone());
    }
    if let Some(path) = &project_path {
        merge_layer(
            &mut merged,
            &mut origins,
            parse_layer(path, true)?,
            path,
            &cwd,
        );
        trace.project = Some(path.clone());
    }
    if let Some(path) = &explicit_path {
        merge_layer(
            &mut merged,
            &mut origins,
            parse_layer(path, true)?,
            path,
            &cwd,
        );
        trace.explicit = Some(path.to_path_buf());
    }
    let mut config: Config = merged
        .try_into()
        .context("cannot resolve merged configuration")?;
    let configured_profiles = config.profiles.keys().cloned().collect();
    for (name, profile) in bundled_profiles()? {
        config.profiles.entry(name).or_insert(profile);
    }
    for (name, profile) in &mut config.profiles {
        if profile.name.is_empty() {
            profile.name = name.clone();
        }
        validate_profile(profile).map_err(|error| anyhow!(error))?;
    }
    validate_languages(&config)?;
    validate_policy_regexes(&config)?;
    let overrides = compile_overrides(&config.overrides)?;
    let settings_file = if let Some(path) = explicit {
        path.to_path_buf()
    } else if trace.project.is_some() {
        cwd.strip_prefix(&root)?
            .components()
            .map(|_| "..")
            .collect::<PathBuf>()
            .join(CONFIG_FILE)
    } else {
        CONFIG_FILE.into()
    };
    Ok(ResolvedConfig {
        config,
        configured_profiles,
        trace,
        settings_file,
        root,
        cwd,
        cli_overrides: CliOverrides::default(),
        overrides,
        origins,
    })
}

pub fn bundled_profiles() -> Result<Vec<(String, DeclarativeProfile)>> {
    #[derive(Deserialize)]
    struct Bundled {
        profiles: BTreeMap<String, DeclarativeProfile>,
    }
    let bundled: Bundled = toml::from_str(include_str!("../assets/profiles.toml"))
        .context("the embedded profile set is not valid TOML")?;
    Ok(bundled.profiles.into_iter().collect())
}

fn merge_layer(
    merged: &mut toml::Value,
    origins: &mut PolicyOrigins,
    layer: toml::Value,
    path: &Path,
    cwd: &Path,
) {
    let mut record = |table: &toml::Value, keys: &[&'static str]| {
        for &key in keys {
            if table.get(key).is_some() {
                origins.fields.insert(key, origin_label(path, cwd));
            }
        }
    };
    if let Some(policy) = layer.get("policy") {
        record(policy, &POLICY_KEYS);
        if let Some(allow) = policy.get("allow") {
            record(allow, &ALLOW_KEYS);
            if let Some(expiry) = allow.get("expiry").and_then(toml::Value::as_table) {
                for tag in expiry.keys() {
                    origins.expiry.insert(tag.clone(), origin_label(path, cwd));
                }
            }
        }
    }
    if let Some(style) = layer.get("style") {
        record(style, &StyleRule::ALL.map(style_key));
    }
    merge_value(merged, layer);
}

fn origin_label(path: &Path, cwd: &Path) -> PathBuf {
    path.strip_prefix(cwd).unwrap_or(path).to_path_buf()
}

fn validate_languages(config: &Config) -> Result<()> {
    for (name, language_config) in &config.languages {
        let language: Language = name.parse().map_err(|_| {
            anyhow!("unknown language configuration key `{name}`; see `ocomment languages`")
        })?;
        if let Some(dialect) = language_config.dialect {
            validate_dialect(language, dialect)
                .with_context(|| format!("invalid dialect for [languages.{name}]"))?;
        }
    }
    for item in &config.overrides {
        if let (Some(language), Some(dialect)) = (item.language, item.dialect) {
            validate_dialect(language, dialect)
                .context("invalid language/dialect path override")?;
        }
    }
    Ok(())
}

pub fn validate_dialect(language: Language, dialect: Dialect) -> Result<()> {
    let supported = language.dialects();
    ensure!(
        supported.contains(&dialect),
        "unsupported dialect `{dialect}` for {language}; supported: {}",
        supported
            .iter()
            .map(|value| value.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(())
}

fn validate_policy_regexes(config: &Config) -> Result<()> {
    let patterns = config
        .policy
        .keep_regex
        .iter()
        .chain(&config.policy.remove_regex)
        .chain(
            config
                .languages
                .values()
                .flat_map(|language| language.keep_regex.iter().chain(&language.remove_regex)),
        )
        .chain(
            config
                .overrides
                .iter()
                .flat_map(|item| item.keep_regex.iter().chain(&item.remove_regex)),
        );
    for pattern in patterns {
        regex::bytes::Regex::new(pattern).map_err(|error| {
            anyhow!(
                "invalid comment policy regex `{}`: {}",
                crate::output::sanitize_path(pattern),
                crate::output::sanitize_message(&error.to_string())
            )
        })?;
    }
    Ok(())
}

fn parse_layer(path: &Path, require_version: bool) -> Result<toml::Value> {
    let text =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let config: Config = toml::from_str(&text).map_err(|error| {
        let message = error.to_string();
        anyhow!(
            "invalid configuration {}: {}{}",
            crate::output::sanitize_path(&path.display().to_string()),
            crate::output::sanitize_message(&message),
            unknown_key_hint(&message) + &unknown_value_hint(&message)
        )
    })?;
    if require_version && config.version != Some(1) {
        let path = path.display();
        bail!("{path} must contain `version = 1` (add `version = 1` at the top of {path})");
    }
    toml::from_str(&text).with_context(|| format!("cannot parse {}", path.display()))
}

fn merge_value(base: &mut toml::Value, overlay: toml::Value) {
    match (base, overlay) {
        (toml::Value::Table(base), toml::Value::Table(overlay)) => {
            for (key, value) in overlay {
                if key == "overrides" {
                    match value {
                        toml::Value::Array(mut incoming) => {
                            if let Some(toml::Value::Array(existing)) = base.get_mut(&key) {
                                existing.append(&mut incoming);
                            } else {
                                base.insert(key, toml::Value::Array(incoming));
                            }
                        }
                        other @ toml::Value::String(_)
                        | other @ toml::Value::Integer(_)
                        | other @ toml::Value::Float(_)
                        | other @ toml::Value::Boolean(_)
                        | other @ toml::Value::Datetime(_)
                        | other @ toml::Value::Table(_) => {
                            base.insert(key, other);
                        }
                    }
                } else if let Some(existing) = base.get_mut(&key) {
                    merge_value(existing, value);
                } else {
                    base.insert(key, value);
                }
            }
        }
        (base, overlay) => *base = overlay,
    }
}

fn compile_overrides(overrides: &[PathOverride]) -> Result<Vec<CompiledOverride>> {
    overrides
        .iter()
        .cloned()
        .map(|value| {
            if value.paths.is_empty() {
                bail!("each [[overrides]] entry needs at least one path glob");
            }
            let matchers = value
                .paths
                .iter()
                .map(|pattern| {
                    Glob::new(pattern)
                        .with_context(|| format!("invalid override glob `{pattern}`"))
                        .map(|glob| glob.compile_matcher())
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(CompiledOverride { matchers, value })
        })
        .collect()
}

pub(crate) fn lexical(path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(
                    resolved.components().next_back(),
                    Some(Component::Normal(_))
                ) =>
            {
                resolved.pop();
            }
            component @ Component::Prefix(_)
            | component @ Component::RootDir
            | component @ Component::ParentDir
            | component @ Component::Normal(_) => resolved.push(component),
        }
    }
    resolved
}

pub fn locate_project(start: &Path) -> Option<PathBuf> {
    let mut directory = Some(start);
    while let Some(current) = directory {
        let candidate = current.join(CONFIG_FILE);
        if candidate.is_file() {
            return Some(candidate);
        }
        directory = current.parent();
    }
    None
}

pub fn locate_repository(start: &Path) -> Option<PathBuf> {
    let start = if start.is_dir() {
        start
    } else {
        start.parent()?
    };
    start
        .ancestors()
        .find(|directory| directory.join(".git").exists())
        .map(Path::to_path_buf)
}

pub fn user_config_path() -> Option<PathBuf> {
    if let Some(base) = env::var_os("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(base).join("ocomment/config.toml"));
    }
    env::var_os("HOME").map(|base| PathBuf::from(base).join(".config/ocomment/config.toml"))
}

fn extend_unique<T: Clone + Eq>(target: &mut Vec<T>, values: &[T]) {
    for value in values {
        if !target.contains(value) {
            target.push(value.clone());
        }
    }
}

fn unknown_value_hint(message: &str) -> String {
    if message.contains("unknown variant") {
        format!(
            "; this is ocomment {}, so a value it does not know may belong to a newer one",
            env!("CARGO_PKG_VERSION")
        )
    } else {
        String::new()
    }
}

fn unknown_key_hint(message: &str) -> String {
    let Some(after) = message.split("unknown field `").nth(1) else {
        return String::new();
    };
    let Some((unknown, rest)) = after.split_once('`') else {
        return String::new();
    };
    let candidates = rest
        .split("expected one of ")
        .nth(1)
        .unwrap_or("")
        .split([',', '`', '\'', ' '])
        .filter(|value| {
            !value.is_empty()
                && value
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
        });
    let unknown = unknown.as_bytes().to_vec();
    candidates
        .filter(|candidate| candidate.len().abs_diff(unknown.len()) <= 3)
        .map(|candidate| {
            let distance = strsim::generic_levenshtein(&unknown, &candidate.as_bytes().to_vec());
            (candidate, distance)
        })
        .min_by_key(|(_, distance)| *distance)
        .filter(|(_, distance)| *distance <= 3)
        .map_or_else(String::new, |(candidate, _)| {
            format!("; did you mean `{candidate}`?")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typo_hint_uses_nearest_key() {
        let message = "unknown field `layuot`, expected one of `mode`, `layout`, `keep_kind`";
        assert_eq!(unknown_key_hint(message), "; did you mean `layout`?");
    }

    #[test]
    fn typo_hint_uses_byte_distance_and_the_first_closest_candidate() {
        for (key, expected) in [
            ("mat", "; did you mean `map`?"),
            ("map中", "; did you mean `map`?"),
            ("map中x", ""),
            ("map😀", ""),
            ("", "; did you mean `map`?"),
        ] {
            let message = format!("unknown field `{key}`, expected one of `map`, `max`");
            assert_eq!(unknown_key_hint(&message), expected, "{key:?}");
        }
    }

    #[test]
    fn a_traced_lookup_returns_the_untraced_answer_and_lines_up_with_it() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().to_path_buf();
        let mut config = Config::default();
        config.policy.keep_regex = vec!["global".to_owned()];
        config.policy.keep_kind = vec![CommentKind::Line];
        config.languages.insert(
            "rust".to_owned(),
            LanguageConfig {
                keep_regex: vec!["language".to_owned()],
                ..LanguageConfig::default()
            },
        );
        config.overrides = vec![PathOverride {
            paths: vec!["nested/**".to_owned()],
            policy: Some(Policy::All),
            keep_regex: vec!["override".to_owned(), "global".to_owned()],
            ..PathOverride::default()
        }];
        let overrides = compile_overrides(&config.overrides).unwrap();
        let resolved = ResolvedConfig {
            config,
            configured_profiles: BTreeSet::new(),
            trace: ConfigTrace::default(),
            settings_file: CONFIG_FILE.into(),
            root: root.clone(),
            cwd: root.clone(),
            cli_overrides: CliOverrides {
                keep_kind_from: Some(0),
                ..CliOverrides::default()
            },
            overrides,
            origins: PolicyOrigins::default(),
        };
        let path = root.join("nested/a.rs");

        let (language, options) = resolved
            .for_path(&path, Language::Rust, Dialect::Standard)
            .unwrap();
        let (traced_language, traced_options, trace) = resolved
            .for_path_traced(&path, Language::Rust, Dialect::Standard)
            .unwrap();
        assert_eq!(traced_language, language);
        assert_eq!(traced_options, options);

        let override_source = Source::Override {
            index: 0,
            paths: vec!["nested/**".to_owned()],
        };
        assert_eq!(options.scan.keep_regex, ["global", "language", "override"]);
        assert_eq!(
            trace.keep_regex,
            [
                Source::Global,
                Source::Language("rust".to_owned()),
                override_source.clone(),
            ]
        );
        assert_eq!(trace.policy, override_source);
        assert_eq!(
            trace.keep_kind,
            [Source::Cli {
                flag: "--keep-kind"
            }]
        );
    }

    #[test]
    fn repository_root_accepts_directory_and_worktree_markers() {
        for marker_is_directory in [true, false] {
            let root = tempfile::tempdir().unwrap();
            if marker_is_directory {
                fs::create_dir(root.path().join(".git")).unwrap();
            } else {
                fs::write(root.path().join(".git"), "gitdir: elsewhere\n").unwrap();
            }
            let nested = root.path().join("a/b");
            fs::create_dir_all(&nested).unwrap();
            assert_eq!(locate_repository(&nested), Some(root.path().to_path_buf()));
        }
    }
}
