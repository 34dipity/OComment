use crate::{Dialect, Language};
use std::path::Path;

/// What [`detect_language`] concluded about a file, and on what evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Detection {
    /// The language to scan the file as.
    pub language: Language,
    /// The dialect that goes with it, [`Dialect::Standard`] unless the evidence named a more specific one.
    pub dialect: Dialect,
    /// What decided it: `extension`, `reserved-filename`, `shebang`, or `content`.
    pub reason: &'static str,
}

impl Detection {
    const fn new(language: Language, dialect: Dialect, reason: &'static str) -> Self {
        Self {
            language,
            dialect,
            reason,
        }
    }

    /// Whether HTML markers in the contents decided the language, which a profile's claim on the path or an editor's language id outranks.
    pub fn from_markup_markers(&self) -> bool {
        self.reason == "content"
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Spelling {
    Exact,
    NumericVersion,
}

const SHEBANGS: [(&str, Language, Dialect, Spelling); 31] = [
    (
        "pwsh",
        Language::Powershell,
        Dialect::Standard,
        Spelling::Exact,
    ),
    (
        "powershell",
        Language::Powershell,
        Dialect::Standard,
        Spelling::Exact,
    ),
    (
        "groovy",
        Language::Groovy,
        Dialect::Standard,
        Spelling::Exact,
    ),
    ("nu", Language::Nushell, Dialect::Standard, Spelling::Exact),
    ("fish", Language::Fish, Dialect::Standard, Spelling::Exact),
    ("just", Language::Just, Dialect::Standard, Spelling::Exact),
    (
        "idris2",
        Language::Idris,
        Dialect::Standard,
        Spelling::Exact,
    ),
    ("idris", Language::Idris, Dialect::Standard, Spelling::Exact),
    ("lean", Language::Lean, Dialect::Standard, Spelling::Exact),
    (
        "python",
        Language::Python,
        Dialect::Standard,
        Spelling::NumericVersion,
    ),
    ("bash", Language::Shell, Dialect::Bash53, Spelling::Exact),
    ("zsh", Language::Shell, Dialect::Zsh, Spelling::Exact),
    ("luajit", Language::Lua, Dialect::Standard, Spelling::Exact),
    (
        "lua",
        Language::Lua,
        Dialect::Standard,
        Spelling::NumericVersion,
    ),
    ("php", Language::Php, Dialect::Standard, Spelling::Exact),
    (
        "truffleruby",
        Language::Ruby,
        Dialect::Standard,
        Spelling::Exact,
    ),
    ("jruby", Language::Ruby, Dialect::Standard, Spelling::Exact),
    ("ruby", Language::Ruby, Dialect::Standard, Spelling::Exact),
    ("rscript", Language::R, Dialect::Standard, Spelling::Exact),
    ("dart", Language::Dart, Dialect::Standard, Spelling::Exact),
    ("swift", Language::Swift, Dialect::Standard, Spelling::Exact),
    (
        "dotnet-script",
        Language::CSharp,
        Dialect::Standard,
        Spelling::Exact,
    ),
    ("perl", Language::Perl, Dialect::Standard, Spelling::Exact),
    (
        "runghc",
        Language::Haskell,
        Dialect::Standard,
        Spelling::Exact,
    ),
    (
        "runhaskell",
        Language::Haskell,
        Dialect::Standard,
        Spelling::Exact,
    ),
    (
        "scala-cli",
        Language::Scala,
        Dialect::Standard,
        Spelling::Exact,
    ),
    ("scala", Language::Scala, Dialect::Standard, Spelling::Exact),
    ("sh", Language::Shell, Dialect::PosixSh, Spelling::Exact),
    (
        "node",
        Language::JavaScript,
        Dialect::Standard,
        Spelling::Exact,
    ),
    (
        "deno",
        Language::JavaScript,
        Dialect::Standard,
        Spelling::Exact,
    ),
    ("r", Language::R, Dialect::Standard, Spelling::Exact),
];

pub(crate) fn nix_shell_body(language: Language) -> bool {
    matches!(
        language,
        Language::Shell
            | Language::Python
            | Language::Ruby
            | Language::Perl
            | Language::R
            | Language::Fish
            | Language::Nushell
            | Language::Powershell
    )
}

fn interpreter(basename: &str) -> Option<Detection> {
    SHEBANGS
        .iter()
        .find(|(name, _, _, spelling)| interpreter_matches(basename, name, *spelling))
        .map(|(_, language, dialect, _)| Detection::new(*language, *dialect, "shebang"))
}

pub(crate) fn nix_shell_options(line: &[u8]) -> Option<&[u8]> {
    let separator = |byte: &u8| byte.is_ascii_whitespace() || *byte == b'\x0b';
    let body = line.strip_prefix(b"#!")?;
    let start = body.iter().position(|byte| !separator(byte))?;
    body[start..]
        .strip_prefix(b"nix-shell")
        .filter(|options| options.first().is_none_or(separator))
}

fn nix_shell_interpreter(source: &[u8]) -> Option<Detection> {
    let mut selected = None;
    for line in source.split(|&b| b == b'\n').skip(1) {
        let Some(options) = nix_shell_options(line) else {
            continue;
        };
        let mut args = split_env_string(std::str::from_utf8(options).ok()?)?.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-i" if selected.is_none() => {
                    let command = args.next()?;
                    if !command
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"/.-_+".contains(&b))
                    {
                        return None;
                    }
                    let found = interpreter(executable_basename(&command)?)?;
                    if !nix_shell_body(found.language) {
                        return None;
                    }
                    selected = Some(found);
                }
                "--pure" | "--impure" | "--packages" | "-p" | "--expr" | "-E" => {}
                option if option.starts_with('-') => return None,
                _ => {}
            }
        }
    }
    selected
}

