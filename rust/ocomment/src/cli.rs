use crate::{
    atomic::{WritePlan, apply_transaction},
    config, coverage, deadline, files, git, hook, interactive, lsp,
    output::{
        self, AnnotationLevel, Detail, Explanations, FileExplanation, Operation, OutputFormat,
        Presentation, ProcessedFile, ProcessedResult, RenderOptions, Verbosity, Writes,
    },
    plugin, ratchet, selftest, tags,
    trace::{TraceMode, trace_decisions, trace_discovery},
    values::{AnnotationLevelArg, CommentKindArg, DialectArg, LanguageArg, LayoutArg, PolicyArg},
};
use anyhow::{Context, Result, bail, ensure};
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::{Shell, generate};
use ocomment_core::{Action, CommentKind, Dialect, Language, PreparedScanner};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    fs,
    io::{self, IsTerminal, Read, Write},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

const LONG_ABOUT: &str = "\
OComment scans source bytes without requiring UTF-8 and reports or removes \
comment tokens. The default policy removes ordinary comments and keeps the \
ones something else depends on: documentation, licence notices, tool and \
language directives, shebangs and encoding lines. Rewrites are prepared and \
committed as one rollback-backed transaction.";

const AFTER_LONG_HELP: &str = "\
EXIT STATUS
  0  The command succeeded.
  1  At least one of the following conditions applies.
     `check` found a removal or rewrite, or `diff` found a change.
     `check` or `fix` needs a decision on a Rust summary.
     `fix --tidy` left a removal, or a staged fix rewrote the index.
     `--deny-skipped` rejected a skipped file.
     `ratchet` found a difference from its ledger.
  2  Invalid source, configuration, plugin, or I/O failure.

FILES
  .ocomment.toml   Project configuration, merged over the user file.
  .ocommentignore  Extra ignore patterns honoured by repository walks.
  .ocomment.lock   Pinned digests of the installed WASM scanner plugins.
  $XDG_CONFIG_HOME/ocomment/config.toml
                   User configuration, merged over the built-in defaults.

EXAMPLES
  ocomment
      Run the default command, `check`, on the current directory.
  ocomment fix --policy all --layout compact src
      Remove every comment under src and close the gaps it leaves.
  ocomment fix --tidy --staged
      Reflow what the style rules decide and leave every removal to you.
  ocomment strip --language rust < before.rs > after.rs
      Strip one file from standard input to standard output.

SEE ALSO
  The complete schemas and guides are available in the OComment repository.";

const MAN_SECTIONS: &str = r#".SH EXIT STATUS
.TP
.B 0
The command succeeded.
.TP
.B 1
At least one of the following conditions applies.
\fBcheck\fR found a removal or rewrite, or \fBdiff\fR found a change.
\fBcheck\fR or \fBfix\fR needs a decision on a Rust summary.
\fBfix \-\-tidy\fR left a removal, or a staged fix rewrote the index.
\fB\-\-deny\-skipped\fR rejected a skipped file.
\fBratchet\fR found a difference from its ledger.
.TP
.B 2
Invalid source, configuration, plugin, or I/O failure.
.SH FILES
.TP
.B \&.ocomment.toml
Project configuration, merged over the user file.
.TP
.B \&.ocommentignore
Extra ignore patterns honoured by repository walks.
.TP
.B \&.ocomment.lock
Pinned digests of the installed WASM scanner plugins.
.TP
.B $XDG_CONFIG_HOME/ocomment/config.toml
User configuration, merged over the built\-in defaults.
.SH EXAMPLES
.TP
.B ocomment
Run the default command, \fBcheck\fR, on the current directory.
.TP
.B ocomment fix \-\-policy all \-\-layout compact src
Remove every comment under src and close the gaps it leaves.
.TP
.B ocomment strip \-\-language rust < before.rs > after.rs
Strip one file from standard input to standard output.
.SH SEE ALSO
The complete schemas and guides are available in the OComment repository.
"#;

#[derive(Parser)]
#[command(
    name = "ocomment",
    bin_name = "ocomment",
    version,
    about = "Check and remove source-code comments safely"
)]
#[command(long_about = LONG_ABOUT)]
#[command(args_conflicts_with_subcommands = true)]
#[command(after_long_help = AFTER_LONG_HELP)]
struct Cli {
    /// Files or directories to check; `-` reads standard input (default: current directory).
    #[arg(value_name = "PATH")]
    paths: Vec<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    common: CommonArgs,
}

#[derive(Clone, Debug, Args)]
pub(crate) struct CommonArgs {
    /// Read this configuration file instead of discovering `.ocomment.toml`.
    #[arg(long, global = true, value_name = "FILE")]
    config: Option<PathBuf>,
    #[command(flatten)]
    policy: PolicyArgs,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Clone, Debug, Args)]
#[command(next_help_heading = "Policy")]
struct PolicyArgs {
    /// Which classes of comment the run is allowed to remove.
    #[arg(
        long,
        global = true,
        value_enum,
        ignore_case = true,
        value_name = "POLICY"
    )]
    policy: Option<PolicyArg>,
    /// How the bytes left behind by a removed comment are laid out.
    #[arg(
        long,
        global = true,
        value_enum,
        ignore_case = true,
        value_name = "LAYOUT"
    )]
    layout: Option<LayoutArg>,
    /// Force this language instead of detecting it from path and contents.
    #[arg(
        long,
        global = true,
        value_enum,
        ignore_case = true,
        value_name = "LANGUAGE"
    )]
    language: Option<LanguageArg>,
    /// Select language and settings by path for strip or `-` in check, diff, and scan.
    #[arg(long, global = true, value_name = "PATH")]
    stdin_filename: Option<PathBuf>,
    /// Force this dialect of the selected language.
    #[arg(
        long,
        global = true,
        value_enum,
        ignore_case = true,
        value_name = "DIALECT"
    )]
    dialect: Option<DialectArg>,
    /// Comma-separated comment kinds to protect on top of the policy.
    #[arg(
        long = "keep-kind",
        global = true,
        value_enum,
        ignore_case = true,
        value_delimiter = ',',
        value_name = "KIND"
    )]
    keep_kind: Vec<CommentKindArg>,
    /// Comma-separated comment kinds to remove regardless of the policy.
    #[arg(
        long = "remove-kind",
        global = true,
        value_enum,
        ignore_case = true,
        value_delimiter = ',',
        value_name = "KIND"
    )]
    remove_kind: Vec<CommentKindArg>,
    /// Scan files another tool writes: lock files, recorded seeds, generated output.
    #[arg(long, global = true)]
    include_generated: bool,
    /// Fail when a file was passed over for one of these reasons, rather than noting it.
    /// With no reason given, the two that are holes rather than decisions: unknown-language and unreadable.
    #[arg(
        long,
        global = true,
        value_name = "REASON",
        value_enum,
        value_delimiter = ',',
        require_equals = true,
        num_args = 0..=1,
        default_missing_value = "unknown-language,unreadable"
    )]
    deny_skipped: Option<Vec<output::SkipReason>>,
    /// Edit a file that failed to scan, outside the bytes the failure covers.
    /// What the scanner calls a comment inside them is a guess: the code under an unterminated block opener is reported as part of it and is not a comment.
    #[arg(long, global = true)]
    force_invalid: bool,
    /// Remove protected comments: shebangs, encoding lines, and the directives the language or its build reads.
    #[arg(long, global = true)]
    force_protected: bool,
}

#[derive(Clone, Debug, Args)]
#[command(next_help_heading = "Output")]
struct OutputArgs {
    /// Output encoding.
    #[arg(
        long,
        global = true,
        value_enum,
        default_value_t,
        value_name = "FORMAT"
    )]
    format: OutputFormat,
    /// When to colour terminal output.
    #[arg(long, global = true, value_enum, default_value_t, value_name = "WHEN")]
    color: ColorChoice,
    /// When to emit terminal hyperlinks for reported paths.
    #[arg(long, global = true, value_enum, default_value_t, value_name = "WHEN")]
    hyperlinks: AutoChoice,
    /// Omit the comment text from human `check` and `scan` lines and from the JSON formats.
    #[arg(long, global = true)]
    no_preview: bool,
    /// The level `--format github` annotates a removable comment at (default: the run's exit status).
    #[arg(long, global = true, value_enum, value_name = "LEVEL")]
    annotation_level: Option<AnnotationLevelArg>,
    /// List every comment `check` and `scan` met and name the rule and setting behind each one.
    #[arg(long, global = true)]
    explain: bool,
    /// Include the byte-for-byte map from the output back to the source in the JSON formats.
    #[arg(long, global = true)]
    source_map: bool,
    /// Record how the run reached its verdicts, on standard error.
    #[arg(long, global = true, value_enum, default_value_t, value_name = "WHEN")]
    trace: TraceChoice,
    /// When to draw the live scanning counter on standard error.
    #[arg(long, global = true, value_enum, default_value_t, value_name = "WHEN")]
    progress: AutoChoice,
    /// How many threads the run uses to walk, read and scan; 0 chooses one per core.
    #[arg(short = 'j', long, global = true, value_name = "N")]
    jobs: Option<usize>,
    /// Also write the end-of-run counts to this file, as one JSON object.
    #[arg(long, global = true, value_name = "FILE")]
    summary: Option<PathBuf>,
    /// Drop the run summary and notes; the command's product (findings, patch, listing) is still written.
    #[arg(short, long, global = true, conflicts_with = "verbose")]
    quiet: bool,
    /// Trace what is scanned and summarize every comment kind and skipped file.
    #[arg(short, long, global = true)]
    verbose: bool,
}

impl CommonArgs {
    pub(crate) fn language(&self) -> Option<Language> {
        self.policy.language.map(Language::from)
    }

