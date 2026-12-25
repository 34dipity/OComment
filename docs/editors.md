# Editor and LSP setup

`ocomment lsp` is an LSP 3.18 stdio server.
It negotiates UTF-8, UTF-16, or UTF-32 positions, accepts incremental document changes, supports pull diagnostics with a push fallback, and exposes comment, selection, document, and workspace fixes.
Diagnostics are hints by default.
Save-time edits are disabled unless `[lsp].on_save = true`.

OComment fixes are code actions, not formatting operations.
Enable `source.fixAll.ocomment` where an editor supports fix-all actions.
Workspace diagnostics and fixes report LSP work-done progress when the client provides a token and advertise it as cancellable; `$/cancelRequest` aborts the pending request with the standard cancellation response.

In a multi-root session, every workspace folder has its own configuration and plugin host.
A document uses the most deeply nested workspace folder that contains it.
An open document outside all folders gets a standalone context discovered from its parent directory and is omitted from workspace-wide fixes;
only a folder-less session treats every open document as workspace scope.
Save-time editing remains an advertised capability so live configuration can turn it on, but the handler is a no-op whenever `[lsp].on_save` is false.

## Neovim

```lua
vim.lsp.config.ocomment = {
  cmd = { "ocomment", "lsp" },
  filetypes = {
    "rust", "ocaml", "c", "cpp", "go", "java", "javascript",
    "typescript", "python", "sh", "html", "css", "jsonc", "sql", "kotlin",
    "toml", "lua", "yaml", "php", "ruby", "zig", "r", "dart", "swift", "cs",
    "scala", "vue", "svelte", "markdown", "pl",
  },
  root_markers = { ".ocomment.toml", ".git" },
}
vim.lsp.enable("ocomment")
```

## Helix

```toml
[language-server.ocomment]
command = "ocomment"
args = ["lsp"]

[[language]]
name = "rust"
language-servers = ["rust-analyzer", "ocomment"]
```

Add `ocomment` to the `language-servers` list for each desired language.

## Zed

```json
{
  "lsp": {
    "ocomment": { "binary": { "path": "ocomment", "arguments": ["lsp"] } }
  }
}
```

Associate the server with the desired languages in the project or extension configuration used by your Zed version.

## Emacs (Eglot)

```elisp
(add-to-list 'eglot-server-programs
             '((rust-mode c-mode c++-mode python-mode js-mode typescript-mode)
               . ("ocomment" "lsp")))
```

## VS Code

The extension is currently source-only and is not distributed through the Visual Studio Marketplace, Open VSX, or GitHub Releases.
To build a local VSIX from a checkout:

```sh
cd editors/vscode
npm ci
npm run package -- --out ocomment.vsix
code --install-extension ocomment.vsix
```

This local build is a client only: it launches the `ocomment` binary, which has to be installed separately and on `PATH`, or named by `ocomment.path`.
The extension's version and any future publication are independent of CLI tags.

It attaches to 154 language identifiers by default.
The language server uses the file name to select a dialect when a client reports a general language identifier.
It also recognizes `.lagda.md`, `.idr.md`, and `.cry.md` as literate Agda, Idris, and Cryptol when the client reports Markdown.
See [checking proofs and build files](languages.md#checking-proofs-and-build-files) for selection rules and overrides.

To limit the extension to a subset, remove identifiers from the following list in your workspace settings.

```json
{
  "ocomment.languages": [
    "rust", "ocaml", "c", "cpp", "objective-c",
    "objective-cpp", "cuda-cpp", "go", "java", "javascript",
    "javascriptreact", "typescript", "typescriptreact", "python", "shellscript",
    "html", "css", "jsonc", "sql", "kotlin",
    "toml", "lua", "yaml", "php", "ruby",
    "zig", "r", "dart", "swift", "csharp",
    "scala", "vue", "svelte", "markdown", "perl",
    "haskell", "literate haskell", "lean4", "lean", "coq",
    "rocq", "agda", "literate agda", "idris", "idris2",
    "literate idris", "isabelle", "isabelle-theory", "sml", "isabelle-ml",
    "fstar", "whyml", "why3", "dafny", "boogie",
    "viper", "silver", "tlaplus", "tla", "quint",
    "alloy", "smtlib", "smt2", "smt-lib", "pvs",
    "acl2", "commonlisp", "lisp", "metamath", "mizar",
    "twelf", "tptp", "nusmv", "smv", "promela",
    "ada", "gpr", "systemverilog", "verilog", "cryptol",
    "saw", "sawscript", "dedukti", "lambdapi", "dockerfile",
    "makefile", "cmake", "just", "justfile", "ninja",
    "meson", "starlark", "bazel", "groovy", "jenkinsfile",
    "gradle", "powershell", "bat", "hcl", "terraform",
    "terraform-vars", "opentofu", "nix", "xml", "xsl",
    "ini", "properties", "java-properties", "dotenv", "env",
    "earthfile", "earthly", "jsonnet", "cue", "dhall",
    "bicep", "rego", "gn", "fish", "nushell",
    "nu", "proto3", "proto", "protobuf", "jinja",
    "jinja2", "gotmpl", "go-template", "helm", "github-actions-workflow",
    "github-actions", "gitlab-ci", "azure-pipelines", "ansible", "abella",
    "beluga", "easycrypt", "proverif", "tamarin", "spthy",
    "prism", "bmethod", "vhdl", "dimacs", "cnf",
    "cabal", "gitconfig", "puppet", "opam", "dune",
    "dune-project", "dune-workspace", "bazelrc", "xcconfig"
  ]
}
```

The extension provides `OComment: Remove comments in file`, `OComment: Remove comments in workspace`, `OComment: Restart server`, and `OComment: Show output`.
The status bar shows the number of removable comments in open files.

```jsonc
{
  "ocomment.path": "",
  "ocomment.extraArgs": [],
  "editor.codeActionsOnSave": { "source.fixAll.ocomment": "explicit" }
}
```

`[lsp].on_save = true` in `.ocomment.toml` does the same thing for everyone working in the repository, rather than for one editor.
The source and its development notes are under [`editors/vscode`](https://github.com/34dipity/OComment/blob/main/editors/vscode/README.md).

The extension is disabled in untrusted workspaces, because `ocomment.path` names an executable it launches.
Run `ocomment doctor` in the same environment when the editor cannot start the process.

Any other LSP client can launch `ocomment lsp` directly; configure the document selectors for the languages listed by `ocomment languages`.
The server speaks stdio and defines no transport flag, so a client that appends `--stdio` has to be told not to.