fn shebang_executable(line: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(line.strip_prefix(b"#!")?).ok()?;
    let mut words: Vec<String> = text.split_ascii_whitespace().map(str::to_owned).collect();
    let direct = words.first()?;
    if executable_basename(direct) != Some("env") {
        return Some(direct.clone());
    }
    words.remove(0);
    env_executable(words)
}

fn env_executable(mut words: Vec<String>) -> Option<String> {
    let mut index = 0usize;
    while index < words.len() {
        let word = &words[index];
        if word == "--" {
            return words.get(index + 1).cloned();
        }
        if word == "-S" || word == "--split-string" {
            let split = words.get(index + 1..)?.join(" ");
            words = split_env_string(&split)?;
            index = 0;
            continue;
        }
        if let Some(value) = word
            .strip_prefix("--split-string=")
            .or_else(|| word.strip_prefix("-S").filter(|value| !value.is_empty()))
        {
            let mut split = value.to_owned();
            if let Some(rest) = words.get(index + 1..)
                && !rest.is_empty()
            {
                split.push(' ');
                split.push_str(&rest.join(" "));
            }
            words = split_env_string(&split)?;
            index = 0;
            continue;
        }
        if matches!(
            word.as_str(),
            "-u" | "--unset" | "-C" | "--chdir" | "-a" | "--argv0"
        ) {
            index = index.checked_add(2)?;
            continue;
        }
        if ["-u", "-C", "-a"]
            .iter()
            .any(|option| word.starts_with(option) && word.len() > option.len())
            || ["--unset=", "--chdir=", "--argv0="]
                .iter()
                .any(|option| word.starts_with(option))
        {
            index += 1;
            continue;
        }
        if matches!(
            word.as_str(),
            "-i" | "--ignore-environment"
                | "-0"
                | "--null"
                | "-v"
                | "--debug"
                | "--block-signal"
                | "--default-signal"
                | "--ignore-signal"
                | "--list-signal-handling"
        ) || ["--block-signal=", "--default-signal=", "--ignore-signal="]
            .iter()
            .any(|option| word.starts_with(option))
        {
            index += 1;
            continue;
        }
        if word.starts_with('-') {
            return None;
        }
        if is_env_assignment(word) {
            index += 1;
            continue;
        }
        return Some(word.clone());
    }
    None
}

fn split_env_string(text: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut quote = None;
    let mut escaped = false;
    for character in text.chars() {
        if escaped {
            word.push(character);
            started = true;
            escaped = false;
            continue;
        }
        match quote {
            Some(mark) if character == mark => quote = None,
            Some('\'') => {
                word.push(character);
                started = true;
            }
            Some('"') if character == '\\' => escaped = true,
            Some('"') => {
                word.push(character);
                started = true;
            }
            Some(_) => unreachable!("only quote characters are stored"),
            None if character == '\\' => escaped = true,
            None if matches!(character, '\'' | '"') => {
                quote = Some(character);
                started = true;
            }
            None if character.is_ascii_whitespace() || character == '\x0b' => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            None => {
                word.push(character);
                started = true;
            }
        }
    }
    if quote.is_some() || escaped {
        return None;
    }
    if started {
        words.push(word);
    }
    Some(words)
}

fn is_env_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first == '_' || first.is_ascii_alphabetic())
        && characters.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

fn executable_basename(executable: &str) -> Option<&str> {
    executable
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
}

fn interpreter_matches(basename: &str, name: &str, spelling: Spelling) -> bool {
    let basename = basename.to_ascii_lowercase();
    match spelling {
        Spelling::Exact => basename == name,
        Spelling::NumericVersion => basename.strip_prefix(name).is_some_and(|suffix| {
            let mut characters = suffix.chars();
            let first = characters.next();
            let last = suffix.chars().next_back();
            suffix.is_empty()
                || (first.is_some_and(|character| character.is_ascii_digit())
                    && last.is_some_and(|character| character.is_ascii_digit())
                    && suffix
                        .chars()
                        .all(|character| character.is_ascii_digit() || character == '.'))
        }),
    }
}

/// Every interpreter name [`detect_language`] reads a `#!` line for, in the order it tries them.
///
/// This is the detector's own table rather than a copy of it, so a caller that documents or publishes the list — `spec/languages.toml` does, and `ocomment languages` prints it — can be checked against what the detector will actually answer to instead of against a second list that may have stopped agreeing.
///
/// These are executable basenames, not substrings to search for in an entire shebang.
/// The Python and Lua entries also accept a numeric version suffix.
///
/// # Examples
///
/// ```
/// use ocomment_core::{Language, detect_language, shebang_interpreters};
///
/// for interpreter in shebang_interpreters() {
///     let line = format!("#!/usr/bin/env {interpreter}\n");
///     let found = detect_language(None, line.as_bytes()).unwrap();
///     assert_eq!(found.reason, "shebang");
/// }
/// let bash = detect_language(None, b"#!/bin/bash\n").unwrap();
/// assert_eq!(bash.dialect, ocomment_core::Dialect::Bash53);
/// ```
pub fn shebang_interpreters() -> impl Iterator<Item = &'static str> {
    SHEBANGS.iter().map(|(name, _, _, _)| *name)
}