    pub(crate) fn dialect(&self) -> Option<Dialect> {
        self.policy.dialect.map(Dialect::from)
    }

    pub(crate) fn config(&self) -> Option<&std::path::Path> {
        self.config.as_deref()
    }

    pub(crate) fn deny_skipped(&self) -> Option<&[output::SkipReason]> {
        self.policy.deny_skipped.as_deref()
    }

    pub(crate) fn hook_arguments(&self, path: PathBuf) -> Option<Vec<String>> {
        command_arguments(self, &GitArgs::default(), &[path])
    }

    pub(crate) fn preview(&self) -> bool {
        !self.output.no_preview
    }

    pub(crate) fn json_options(&self) -> output::JsonOptions {
        output::JsonOptions {
            preview: self.preview(),
            explain: self.output.explain,
            source_map: self.output.source_map,
        }
    }

    fn verbosity(&self) -> Verbosity {
        Verbosity::from_flags(self.output.quiet, self.output.verbose)
    }
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum ColorChoice {
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum AutoChoice {
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum TraceChoice {
    /// Record nothing, and collect nothing to record.
    #[default]
    Off,
    /// One line per step, for a person reading a terminal.
    Human,
    /// One JSON object per line, against `spec/trace.schema.json`.
    Json,
}

impl From<TraceChoice> for TraceMode {
    fn from(value: TraceChoice) -> Self {
        match value {
            TraceChoice::Off => Self::Off,
            TraceChoice::Human => Self::Human,
            TraceChoice::Json => Self::Json,
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Report removals, rewrites, and Rust summary warnings
    Check(TargetArgs),
    /// Remove comments in place through an atomic, rollback-backed transaction
    Fix(FixArgs),
    /// Print a unified diff of the changes fix would make
    Diff {
        #[command(flatten)]
        target: TargetArgs,
        #[arg(
            long,
            help = "Preview only the style changes that `fix --tidy` would make"
        )]
        tidy: bool,
    },
    /// List every comment with its kind, disposition and byte span
    Scan(TargetArgs),
    /// Read source on stdin and write the stripped result to stdout
    Strip,
    /// Run the LSP 3.18 server over stdio
    Lsp,
    /// Write a starter .ocomment.toml or Lefthook configuration
    Init(InitArgs),
    /// Show, locate, explain, or export the resolved configuration
    Config(ConfigArgs),
    /// List built-in languages, extensions, and dialects
    Languages,
    /// List the declarative profiles that read files no built-in language does
    Profiles,
    /// Manage sandboxed WASM scanner plugins
    Plugin(PluginArgs),
    /// Generate shell completions
    Completions {
        /// Shell whose completion script is written to stdout.
        shell: Shell,
    },
    /// Report which files a walk scanned and which it passed over, and why
    Coverage(TargetArgs),
    /// Count the tags this tree's comments open with, against the ones it allows
    Tags(TargetArgs),
    /// Check the tree against its ledger, or record the tree in one
    Ratchet(RatchetArgs),
    /// Answer an agent editing hook in the host's own protocol
    Hook(HookArgs),
    /// Re-run the shared corpus against this binary and report any disagreement
    Selftest,
    /// Diagnose the environment (config, git, plugins, tools)
    Doctor,
    /// Render the roff manual page to stdout
    Man,
}

#[derive(Clone, Debug, Default, Args)]
struct TargetArgs {
    /// Files or directories to process; `-` reads standard input (default: current directory).
    #[arg(value_name = "PATH")]
    paths: Vec<PathBuf>,
    #[command(flatten)]
    git: GitArgs,
}

#[derive(Clone, Debug, Default, Args)]
struct GitArgs {
    #[arg(
        long,
        help = "Read staged files from the Git index, which only `fix` can update"
    )]
    staged: bool,
    /// With `--staged`, do not attempt a uniquely mappable working-tree update.
    #[arg(long, requires = "staged")]
    index_only: bool,
    /// Check only the working-tree files that differ from this revision's merge base with HEAD.
    #[arg(long, value_name = "REV", conflicts_with = "staged")]
    base: Option<String>,
}

#[derive(Args)]
struct FixArgs {
    /// Files or directories to rewrite (default: current directory).
    #[arg(value_name = "PATH")]
    paths: Vec<PathBuf>,
    #[command(flatten)]
    git: GitArgs,
    /// Print the patch `fix` would apply and write nothing.
    #[arg(long)]
    dry_run: bool,
    #[arg(
        long,
        conflicts_with = "interactive",
        help = "Apply style edits and leave removal candidates in place",
        long_help = "Apply style edits and leave removal candidates in place.\n\
                     When writing files, return 1 if removal candidates remain or the Git index changes.\n\
                     With `--dry-run`, preview the same edits as `diff --tidy`.\n\
                     The preview returns 1 for planned style edits.\n\
                     Removal candidates alone leave the preview status at 0."
    )]
    tidy: bool,
    /// Ask about each comment in turn and remove only the accepted ones.
    ///
    /// The index has no working-tree line to show a hunk from, `--dry-run` writes nothing whatever the answers were, and `-q` asks for a run with no commentary at all.
    /// None of the three can also be a conversation.
    #[arg(short = 'i', long, conflicts_with_all = ["staged", "dry_run", "quiet"])]
    interactive: bool,
}

const fn selected_writes(tidy: bool) -> Writes {
    if tidy {
        Writes::RewritesOnly
    } else {
        Writes::Everything
    }
}

impl FixArgs {
    fn target(self) -> TargetArgs {
        TargetArgs {
            paths: self.paths,
            git: self.git,
        }
    }
}

#[derive(Args)]
struct HookArgs {
    /// Which host's hook protocol is spoken on standard input and output.
    #[arg(value_enum)]
    surface: hook::Surface,
}

