type language =
  | Rust | Ocaml | C | Cpp | Go | Java | JavaScript | TypeScript | Python
  | Shell | Html | Css | Jsonc | Sql | Kotlin | Toml | Lua | Yaml | Php | Ruby
  | Zig | R | Dart | Swift | CSharp | Scala | Vue | Svelte | Markdown | Perl | Haskell | Lean
  | Rocq | Agda | Idris | Isabelle | Sml | Fstar | Whyml | Dafny | Boogie | Viper | Tla
  | Quint | Alloy | Smtlib | Pvs | Acl2 | Metamath | Mizar | Twelf | Tptp | Nusmv | Promela
  | Ada | Systemverilog | Cryptol | Saw | Dedukti | Lambdapi | Abella | Beluga | Easycrypt
  | Proverif | Tamarin | Prism | Bmethod | Vhdl | Dimacs | Cabal | Ninja | Properties | Ini
  | Batch | Dockerfile | Makefile | Cmake | Meson | Gn | Starlark | Just | Gitconfig | Opam | Dune
  | Dotenv | Earthly | Fish | Nushell | Protobuf | Rego | Hcl | Nix | Dhall | Jsonnet | Cue
  | Bicep | Groovy | Powershell | Puppet | Xml | Jinja | Gotemplate | Bazelrc | Xcconfig | Unknown

type policy = RemoveNothing | Conservative | Standard | All

type dialect =
  | Standard | Jsx | Tsx | ObjectiveC | ObjectiveCpp | GnuC | GnuCpp | Cuda
  | PosixSh | Bash53 | Zsh | PostgreSql | MySql | Sqlite | TSql | Oracle | Scss
  | Sass | LiterateHaskell | LiterateIdris | LiterateAgda | AgdaMarkdown | IdrisMarkdown
  | AgdaTypst | IdrisTypst | AgdaOrg | IdrisOrg | IdrisTex | IdrisPackage | AgdaRst | AgdaForester | CryptolTex
  | CryptolRst | CryptolMarkdown

type byte_span = { start : int; finish : int }

type comment_kind =
  | Line | Block | DocLine | DocBlock | Directive | License | HtmlComment
  | Shebang | Encoding | OptimizerHint | VersionComment | LoadBearing