/// Detect a built-in language from filename, shebang, then conservative content hints.
///
/// The evidence is weighed in that order and the first answer wins, so a `.py` file whose first line says `#!/bin/sh` is still Python.
/// `path` is optional because a buffer in an editor may have no name yet; with no path and no shebang, only a handful of unmistakable content hints are left, and `None` means the caller has to name the language itself.
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// use ocomment_core::{Dialect, Language, detect_language};
///
/// let found = detect_language(Some(Path::new("src/app.tsx")), b"").unwrap();
/// assert_eq!(found.language, Language::TypeScript);
/// assert_eq!(found.dialect, Dialect::Tsx);
/// assert_eq!(found.reason, "extension");
///
/// let piped = detect_language(None, b"#!/usr/bin/env python3\n").unwrap();
/// assert_eq!(piped.language, Language::Python);
///
/// assert!(detect_language(None, b"x = 1\n").is_none());
/// ```
pub fn detect_language(path: Option<&Path>, source: &[u8]) -> Option<Detection> {
    if let Some(path) = path {
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        let lower = name.to_ascii_lowercase();
        let extension = path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let from_extension = |suffix: &str| match suffix {
            "rs" => Some((Language::Rust, Dialect::Standard)),
            "ml" | "mli" | "mlt" => Some((Language::Ocaml, Dialect::Standard)),
            "c" | "h" => Some((Language::C, Dialect::Standard)),
            "m" => Some((Language::C, Dialect::ObjectiveC)),
            "cc" | "cpp" | "cxx" | "hh" | "hpp" | "hxx" => Some((Language::Cpp, Dialect::Standard)),
            "mm" => Some((Language::Cpp, Dialect::ObjectiveCpp)),
            "cu" | "cuh" => Some((Language::Cpp, Dialect::Cuda)),
            "go" => Some((Language::Go, Dialect::Standard)),
            "java" => Some((Language::Java, Dialect::Standard)),
            "js" | "mjs" | "cjs" => Some((Language::JavaScript, Dialect::Standard)),
            "jsx" => Some((Language::JavaScript, Dialect::Jsx)),
            "ts" | "mts" | "cts" => Some((Language::TypeScript, Dialect::Standard)),
            "tsx" => Some((Language::TypeScript, Dialect::Tsx)),
            "py" | "pyw" | "pyi" => Some((Language::Python, Dialect::Standard)),
            "sh" => Some((Language::Shell, Dialect::PosixSh)),
            "bash" => Some((Language::Shell, Dialect::Bash53)),
            "zsh" => Some((Language::Shell, Dialect::Zsh)),
            "html" | "htm" | "xhtml" | "shtml" => Some((Language::Html, Dialect::Standard)),
            "css" => Some((Language::Css, Dialect::Standard)),
            "jsonc" | "json5" | "json" | "xctestplan" => Some((Language::Jsonc, Dialect::Standard)),
            "sql" => Some((Language::Sql, Dialect::Standard)),
            "kt" | "kts" => Some((Language::Kotlin, Dialect::Standard)),
            "toml" => Some((Language::Toml, Dialect::Standard)),
            "lua" | "rockspec" => Some((Language::Lua, Dialect::Standard)),
            "yml" | "yaml" => Some((Language::Yaml, Dialect::Standard)),
            "php" | "phtml" | "phpt" => Some((Language::Php, Dialect::Standard)),
            "rb" | "rbw" | "rake" | "gemspec" | "ru" | "podspec" | "jbuilder" | "thor" | "rbi" => {
                Some((Language::Ruby, Dialect::Standard))
            }
            "zig" | "zon" => Some((Language::Zig, Dialect::Standard)),
            "r" => Some((Language::R, Dialect::Standard)),
            "dart" => Some((Language::Dart, Dialect::Standard)),
            "swift" => Some((Language::Swift, Dialect::Standard)),
            "cs" | "csx" => Some((Language::CSharp, Dialect::Standard)),
            "scala" | "sc" | "sbt" => Some((Language::Scala, Dialect::Standard)),
            "md" | "markdown" | "rmd" => Some((Language::Markdown, Dialect::Standard)),
            "pl" | "pm" | "t" => Some((Language::Perl, Dialect::Standard)),
            "hs" | "hs-boot" | "hsig" => Some((Language::Haskell, Dialect::Standard)),
            "lhs" | "lhs-boot" => Some((Language::Haskell, Dialect::LiterateHaskell)),
            "vue" => Some((Language::Vue, Dialect::Standard)),
            "svelte" => Some((Language::Svelte, Dialect::Standard)),
            "lean" => Some((Language::Lean, Dialect::Standard)),
            "v" | "coq" | "rocq" => Some((Language::Rocq, Dialect::Standard)),
            "agda" => Some((Language::Agda, Dialect::Standard)),
            "idr" => Some((Language::Idris, Dialect::Standard)),
            "ipkg" => Some((Language::Idris, Dialect::IdrisPackage)),
            "lidr" => Some((Language::Idris, Dialect::LiterateIdris)),
            "lagda" | "lagda.tex" => Some((Language::Agda, Dialect::LiterateAgda)),
            "lagda.md" => Some((Language::Agda, Dialect::AgdaMarkdown)),
            "idr.md" | "lidr.md" | "idr.markdown" | "lidr.markdown" | "idr.dj" | "lidr.dj" => {
                Some((Language::Idris, Dialect::IdrisMarkdown))
            }
            "lagda.typ" => Some((Language::Agda, Dialect::AgdaTypst)),
            "idr.typ" | "lidr.typ" => Some((Language::Idris, Dialect::IdrisTypst)),
            "lagda.org" => Some((Language::Agda, Dialect::AgdaOrg)),
            "idr.org" | "lidr.org" => Some((Language::Idris, Dialect::IdrisOrg)),
            "idr.tex" | "lidr.tex" | "idr.ltx" | "lidr.ltx" => {
                Some((Language::Idris, Dialect::IdrisTex))
            }
            "lagda.rst" => Some((Language::Agda, Dialect::AgdaRst)),
            "lagda.tree" => Some((Language::Agda, Dialect::AgdaForester)),
            "thy" => Some((Language::Isabelle, Dialect::Standard)),
            "sml" | "sig" | "fun" => Some((Language::Sml, Dialect::Standard)),
            "fst" | "fsti" => Some((Language::Fstar, Dialect::Standard)),
            "why" | "mlw" => Some((Language::Whyml, Dialect::Standard)),
            "dfy" => Some((Language::Dafny, Dialect::Standard)),
            "bpl" => Some((Language::Boogie, Dialect::Standard)),
            "vpr" => Some((Language::Viper, Dialect::Standard)),
            "tla" => Some((Language::Tla, Dialect::Standard)),
            "qnt" => Some((Language::Quint, Dialect::Standard)),
            "als" => Some((Language::Alloy, Dialect::Standard)),
            "smt2" | "smt" | "smtlib" | "sy" => Some((Language::Smtlib, Dialect::Standard)),
            "pvs" => Some((Language::Pvs, Dialect::Standard)),
            "acl2" | "lisp" | "lsp" => Some((Language::Acl2, Dialect::Standard)),
            "metamath" => Some((Language::Metamath, Dialect::Standard)),
            "miz" => Some((Language::Mizar, Dialect::Standard)),
            "elf" | "lf" => Some((Language::Twelf, Dialect::Standard)),
            "p" | "ax" | "tptp" => Some((Language::Tptp, Dialect::Standard)),
            "smv" => Some((Language::Nusmv, Dialect::Standard)),
            "pml" | "prom" => Some((Language::Promela, Dialect::Standard)),
            "adb" | "ads" | "ada" | "gpr" => Some((Language::Ada, Dialect::Standard)),
            "sv" | "svh" | "vh" => Some((Language::Systemverilog, Dialect::Standard)),
            "cry" => Some((Language::Cryptol, Dialect::Standard)),
            "cry.tex" => Some((Language::Cryptol, Dialect::CryptolTex)),
            "cry.rst" => Some((Language::Cryptol, Dialect::CryptolRst)),
            "cry.md" | "cry.markdown" => Some((Language::Cryptol, Dialect::CryptolMarkdown)),
            "saw" => Some((Language::Saw, Dialect::Standard)),
            "dk" => Some((Language::Dedukti, Dialect::Standard)),
            "lp" => Some((Language::Lambdapi, Dialect::Standard)),
            "thm" => Some((Language::Abella, Dialect::Standard)),
            "bel" => Some((Language::Beluga, Dialect::Standard)),
            "ec" | "eca" => Some((Language::Easycrypt, Dialect::Standard)),
            "pv" | "pvl" | "pcv" => Some((Language::Proverif, Dialect::Standard)),
            "spthy" => Some((Language::Tamarin, Dialect::Standard)),
            "prism" | "pctl" | "csl" => Some((Language::Prism, Dialect::Standard)),
            "mch" | "ref" | "imp" => Some((Language::Bmethod, Dialect::Standard)),
            "vhd" | "vhdl" | "vho" => Some((Language::Vhdl, Dialect::Standard)),
            "dimacs" | "qdimacs" | "wcnf" => Some((Language::Dimacs, Dialect::Standard)),
            "cabal" => Some((Language::Cabal, Dialect::Standard)),
            "ninja" => Some((Language::Ninja, Dialect::Standard)),
            "properties" => Some((Language::Properties, Dialect::Standard)),
            "ini" => Some((Language::Ini, Dialect::Standard)),
            "bat" | "cmd" => Some((Language::Batch, Dialect::Standard)),
            "dockerfile" | "containerfile" => Some((Language::Dockerfile, Dialect::Standard)),
            "mk" | "mak" | "make" => Some((Language::Makefile, Dialect::Standard)),
            "cmake" => Some((Language::Cmake, Dialect::Standard)),
            "meson" => Some((Language::Meson, Dialect::Standard)),
            "gn" | "gni" => Some((Language::Gn, Dialect::Standard)),
            "bzl" | "star" | "bazel" | "buck" => Some((Language::Starlark, Dialect::Standard)),
            "just" => Some((Language::Just, Dialect::Standard)),
            "dune" => Some((Language::Dune, Dialect::Standard)),
            "gitconfig" => Some((Language::Gitconfig, Dialect::Standard)),
            "opam" | "opam.locked" => Some((Language::Opam, Dialect::Standard)),
            "env" => Some((Language::Dotenv, Dialect::Standard)),
            "earthfile" => Some((Language::Earthly, Dialect::Standard)),
            "fish" => Some((Language::Fish, Dialect::Standard)),
            "nu" => Some((Language::Nushell, Dialect::Standard)),
            "proto" | "proto3" => Some((Language::Protobuf, Dialect::Standard)),
            "rego" => Some((Language::Rego, Dialect::Standard)),
            "hcl" | "tf" | "tfvars" | "tofu" => Some((Language::Hcl, Dialect::Standard)),
            "nix" => Some((Language::Nix, Dialect::Standard)),
            "dhall" => Some((Language::Dhall, Dialect::Standard)),
            "jsonnet" | "libsonnet" => Some((Language::Jsonnet, Dialect::Standard)),
            "cue" => Some((Language::Cue, Dialect::Standard)),
            "bicep" | "bicepparam" => Some((Language::Bicep, Dialect::Standard)),
            "groovy" | "gvy" | "gy" | "gsh" | "gradle" | "jenkinsfile" => {
                Some((Language::Groovy, Dialect::Standard))
            }
            "ps1" | "psm1" | "psd1" => Some((Language::Powershell, Dialect::Standard)),
            "pp" => Some((Language::Puppet, Dialect::Standard)),
            "xml" | "pom" | "csproj" | "vcxproj" | "fsproj" | "vbproj" | "props" | "targets"
            | "xaml" | "nuspec" | "resx" | "runsettings" | "wixproj" | "xslt" | "xsl" | "xsd"
            | "plist" | "entitlements" | "xcprivacy" | "xcscheme" | "xcworkspacedata" => {
                Some((Language::Xml, Dialect::Standard))
            }
            "j2" | "jinja" | "jinja2" => Some((Language::Jinja, Dialect::Standard)),
            "gotmpl" | "gohtml" | "tpl" => Some((Language::Gotemplate, Dialect::Standard)),
            "bazelrc" => Some((Language::Bazelrc, Dialect::Standard)),
            "xcconfig" => Some((Language::Xcconfig, Dialect::Standard)),
            "scss" => Some((Language::Css, Dialect::Scss)),
            "sass" => Some((Language::Css, Dialect::Sass)),
            _ => None,
        };
        let content = source.strip_prefix(b"\xef\xbb\xbf").unwrap_or(source);
        if matches!(extension.as_str(), "plist" | "entitlements" | "xcprivacy")
            && !content.is_empty()
            && !content.trim_ascii_start().starts_with(b"<")
        {
            return None;
        }
        if extension == "v" && crate::scanner::hardware_source(source) {
            return Some(Detection::new(
                Language::Systemverilog,
                Dialect::Standard,
                "extension",
            ));
        }
        if extension == "cnf" && dimacs_header(content) {
            return Some(Detection::new(
                Language::Dimacs,
                Dialect::Standard,
                "extension",
            ));
        }
        if extension == "mm" && metamath_database(content) {
            return Some(Detection::new(
                Language::Metamath,
                Dialect::Standard,
                "extension",
            ));
        }
        let by_extension = lower
            .rmatch_indices('.')
            .nth(1)
            .and_then(|(dot, _)| from_extension(&lower[dot + 1..]))
            .or_else(|| from_extension(&extension));
        if let Some((language, dialect)) = by_extension {
            return Some(Detection::new(language, dialect, "extension"));
        }
        let uppercase = name.bytes().all(|byte| byte.is_ascii_uppercase());
        let reserved = match lower.as_str() {
            ".envrc" | ".bashrc" | ".bash_profile" | ".bash_login" | ".bash_logout"
            | "pkgbuild" => Some((Language::Shell, Dialect::Bash53)),
            ".zshrc" | ".zprofile" | ".zshenv" | ".zlogin" | ".zlogout" => {
                Some((Language::Shell, Dialect::Zsh))
            }
            ".profile" | ".xprofile" => Some((Language::Shell, Dialect::PosixSh)),
            "root" if uppercase => Some((Language::Isabelle, Dialect::Standard)),
            "cabal.project" | "cabal.project.local" | "cabal.project.freeze" => {
                Some((Language::Cabal, Dialect::Standard))
            }
            ".npmrc" | ".pylintrc" | ".coveragerc" | "setup.cfg" | "ansible.cfg" => {
                Some((Language::Ini, Dialect::Standard))
            }
            "dockerfile" | "containerfile" => Some((Language::Dockerfile, Dialect::Standard)),
            "makefile" | "gnumakefile" | "bsdmakefile" | "makefile.am" | "makefile.in" => {
                Some((Language::Makefile, Dialect::Standard))
            }
            "cmakelists.txt" => Some((Language::Cmake, Dialect::Standard)),
            "meson.build" | "meson.options" | "meson_options.txt" => {
                Some((Language::Meson, Dialect::Standard))
            }
            ".gn" => Some((Language::Gn, Dialect::Standard)),
            "tiltfile" => Some((Language::Starlark, Dialect::Standard)),
            "build" | "workspace" | "buck" | "targets" if uppercase => {
                Some((Language::Starlark, Dialect::Standard))
            }
            "justfile" | ".justfile" => Some((Language::Just, Dialect::Standard)),
            "dune" | "dune-project" | "dune-workspace" => Some((Language::Dune, Dialect::Standard)),
            ".gitconfig" | ".gitmodules" => Some((Language::Gitconfig, Dialect::Standard)),
            "opam" | "opam.locked" => Some((Language::Opam, Dialect::Standard)),
            ".env" => Some((Language::Dotenv, Dialect::Standard)),
            "earthfile" => Some((Language::Earthly, Dialect::Standard)),
            "jenkinsfile" => Some((Language::Groovy, Dialect::Standard)),
            "nuget.config" | "packages.config" | "app.config" | "web.config" => {
                Some((Language::Xml, Dialect::Standard))
            }
            ".bazelrc" | "bazel.rc" => Some((Language::Bazelrc, Dialect::Standard)),
            "sconstruct" | "sconscript" | "wscript" => Some((Language::Python, Dialect::Standard)),
            "module.bazel.lock" => Some((Language::Jsonc, Dialect::Standard)),
            "cargo.lock" | "pipfile" | "poetry.lock" | "uv.lock" | "pdm.lock" => {
                Some((Language::Toml, Dialect::Standard))
            }
            ".clang-format" | ".clang-tidy" | ".yamllint" | ".ansible-lint" | ".clangd"
            | ".yamlfmt" => Some((Language::Yaml, Dialect::Standard)),
            "gemfile" | "rakefile" | "guardfile" | "capfile" | "vagrantfile" | "brewfile"
            | "podfile" | "fastfile" | "appfile" | "berksfile" | "thorfile" | "dangerfile"
            | ".irbrc" | ".pryrc" => Some((Language::Ruby, Dialect::Standard)),
            ".rprofile" => Some((Language::R, Dialect::Standard)),
            _ => None,
        };
        let reserved = reserved.or_else(|| {
            let (prefix, suffix) = lower
                .split_once('.')
                .filter(|(_, suffix)| !suffix.is_empty())?;
            let syntax = match prefix {
                "dockerfile" | "containerfile"
                    if suffix != "dockerignore" && !suffix.ends_with(".dockerignore") =>
                {
                    Language::Dockerfile
                }
                "makefile" | "gnumakefile" => Language::Makefile,
                "justfile" => Language::Just,
                "" if suffix
                    .strip_prefix("env.")
                    .is_some_and(|name| !name.is_empty()) =>
                {
                    Language::Dotenv
                }
                "jenkinsfile" => Language::Groovy,
                _ => return None,
            };
            Some((syntax, Dialect::Standard))
        });
        if let Some((language, dialect)) = reserved {
            return Some(Detection::new(language, dialect, "reserved-filename"));
        }
        if matches!(extension.as_str(), "patch" | "diff")
            && (content.starts_with(b"diff --git ")
                || (content.starts_with(b"--- ")
                    && content
                        .split(|&b| b == b'\n')
                        .nth(1)
                        .is_some_and(|s| s.starts_with(b"+++ "))))
        {
            return None;
        }
    }

    let first_line = source.split(|byte| *byte == b'\n').next().unwrap_or(source);
    if let Some(executable) = shebang_executable(first_line)
        && let Some(basename) = executable_basename(&executable)
    {
        if basename.eq_ignore_ascii_case("nix-shell") {
            return nix_shell_interpreter(source);
        }
        if let Some(detection) = interpreter(basename) {
            return Some(detection);
        }
    }

    let prefix = &source[..source.len().min(4096)];
    let text = String::from_utf8_lossy(prefix).to_ascii_lowercase();
    if text.contains("<!doctype html") || text.contains("<html") {
        return Some(Detection::new(Language::Html, Dialect::Standard, "content"));
    }
    if text.trim_start().starts_with("<?xml") && text.contains("<html") {
        return Some(Detection::new(Language::Html, Dialect::Standard, "content"));
    }
    None
}