#[derive(Args)]
struct InitArgs {
    /// Which starter file to write.
    #[arg(value_enum, default_value_t)]
    kind: InitKind,
    /// For the Lefthook hook, run `fix --tidy` instead of `check`.
    ///
    /// The hook writes what the style rules settle and leaves every removal reported and unapplied, which is the shape a gate on every commit wants.
    #[arg(long, conflicts_with = "fix")]
    tidy: bool,
    /// For the Lefthook hook, run `fix` instead of `check`.
    ///
    /// The removals too, including the comments above them that were worth keeping.
    /// `--tidy` is the one that writes nothing a reader would have wanted back.
    #[arg(long)]
    fix: bool,
    /// Replace the file if it already exists.
    #[arg(long, conflicts_with = "stdout")]
    force: bool,
    /// Print the template to standard output and write no file.
    #[arg(long)]
    stdout: bool,
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum InitKind {
    #[default]
    Config,
    Lefthook,
}

#[derive(Args)]
struct ConfigArgs {
    /// Which view of the resolved configuration to print.
    #[arg(value_enum, default_value_t)]
    action: ConfigAction,
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum ConfigAction {
    #[default]
    Show,
    Locate,
    Explain,
    Schema,
}

#[derive(Args)]
struct PluginArgs {
    #[command(subcommand)]
    command: PluginCommand,
}

#[derive(Subcommand)]
enum PluginCommand {
    /// Install a plugin and pin its digest in .ocomment.lock
    Add {
        /// Path or URL of the WASM component to install.
        source: String,
        /// Name to register the plugin under (default: the file stem).
        #[arg(long, value_name = "NAME")]
        name: Option<String>,
        /// Expected SHA-256 digest of the component, verified before install.
        #[arg(long, value_name = "HEX")]
        sha256: Option<String>,
        /// Publisher identity recorded alongside the pinned digest.
        #[arg(long, value_name = "IDENTITY")]
        identity: Option<String>,
    },
    /// Uninstall a plugin and drop its lock entry
    Remove {
        /// Name of the plugin to remove.
        name: String,
    },
    /// List the installed plugins and their pinned digests
    List,
    /// Re-fetch plugins and refresh their pinned digests
    Update {
        /// Name of the plugin to update (default: all of them).
        name: Option<String>,
    },
    /// Check installed plugins against their pinned digests
    Verify {
        /// Name of the plugin to verify (default: all of them).
        name: Option<String>,
    },
    /// Scaffold a new plugin crate from the scanner WIT world
    New {
        /// Directory to create the plugin crate in.
        path: PathBuf,
    },
}

#[derive(Clone, Copy, Default)]
struct RunFlags {
    dry_run: bool,
    interactive: bool,
}

impl RunFlags {
    const NONE: Self = Self {
        dry_run: false,
        interactive: false,
    };
    const DRY_RUN: Self = Self {
        dry_run: true,
        interactive: false,
    };
    const INTERACTIVE: Self = Self {
        dry_run: false,
        interactive: true,
    };
}

fn removal_action_diff() -> bool {
    std::env::var_os("OCOMMENT_BIN").is_some_and(|binary| !binary.is_empty())
        && std::env::var_os("INPUT_COMMAND").is_some_and(|command| command == "diff")
        && std::env::var_os("INPUT_UPLOAD_SARIF")
            .is_some_and(|upload| upload == "true" || upload == "false")
}

pub fn run() -> Result<u8> {
    let cli = Cli::parse();
    let common = cli.common;
    if common.policy.stdin_filename.is_some() {
        let input = match &cli.command {
            None => cli
                .paths
                .iter()
                .any(|path| path.as_os_str() == STDIN_ARGUMENT),
            Some(
                Command::Check(args) | Command::Scan(args) | Command::Diff { target: args, .. },
            ) => args
                .paths
                .iter()
                .any(|path| path.as_os_str() == STDIN_ARGUMENT),
            Some(Command::Strip) => true,
            _ => false,
        };
        ensure!(
            input,
            "--stdin-filename requires `-` with check, scan, or diff, or the strip command"
        );
    }
    if let Some(jobs) = common.output.jobs {
        rayon::ThreadPoolBuilder::new()
            .num_threads(jobs)
            .build_global()
            .context("cannot use that many threads")?;
    }
    if common.output.explain
        && !matches!(
            common.output.format,
            OutputFormat::Human | OutputFormat::Review | OutputFormat::Json | OutputFormat::Jsonl
        )
    {
        bail!("--explain is only available with --format human, review, json or jsonl");
    }
    if common.output.explain
        && !matches!(
            cli.command,
            None | Some(Command::Check(_) | Command::Scan(_))
        )
    {
        bail!("--explain is only available with `check` and `scan`");
    }
    match cli.command {
        None => run_target(
            Operation::Check,
            TargetArgs {
                paths: cli.paths,
                ..Default::default()
            },
            &common,
            RunFlags::NONE,
        ),
        Some(Command::Check(args)) => run_target(Operation::Check, args, &common, RunFlags::NONE),
        Some(Command::Fix(args)) if args.dry_run => {
            let operation = Operation::Diff(selected_writes(args.tidy));
            run_target(operation, args.target(), &common, RunFlags::DRY_RUN)
        }
        Some(Command::Fix(args)) if args.interactive => {
            if !common.output.format.for_a_person() {
                bail!("--interactive is only available with --format human or review");
            }
            if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                bail!("--interactive needs a terminal; run without -i or use `ocomment diff`");
            }
            run_target(
                Operation::Fix(selected_writes(args.tidy)),
                args.target(),
                &common,
                RunFlags::INTERACTIVE,
            )
        }
        Some(Command::Fix(args)) => {
            let operation = Operation::Fix(selected_writes(args.tidy));
            run_target(operation, args.target(), &common, RunFlags::NONE)
        }
        Some(Command::Diff { tidy: true, .. }) if removal_action_diff() => {
            bail!(
                "run `ocomment diff --tidy` directly because the action checks for removable comments"
            );
        }
        Some(Command::Diff { target, tidy }) => run_target(
            Operation::Diff(selected_writes(tidy)),
            target,
            &common,
            RunFlags::NONE,
        ),
        Some(Command::Scan(args)) => run_target(Operation::Scan, args, &common, RunFlags::NONE),
        Some(Command::Strip) => run_strip(&common),
        Some(Command::Lsp) => lsp::run(&common),
        Some(Command::Init(args)) => run_init(args, common.verbosity()),
        Some(Command::Config(args)) => run_config(args, &common),
        Some(Command::Languages) => print_languages(&common),
        Some(Command::Profiles) => print_profiles(&common),
        Some(Command::Plugin(args)) => run_plugin(args, &common),
        Some(Command::Completions { shell }) => run_completions(shell),
        Some(Command::Coverage(target)) => run_coverage(&target, &common),
        Some(Command::Tags(target)) => run_tags(&target, &common),
        Some(Command::Ratchet(args)) => run_ratchet(&args, &common),
        Some(Command::Hook(args)) => hook::run(args.surface, &common),
        Some(Command::Selftest) => selftest::run(common.output.format, common.verbosity()),
        Some(Command::Doctor) => run_doctor(&common),
        Some(Command::Man) => run_man(),
    }
}

pub(crate) fn scan_bytes(
    bytes: &[u8],
    file: &files::SourceFile,
    scanner: &PreparedScanner,
    plugin_host: &plugin::PluginHost,
) -> Result<ocomment_core::ScanReport> {
    if let Some(name) = &file.plugin {
        let extension = file
            .selection_path()
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("unknown")
            .to_ascii_lowercase();
        return plugin_host.scan_report(
            name,
            bytes,
            plugin::PluginLanguage {
                id: &extension,
                policy: file.policy_language,
            },
            file.selection_path(),
            &file.options,
            scanner,
        );
    }
    Ok(match &file.profile {
        Some(profile) => scanner
            .scan_profile(bytes, profile)
            .expect("profiles were validated while loading configuration"),
        None => scanner.scan(bytes, file.language),
    })
}

fn append_option_values(
    args: &mut Vec<String>,
    name: &str,
    values: &[impl ValueEnum],
) -> Option<()> {
    if !values.is_empty() {
        let mut names = Vec::with_capacity(values.len());
        for value in values {
            names.push(value.to_possible_value()?.get_name().to_owned());
        }
        args.push(format!("--{name}={}", names.join(",")));
    }
    Some(())
}

impl PolicyArgs {
    fn append_policy_options(&self, args: &mut Vec<String>) -> Option<()> {
        let Self {
            policy,
            layout,
            language,
            stdin_filename,
            dialect,
            keep_kind,
            remove_kind,
            include_generated,
            deny_skipped,
            force_invalid,
            force_protected,
        } = self;
        if stdin_filename.is_some() {
            return None;
        }
        append_option_values(args, "policy", policy.as_slice())?;
        append_option_values(args, "layout", layout.as_slice())?;
        append_option_values(args, "language", language.as_slice())?;
        append_option_values(args, "dialect", dialect.as_slice())?;
        append_option_values(args, "keep-kind", keep_kind)?;
        append_option_values(args, "remove-kind", remove_kind)?;
        if *include_generated {
            args.push("--include-generated".to_owned());
        }
        if let Some(reasons) = deny_skipped {
            append_option_values(args, "deny-skipped", reasons)?;
        }
        if *force_invalid {
            args.push("--force-invalid".to_owned());
        }
        if *force_protected {
            args.push("--force-protected".to_owned());
        }
        Some(())
    }
}

fn command_arguments(common: &CommonArgs, git: &GitArgs, paths: &[PathBuf]) -> Option<Vec<String>> {
    let mut arguments = Vec::new();
    if let Some(config) = common.config() {
        arguments.push(format!("--config={}", config.to_str()?));
    }
    common.policy.append_policy_options(&mut arguments)?;
    let GitArgs {
        staged,
        index_only,
        base,
    } = git;
    if *staged {
        arguments.push("--staged".to_owned());
        if *index_only {
            arguments.push("--index-only".to_owned());
        }
    } else if let Some(base) = base {
        arguments.push(format!("--base={base}"));
    }
    if !paths.is_empty() {
        arguments.push("--".to_owned());
        for path in paths {
            arguments.push(path.to_str()?.to_owned());
        }
    }
    Some(arguments)
}

fn run_target(
    operation: Operation,
    args: TargetArgs,
    common: &CommonArgs,
    flags: RunFlags,
) -> Result<u8> {
    let mut resolved = config::load(common.config.as_deref())?;
    apply_cli_overrides(&mut resolved, common);
    let plugin_host = plugin::PluginHost::load(&resolved.root, &resolved.config.plugins)?;
    let presentation = presentation(common);
    let verbosity = common.verbosity();
    if common.output.format.for_a_person() {
        trace_run(&resolved, &args.paths, verbosity)?;
    }
    let progress = progress_enabled(common);
    let mut git = args.git;
    git.staged |= resolved.config.git.staged;
    git.index_only |= resolved.config.git.index_only;
    if operation.writes() && !git.staged && args.paths.is_empty() {
        note_fix_scope(&resolved, common)?;
    }
    let rewrites = operation.writes() || flags.dry_run;
    let (paths, stdin) = target_paths(&args.paths, rewrites, git.staged)?;
    ensure!(
        !stdin || git.base.is_none(),
        "cannot read standard input with --base"
    );
    let command_args = if !stdin
        && (common.output.format.for_a_person() || common.output.format == OutputFormat::Agent)
    {
        command_arguments(common, &git, &paths)
    } else {
        None
    };
    if git.staged {
        if common.output.explain {
            bail!(
                "--explain is not available with --staged; explain the working tree with \
                 `ocomment check --explain`"
            );
        }
        return git::run_staged(git::StagedRequest {
            operation,
            paths: &paths,
            format: common.output.format,
            command_args,
            index_only: git.index_only,
            resolved: &mut resolved,
            plugin_host: &plugin_host,
            forced_language: common.language(),
            forced_dialect: common.dialect(),
            presentation,
            verbosity,
            preview: !common.output.no_preview,
            json: common.json_options(),
            annotation_level: common.output.annotation_level.map(AnnotationLevel::from),
            deny_skipped: common.deny_skipped(),
            summary: common.output.summary.as_deref(),
            dry_run: flags.dry_run,
        });
    }
    let discovery = match &git.base {
        Some(base) => base_targets(base, &paths, &mut resolved, common, verbosity)?,
        None => read_targets(&paths, stdin, &resolved, common)?,
    };
    let now = std::time::SystemTime::now();
    let total = discovery.files.len();
    let counter = Progress::default();
    let trace_mode = TraceMode::from(common.output.trace);
    let explain = common.output.explain;
    let needs_explanations =
        explain || trace_mode.is_on() || common.output.format == OutputFormat::Agent;
    let materialize_output = operation.writes()
        || flags.interactive
        || (matches!(operation, Operation::Diff(_)) && common.output.format.for_a_person());
    let materialize_source_map = common.output.source_map
        && matches!(
            common.output.format,
            OutputFormat::Json | OutputFormat::Jsonl
        );
    let needs_plan = materialize_output
        || materialize_source_map
        || operation.is_tidy_preview()
        || matches!(
            common.output.format,
            OutputFormat::Sarif | OutputFormat::Json | OutputFormat::Jsonl
        );
    {
        let stderr = io::stderr();
        let mut sink = stderr.lock();
        let layers = config_trace(&resolved.trace);
        crate::trace::emit(
            &mut sink,
            trace_mode,
            &crate::trace::TraceEvent::ConfigResolved {
                root: output::sanitize_path(&resolved.root.to_string_lossy()),
                sources: &layers,
            },
        )?;
        trace_discovery(&mut sink, trace_mode, &discovery.files, &discovery.skipped)?;
    }
    let mut scanners = HashMap::new();
    for file in &discovery.files {
        if !scanners.contains_key(&file.options.scan) {
            let scanner = PreparedScanner::new(file.options.scan.clone())
                .context("cannot prepare comment policy")?;
            scanners.insert(file.options.scan.clone(), Arc::new(scanner));
        }
    }
    let processed = discovery
        .files
        .into_par_iter()
        .map(|file| {
            let trace = if needs_explanations {
                let (traced_language, traced_options, trace) = resolved.for_path_traced(
                    file.selection_path(),
                    file.policy_language,
                    file.dialect,
                )?;
                debug_assert_eq!(traced_language, file.policy_language);
                debug_assert_eq!(traced_options, file.options);
                Some(trace)
            } else {
                None
            };
            let language = file.language;
            let read_by = file.read_by();
            let options = file.options.clone();
            let scanner = scanners
                .get(&options.scan)
                .expect("every discovered policy was prepared");
            let material = trace.map(|trace| FileExplanation {
                options: options.scan.clone(),
                trace,
            });
            let mut report = scan_bytes(&file.source, &file, scanner, &plugin_host)?;
            let overdue = if let Some(path) = file.history_path() {
                deadline::apply(
                    &resolved.cwd,
                    path,
                    &file.source,
                    &mut report,
                    &options.scan.allow,
                    now,
                )?
            } else {
                deadline::Overdue::default()
            };
            let result = if needs_plan {
                let plan = match operation.half() {
                    Some(Writes::RewritesOnly) => ocomment_core::plan_rewrites(
                        &file.source,
                        report,
                        options.scan.force_invalid,
                    ),
                    Some(Writes::Everything) | None => ocomment_core::plan_report(
                        &file.source,
                        report,
                        options.layout,
                        options.scan.force_invalid,
                    ),
                };
                let result = ProcessedResult::plan(
                    &file.source,
                    plan,
                    materialize_output,
                    materialize_source_map,
                );
                if operation.writes()
                    && result.changed()
                    && (result.report.valid || !options.scan.force_invalid)
                {
                    let rescan = scan_bytes(result.output(), &file, scanner, &plugin_host)?;
                    verify_rewrite(&file.path, &rescan, operation)?;
                }
                result
            } else {
                let changed =
                    (report.valid || scanner.options().force_invalid) && report.changes_bytes();
                ProcessedResult::report(report, changed)
            };
            if progress {
                counter.report(total);
            }
            Ok::<_, anyhow::Error>((
                ProcessedFile {
                    path: file.path,
                    source: file.source,
                    language,
                    read_by,
                    result,
                },
                material,
                overdue,
            ))
        })
        .collect::<Result<Vec<_>>>();
    if progress {
        counter.clear();
    }
    let processed = processed?;
    let mut explanations = Explanations::new();
    let mut files = Vec::with_capacity(processed.len());
    let mut overdue = deadline::Overdue::default();
    for (file, material, file_overdue) in processed {
        if let Some(material) = material {
            explanations.insert(file.path.clone(), material);
        }
        overdue.absorb(&file_overdue);
        files.push(file);
    }

    let report_invalid = output::invalid(&files);
    let io_invalid = discovery.skipped.iter().any(|item| item.error);
    let invalid = report_invalid || io_invalid;
    let may_fix = !io_invalid && (!report_invalid || resolved.config.policy.force_invalid);
    let denied = coverage::denied(&discovery.skipped, common.deny_skipped());
    if flags.interactive && may_fix {
        return run_interactive(
            &files,
            &discovery.skipped,
            &denied,
            invalid,
            presentation,
            verbosity,
        );
    }
    let applied = operation.writes() && may_fix;
    if applied {
        let plans = files
            .iter()
            .filter(|file| file.result.changed())
            .map(|file| WritePlan {
                path: file.path.clone(),
                original: Cow::Borrowed(&file.source),
                replacement: Cow::Borrowed(file.result.output()),
            })
            .collect();
        apply_transaction(plans)?;
    }
    {
        let stderr = io::stderr();
        let mut sink = stderr.lock();
        trace_decisions(&mut sink, trace_mode, &files, &explanations)?;
    }
    output::render_explained(
        &files,
        &discovery.skipped,
        &RenderOptions {
            settings_file: resolved.settings_file.clone(),
            command_args,
            denied_skips: denied.len(),
            format: common.output.format,
            operation,
            presentation,
            verbosity,
            preview: !common.output.no_preview,
            json: common.json_options(),
            explain,
            dry_run: flags.dry_run,
            force_invalid: resolved.config.policy.force_invalid,
            applied,
            policy: resolved.config.policy.mode,
            annotation_level: common.output.annotation_level.map(AnnotationLevel::from),
        },
        &explanations,
    )?;
    if let Some(path) = &common.output.summary {
        output::write_summary(
            path,
            &files,
            &discovery.skipped,
            operation,
            common.deny_skipped().map(|_| denied.len()),
        )?;
    }
    if common.output.format.for_a_person()
        && let Some(line) = overdue.note()
    {
        let stderr = io::stderr();
        let mut sink = stderr.lock();
        output::note(&mut sink, verbosity, Detail::Normal, &line)?;
    }
    let walked = !stdin
        && git.base.is_none()
        && (paths.is_empty() || paths.iter().any(|path| path.is_dir()));
    if walked {
        let (_, root_options, root_trace) = resolved.for_path_traced(
            &resolved.root.clone(),
            Language::Unknown,
            Dialect::Standard,
        )?;
        output::report_unused_settings(&files, &root_options.scan, &root_trace, verbosity)?;
        let reached: Vec<&std::path::Path> = files
            .iter()
            .map(|file| file.path.as_path())
            .chain(discovery.skipped.iter().map(|item| item.path.as_path()))
            .collect();
        output::report_unused_overrides(
            &resolved.unused_overrides(reached.iter().copied()),
            reached.len(),
            verbosity,
        )?;
    }
    if invalid {
        return Ok(2);
    }
    let denied = deny_exit_code(&denied, verbosity, false)?;
    Ok(output::exit_code(operation, &files, false).max(denied))
}

fn verify_rewrite(
    path: &std::path::Path,
    rewritten: &ocomment_core::ScanReport,
    operation: Operation,
) -> Result<()> {
    let path = output::sanitize_path(&path.to_string_lossy());
    ensure!(
        rewritten.valid,
        "{path}: the rewrite does not scan cleanly, so nothing was written. \
         This is a defect in OComment; the file is unchanged."
    );
    let (left, subject) = if operation.half() == Some(Writes::RewritesOnly) {
        let comments = rewritten
            .comments
            .iter()
            .filter(|comment| comment.action() == Action::Rewrite)
            .count();
        (
            comments + rewritten.runs.len(),
            "comment(s) left to rewrite",
        )
    } else {
        let comments = rewritten
            .comments
            .iter()
            .filter(|comment| comment.action().removes())
            .count();
        (comments, "removable comment(s)")
    };
    ensure!(
        left == 0,
        "{path}: the rewrite still holds {left} {subject}, so nothing \
         was written. This is a defect in OComment; the file is unchanged."
    );
    Ok(())
}

fn run_interactive(
    files: &[ProcessedFile],
    skipped: &[files::SkippedFile],
    denied: &[&files::SkippedFile],
    invalid: bool,
    presentation: Presentation,
    verbosity: Verbosity,
) -> Result<u8> {
    let offered: usize = files.iter().map(|file| file.result.edits.len()).sum();
    let selection = {
        let stdin = io::stdin();
        let mut answers = stdin.lock();
        let mut questions = output::stdout();
        let selection = interactive::select(files, &mut answers, &mut questions, &presentation)?;
        output::finish(&mut questions)?;
        selection
    };
    let outcome = output::InteractiveOutcome {
        removed: selection.accepted,
        reviewed: selection.accepted + selection.declined,
        offered,
        changed: selection.plans.len(),
        scanned: files.len(),
    };
    let aborted = selection.aborted;
    if !aborted {
        apply_transaction(selection.plans)?;
    }
    let stderr = io::stderr();
    let mut report = stderr.lock();
    if aborted {
        output::note(
            &mut report,
            verbosity,
            Detail::Normal,
            "Aborted; nothing was written.",
        )?;
        return Ok(0);
    }
    for line in output::skip_lines(skipped, presentation, verbosity) {
        output::note(&mut report, verbosity, Detail::Normal, &line)?;
    }
    let pending = selection.pending.len();
    if pending > 0 {
        let mut findings = output::stdout();
        for message in selection.pending {
            output::wrote(writeln!(findings, "{message}"))?;
        }
        output::finish(&mut findings)?;
    }
    if offered > 0 || pending == 0 {
        output::note(
            &mut report,
            verbosity,
            Detail::Normal,
            &output::interactive_summary(outcome),
        )?;
    }
    if pending > 0 {
        output::note(
            &mut report,
            verbosity,
            Detail::Normal,
            &output::review_summaries(pending),
        )?;
    }
    if invalid {
        return Ok(2);
    }
    let denied = deny_exit_code(denied, verbosity, false)?;
    Ok(denied.max(u8::from(pending > 0)))
}

const STDIN_ARGUMENT: &str = "-";

fn target_paths(paths: &[PathBuf], rewrites: bool, staged: bool) -> Result<(Vec<PathBuf>, bool)> {
    let is_stdin = |path: &PathBuf| path.as_os_str() == STDIN_ARGUMENT;
    match paths.iter().filter(|path| is_stdin(path)).count() {
        0 => return Ok((paths.to_vec(), false)),
        1 => {}
        _ => bail!("cannot read standard input twice; `-` may appear only once"),
    }
    if rewrites {
        bail!("cannot rewrite standard input in place; use `ocomment strip`");
    }
    if staged {
        bail!("cannot read standard input with --staged; the index is the source");
    }
    Ok((
        paths
            .iter()
            .filter(|path| !is_stdin(path))
            .cloned()
            .collect(),
        true,
    ))
}

fn base_targets(
    base: &str,
    paths: &[PathBuf],
    resolved: &mut config::ResolvedConfig,
    common: &CommonArgs,
    verbosity: Verbosity,
) -> Result<files::Discovery> {
    let (root, changed) = git::changed_since(base)?;
    let selected: Vec<PathBuf> = if paths.is_empty() {
        changed
    } else {
        let scopes: Vec<PathBuf> = paths
            .iter()
            .map(|path| config::lexical(&resolved.cwd.join(path)))
            .collect();
        changed
            .into_iter()
            .filter(|path| {
                scopes
                    .iter()
                    .any(|scope| path == scope || path.starts_with(scope))
            })
            .collect()
    };
    resolved.cwd = root;
    if selected.is_empty() {
        let stderr = io::stderr();
        let mut sink = stderr.lock();
        output::note(
            &mut sink,
            verbosity,
            Detail::Normal,
            &format!(
                "--base {}: no changed files to check, so nothing was examined.",
                output::sanitize_message(base)
            ),
        )?;
        return Ok(files::Discovery::default());
    }
    files::discover_workspace_with(&selected, resolved, common.language(), common.dialect())
}

fn read_targets(
    paths: &[PathBuf],
    stdin: bool,
    resolved: &config::ResolvedConfig,
    common: &CommonArgs,
) -> Result<files::Discovery> {
    if !stdin {
        return files::discover(paths, resolved, common.language(), common.dialect());
    }
    let mut discovery = if paths.is_empty() {
        files::Discovery::default()
    } else {
        files::discover(paths, resolved, common.language(), common.dialect())?
    };
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .read_to_end(&mut bytes)
        .context("cannot read standard input")?;
    match files::stdin_source(
        bytes,
        resolved,
        common.policy.stdin_filename.as_deref(),
        files::StdinUse::Report,
    ) {
        Ok(file) => discovery.files.push(file),
        Err(skipped) if skipped.error => {
            let reason = skipped.reason;
            bail!("{reason}")
        }
        Err(skipped) => discovery.skipped.push(skipped),
    }
    discovery
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    discovery
        .skipped
        .sort_by(|left, right| left.path.cmp(&right.path));
    Ok(discovery)
}

fn run_strip(common: &CommonArgs) -> Result<u8> {
    ensure!(
        common.output.format.for_a_person(),
        "`ocomment strip` is only available with --format human or review"
    );
    let mut source = Vec::new();
    io::stdin()
        .lock()
        .read_to_end(&mut source)
        .context("cannot read standard input")?;
    let mut resolved = config::load(common.config.as_deref())?;
    apply_cli_overrides(&mut resolved, common);
    let file = files::stdin_source(
        source,
        &resolved,
        common.policy.stdin_filename.as_deref(),
        files::StdinUse::Strip,
    )
    .map_err(|skipped| anyhow::anyhow!(skipped.reason))?;
    let scanner =
        PreparedScanner::new(file.options.scan.clone()).context("cannot prepare comment policy")?;
    let plugins = if file.plugin.is_some() {
        plugin::PluginHost::load(&resolved.root, &resolved.config.plugins)?
    } else {
        plugin::PluginHost::default()
    };
    let report = scan_bytes(&file.source, &file, &scanner, &plugins)?;
    let result = ocomment_core::plan_report(
        &file.source,
        report,
        file.options.layout,
        file.options.scan.force_invalid,
    )
    .finish(&file.source);
    let stderr = io::stderr();
    let mut report = stderr.lock();
    for diagnostic in &result.report.diagnostics {
        output::note(
            &mut report,
            common.verbosity(),
            Detail::Normal,
            &format!(
                "stdin:{}..{}: {}: {}",
                diagnostic.span.start,
                diagnostic.span.end,
                output::sanitize_message(&diagnostic.code),
                output::sanitize_message(&diagnostic.message)
            ),
        )?;
    }
    if !result.report.valid && !resolved.config.policy.force_invalid {
        return Ok(2);
    }
    let mut stdout = output::stdout();
    output::wrote(stdout.write_all(&result.output))?;
    output::finish(&mut stdout)?;
    Ok(if result.report.valid { 0 } else { 2 })
}

pub(crate) fn apply_cli_overrides(resolved: &mut config::ResolvedConfig, common: &CommonArgs) {
    let policy = &common.policy;
    let config = &mut resolved.config;
    let overrides = &mut resolved.cli_overrides;
    overrides.language = common.language();
    overrides.dialect = common.dialect();
    if let Some(value) = policy.policy {
        config.policy.mode = *value;
        overrides.policy = true;
    }
    if let Some(value) = policy.layout {
        config.policy.layout = *value;
        overrides.layout = true;
    }
    if !policy.keep_kind.is_empty() {
        overrides.keep_kind_from = Some(config.policy.keep_kind.len());
        config
            .policy
            .keep_kind
            .extend(policy.keep_kind.iter().copied().map(CommentKind::from));
    }
    if !policy.remove_kind.is_empty() {
        overrides.remove_kind_from = Some(config.policy.remove_kind.len());
        config
            .policy
            .remove_kind
            .extend(policy.remove_kind.iter().copied().map(CommentKind::from));
    }
    if policy.force_invalid {
        config.policy.force_invalid = true;
    }
    if policy.force_protected {
        config.policy.force_protected = true;
    }
    if policy.include_generated {
        config.files.include_generated = true;
    }
}

const ROFF_PREAMBLE: &str = concat!(r".ie \n(.g .ds Aq \(aq", "\n", r".el .ds Aq '", "\n");

fn append_fragment(page: &mut String, fragment: &[u8]) -> Result<()> {
    let text = std::str::from_utf8(fragment).context("the manual page is not valid UTF-8")?;
    page.push_str(text.strip_prefix(ROFF_PREAMBLE).unwrap_or(text));
    Ok(())
}

fn command_options(command: &clap::Command, path: &str, page: &mut String) -> Result<()> {
    for subcommand in command.get_subcommands() {
        if subcommand.is_hide_set() || subcommand.get_name() == "help" {
            continue;
        }
        let name = format!("{path} {}", subcommand.get_name());
        let mut own = subcommand.clone();
        let inherited: Vec<clap::Id> = own
            .get_arguments()
            .filter(|argument| {
                argument.is_global_set()
                    || argument.get_id() == "help"
                    || argument.get_id() == "version"
            })
            .map(|argument| argument.get_id().clone())
            .collect();
        for id in inherited {
            own = own.mut_arg(id, |argument| argument.hide(true));
        }
        let mut fragment = Vec::new();
        clap_mangen::Man::new(own)
            .render_options_section(&mut fragment)
            .context("cannot render the manual page")?;
        let mut rendered = String::new();
        append_fragment(&mut rendered, &fragment)?;
        if let Some(body) = rendered.strip_prefix(".SH OPTIONS\n")
            && !body.is_empty()
        {
            page.push_str(&format!(".SS {}\n{body}", name.replace('-', "\\-")));
        }
        command_options(subcommand, &name, page)?;
    }
    Ok(())
}

fn run_man() -> Result<u8> {
    let man = clap_mangen::Man::new(Cli::command().after_long_help(None))
        .title("OCOMMENT")
        .manual("User Commands");
    let mut page = String::new();
    let mut fragment = Vec::new();
    man.render_title(&mut fragment)
        .context("cannot render the manual page")?;
    page.push_str(std::str::from_utf8(&fragment).context("the manual page is not valid UTF-8")?);
    type Section = fn(&clap_mangen::Man, &mut dyn Write) -> io::Result<()>;
    for section in [
        clap_mangen::Man::render_name_section as Section,
        clap_mangen::Man::render_synopsis_section,
        clap_mangen::Man::render_description_section,
        clap_mangen::Man::render_options_section,
        clap_mangen::Man::render_subcommands_section,
    ] {
        fragment.clear();
        section(&man, &mut fragment).context("cannot render the manual page")?;
        append_fragment(&mut page, &fragment)?;
    }
    let mut per_command = String::new();
    let mut root = Cli::command();
    root.build();
    command_options(&root, "ocomment", &mut per_command)?;
    if !per_command.is_empty() {
        page.push_str(".SH COMMAND OPTIONS\n");
        page.push_str(&per_command);
    }
    fragment.clear();
    man.render_version_section(&mut fragment)
        .context("cannot render the manual page")?;
    append_fragment(&mut page, &fragment)?;
    if !page.ends_with('\n') {
        page.push('\n');
    }
    page.push_str(MAN_SECTIONS);
    let mut stdout = output::stdout();
    output::wrote(stdout.write_all(page.as_bytes()))?;
    output::finish(&mut stdout)?;
    Ok(0)
}

fn bash_completions(generated: &str) -> String {
    let mut output = String::from(
        r#"_ocomment_candidates() {
    local candidate
    if [[ $1 == -f && ${BASH_VERSINFO[0]} -ge 4 && -n ${COMP_LINE-} ]]; then
        compopt -o filenames
    fi
    while IFS= read -r candidate; do
        COMPREPLY+=("$candidate")
    done < <(compgen "$@")
}

"#,
    );
    for line in generated.lines() {
        let args = line
            .trim_start()
            .strip_prefix("COMPREPLY=(")
            .and_then(|s| s.strip_suffix(')'))
            .and_then(|s| s.trim().strip_prefix("$(compgen "))
            .and_then(|s| s.strip_suffix(')'));
        if let Some(args) = args {
            output.push_str(&line[..line.len() - line.trim_start().len()]);
            output.push_str("_ocomment_candidates ");
            if let Some(path) = args.strip_prefix("-f ") {
                output.push_str("-f -- ");
                output.push_str(path);
            } else {
                output.push_str(args);
            }
        } else {
            output.push_str(line);
        }
        output.push('\n');
        if line == "_ocomment() {" {
            output.push_str("    local IFS=$' \\t\\n'\n");
        }
    }
    output.push_str(
        r#"
if [[ ${BASH_VERSINFO[0]} -lt 4 ]]; then
    complete -F _ocomment -o filenames -o bashdefault -o default ocomment
fi
"#,
    );
    output
}