fn dimacs_header(source: &[u8]) -> bool {
    let Some(header) = source
        .split(|b| matches!(b, b'\n' | b'\r'))
        .map(<[u8]>::trim_ascii)
        .find(|line| !line.is_empty() && !line.starts_with(b"c"))
    else {
        return false;
    };
    let mut words = header
        .split(u8::is_ascii_whitespace)
        .filter(|s| !s.is_empty());
    let number = |s: &[u8]| s.iter().all(u8::is_ascii_digit);
    words.next() == Some(b"p".as_slice())
        && matches!(words.next(), Some(b"cnf" | b"wcnf"))
        && words.next().is_some_and(number)
        && words.next().is_some_and(number)
}

fn metamath_database(source: &[u8]) -> bool {
    let Some(start) = source.trim_ascii_start().strip_prefix(b"$") else {
        return false;
    };
    matches!(start, [b'(' | b'{' | b'c' | b'v' | b'd' | b'[', next, ..] if next.is_ascii_whitespace())
}

#[cfg(test)]
mod tests {
    use super::*;

    type ExpectedDetection = Option<(Language, Dialect)>;

    #[test]
    fn property_list_detection_keeps_non_xml_data_out_of_the_xml_scanner() {
        for name in [
            "Config.PLIST",
            "Build.entitlements",
            "PrivacyInfo.xcprivacy",
        ] {
            let language = |source: &[u8]| {
                detect_language(Some(Path::new(name)), source).map(|found| found.language)
            };
            for source in [
                &b"\xef\xbb\xbf<?xml version=\"1.0\"?><plist/>"[..],
                b"\n<plist version=\"1.0\"><dict/></plist>",
                b"<!-- optional --><plist/>",
                b"<!DOCTYPE plist><plist/>",
            ] {
                assert_eq!(language(source), Some(Language::Xml));
            }
            for source in [
                &b"{ Endpoint = \"data <!--literal-->\"; }"[..],
                b"(\"<!--literal-->\")",
                b"bplist00\0<!--literal-->",
            ] {
                assert_eq!(language(source), None);
            }
        }
    }

    #[test]
    fn metamath_tokens_disambiguate_objective_cpp_files() {
        let language = |source: &str| {
            detect_language(Some(Path::new("model.mm")), source.as_bytes())
                .map(|found| (found.language, found.dialect))
        };
        for sample in [
            "\u{feff}$( demo $)\n$c x $.",
            "\n $c wff $.",
            "$[ set.mm $]",
        ] {
            assert_eq!(
                language(sample),
                Some((Language::Metamath, Dialect::Standard))
            );
        }
        for sample in ["", "// $c wff $.\n", "@interface Model\n@end", "$class *p;"] {
            assert_eq!(
                language(sample),
                Some((Language::Cpp, Dialect::ObjectiveCpp))
            );
        }
    }

    #[test]
    fn verilog_syntax_disambiguates_rocq_files() {
        let detect = |name: &str, text: &str| {
            detect_language(Some(Path::new(name)), text.as_bytes()).map(|value| value.language)
        };
        for text in [
            "(* Example:\nmodule top;\nendmodule\n*)\nCheck True.\n",
            "Definition s := \"\nmodule top;\nendmodule\n\".\n",
            "(* a (* \"*)\" *)\n`include \"input.v\"\n*) Module M.\n",
        ] {
            assert_eq!(detect("Proof.v", text), Some(Language::Rocq));
        }
        for text in [
            "// project\nmodule top;\nendmodule\n",
            "/* preamble */ module top(input a); endmodule\n",
            "(* keep = \"true\" *) module top;\nendmodule\n",
            "\u{feff}`timescale 1ns / 1ps\n",
            "module counter\n  #(parameter W=8) (); endmodule\n",
        ] {
            assert_eq!(detect("top.v", text), Some(Language::Systemverilog));
        }
    }