fn run_completions(shell: Shell) -> Result<u8> {
    let mut script = Vec::new();
    generate(shell, &mut Cli::command(), "ocomment", &mut script);
    if shell == Shell::Bash {
        let generated = std::str::from_utf8(&script).context("invalid Bash completion script")?;
        script = bash_completions(generated).into_bytes();
    }
    let mut stdout = output::stdout();
    output::wrote(stdout.write_all(&script))?;
    output::finish(&mut stdout)?;
    Ok(0)
}

fn run_init(args: InitArgs, verbosity: Verbosity) -> Result<u8> {
    let (path, contents, next_step) = match args.kind {
        InitKind::Config => (
            config::CONFIG_FILE,
            include_str!("../assets/default-config.toml").to_owned(),
            "edit [policy] and run `ocomment check`",
        ),
        InitKind::Lefthook => {
            let command = if args.tidy {
                "ocomment fix --tidy --staged"
            } else if args.fix {
                "ocomment fix --staged"
            } else {
                "ocomment check --staged"
            };
            (
                "lefthook.yml",
                format!("pre-commit:\n  commands:\n    ocomment:\n      run: {command}\n"),
                "run `lefthook install` to activate the hook",
            )
        }
    };
    let mut stdout = output::stdout();
    if args.stdout {
        output::wrote(write!(stdout, "{contents}"))?;
        output::finish(&mut stdout)?;
        return Ok(0);
    }
    write_template(&mut stdout, path, &contents, args.force, next_step)?;
    output::finish(&mut stdout)?;
    note_inherited_config(verbosity)?;
    Ok(0)
}