    #[test]
    fn cnf_needs_a_numeric_problem_header() {
        let detect = |name: &str, text: &str| {
            detect_language(Some(Path::new(name)), text.as_bytes()).map(|value| value.language)
        };
        for text in [
            "c preamble\np cnf 7 1\n7 0",
            "\u{feff}c title\r\np wcnf 2 1 3\r\n2 1 0",
            "  p cnf\t2 1\n1 -2 0\n",
        ] {
            assert_eq!(detect("solver.cnf", text), Some(Language::Dimacs));
        }
        for text in [
            "[client]\n# p cnf 4 2",
            "p cnf is a description",
            "p cnf 1 x",
            "p cnf 4",
            "c data",
        ] {
            assert_eq!(detect("my.cnf", text), None);
        }
    }

    #[test]
    fn dockerfile_suffix_keeps_recognized_extensions() {
        let guess =
            |path: &str| detect_language(Some(Path::new(path)), b"").map(|value| value.language);
        assert_eq!(guess("Dockerfile.dev"), Some(Language::Dockerfile));
        assert_eq!(
            guess("path/CONTAINERFILE.release"),
            Some(Language::Dockerfile)
        );
        assert_eq!(guess("Dockerfile.backend.rs"), Some(Language::Rust));
        assert_eq!(guess("Dockerfile.dockerignore"), None);
        assert_eq!(guess("Containerfile.prod.dockerignore"), None);
        assert_eq!(guess("Dockerfile."), None);
    }