fn note_inherited_config(verbosity: Verbosity) -> Result<()> {
    let Ok(directory) = std::env::current_dir() else {
        return Ok(());
    };
    let Some(inherited) = directory.parent().and_then(config::locate_project) else {
        return Ok(());
    };
    let stderr = io::stderr();
    let mut report = stderr.lock();
    output::note(
        &mut report,
        verbosity,
        Detail::Normal,
        &format!(
            "note: {} already applies to this directory",
            output::sanitize_path(&inherited.display().to_string())
        ),
    )
}

fn write_template(
    output: &mut impl Write,
    path: &str,
    contents: &str,
    force: bool,
    next_step: &str,
) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true);
    if force {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    let mut file = options.open(path).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            anyhow::anyhow!(
                "{path} already exists; use --force to overwrite or --stdout to print the template"
            )
        } else {
            anyhow::Error::new(error).context(format!("cannot write {path}"))
        }
    })?;
    file.write_all(contents.as_bytes())
        .with_context(|| format!("cannot write {path}"))?;
    output::wrote(writeln!(output, "created {path} — {next_step}"))?;
    Ok(())
}

fn run_config(args: ConfigArgs, common: &CommonArgs) -> Result<u8> {
    ensure!(
        common.output.format.for_a_person(),
        "`ocomment config` is only available with --format human or review"
    );
    let mut stdout = output::stdout();
    match args.action {
        ConfigAction::Schema => {
            output::wrote(write!(
                stdout,
                "{}",
                include_str!("../assets/config.schema.json")
            ))?;
        }
        action @ ConfigAction::Show
        | action @ ConfigAction::Locate
        | action @ ConfigAction::Explain => {
            let mut resolved = config::load(common.config.as_deref())?;
            apply_cli_overrides(&mut resolved, common);
            match action {
                ConfigAction::Show => {
                    resolved.config.version = Some(1);
                    output::wrote(write!(
                        stdout,
                        "{}",
                        toml::to_string_pretty(&resolved.config)?
                    ))?;
                }
                ConfigAction::Locate => {
                    if let Some(path) = &resolved.trace.user {
                        output::wrote(writeln!(
                            stdout,
                            "user\t{}",
                            output::sanitize_path(&path.display().to_string())
                        ))?;
                    }
                    if let Some(path) = &resolved.trace.project {
                        output::wrote(writeln!(
                            stdout,
                            "project\t{}",
                            output::sanitize_path(&path.display().to_string())
                        ))?;
                    }
                    if let Some(path) = &resolved.trace.explicit {
                        output::wrote(writeln!(
                            stdout,
                            "explicit\t{}",
                            output::sanitize_path(&path.display().to_string())
                        ))?;
                    }
                    if resolved.trace.user.is_none()
                        && resolved.trace.project.is_none()
                        && resolved.trace.explicit.is_none()
                    {
                        output::wrote(writeln!(stdout, "built-in defaults"))?;
                    }
                }
                ConfigAction::Explain => {
                    output::wrote(writeln!(
                        stdout,
                        "precedence: built-in < XDG user < project < path override < CLI"
                    ))?;
                    output::wrote(writeln!(stdout, "root: {}", root_row(&resolved)))?;
                    output::wrote(writeln!(
                        stdout,
                        "policy: {}; layout: {}",
                        resolved.config.policy.mode, resolved.config.policy.layout
                    ))?;
                    let (_, root_options, root_trace) = resolved.for_path_traced(
                        &resolved.root.clone(),
                        Language::Unknown,
                        Dialect::Standard,
                    )?;
                    let scan = &root_options.scan;
                    let mut wrote_any = false;
                    for (key, kinds) in [
                        ("keep_kind", &scan.keep_kinds),
                        ("remove_kind", &scan.remove_kinds),
                    ] {
                        for (index, kind) in kinds.iter().enumerate() {
                            wrote_any = true;
                            output::wrote(writeln!(
                                stdout,
                                "{key} #{index} `{kind}`{}",
                                setting_origin(&root_trace, key, index)
                            ))?;
                        }
                    }
                    for (key, patterns) in [
                        ("keep_regex", &scan.keep_regex),
                        ("remove_regex", &scan.remove_regex),
                    ] {
                        for (index, pattern) in patterns.iter().enumerate() {
                            wrote_any = true;
                            output::wrote(writeln!(
                                stdout,
                                "{key} #{index} `{}`{}",
                                output::sanitize_message(pattern),
                                setting_origin(&root_trace, key, index)
                            ))?;
                        }
                    }
                    if wrote_any {
                        output::wrote(writeln!(
                            stdout,
                            "a walk reports any of these that met no comment; \
                             `ocomment check` over the root is that walk"
                        ))?;
                    } else {
                        output::wrote(writeln!(
                            stdout,
                            "no keep_kind, remove_kind, keep_regex or remove_regex is set"
                        ))?;
                    }
                }
                ConfigAction::Schema => unreachable!(),
            }
        }
    }
    output::finish(&mut stdout)?;
    Ok(0)
}