    #[test]
    fn makefile_suffix_keeps_recognized_extensions() {
        let guess =
            |path: &str| detect_language(Some(Path::new(path)), b"").map(|value| value.language);
        assert_eq!(guess("Makefile.unit"), Some(Language::Makefile));
        assert_eq!(guess("scripts/gnumakefile.clean"), Some(Language::Makefile));
        assert_eq!(guess("Makefile.check.py"), Some(Language::Python));
    }

    #[test]
    fn just_suffix_keeps_recognized_extensions() {
        let guess =
            |path: &str| detect_language(Some(Path::new(path)), b"").map(|value| value.language);
        assert_eq!(guess("justfile.prod"), Some(Language::Just));
        assert_eq!(guess("justfile.jsonc"), Some(Language::Jsonc));
    }

    #[test]
    fn dotenv_suffix_keeps_recognized_extensions() {
        let guess =
            |path: &str| detect_language(Some(Path::new(path)), b"").map(|value| value.language);
        assert_eq!(guess(".env.production"), Some(Language::Dotenv));
        assert_eq!(guess("ci/.env.test.local"), Some(Language::Dotenv));
        assert_eq!(guess(".env.rc.sh"), Some(Language::Shell));
        assert_eq!(guess("app.env.local"), None);
    }

    #[test]
    fn groovy_suffix_keeps_recognized_extensions() {
        let guess =
            |path: &str| detect_language(Some(Path::new(path)), b"").map(|value| value.language);
        assert_eq!(guess("Jenkinsfile.prod"), Some(Language::Groovy));
        assert_eq!(guess("Jenkinsfile.yaml"), Some(Language::Yaml));
    }

    #[test]
    fn uppercase_build_and_session_names_leave_other_scripts_to_the_shebang() {
        let script = b"#!/bin/bash\nif [ $# -eq 0 ]; then exit 1; fi\n";
        for path in [
            "build",
            "Build",
            "workspace",
            "buck",
            "targets",
            "root",
            "Root",
        ] {
            let path = Some(Path::new(path));
            let found = detect_language(path, script).unwrap();
            assert_eq!(
                (found.language, found.reason),
                (Language::Shell, "shebang"),
                "{path:?}"
            );
            assert_eq!(detect_language(path, b""), None, "{path:?}");
        }
    }

    #[test]
    fn extensions_and_shebangs() {
        assert_eq!(
            detect_language(Some(Path::new("x.tsx")), b"")
                .unwrap()
                .dialect,
            Dialect::Tsx
        );
        assert_eq!(
            detect_language(None, b"#!/usr/bin/env python3\n")
                .unwrap()
                .language,
            Language::Python
        );
    }

    #[test]
    fn vertical_tabs_separate_interpreters_in_wrapper_arguments() {
        for args in [
            "nix-shell\n#!\x0bnix-shell -i bash",
            "nix-shell\n#! nix-shell\x0b-i bash",
            "nix-shell\n#! nix-shell -i\x0bbash",
            "-S bash\x0b-eu",
        ] {
            let source = format!("#!/usr/bin/env {args}\n");
            let found = detect_language(None, source.as_bytes());
            assert_eq!(found.map(|d| d.dialect), Some(Dialect::Bash53), "{args:?}");
        }
    }

    #[test]
    fn nix_shell_without_a_known_interpreter_does_not_identify_the_body() {
        for source in [
            "#!/usr/bin/env nix-shell\n",
            "#!/usr/bin/nix-shell\n#! nix-shell -p bash\n",
            "#!/usr/bin/env nix-shell\n#! nix-shell -i custom\nprint '<html>'\n",
            "#!/usr/bin/env -S nix-shell\n#! nix-shell -i\n",
        ] {
            assert_eq!(
                detect_language(Some(Path::new("script")), source.as_bytes()),
                None,
                "{source}"
            );
            assert_eq!(
                detect_language(Some(Path::new("entry.nix")), source.as_bytes())
                    .unwrap()
                    .language,
                Language::Nix
            );
        }
    }