fn setting_origin(trace: &config::PolicyTrace, key: &str, index: usize) -> String {
    trace
        .origin_at(key, index)
        .map_or_else(String::new, |origin| format!(" ({origin})"))
}

const LANGUAGE_TABLE: &str = include_str!("../assets/languages.toml");

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct LanguageRow {
    name: String,
    editor_ids: Vec<String>,
    extensions: Vec<String>,
    dialects: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    extension_dialects: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reserved_names: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    shebangs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LanguageTable {
    version: u32,
    languages: Vec<LanguageRow>,
}

fn language_table() -> Result<Vec<LanguageRow>> {
    let table: LanguageTable = toml::from_str(LANGUAGE_TABLE)
        .context("the embedded spec/languages.toml is not a language table")?;
    ensure!(
        table.version == 1,
        "the embedded spec/languages.toml is version {}, which this build does not know",
        table.version
    );
    Ok(table.languages)
}

fn print_languages(common: &CommonArgs) -> Result<u8> {
    let rows = language_table()?;
    let mut stdout = output::stdout();
    match common.output.format {
        OutputFormat::Human | OutputFormat::Review => {
            output::wrote(writeln!(stdout, "language\textensions\tdialects\tnotes"))?;
            for row in &rows {
                let extensions = row.extensions.join(",");
                let dialects = row.dialects.join(",");
                let line = match &row.notes {
                    Some(notes) => format!("{}\t{extensions}\t{dialects}\t{notes}", row.name),
                    None => format!("{}\t{extensions}\t{dialects}", row.name),
                };
                output::wrote(writeln!(stdout, "{line}"))?;
            }
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&rows)
                .context("cannot render the language table as JSON")?;
            output::wrote(writeln!(stdout, "{json}"))?;
        }
        OutputFormat::Jsonl | OutputFormat::Sarif | OutputFormat::Github | OutputFormat::Agent => {
            bail!("`ocomment languages` is only available with --format human or --format json")
        }
    }
    output::finish(&mut stdout)?;
    Ok(0)
}

#[derive(Serialize)]
struct ProfileRow {
    name: String,
    source: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    filenames: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    extensions: Vec<String>,
    comments: Vec<String>,
}

fn profile_table(common: &CommonArgs) -> Result<Vec<ProfileRow>> {
    let resolved = config::load(common.config.as_deref())?;
    Ok(resolved
        .config
        .profiles
        .iter()
        .map(|(name, profile)| ProfileRow {
            name: name.clone(),
            source: if resolved.configured_profiles.contains(name) {
                "configured"
            } else {
                "bundled"
            },
            filenames: profile.filenames.clone(),
            extensions: profile.extensions.clone(),
            comments: profile
                .line_comments
                .iter()
                .map(|delimiter| delimiter.start.clone())
                .chain(
                    profile
                        .block_comments
                        .iter()
                        .map(|delimiter| format!("{}…{}", delimiter.start, delimiter.end)),
                )
                .collect(),
        })
        .collect())
}