    #[test]
    fn nix_shell_selects_one_explicit_interpreter_from_option_lines() {
        for (options, language, dialect) in [
            ("-i bash -p bash", Language::Shell, Dialect::Bash53),
            (
                "-i 'python3.14' -p 'python3.withPackages (p: [p.click])'",
                Language::Python,
                Dialect::Standard,
            ),
            ("-i perl", Language::Perl, Dialect::Standard),
            ("-i ruby", Language::Ruby, Dialect::Standard),
            ("-i Rscript", Language::R, Dialect::Standard),
            ("-i fish", Language::Fish, Dialect::Standard),
            ("-i nu", Language::Nushell, Dialect::Standard),
            ("-i pwsh", Language::Powershell, Dialect::Standard),
            (
                "-p jq\n#!nix-shell -i /bin/sh",
                Language::Shell,
                Dialect::PosixSh,
            ),
            ("--pure -p git -i zsh", Language::Shell, Dialect::Zsh),
        ] {
            let source = format!("#!/usr/bin/env nix-shell\n#! nix-shell {options}\n");
            let found =
                detect_language(None, source.as_bytes()).expect("known nix-shell interpreter");
            assert_eq!(
                (found.language, found.dialect, found.reason),
                (language, dialect, "shebang")
            );
        }
        for options in [
            "-i bash -i python",
            "-i ruby\n#! nix-shell -i bash",
            "-i nix-shell",
            "--argstr name -i bash",
            "-i bash --run custom",
            "-i '${command}/bash'",
            "-i 'bash",
            "-i 'bash; python'",
            "-p 'foo -i python'",
            "-i runghc",
            "-i ''",
        ] {
            let source = format!("#!/bin/nix-shell\n#! nix-shell {options}\n");
            assert_eq!(detect_language(None, source.as_bytes()), None, "{source}");
        }
    }

    #[test]
    fn shebang_uses_only_the_executable_basename() {
        let cases: &[(&[u8], ExpectedDetection)] = &[
            (
                b"#!/opt/python/bin/ruby -w\n",
                Some((Language::Ruby, Dialect::Standard)),
            ),
            (
                b"#!/usr/share/swift/usr/bin/swift\n",
                Some((Language::Swift, Dialect::Standard)),
            ),
            (
                b"#!/usr/bin/python3.12 -I\n",
                Some((Language::Python, Dialect::Standard)),
            ),
            (b"#!/opt/python/bin/custom\n", None),
            (b"#!/usr/bin/custom ruby python node\n", None),
            (b"#!/usr/bin/myenv python3\n", None),
            (b"#!/usr/bin/python-wrapper\n", None),
            (b"#!/usr/bin/python3.\n", None),
            (b"#!/usr/bin/bashful\n", None),
        ];
        for (line, expected) in cases {
            let actual = detect_language(None, line)
                .map(|detection| (detection.language, detection.dialect));
            assert_eq!(
                actual,
                *expected,
                "shebang: {}",
                String::from_utf8_lossy(line)
            );
        }
    }

    #[test]
    fn env_options_assignments_and_separator_reach_only_the_command() {
        let cases: &[(&[u8], Language)] = &[
            (
                b"#!/usr/bin/env -i LANG=C -- python3 -I\n",
                Language::Python,
            ),
            (b"#!/usr/bin/env -u python -- ruby -w\n", Language::Ruby),
            (
                b"#!/usr/bin/env --unset=python LUA=perl lua\n",
                Language::Lua,
            ),
            (b"#!/usr/bin/env -C /python -- node\n", Language::JavaScript),
            (b"#!/usr/bin/env PYTHON=python perl -w\n", Language::Perl),
            (
                b"#!/usr/bin/env --argv0=python dotnet-script\n",
                Language::CSharp,
            ),
        ];
        for (line, expected) in cases {
            let detection = detect_language(None, line)
                .unwrap_or_else(|| panic!("did not detect {}", String::from_utf8_lossy(line)));
            assert_eq!(
                detection.language,
                *expected,
                "shebang: {}",
                String::from_utf8_lossy(line)
            );
        }

        for line in [
            b"#!/usr/bin/env PYTHON=python custom ruby\n".as_slice(),
            b"#!/usr/bin/env -u python custom node\n",
            b"#!/usr/bin/env --unknown python\n",
        ] {
            assert!(
                detect_language(None, line).is_none(),
                "an env value or argument was mistaken for a command: {}",
                String::from_utf8_lossy(line)
            );
        }
    }

    #[test]
    fn env_split_string_finds_its_first_command_word() {
        let cases: &[(&[u8], Language)] = &[
            (b"#!/usr/bin/env -S python3 -I\n", Language::Python),
            (b"#!/usr/bin/env --split-string=ruby -w\n", Language::Ruby),
            (
                b"#!/usr/bin/env --split-string=node --no-warnings\n",
                Language::JavaScript,
            ),
            (
                b"#!/usr/bin/env -S LANG=C -- scala-cli shebang\n",
                Language::Scala,
            ),
        ];
        for (line, expected) in cases {
            let detection = detect_language(None, line)
                .unwrap_or_else(|| panic!("did not detect {}", String::from_utf8_lossy(line)));
            assert_eq!(
                detection.language,
                *expected,
                "shebang: {}",
                String::from_utf8_lossy(line)
            );
        }
    }
}