fn print_profiles(common: &CommonArgs) -> Result<u8> {
    let rows = profile_table(common)?;
    let mut stdout = output::stdout();
    match common.output.format {
        OutputFormat::Human | OutputFormat::Review => {
            output::wrote(writeln!(stdout, "profile\tsource\tfiles\tcomments"))?;
            for row in &rows {
                let files = row
                    .filenames
                    .iter()
                    .cloned()
                    .chain(row.extensions.iter().map(|extension| {
                        let mut suffix = format!(".{}", extension.trim_start_matches('.'));
                        if row.filenames.contains(&suffix) {
                            suffix.insert(0, '*');
                        }
                        suffix
                    }))
                    .collect::<Vec<_>>()
                    .join(",");
                output::wrote(writeln!(
                    stdout,
                    "{}\t{}\t{files}\t{}",
                    row.name,
                    row.source,
                    row.comments.join(" ")
                ))?;
            }
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(&rows)
                .context("cannot render the profile table as JSON")?;
            output::wrote(writeln!(stdout, "{json}"))?;
        }
        OutputFormat::Jsonl | OutputFormat::Sarif | OutputFormat::Github | OutputFormat::Agent => {
            bail!("`ocomment profiles` is only available with --format human or --format json")
        }
    }
    output::finish(&mut stdout)?;
    Ok(0)
}

fn run_plugin(args: PluginArgs, common: &CommonArgs) -> Result<u8> {
    let resolved = config::load(common.config.as_deref())?;
    let mut stdout = output::stdout();
    match args.command {
        PluginCommand::Add {
            source,
            name,
            sha256,
            identity,
        } => plugin::add(
            &mut stdout,
            &resolved.root,
            &source,
            name.as_deref(),
            sha256.as_deref(),
            identity.as_deref(),
        )?,
        PluginCommand::Remove { name } => plugin::remove(&mut stdout, &resolved.root, &name)?,
        PluginCommand::List => plugin::list(&mut stdout, &resolved.root)?,
        PluginCommand::Update { name } => {
            plugin::update(&mut stdout, &resolved.root, name.as_deref())?;
        }
        PluginCommand::Verify { name } => {
            plugin::verify(&mut stdout, &resolved.root, name.as_deref())?;
        }
        PluginCommand::New { path } => plugin::new_plugin(&mut stdout, &path)?,
    }
    output::finish(&mut stdout)?;
    Ok(0)
}

const STAGED_READS: &str = "--staged";

const PROBED_TOOLS: [(&str, &[&str], &str); 5] = [
    ("git", &["--version"], STAGED_READS),
    ("curl", &["--version"], plugin::HTTPS_SOURCES),
    ("gh", &["--version"], plugin::GH_SOURCES),
    ("oras", &["version"], plugin::OCI_SOURCES),
    ("cosign", &["version"], plugin::SIGNATURE_VERIFICATION),
];

enum Probe {
    Found(String),
    Missing,
    Failed(String),
}

fn probe(tool: &str, args: &[&str]) -> Probe {
    let output = match std::process::Command::new(tool).args(args).output() {
        Ok(output) => output,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Probe::Missing,
        Err(error) => return Probe::Failed(error.to_string()),
    };
    let version = version_line(&output.stdout).or_else(|| version_line(&output.stderr));
    match (output.status.success(), version) {
        (true, Some(line)) => Probe::Found(line),
        (true, None) => Probe::Failed("ran but said nothing about itself".to_owned()),
        (false, Some(line)) => Probe::Failed(line),
        (false, None) => Probe::Failed(output.status.to_string()),
    }
}

fn version_line(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut fallback = None;
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if line.chars().any(|character| character.is_ascii_digit()) {
            return Some(output::sanitize_line(line));
        }
        fallback.get_or_insert_with(|| output::sanitize_line(line));
    }
    fallback
}

#[derive(Clone, Debug, Args)]
struct RatchetArgs {
    /// Rewrite the ledger to match the tree, rather than checking against it.
    #[arg(long)]
    update: bool,
    /// Files or directories to compare with the ledger (default: current directory).
    #[arg(value_name = "PATH")]
    paths: Vec<PathBuf>,
}

fn run_ratchet(args: &RatchetArgs, common: &CommonArgs) -> Result<u8> {
    let mut resolved = config::load(common.config.as_deref())?;
    apply_cli_overrides(&mut resolved, common);
    ensure!(
        !resolved.config.git.staged,
        "ratchet requires a working tree. Disable staged in [git] before using the ledger."
    );
    let configured = resolved.config.ratchet.ledger.clone();
    ensure!(
        !configured.is_empty(),
        "no ledger is configured; set `[ratchet] ledger` in .ocomment.toml \
         (for example `ledger = \".ocomment-ledger\"`)"
    );
    let ledger = ratchet::path(&resolved.root, &configured);
    let (paths, stdin) = target_paths(&args.paths, false, false)?;
    ensure!(
        !stdin,
        "a ledger records a tree; standard input is one source with no tree around it"
    );
    let discovery = read_targets(&paths, false, &resolved, common)?;
    let denied = coverage::denied(&discovery.skipped, common.deny_skipped());
    let denied = deny_exit_code(&denied, common.verbosity(), false)?;
    if denied != 0 {
        return Ok(denied);
    }
    let found = ratchet::count(
        &scan_for_counts(discovery.files, &resolved)?,
        &resolved.root,
    );

    if args.update {
        ratchet::write(&ledger, &found, common.verbosity())?;
        return Ok(0);
    }
    let recorded = ratchet::read(&ledger)?;
    let drift = ratchet::compare(&recorded, &found);
    ratchet::report(&drift, &ledger, common.output.format, common.verbosity())?;
    Ok(u8::from(!drift.is_empty()))
}

fn scan_for_counts(
    sources: Vec<files::SourceFile>,
    resolved: &config::ResolvedConfig,
) -> Result<Vec<ProcessedFile>> {
    let plugin_host = plugin::PluginHost::load(&resolved.root, &resolved.config.plugins)?;
    let mut scanners: HashMap<ocomment_core::ScanOptions, Arc<PreparedScanner>> = HashMap::new();
    let mut files = Vec::with_capacity(sources.len());
    for file in sources {
        let scanner = match scanners.get(&file.options.scan) {
            Some(scanner) => Arc::clone(scanner),
            None => {
                let scanner = Arc::new(
                    PreparedScanner::new(file.options.scan.clone())
                        .context("cannot prepare comment policy")?,
                );
                scanners.insert(file.options.scan.clone(), Arc::clone(&scanner));
                scanner
            }
        };
        let report = scan_bytes(&file.source, &file, &scanner, &plugin_host)?;
        let changed = report.changes_bytes();
        let read_by = file.read_by();
        files.push(ProcessedFile {
            path: file.path,
            source: file.source,
            language: file.language,
            read_by,
            result: ProcessedResult::report(report, changed),
        });
    }
    Ok(files)
}

fn report_targets(
    command: &str,
    target: &TargetArgs,
    resolved: &mut config::ResolvedConfig,
    common: &CommonArgs,
) -> Result<files::Discovery> {
    let staged = target.git.staged;
    let (paths, stdin) = target_paths(&target.paths, false, staged)?;
    ensure!(
        !stdin,
        "{command} reports on a walk; standard input is one source with no walk around it"
    );
    if staged {
        git::discover_staged(
            &paths,
            resolved,
            common.language(),
            common.dialect(),
            common.verbosity(),
        )
    } else if let Some(base) = &target.git.base {
        base_targets(base, &paths, resolved, common, common.verbosity())
    } else {
        read_targets(&paths, stdin, resolved, common)
    }
}

fn run_coverage(target: &TargetArgs, common: &CommonArgs) -> Result<u8> {
    let mut resolved = config::load(common.config.as_deref())?;
    apply_cli_overrides(&mut resolved, common);
    let discovery = report_targets("coverage", target, &mut resolved, common)?;
    let not_walked = if target.git.staged || target.git.base.is_some() {
        Vec::new()
    } else {
        let reached: Vec<PathBuf> = discovery
            .files
            .iter()
            .map(|file| file.path.clone())
            .chain(discovery.skipped.iter().map(|item| item.path.clone()))
            .collect();
        files::not_walked(&target.paths, &resolved, &reached)?
    };
    let coverage = coverage::Coverage::compute(&discovery.files, &discovery.skipped, &not_walked);
    coverage::render(&coverage, common.output.format)?;
    let denied = coverage::denied(&discovery.skipped, common.deny_skipped());
    deny_exit_code(&denied, common.verbosity(), target.git.staged)
}

fn run_tags(target: &TargetArgs, common: &CommonArgs) -> Result<u8> {
    let mut resolved = config::load(common.config.as_deref())?;
    apply_cli_overrides(&mut resolved, common);
    let discovery = report_targets("tags", target, &mut resolved, common)?;
    let plugin_host = plugin::PluginHost::load(&resolved.root, &resolved.config.plugins)?;
    let mut inventory = tags::Inventory::new(&resolved.config.policy.allow);
    let mut scanners = HashMap::new();
    for file in &discovery.files {
        if !scanners.contains_key(&file.options.scan) {
            let scanner = PreparedScanner::new(file.options.scan.clone())
                .context("cannot prepare comment policy")?;
            scanners.insert(file.options.scan.clone(), Arc::new(scanner));
        }
        let scanner = scanners
            .get(&file.options.scan)
            .expect("every discovered policy was prepared");
        let report = scan_bytes(&file.source, file, scanner, &plugin_host)?;
        inventory.absorb(file, &report);
    }
    let scope = if target.git.staged {
        tags::Scope::Staged
    } else if target.git.base.is_some() {
        tags::Scope::Base
    } else if target.paths.is_empty() {
        tags::Scope::Walk
    } else {
        tags::Scope::Paths
    };
    tags::render(&inventory, common.output.format, scope)?;
    let denied = coverage::denied(&discovery.skipped, common.deny_skipped());
    deny_exit_code(&denied, common.verbosity(), target.git.staged)
}

pub(crate) fn deny_exit_code(
    denied: &[&files::SkippedFile],
    verbosity: Verbosity,
    staged: bool,
) -> Result<u8> {
    if denied.is_empty() {
        return Ok(0);
    }
    let stderr = io::stderr();
    let mut report = stderr.lock();
    for item in denied {
        output::note(
            &mut report,
            verbosity,
            Detail::Normal,
            &format!(
                "{}: passed over, and --deny-skipped refuses that",
                output::sanitize_path(&item.path.to_string_lossy())
            ),
        )?;
    }
    let advice = if denied
        .iter()
        .any(|item| !item.error && item.reason == crate::generated::REASON)
    {
        if staged {
            "Run ocomment check --include-generated --staged to inspect the index."
        } else {
            "Run ocomment check --include-generated with the same targets."
        }
    } else {
        "Teach the language, exclude the path, or drop the reason from --deny-skipped."
    };
    output::note(
        &mut report,
        verbosity,
        Detail::Normal,
        &format!(
            "{} {} not covered. {advice}",
            output::plural(denied.len(), "file"),
            if denied.len() == 1 { "was" } else { "were" }
        ),
    )?;
    Ok(1)
}

fn running_binary() -> String {
    let Ok(path) = std::env::current_exe() else {
        return "unavailable".to_owned();
    };
    let shown = output::sanitize_path(&path.to_string_lossy());
    match std::fs::read(&path) {
        Ok(bytes) => {
            let digest = crate::plugin::hex_sha256(&bytes);
            format!("{shown} (sha256:{digest})")
        }
        Err(error) => format!("{shown} (unreadable: {error})"),
    }
}

fn run_doctor(common: &CommonArgs) -> Result<u8> {
    let stdout_tty = io::stdout().is_terminal();
    let mut stdout = output::stdout();
    output::wrote(writeln!(stdout, "ocomment {}", env!("CARGO_PKG_VERSION")))?;
    output::wrote(writeln!(stdout, "binary: {}", running_binary()))?;
    match std::env::current_dir() {
        Ok(directory) => output::wrote(writeln!(
            stdout,
            "cwd: {}",
            output::sanitize_path(&directory.to_string_lossy())
        ))?,
        Err(error) => output::wrote(writeln!(stdout, "cwd: unavailable ({error})"))?,
    }
    let resolved = config::load(common.config.as_deref())?;
    output::wrote(writeln!(stdout, "root: {}", root_row(&resolved)))?;
    for source in config_trace(&resolved.trace) {
        output::wrote(writeln!(stdout, "config: {source}"))?;
    }
    output::wrote(writeln!(stdout, "configuration: ok"))?;
    output::wrote(writeln!(
        stdout,
        "languages: {} built in",
        Language::ALL.len()
    ))?;
    output::wrote(writeln!(
        stdout,
        "stdout: {}",
        if stdout_tty {
            "a terminal"
        } else {
            "not a terminal"
        }
    ))?;
    output::wrote(writeln!(
        stdout,
        "NO_COLOR: {}",
        if std::env::var_os("NO_COLOR").is_some() {
            "set"
        } else {
            "unset"
        }
    ))?;
    for (tool, arguments, purpose) in PROBED_TOOLS {
        let row = match probe(tool, arguments) {
            Probe::Found(version) => format!("{tool}: {version}"),
            Probe::Missing => format!("{tool}: not found (needed for {purpose})"),
            Probe::Failed(reason) => format!("{tool}: failed (needed for {purpose}): {reason}"),
        };
        output::wrote(writeln!(stdout, "{row}"))?;
    }
    plugin::verify(&mut stdout, &resolved.root, None)?;
    output::wrote(writeln!(
        stdout,
        "LSP: stdio server available; on-save is opt-in ({})",
        resolved.config.lsp.on_save
    ))?;
    output::finish(&mut stdout)?;
    Ok(0)
}

const PROGRESS_STEP: usize = 50;

fn progress_enabled(common: &CommonArgs) -> bool {
    common.output.format.for_a_person()
        && common.verbosity().shows(Detail::Normal)
        && match common.output.progress {
            AutoChoice::Auto => io::stderr().is_terminal(),
            AutoChoice::Always => true,
            AutoChoice::Never => false,
        }
}

#[derive(Default)]
struct Progress {
    scanned: AtomicUsize,
    drawn: AtomicBool,
}

impl Progress {
    fn report(&self, total: usize) {
        let seen = self.scanned.fetch_add(1, Ordering::Relaxed) + 1;
        if !seen.is_multiple_of(PROGRESS_STEP) && seen != total {
            return;
        }
        let mut stderr = io::stderr().lock();
        let _ = write!(stderr, "\rocomment: scanning {seen}/{total} files");
        let _ = stderr.flush();
        self.drawn.store(true, Ordering::Relaxed);
    }

    fn clear(&self) {
        if !self.drawn.load(Ordering::Relaxed) {
            return;
        }
        let mut stderr = io::stderr().lock();
        let _ = write!(stderr, "\r\x1b[2K");
        let _ = stderr.flush();
    }
}

fn presentation(common: &CommonArgs) -> Presentation {
    let stdout_tty = io::stdout().is_terminal();
    let no_color = std::env::var_os("NO_COLOR").is_some();
    Presentation {
        color: !no_color
            && match common.output.color {
                ColorChoice::Auto => stdout_tty,
                ColorChoice::Always => true,
                ColorChoice::Never => false,
            },
        hyperlinks: match common.output.hyperlinks {
            AutoChoice::Auto => stdout_tty,
            AutoChoice::Always => true,
            AutoChoice::Never => false,
        },
    }
}

fn root_row(resolved: &config::ResolvedConfig) -> String {
    output::sanitize_path(&resolved.root.to_string_lossy())
}

fn target_label(paths: &[PathBuf]) -> String {
    if paths.is_empty() {
        return files::DEFAULT_TARGET.to_owned();
    }
    paths
        .iter()
        .map(|path| output::sanitize_path(&path.display().to_string()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn note_fix_scope(resolved: &config::ResolvedConfig, common: &CommonArgs) -> Result<()> {
    if resolved.cwd == resolved.root || !common.output.format.for_a_person() {
        return Ok(());
    }
    let stderr = io::stderr();
    let mut report = stderr.lock();
    output::note(
        &mut report,
        common.verbosity(),
        Detail::Normal,
        &format!(
            "note: fixing files under {} (project root: {})",
            files::DEFAULT_TARGET,
            root_row(resolved)
        ),
    )
}

fn named_flag(flag: &str) -> Option<String> {
    let arguments: Vec<String> = std::env::args_os()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let long = format!("--{flag}");
    let assigned = format!("--{flag}=");
    arguments.iter().enumerate().find_map(|(index, argument)| {
        argument
            .strip_prefix(&assigned)
            .map(ToOwned::to_owned)
            .or_else(|| (*argument == long).then(|| arguments.get(index + 1).cloned())?)
    })
}

fn renamed_policy() -> Option<(String, &'static str)> {
    let spelling = named_flag("policy")?;
    ocomment_core::Policy::ALL
        .into_iter()
        .find(|policy| policy.aliases().contains(&spelling.as_str()))
        .map(|policy| (spelling, policy.as_str()))
}

fn trace_run(
    resolved: &config::ResolvedConfig,
    paths: &[PathBuf],
    verbosity: Verbosity,
) -> Result<()> {
    let stderr = io::stderr();
    let mut report = stderr.lock();
    output::note(
        &mut report,
        verbosity,
        Detail::Verbose,
        &format!("root: {}", root_row(resolved)),
    )?;
    output::note(
        &mut report,
        verbosity,
        Detail::Verbose,
        &format!("target: {}", target_label(paths)),
    )?;
    for source in config_trace(&resolved.trace) {
        output::note(
            &mut report,
            verbosity,
            Detail::Verbose,
            &format!("config: {source}"),
        )?;
    }
    if let Some((spelling, name)) = renamed_policy() {
        output::note(
            &mut report,
            verbosity,
            Detail::Normal,
            &format!(
                "`--policy {spelling}` is the old name for `{name}` and still resolves to it; \
                 the spelling will not always"
            ),
        )?;
    }
    Ok(())
}

fn config_trace(trace: &config::ConfigTrace) -> Vec<String> {
    let sources: Vec<String> = [
        ("user", &trace.user),
        ("project", &trace.project),
        ("explicit", &trace.explicit),
    ]
    .into_iter()
    .filter_map(|(label, path)| {
        path.as_ref()
            .map(|path| format!("{label} {}", output::sanitize_path(&path.to_string_lossy())))
    })
    .collect();
    if sources.is_empty() {
        return vec!["built-in defaults".to_owned()];
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::{Parser, error::ErrorKind};

    #[test]
    fn help_keeps_the_product_name_for_executable_aliases() {
        for arguments in [
            &["renamed.exe", "--help"][..],
            &["renamed.exe", "check", "--help"][..],
        ] {
            let help = Cli::try_parse_from(arguments).err().expect("help output");
            assert_eq!(help.kind(), ErrorKind::DisplayHelp);
            let text = help.to_string();
            assert!(text.contains("Usage: ocomment"), "{text}");
            assert!(!text.contains("renamed.exe"), "{text}");
        }
    }
}
