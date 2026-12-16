include Syntax

type protection = NoProtection | Preamble | LoadBearingTier

let protection_of = function
  | Shebang | Encoding -> Preamble
  | LoadBearing | OptimizerHint | VersionComment -> LoadBearingTier
  | Line | Block | DocLine | DocBlock | Directive | License | HtmlComment -> NoProtection

let protection_reason = function
  | NoProtection -> None
  | Preamble -> Some "required source preamble"
  | LoadBearingTier -> Some "required by the language or its build"

type style_rule = Wrap | SpaceAfterMarker | TrailingWhitespace

let style_rule_name = function
  | Wrap -> "wrap"
  | SpaceAfterMarker -> "space-after-marker"
  | TrailingWhitespace -> "trailing-whitespace"

type wrap = Preserve | Unwrap | Sentence

let wrap_name = function
  | Preserve -> "preserve" | Unwrap -> "unwrap" | Sentence -> "sentence"

let wrap_rewrites = function Preserve -> false | Unwrap | Sentence -> true
let wrap_breaks_sentences = function Sentence -> true | Preserve | Unwrap -> false

let all_style_rules = [ Wrap; SpaceAfterMarker; TrailingWhitespace ]

type disposition = Remove | Keep of string | Rewrite of style_rule * bytes
type severity = Error | Warning | Info | Hint
type diagnostic = { code : string; message : string; severity : severity; span : byte_span }

type shape_rule = Tagged of string | Trailing | TooLong of int * int

let subject_to_style = function
  | Line | Block | DocLine | DocBlock | HtmlComment -> true
  | License | Directive | Shebang | Encoding | OptimizerHint | VersionComment
  | LoadBearing -> false

type comment =
  { span : byte_span; kind : comment_kind; disposition : disposition;
    shape : shape_rule option; kept_by_regex : (int * string) option;
    literate_gaps : byte_span list;
    embedded_layout : language option }

let shape_disposition = function
  | Tagged tag -> Keep (Printf.sprintf "tagged `%s`" tag)
  | Trailing | TooLong _ -> Remove

let decide (comment : comment) rule =
  { comment with disposition = shape_disposition rule; shape = Some rule }
type layout = Lines | Columns | Compact

type style_rules = {
  wrap : wrap;
  space_after_marker : bool option;
  trailing_whitespace : bool option;
}

let no_style_rules =
  { wrap = Preserve; space_after_marker = None; trailing_whitespace = None }

let style_rules_empty rules =
  rules.wrap = Preserve && rules.space_after_marker = None
  && rules.trailing_whitespace = None

let style_rule_asked_for rules = function
  | Wrap -> wrap_rewrites rules.wrap
  | SpaceAfterMarker -> rules.space_after_marker = Some true
  | TrailingWhitespace -> rules.trailing_whitespace = Some false

type allow_rules = {
  tags : string list;
  max_lines : int option;
  max_doc_lines : int option;
  trailing : bool option;
  expiring_tags : string list;
}

type protection_tier = Tool | ProfileLoadBearing

type protected_pattern =
  { pattern : string; reason : string; tier : protection_tier }

type scan_options = {
  policy : policy;
  dialect : dialect;
  force_invalid : bool;
  force_protected : bool;
  keep_kinds : comment_kind list;
  remove_kinds : comment_kind list;
  keep_regex : string list;
  remove_regex : string list;
  allow : allow_rules;
  style : style_rules;
  protected : protected_pattern list;
}

type transform_options = { scan : scan_options; layout : layout }
type prose_origin = Comments | Document

let prose_origin_name = function Comments -> "comments" | Document -> "document"

type prose_run = { run_span : byte_span; run_origin : prose_origin;
                   run_rule : style_rule; run_replacement : bytes }

type scan_report = { language : language; comments : comment list;
  runs : prose_run list; diagnostics : diagnostic list; valid : bool }
type edit = { span : byte_span; replacement : bytes }
type source_map_segment = { original : byte_span; output : byte_span; exact : bool }
type source_map = source_map_segment list
type transform_result = { output : bytes; edits : edit list; report : scan_report; source_map : source_map }

type line_delimiter = {
  line_start : string;
  requires_boundary : bool;
  requires_line_start : bool;
  requires_first_nonblank : bool;
  ends_at_lf : bool;
  forbidden_after : string;
  line_kind : comment_kind;
}

type block_delimiter = {
  block_start : string;
  block_end_token : string;
  nested : bool;
  block_kind : comment_kind;
}

type string_delimiter = {
  string_start : string;
  string_end : string;
  escape : string option;
  multiline : bool;
}

type declarative_profile = {
  name : string;
  extensions : string list;
  line_comments : line_delimiter list;
  block_comments : block_delimiter list;
  strings : string_delimiter list;
  protected_patterns : protected_pattern list;
  doc_continuation : bool;
}

let default_scan_options = {
  policy = Conservative; dialect = Standard; force_invalid = false; force_protected = false;
  keep_kinds = []; remove_kinds = []; keep_regex = []; remove_regex = [];
  allow = { tags = []; max_lines = None; max_doc_lines = None; trailing = None; expiring_tags = [] };
  style = no_style_rules;
  protected = [];
}

let default_transform_options = { scan = default_scan_options; layout = Lines }

let lowercase value = String.lowercase_ascii value

let language_of_string value =
  let key = lowercase value in
  match String.to_seq key |> Seq.filter (function '_' | '-' -> false | _ -> true)
        |> String.of_seq with
  | "rust" | "rs" -> Ok Rust | "ocaml" | "ml" -> Ok Ocaml | "c" -> Ok C
  | "cpp" | "c++" | "cxx" -> Ok Cpp | "go" | "golang" -> Ok Go | "java" -> Ok Java
  | "javascript" | "js" | "jsx" | "ecmascript" -> Ok JavaScript
  | "typescript" | "ts" | "tsx" -> Ok TypeScript | "python" | "py" -> Ok Python
  | "shell" | "sh" | "bash" | "zsh" -> Ok Shell | "html" | "htm" -> Ok Html
  | "css" -> Ok Css | "jsonc" | "json5" -> Ok Jsonc | "sql" -> Ok Sql
  | "kotlin" | "kt" | "kts" -> Ok Kotlin | "toml" -> Ok Toml | "lua" -> Ok Lua
  | "githubactionsworkflow" | "githubactions" | "gitlabci" | "azurepipelines"
  | "ansible" | "circleci" | "buildkite" | "travisci" | "bitbucketpipelines" -> Ok Yaml
  | "yaml" | "yml" -> Ok Yaml | "php" -> Ok Php | "ruby" | "rb" -> Ok Ruby
  | "zig" -> Ok Zig | "r" | "rscript" -> Ok R | "dart" -> Ok Dart
  | "swift" -> Ok Swift
  | "csharp" | "cs" | "c#" -> Ok CSharp
  | "scala" -> Ok Scala
  | "vue" -> Ok Vue
  | "svelte" -> Ok Svelte
  | "markdown" -> Ok Markdown
  | "perl" -> Ok Perl
  | "haskell" | "liquidhaskell" -> Ok Haskell
  | "verus" | "kani" | "creusot" -> Ok Rust
  | "jml" -> Ok Java
  | "acsl" -> Ok C
  | "lean" | "lean4" -> Ok Lean
  | "rocq" | "coq" -> Ok Rocq
  | "agda" -> Ok Agda
  | "idris" | "idris2" -> Ok Idris
  | "isabelle" | "isar" -> Ok Isabelle
  | "sml" | "standardml" | "hol4" -> Ok Sml
  | "fstar" | "f*" -> Ok Fstar
  | "whyml" | "why3" -> Ok Whyml
  | "dafny" -> Ok Dafny
  | "boogie" -> Ok Boogie
  | "viper" | "silver" -> Ok Viper
  | "tla" | "tlaplus" | "tla+" | "pluscal" -> Ok Tla
  | "quint" -> Ok Quint
  | "alloy" -> Ok Alloy
  | "smtlib" | "smt2" | "smtlib2" | "smt" | "sygus" | "z3" -> Ok Smtlib
  | "pvs" -> Ok Pvs
  | "acl2" | "lisp" | "commonlisp" -> Ok Acl2
  | "metamath" -> Ok Metamath
  | "mizar" -> Ok Mizar
  | "twelf" | "lf" -> Ok Twelf
  | "tptp" -> Ok Tptp
  | "nusmv" | "smv" | "nuxmv" -> Ok Nusmv
  | "promela" | "spin" -> Ok Promela
  | "ada" | "spark" -> Ok Ada
  | "systemverilog" | "verilog" -> Ok Systemverilog
  | "cryptol" -> Ok Cryptol
  | "saw" | "sawscript" -> Ok Saw
  | "dedukti" -> Ok Dedukti
  | "lambdapi" -> Ok Lambdapi
  | "abella" -> Ok Abella
  | "beluga" | "harpoon" -> Ok Beluga
  | "easycrypt" -> Ok Easycrypt
  | "proverif" -> Ok Proverif
  | "tamarin" | "spthy" -> Ok Tamarin
  | "prism" -> Ok Prism
  | "bmethod" | "prob" -> Ok Bmethod
  | "vhdl" | "vhdl2008" -> Ok Vhdl
  | "dimacs" | "cnf" | "qdimacs" -> Ok Dimacs
  | "cabal" -> Ok Cabal
  | "ninja" -> Ok Ninja
  | "properties" | "javaproperties" -> Ok Properties
  | "ini" -> Ok Ini
  | "batch" | "bat" | "cmd" -> Ok Batch
  | "dockerfile" | "docker" | "containerfile" -> Ok Dockerfile
  | "makefile" | "make" | "gnumake" -> Ok Makefile
  | "cmake" -> Ok Cmake
  | "meson" -> Ok Meson
  | "gn" -> Ok Gn
  | "starlark" | "bazel" | "buck" | "tilt" -> Ok Starlark
  | "just" | "justfile" -> Ok Just
  | "gitconfig" | "gitmodules" -> Ok Gitconfig
  | "opam" -> Ok Opam
  | "dune" | "duneproject" | "duneworkspace" -> Ok Dune
  | "dotenv" | "env" -> Ok Dotenv
  | "earthly" | "earthfile" -> Ok Earthly
  | "fish" -> Ok Fish
  | "nushell" | "nu" -> Ok Nushell
  | "protobuf" | "proto" | "proto3" -> Ok Protobuf
  | "rego" | "opa" -> Ok Rego
  | "hcl" | "terraform" | "tf" | "opentofu" | "terragrunt" | "tfvars" | "terraformvars" -> Ok Hcl
  | "nix" -> Ok Nix
  | "dhall" -> Ok Dhall
  | "jsonnet" -> Ok Jsonnet
  | "cue" -> Ok Cue
  | "bicep" -> Ok Bicep
  | "groovy" | "jenkinsfile" | "jenkins" | "gradle" -> Ok Groovy
  | "powershell" | "pwsh" | "ps1" -> Ok Powershell
  | "puppet" -> Ok Puppet
  | "xml" | "maven" | "msbuild" | "ant" -> Ok Xml
  | "jinja" | "jinja2" -> Ok Jinja
  | "gotemplate" | "gotmpl" | "helm" -> Ok Gotemplate
  | "bazelrc" -> Ok Bazelrc
  | "xcconfig" -> Ok Xcconfig
  | _ -> Error ("unsupported language `" ^ key ^ "`")

let string_of_language = function
  | Rust -> "rust" | Ocaml -> "ocaml" | C -> "c" | Cpp -> "cpp" | Go -> "go"
  | Java -> "java" | JavaScript -> "javascript" | TypeScript -> "typescript"
  | Python -> "python" | Shell -> "shell" | Html -> "html" | Css -> "css"
  | Jsonc -> "jsonc" | Sql -> "sql" | Kotlin -> "kotlin" | Toml -> "toml"
  | Lua -> "lua" | Yaml -> "yaml" | Php -> "php" | Ruby -> "ruby"
  | Zig -> "zig" | R -> "r" | Dart -> "dart" | Swift -> "swift"
  | CSharp -> "csharp"
  | Scala -> "scala"
  | Vue -> "vue"
  | Svelte -> "svelte"
  | Markdown -> "markdown"
  | Perl -> "perl"
  | Haskell -> "haskell"
  | Lean -> "lean"
  | Rocq -> "rocq"
  | Agda -> "agda"
  | Idris -> "idris"
  | Isabelle -> "isabelle"
  | Sml -> "sml"
  | Fstar -> "fstar"
  | Whyml -> "whyml"
  | Dafny -> "dafny"
  | Boogie -> "boogie"
  | Viper -> "viper"
  | Tla -> "tla"
  | Quint -> "quint"
  | Alloy -> "alloy"
  | Smtlib -> "smtlib"
  | Pvs -> "pvs"
  | Acl2 -> "acl2"
  | Metamath -> "metamath"
  | Mizar -> "mizar"
  | Twelf -> "twelf"
  | Tptp -> "tptp"
  | Nusmv -> "nusmv"
  | Promela -> "promela"
  | Ada -> "ada"
  | Systemverilog -> "systemverilog"
  | Cryptol -> "cryptol"
  | Saw -> "saw"
  | Dedukti -> "dedukti"
  | Lambdapi -> "lambdapi"
  | Abella -> "abella"
  | Beluga -> "beluga"
  | Easycrypt -> "easycrypt"
  | Proverif -> "proverif"
  | Tamarin -> "tamarin"
  | Prism -> "prism"
  | Bmethod -> "bmethod"
  | Vhdl -> "vhdl"
  | Dimacs -> "dimacs"
  | Cabal -> "cabal"
  | Ninja -> "ninja"
  | Properties -> "properties"
  | Ini -> "ini"
  | Batch -> "batch"
  | Dockerfile -> "dockerfile"
  | Makefile -> "makefile"
  | Cmake -> "cmake"
  | Meson -> "meson"
  | Gn -> "gn"
  | Starlark -> "starlark"
  | Just -> "just"
  | Gitconfig -> "gitconfig"
  | Opam -> "opam"
  | Dune -> "dune"
  | Dotenv -> "dotenv"
  | Earthly -> "earthly"
  | Fish -> "fish"
  | Nushell -> "nushell"
  | Protobuf -> "protobuf"
  | Rego -> "rego"
  | Hcl -> "hcl"
  | Nix -> "nix"
  | Dhall -> "dhall"
  | Jsonnet -> "jsonnet"
  | Cue -> "cue"
  | Bicep -> "bicep"
  | Groovy -> "groovy"
  | Powershell -> "powershell"
  | Puppet -> "puppet"
  | Xml -> "xml"
  | Jinja -> "jinja"
  | Gotemplate -> "gotemplate"
  | Bazelrc -> "bazelrc"
  | Xcconfig -> "xcconfig"
  | Unknown -> "unknown"

let string_of_comment_kind = function
  | Line -> "line" | Block -> "block" | DocLine -> "doc-line" | DocBlock -> "doc-block"
  | Directive -> "directive" | License -> "license" | HtmlComment -> "html-comment"
  | Shebang -> "shebang" | Encoding -> "encoding" | OptimizerHint -> "optimizer-hint"
  | VersionComment -> "version-comment" | LoadBearing -> "load-bearing"

let starts = Lexeme.starts

let c_line_kind source index =
  if starts source index "//!" then DocLine
  else if starts source index "///" && not (starts source index "////") then DocLine
  else Line

let c_block_kind source index =
  if starts source index "/*!" then DocBlock
  else if starts source index "/**"
          && not (starts source index "/***")
          && not (starts source index "/**/") then DocBlock
  else Block

let find_from source index token =
  let source_length = Bytes.length source and token_length = String.length token in
  let index = max 0 index in
  if token_length = 0 then Some (min index source_length)
  else if token_length <= 16 then
    let rec loop cursor =
      if cursor + token_length > source_length then None
      else if starts source cursor token then Some cursor else loop (cursor + 1)
    in loop index
  else begin
    let prefix = Array.make token_length 0 in
    let matched = ref 0 in
    for cursor = 1 to token_length - 1 do
      while !matched > 0 && String.get token !matched <> String.get token cursor do
        matched := prefix.(!matched - 1)
      done;
      if String.get token !matched = String.get token cursor then incr matched;
      prefix.(cursor) <- !matched
    done;
    let rec fallback matched character =
      if matched > 0 && String.get token matched <> character
      then fallback prefix.(matched - 1) character
      else matched in
    let rec search cursor matched =
      if cursor >= source_length then None else
      let character = Bytes.get source cursor in
      let matched = fallback matched character in
      let matched = if String.get token matched = character then matched + 1 else matched in
      if matched = token_length then Some (cursor + 1 - token_length)
      else search (cursor + 1) matched
    in search index 0
  end

let count_run source index byte =
  let rec loop cursor =
    if cursor < Bytes.length source && Bytes.get source cursor = byte then loop (cursor + 1)
    else cursor in
  loop index - index

let line_end = Lexeme.line_end

let ascii_whitespace = Lexeme.ascii_whitespace

let js_is_space = function
  | ' ' | '\t' | '\n' | '\011' | '\012' | '\r' -> true
  | _ -> false

let js_identifier_start character =
  (character >= 'a' && character <= 'z') || (character >= 'A' && character <= 'Z') ||
  character = '_' || character = '$' || Char.code character land 0x80 <> 0

let js_identifier_continue character =
  js_identifier_start character || (character >= '0' && character <= '9')

let mem_kind kind kinds = List.exists (( = ) kind) kinds

let compile_policy_regex pattern =
  let parsed_flags =
    if String.starts_with ~prefix:"(?" pattern then
      match String.index_from_opt pattern 2 ')' with
      | Some finish ->
        let flags = String.sub pattern 2 (finish - 2) in
        let rec options index result =
          if index = String.length flags then Some result else
          match String.get flags index with
          | 'i' -> options (index + 1) (`Caseless :: result)
          | 'm' -> options (index + 1) (`Multiline :: result)
          | 's' -> options (index + 1) (`Dotall :: result)
          | 'U' -> options (index + 1) (`Ungreedy :: result)
          | _ -> None in
        Option.map (fun opts -> opts, String.sub pattern (finish + 1)
          (String.length pattern - finish - 1)) (options 0 [])
      | None -> None
    else None in
  match parsed_flags with
  | Some (opts, body) -> Re.Perl.compile_pat ~opts body
  | None -> Re.Perl.compile_pat pattern

let regex_matches patterns raw =
  List.exists (fun pattern ->
    try Re.execp (compile_policy_regex pattern) raw
    with Re.Perl.Parse_error | Re.Perl.Not_supported -> false) patterns

let disposition options kind raw =
  if mem_kind kind options.keep_kinds then Keep "kept by keep_kind"
  else if regex_matches options.keep_regex raw then Keep "kept by keep_regex"
  else if protection_of kind <> NoProtection && not options.force_protected then
    (match protection_reason (protection_of kind) with
     | Some reason -> Keep reason
     | None -> Remove)
  else if mem_kind kind options.remove_kinds || regex_matches options.remove_regex raw then Remove
  else if options.policy = All then Remove
  else if kind = HtmlComment then Keep "HTML comments are DOM-observable"
  else if kind = Directive then Keep "tool or language directive"
  else if (kind = License || kind = DocLine || kind = DocBlock)
          && options.policy = Conservative then Keep "conservative policy"
  else if options.policy = RemoveNothing then Keep "policy none removes nothing"
  else Remove

let contains text needle =
  let text_length = String.length text and needle_length = String.length needle in
  let rec loop index =
    index + needle_length <= text_length &&
    (String.sub text index needle_length = needle || loop (index + 1))
  in needle_length = 0 || loop 0

let claim options kind raw =
  match List.find_opt (fun item -> contains raw item.pattern) options.protected with
  | None -> (kind, disposition options kind raw)
  | Some protected ->
    let kind = match protected.tier with
      | Tool -> Directive
      | ProfileLoadBearing -> LoadBearing in
    let decided = match disposition options kind raw with
      | Keep _ | Rewrite _ -> Keep protected.reason
      | Remove -> Remove in
    (kind, decided)

let unicode_whitespace = function
  | 0x09 | 0x0a | 0x0b | 0x0c | 0x0d | 0x20 | 0x85 | 0xa0 | 0x1680
  | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 -> true
  | value -> value >= 0x2000 && value <= 0x200a

let utf8_decode text index =
  let length = String.length text in
  let byte offset = Char.code (String.get text (index + offset)) in
  let continuation offset = index + offset < length && byte offset land 0xc0 = 0x80 in
  let head = byte 0 in
  if head < 0x80 then (head, 1)
  else if head land 0xe0 = 0xc0 && head >= 0xc2 && continuation 1 then
    (((head land 0x1f) lsl 6) lor (byte 1 land 0x3f), 2)
  else if head land 0xf0 = 0xe0 && continuation 1 && continuation 2 then
    let scalar = ((head land 0x0f) lsl 12) lor ((byte 1 land 0x3f) lsl 6) lor (byte 2 land 0x3f) in
    if scalar < 0x800 || (scalar >= 0xd800 && scalar <= 0xdfff) then (0xfffd, 1) else (scalar, 3)
  else if head land 0xf8 = 0xf0 && continuation 1 && continuation 2 && continuation 3 then
    let scalar = ((head land 0x07) lsl 18) lor ((byte 1 land 0x3f) lsl 12) lor
      ((byte 2 land 0x3f) lsl 6) lor (byte 3 land 0x3f) in
    if scalar < 0x10000 || scalar > 0x10ffff then (0xfffd, 1) else (scalar, 4)
  else (0xfffd, 1)

let unicode_indent text =
  let length = String.length text in
  let rec front index =
    if index >= length then index
    else let scalar, width = utf8_decode text index in
      if unicode_whitespace scalar then front (index + width) else index in
  front 0

let unicode_trim_from text start =
  let length = String.length text in
  let rec back index finish =
    if index >= length then finish
    else let scalar, width = utf8_decode text index in
      back (index + width) (if unicode_whitespace scalar then finish else index + width) in
  String.sub text start (back start start - start)

let unicode_trim text = unicode_trim_from text (unicode_indent text)

let comment_openers =
  ["<!--"; "///"; "//!"; "//"; "/**"; "/*!"; "/*"; "(**"; "(*"; "{-"; "/-"; ";;"; ";"; "--"; "%"; "#"]

let comment_closers = ["-->"; "*/"; "*)"; "-}"; "-/"]

let strip_registered_markers raw =
  let openers = comment_openers in
  let closers = comment_closers in
  let start = match List.find_opt (fun marker -> String.starts_with ~prefix:marker raw) openers with
    | Some marker -> String.length marker
    | None -> 0 in
  let finish = match List.find_opt (fun marker ->
      String.length raw >= String.length marker &&
      String.sub raw (String.length raw - String.length marker) (String.length marker) = marker)
      closers with
    | Some marker -> String.length raw - String.length marker
    | None -> String.length raw in
  let start = min start finish in
  String.sub raw start (finish - start)

let strip_comment_markers raw =
  let n = String.length raw in
  let rec repeated marker at =
    if at < n && raw.[at] = marker then repeated marker (at + 1) else at in
  let prefix =
    if String.starts_with ~prefix:"::" raw || String.starts_with ~prefix:"\\*" raw then Some 2
    else if n > 1 && raw.[0] = 'c' && ascii_whitespace raw.[1] then Some 1
    else if n > 0 && (raw.[0] = ';' || raw.[0] = '%') then Some (repeated raw.[0] 1)
    else Manifest.batch_marker raw in
  match prefix with
  | Some start -> String.sub raw start (n - start)
  | None -> strip_registered_markers raw

let trim_markers raw = strip_comment_markers raw |> unicode_trim |> lowercase

let is_legal text =
  List.exists (contains text) ["spdx-license-identifier"; "copyright"; "licensed under";
    "permission is hereby granted"; "all rights reserved"; "@license"; "@preserve"]

let opens_with_keyword compact keyword =
  let length = String.length keyword in
  String.starts_with ~prefix:keyword compact &&
  (String.length compact = length ||
   (match compact.[length] with
    | ' ' | '\t' | '\n' | '\012' | '\r' -> true
    | _ -> false))

let trim_dashes text =
  let length = String.length text in
  let rec loop index = if index < length && text.[index] = '-' then loop (index + 1) else index in
  let start = loop 0 in
  String.sub text start (length - start)

let trim_ascii_end text =
  let rec loop finish =
    if finish > 0 && ascii_whitespace text.[finish - 1] then loop (finish - 1) else finish in
  String.sub text 0 (loop (String.length text))

let dart_language_version raw =
  let length = String.length raw in
  let spaces index =
    let rec loop cursor =
      if cursor < length && raw.[cursor] = ' ' then loop (cursor + 1) else cursor in
    loop index in
  let digits index =
    let rec loop cursor =
      if cursor < length && raw.[cursor] >= '0' && raw.[cursor] <= '9' then loop (cursor + 1)
      else cursor in
    let finish = loop index in
    if finish = index then None else Some finish in
  let literal index token =
    let token_length = String.length token in
    if index + token_length <= length && String.sub raw index token_length = token
    then Some (index + token_length) else None in
  match literal 0 "//" with
  | None -> false
  | Some index ->
    if index < length && raw.[index] = '/' then false
    else match literal (spaces index) "@dart" with
      | None -> false
      | Some index ->
        match literal (spaces index) "=" with
        | None -> false
        | Some index ->
          match digits (spaces index) with
          | None -> false
          | Some index ->
            match literal index "." with
            | None -> false
            | Some index ->
              match digits index with
              | None -> false
              | Some index -> spaces index = length

let directive_compact text =
  text |> String.to_seq |>
    Seq.drop_while (fun character -> String.contains "!/*#@ " character) |> String.of_seq

let bundler_directive compact =
  let webpack =
    match String.length compact >= 7 && String.sub compact 0 7 = "webpack" with
    | false -> false
    | true ->
      let rest = String.sub compact 7 (String.length compact - 7) in
      let rec option index =
        if index >= String.length rest then index
        else match rest.[index] with
          | 'a' .. 'z' | 'A' .. 'Z' | '0' .. '9' -> option (index + 1)
          | _ -> index
      in
      let stop = option 0 in
      stop > 0 && stop < String.length rest && rest.[stop] = ':'
  in
  webpack || opens_with_keyword compact "vite-ignore"

let mise_task_header raw =
  let length = String.length raw in
  let after_marker =
    if String.starts_with ~prefix:"#" raw then Some 1
    else if String.starts_with ~prefix:"//" raw then Some 2
    else None in
  match after_marker with
  | None -> false
  | Some index ->
    let rec skip cursor =
      if cursor < length && ascii_whitespace raw.[cursor] then skip (cursor + 1) else cursor in
    let start = skip index in
    let rest = String.sub raw start (length - start) in
    List.exists (fun word ->
        let size = String.length word in
        String.starts_with ~prefix:word rest &&
        (String.length rest = size || ascii_whitespace rest.[size]))
      ["MISE"; "[MISE]"; "USAGE"; "[USAGE]"]

let biome_suppression text raw =
  let block = String.starts_with ~prefix:"/*" raw
    || String.starts_with ~prefix:"<!--" raw in
  String.split_on_char '\n' text |> List.exists (fun line ->
    let line = unicode_trim line in
    let line = if block then
      line |> String.to_seq |> Seq.drop_while ((=) '*') |> String.of_seq |> unicode_trim
      else line in
    List.exists (fun marker ->
      let size = String.length marker in
      String.starts_with ~prefix:marker line
      && (String.length line = size || unicode_whitespace (fst (utf8_decode line size))))
      ["biome-ignore"; "biome-ignore-all"; "biome-ignore-start"; "biome-ignore-end"])

let has_directive_marker language text raw =
  let compact = directive_compact text in
  mise_task_header raw || biome_suppression text raw ||
  let prefixes = ["sourcemappingurl="; "sourceurl="; "#__pure__"; "@__pure__";
    "__pure__"; "#__no_side_effects__"; "__no_side_effects__"; "ts-ignore";
    "ts-expect-error"; "ts-nocheck"; "ts-check"; "eslint"; "prettier-ignore";
    "stylelint";
    "noinspection"; "nolint"; "noqa"; "type: ignore"; "fmt:"; "rustfmt::";
    "clang-format"; "spotless:"; "ktlint-disable"; "ktlint-enable"; "detekt:";
    "istanbul ignore"; "c8 ignore"; "coverage:"; "formatter:";
    "ocomment:"; "region"; "endregion"] in
  List.exists (fun prefix -> String.starts_with ~prefix compact) prefixes ||
  opens_with_keyword compact "shellcheck" ||
  opens_with_keyword compact "nosonar" ||
  match language with
  | Go ->
    String.starts_with ~prefix:"//go:" raw
    || String.starts_with ~prefix:"/*go:" raw
    || String.starts_with ~prefix:"//line " raw
    || String.starts_with ~prefix:"/*line " raw
    || List.exists (fun prefix -> String.starts_with ~prefix compact)
         ["+build"; "lint:ignore"; "lint:file-ignore"]
  | TypeScript ->
    (String.starts_with ~prefix:"///" raw && String.starts_with ~prefix:"<" compact)
    || bundler_directive compact
  | JavaScript -> bundler_directive compact
  | C | Cpp -> List.exists (fun prefix -> String.starts_with ~prefix compact)
      ["pragma"; "line "; "cppcheck-suppress"]
  | Python -> List.exists (fun prefix -> String.starts_with ~prefix compact)
      ["pyright:"; "mypy:"; "ruff:"; "fmt:"; "pylint:"; "pragma:"]
  | Java -> List.exists (fun prefix -> String.starts_with ~prefix compact)
      ["$non-nls"; "checkstyle:"]
  | Perl -> List.exists (opens_with_keyword compact) ["no critic"; "use critic"]
  | Dockerfile -> opens_with_keyword compact "hadolint"
  | Shell -> opens_with_keyword compact "hadolint" ||
      String.starts_with ~prefix:"syntax=" compact
  | Toml -> opens_with_keyword compact ":schema" ||
      String.starts_with ~prefix:"taplo:" compact
  | Lua -> (String.starts_with ~prefix:"---@" raw &&
      String.starts_with ~prefix:"@diagnostic" (trim_dashes text)) ||
      List.exists (fun prefix -> String.starts_with ~prefix compact)
        ["luacheck:"; "selene:"; "stylua:"; "luacov:"]
  | Yaml -> opens_with_keyword text "@schema" ||
      (String.starts_with ~prefix:"zizmor:" text &&
       let rest = String.sub text 7 (String.length text - 7) |> unicode_trim in
       String.starts_with ~prefix:"ignore[" rest &&
       Option.fold ~none:false ~some:((<) 7) (String.index_opt rest ']')) ||
      List.exists (opens_with_keyword compact) ["yamllint"; "nosec"; "kics-scan"] ||
      List.exists (fun prefix -> String.starts_with ~prefix compact)
        ["yaml-language-server:"; "renovate:"; "checkov:skip"; "trivy:ignore"]
  | Php -> opens_with_keyword text "@psalm-suppress" ||
      String.starts_with ~prefix:"@phpstan-ignore" text ||
      String.starts_with ~prefix:"@codecoverageignore" text ||
      String.starts_with ~prefix:"phpcs:" compact
  | Ruby -> List.exists (fun prefix -> String.starts_with ~prefix compact)
      ["frozen_string_literal:"; "warn_indent:"; "shareable_constant_value:";
       "rubocop:"; "standard:"; "typed:"]
  | R -> opens_with_keyword compact "nocov" ||
      String.starts_with ~prefix:"styler:" compact
  | Zig ->
    String.starts_with ~prefix:"//" raw &&
    not (String.length raw > 2 && (raw.[2] = '/' || raw.[2] = '!')) &&
    (text = "zig fmt: off" || text = "zig fmt: on")
  | Dart ->
    dart_language_version raw ||
    (let phrase = trim_ascii_end raw in
     phrase = "// dart format off" || phrase = "// dart format on") ||
    List.exists (fun prefix -> String.starts_with ~prefix compact)
      ["ignore:"; "ignore_for_file:"]
  | Swift ->
    List.exists (fun prefix -> String.starts_with ~prefix compact)
      ["swift-tools-version:"; "swiftlint:"; "swiftformat:"] ||
    (match String.starts_with ~prefix:"swift-format-ignore" compact with
     | false -> false
     | true ->
       let rest = String.sub compact 19 (String.length compact - 19) in
       let tail =
         if String.starts_with ~prefix:"-file" rest
         then String.sub rest 5 (String.length rest - 5) else rest in
       tail = "" || tail.[0] = ':' || tail.[0] = ' ' || tail.[0] = '\t'
       || tail.[0] = '\n' || tail.[0] = '\r' || tail.[0] = '\x0b' || tail.[0] = '\x0c')
  | CSharp ->
    contains text "<auto-generated" || contains text "<autogenerated" ||
    (match String.starts_with ~prefix:"resharper" compact with
     | false -> false
     | true ->
       let rest = String.sub compact 9 (String.length compact - 9) in
       let rec skip index =
         if index < String.length rest && (rest.[index] = ' ' || rest.[index] = '\t')
         then skip (index + 1) else index in
       let start = skip 0 in
       start > 0 &&
       (let verb = String.sub rest start (String.length rest - start) in
        String.starts_with ~prefix:"disable" verb
        || String.starts_with ~prefix:"restore" verb)) ||
    raw = "// csharpier-ignore" || raw = "// csharpier-ignore-start"
    || raw = "// csharpier-ignore-end"
  | Scala ->
    compact = "format: off" || compact = "format: on"
    || compact = "> using" || String.starts_with ~prefix:"> using " compact
    || String.starts_with ~prefix:"> using\t" compact
  | _ -> false

let is_directive language text raw =
  has_directive_marker language text raw ||
  (String.contains raw ':' && contains raw "gitleaks:allow")

let bundler_is_load_bearing compact =
  bundler_directive compact ||
  List.exists (fun prefix -> String.starts_with ~prefix compact)
    ["#__pure__"; "@__pure__"; "__pure__"; "#__no_side_effects__";
     "__no_side_effects__"]

let is_load_bearing language text raw =
  let compact = directive_compact text in
  mise_task_header raw ||
  match language with
  | Go -> String.starts_with ~prefix:"//go:" raw
      || String.starts_with ~prefix:"/*go:" raw
      || String.starts_with ~prefix:"+build" compact
  | Swift -> String.starts_with ~prefix:"swift-tools-version:" compact
  | Ruby -> List.exists (fun prefix -> String.starts_with ~prefix compact)
      ["frozen_string_literal:"; "warn_indent:"; "shareable_constant_value:"]
  | Shell -> String.starts_with ~prefix:"syntax=" compact
  | Dart -> dart_language_version raw
  | Scala ->
    compact = "> using" || String.starts_with ~prefix:"> using " compact
    || String.starts_with ~prefix:"> using\t" compact
  | TypeScript ->
    (String.starts_with ~prefix:"///" raw && String.starts_with ~prefix:"<" compact)
    || bundler_is_load_bearing compact
  | JavaScript -> bundler_is_load_bearing compact
  | _ -> false

let within_first_two_lines source finish =
  let limit = min finish (Bytes.length source) in
  let rec loop index line_breaks =
    if index >= limit then true
    else if Bytes.get source index = '\r' then
      let next = if index + 1 < limit && Bytes.get source (index + 1) = '\n'
        then index + 2 else index + 1 in
      if line_breaks = 1 then false else loop next (line_breaks + 1)
    else if Bytes.get source index = '\n' then
      if line_breaks = 1 then false else loop (index + 1) (line_breaks + 1)
    else loop (index + 1) line_breaks
  in loop 0 0

let byte_order_mark_width = Lexeme.byte_order_mark_width

let encoding_declaration source start raw =
  if not (within_first_two_lines source start) || not (String.starts_with ~prefix:"#" raw)
  then false else
  let rec find_line_start index =
    if index = 0 then 0
    else if Bytes.get source (index - 1) = '\r' || Bytes.get source (index - 1) = '\n'
    then index else find_line_start (index - 1) in
  let line_start = find_line_start start in
  let prefix_start = if line_start = 0 then byte_order_mark_width source else line_start in
  let rec prefix_is_space index =
    index >= start || match Bytes.get source index with
      | ' ' | '\t' | '\x0c' -> prefix_is_space (index + 1)
      | _ -> false in
  let body = String.sub raw 1 (String.length raw - 1) in
  let rec find_coding index =
    if index + 6 > String.length body then None
    else if String.sub body index 6 = "coding" then Some (index + 6)
    else find_coding (index + 1) in
  let valid_encoding_char = function
    | 'a' .. 'z' | 'A' .. 'Z' | '0' .. '9' | '-' | '_' | '.' -> true
    | _ -> false in
  prefix_is_space prefix_start && match find_coding 0 with
  | None -> false
  | Some cursor ->
    if cursor >= String.length body ||
      (String.get body cursor <> ':' && String.get body cursor <> '=') then false
    else
      let rec skip_space index =
        if index < String.length body &&
          (String.get body index = ' ' || String.get body index = '\t')
        then skip_space (index + 1) else index in
      let encoding = skip_space (cursor + 1) in
      encoding < String.length body && valid_encoding_char (String.get body encoding)

let action_space = function
  | ' ' | '\t' | '\n' | '\012' | '\r' -> true
  | _ -> false

let action_trim text =
  let length = String.length text in
  let rec left index = if index < length && action_space text.[index]
    then left (index + 1) else index in
  let first = left 0 in
  let rec right index = if index > first && action_space text.[index - 1]
    then right (index - 1) else index in
  String.sub text first (right length - first)

let action_reference text =
  let length = String.length text in
  let byte_valid byte = Char.code byte > Char.code ' ' &&
    not (List.mem byte ['\127'; '~'; '^'; ':'; '?'; '*'; '['; '\\']) in
  let rec pairs index = index + 1 >= length ||
    (not ((text.[index] = '.' && text.[index + 1] = '.') ||
          (text.[index] = '@' && text.[index + 1] = '{')) && pairs (index + 1)) in
  length > 0 && text <> "@" && text.[length - 1] <> '.' &&
  String.for_all byte_valid text && pairs 0 &&
  List.for_all (fun part -> part <> "" && part.[0] <> '.' &&
    not (String.ends_with ~suffix:".lock" part)) (String.split_on_char '/' text)

let action_version text =
  let length = String.length text in
  let digit_at index = index < length && text.[index] >= '0' && text.[index] <= '9' in
  let number_at index = digit_at (if index < length && text.[index] = 'v'
    then index + 1 else index) in
  let prefix_byte = function
    | 'a' .. 'z' | 'A' .. 'Z' | '0' .. '9' | '_' | '-' -> true
    | _ -> false in
  let rec candidate index = index < length &&
    ((number_at index && (index = 0 ||
      (List.mem text.[index - 1] ['-'; '/'] &&
       String.for_all prefix_byte (String.sub text 0 (index - 1))))) ||
     candidate (index + 1)) in
  action_reference text && candidate 0

let action_annotation text =
  let text = action_trim text in
  if action_reference text then true
  else
    let words = String.map (fun byte -> if action_space byte then ' ' else byte) text
      |> String.split_on_char ' ' |> List.filter (fun word -> word <> "") in
    let version = match words with
      | "pin" :: version :: _ -> version
      | "tag" :: "=" :: version :: _ -> version
      | "tag" :: value :: _ when String.starts_with ~prefix:"=" value ->
        String.sub value 1 (String.length value - 1)
      | word :: rest when String.starts_with ~prefix:"tag=" word ->
        let value = String.sub word 4 (String.length word - 4) in
        if value <> "" then value else (match rest with next :: _ -> next | [] -> "")
      | version :: _ -> version
      | [] -> "" in
    action_version version

let action_pin_line source start raw =
  let rec line_start index =
    if index = 0 || List.mem (Bytes.get source (index - 1)) ['\r'; '\n'] then index
    else line_start (index - 1) in
  let first = line_start start in
  let prefix = Bytes.sub_string source first (start - first) in
  let prefix = if String.starts_with ~prefix:"\xef\xbb\xbf" prefix
    then String.sub prefix 3 (String.length prefix - 3) else prefix in
  let prefix = action_trim prefix in
  let prefix = if String.starts_with ~prefix:"-" prefix then
    if String.length prefix > 1 && action_space prefix.[1]
    then action_trim (String.sub prefix 1 (String.length prefix - 1)) else ""
    else prefix in
  match String.index_opt prefix ':' with
  | None -> false
  | Some colon ->
    let key = action_trim (String.sub prefix 0 colon) in
    let value = String.sub prefix (colon + 1) (String.length prefix - colon - 1) in
    if not (List.mem key ["uses"; "'uses'"; "\"uses\""]) || value = "" ||
      not (List.mem value.[0] [' '; '\t']) then false else
    let value = action_trim value in
    let length = String.length value in
    let value = if length > 0 && List.mem value.[0] ['\''; '"'] then
      if length >= 2 && value.[length - 1] = value.[0]
      then String.sub value 1 (length - 2) else ""
      else value in
    match String.rindex_opt value '@' with
    | None -> false
    | Some at ->
      let path = String.sub value 0 at in
      let digest = String.sub value (at + 1) (String.length value - at - 1) in
      let parts = String.split_on_char '/' path in
      let path_byte = function
        | 'a' .. 'z' | 'A' .. 'Z' | '0' .. '9' | '_' | '-' | '.' | '/' -> true
        | _ -> false in
      let hex = function '0' .. '9' | 'a' .. 'f' | 'A' .. 'F' -> true | _ -> false in
      List.length parts >= 2 && String.for_all path_byte path &&
      List.for_all (fun part -> part <> "" && part <> "." && part <> "..") parts &&
      List.mem (String.length digest) [40; 64] && String.for_all hex digest &&
      String.starts_with ~prefix:"#" raw &&
      action_annotation (String.sub raw 1 (String.length raw - 1))

let dune_script = "(* -*- tuareg -*- *)"

let dune_script_marker language start raw =
  language = Dune && start = 0 && raw = dune_script

let haskell_guards_splice source start finish raw =
  let line = String.starts_with ~prefix:"--" raw in
  if not (line || String.starts_with ~prefix:"{-" raw) then false else
  let size = Bytes.length source in
  let space i = match Bytes.get source i with
    | ' ' | '\t' | '\011' | '\012' -> true
    | _ -> false in
  let rec before i = i >= 0 &&
    (if space i then before (i - 1) else Bytes.get source i = '\\') in
  let rec next i = if i < size && space i then next (i + 1) else i in
  let tail = next finish in
  let newline = tail < size && match Bytes.get source tail with
    | '\r' | '\n' -> true | _ -> false in
  let rec first_end i =
    if i = finish || Bytes.get source i = '\r' || Bytes.get source i = '\n'
    then i else first_end (i + 1) in
  let stop = first_end start in
  (line && (newline || stop < finish) && before (stop - 1)) ||
  (before (start - 1) &&
    (newline || tail = size || starts source tail "--" || starts source tail "{-" ||
     stop < finish))

let has_intrinsic_kinds = function
  | Haskell | Lean | Rocq | Agda | Idris | Isabelle | Sml | Fstar | Whyml | Dafny
  | Boogie | Viper | Tla | Quint | Alloy | Smtlib | Pvs | Acl2 | Metamath | Mizar
  | Twelf | Tptp | Nusmv | Promela | Ada | Systemverilog | Cryptol | Saw | Dedukti
  | Lambdapi | Abella | Beluga | Easycrypt | Proverif | Tamarin | Prism | Bmethod
  | Vhdl | Dimacs | Cabal | Ninja | Properties | Ini | Batch | Dockerfile | Makefile
  | Cmake | Meson | Gn | Starlark | Just | Gitconfig | Opam | Dune | Dotenv | Earthly | Fish
  | Nushell | Protobuf | Rego | Hcl | Nix | Dhall | Jsonnet | Cue | Bicep | Groovy
  | Powershell | Puppet | Xml | Jinja | Gotemplate | Bazelrc | Xcconfig -> true
  | _ -> false

let classify source language lexical start finish =
  let raw = Bytes.sub_string source start (finish - start) in
  let text = trim_markers raw in
  if start = byte_order_mark_width source && String.starts_with ~prefix:"#!" raw then Shebang
  else if (language = Python || language = Ruby) &&
    encoding_declaration source start raw then Encoding
  else if dune_script_marker language start raw then LoadBearing
  else if language = Haskell && haskell_guards_splice source start finish raw then LoadBearing
  else if language = Sql && String.starts_with ~prefix:"/*+" raw then OptimizerHint
  else if language = Sql && String.starts_with ~prefix:"/*!" raw then VersionComment
  else if (language = C || language = Cpp || language = Java) &&
    (String.starts_with ~prefix:"//@" raw || String.starts_with ~prefix:"/*@" raw)
  then LoadBearing
  else if lexical = LoadBearing && (language = Go || has_intrinsic_kinds language) then lexical
  else match Automation.instruction language raw with
    | Some Directive when language = Powershell && not (Powershell.leading source start) -> lexical
    | Some kind -> kind
    | None when is_legal text -> License
    | None when (lexical = DocLine || lexical = DocBlock) && has_intrinsic_kinds language -> lexical
    | None when language = Yaml && action_pin_line source start raw -> Directive
    | None when is_directive language text raw ->
      if is_load_bearing language text raw then LoadBearing else Directive
    | None -> lexical

type yaml_block_scalar = { body_end : int; content_indent : int; keeps_empties : bool }

type accumulator = {
  mutable comments_rev : comment list;
  mutable diagnostics_rev : diagnostic list;
  mutable yaml_blocks_rev : yaml_block_scalar list;
}

let make_comment ?(literate_gaps = []) source language options lexical start finish =
  let start = max 0 (min start (Bytes.length source)) in
  let finish = max start (min finish (Bytes.length source)) in
  let kind = classify source language lexical start finish in
  let raw = Bytes.sub_string source start (finish - start) in
  let kind, decided = claim options kind raw in
  { span = { start; finish }; kind; disposition = decided; shape = None; kept_by_regex = None; literate_gaps; embedded_layout = None }

let add_comment ?literate_gaps accumulator source language options lexical start finish =
  let comment = make_comment ?literate_gaps source language options lexical start finish in
  accumulator.comments_rev <- comment :: accumulator.comments_rev

let add_error accumulator code message start finish =
  accumulator.diagnostics_rev <- { code; message; severity = Error; span = { start; finish } } :: accumulator.diagnostics_rev

let quoted_end ?(lf_only=false) source start multiline =
  let quote = Bytes.get source start in
  let rec loop index =
    if index >= Bytes.length source then (index, false)
    else match Bytes.get source index with
      | '\\' -> loop (min (Bytes.length source) (index + 2))
      | character when character = quote -> (index + 1, true)
      | '\r' when lf_only && not (starts source index "\r\n") -> loop (index + 1)
      | ('\r' | '\n') when not multiline -> (index, false)
      | _ -> loop (index + 1)
  in loop (start + 1)

let block_end source start nested =
  let rec loop index depth =
    if index >= Bytes.length source then (index, false)
    else if nested && starts source index "/*" then loop (index + 2) (depth + 1)
    else if starts source index "*/" then if depth = 1 then (index + 2, true) else loop (index + 2) (depth - 1)
    else loop (index + 1) depth
  in loop (start + 2) 1

type mapped_bytes = { mapped : bytes; origins : byte_span array; original_length : int }

let mapped_span mapping span =
  if span.start = span.finish then
    let point = if span.start < Array.length mapping.origins
      then mapping.origins.(span.start).start else mapping.original_length in
    { start = point; finish = point }
  else
    let start = if span.start < Array.length mapping.origins
      then mapping.origins.(span.start).start else mapping.original_length in
    let finish = if span.finish = Bytes.length mapping.mapped then mapping.original_length
      else if span.finish > 0 && span.finish - 1 < Array.length mapping.origins
      then mapping.origins.(span.finish - 1).finish else mapping.original_length in
    { start; finish }

let merge_mapped accumulator report mapping =
  List.iter (fun (comment : comment) ->
    accumulator.comments_rev <- { comment with span = mapped_span mapping comment.span }
      :: accumulator.comments_rev) report.comments;
  List.iter (fun (diagnostic : diagnostic) ->
    accumulator.diagnostics_rev <- { diagnostic with span = mapped_span mapping diagnostic.span }
      :: accumulator.diagnostics_rev) report.diagnostics

let without_c_line_splices source =
  let buffer = Buffer.create (Bytes.length source) and origins = ref [] in
  let rec loop index =
    if index >= Bytes.length source then ()
    else if starts source index "\\\r\n" then loop (index + 3)
    else if starts source index "\\\n" then loop (index + 2)
    else begin
      Buffer.add_char buffer (Bytes.get source index);
      origins := { start = index; finish = index + 1 } :: !origins;
      loop (index + 1)
    end
  in
  loop 0;
  { mapped = Bytes.of_string (Buffer.contents buffer);
    origins = Array.of_list (List.rev !origins); original_length = Bytes.length source }

let without_fence_indentation source indent =
  let length = Bytes.length source in
  let buffer = Buffer.create length and origins = ref [] in
  let keep character origin =
    Buffer.add_char buffer character;
    origins := { start = origin; finish = origin + 1 } :: !origins in
  let rec strip index column =
    if column >= indent || index >= length then index
    else match Bytes.get source index with
      | ' ' -> strip (index + 1) (column + 1)
      | '\t' ->
        let stop = (column / 4 + 1) * 4 in
        for _ = 1 to stop - indent do keep ' ' index done;
        strip (index + 1) stop
      | _ -> index in
  let rec copy index =
    if index < length then begin
      let character = Bytes.get source index in
      keep character index;
      let next = index + 1 in
      let ends_line = character = '\n'
        || (character = '\r' && (next >= length || Bytes.get source next <> '\n')) in
      copy (if ends_line then strip next 0 else next)
    end in
  copy 0;
  { mapped = Bytes.of_string (Buffer.contents buffer);
    origins = Array.of_list (List.rev !origins); original_length = length }

let hex_digit = function
  | '0' .. '9' as value -> Some (Char.code value - Char.code '0')
  | 'a' .. 'f' as value -> Some (Char.code value - Char.code 'a' + 10)
  | 'A' .. 'F' as value -> Some (Char.code value - Char.code 'A' + 10)
  | _ -> None

let hex4 source start =
  let rec loop index value =
    if index = start + 4 then Some value
    else match hex_digit (Bytes.get source index) with
      | Some digit -> loop (index + 1) (value * 16 + digit)
      | None -> None
  in
  if start + 4 <= Bytes.length source then loop start 0 else None

let java_unicode source =
  let buffer = Buffer.create (Bytes.length source) and origins = ref [] and invalid = ref [] in
  let add_origin start finish character =
    Buffer.add_char buffer character;
    origins := { start; finish } :: !origins in
  let add_codepoint start finish value =
    let encoded = Buffer.create 4 in
    Buffer.add_utf_8_uchar encoded (Uchar.of_int value);
    String.iter (add_origin start finish) (Buffer.contents encoded) in
  let rec loop index slash_run last_was_escape =
    if index >= Bytes.length source then () else
    let eligible = Bytes.get source index = '\\' && (last_was_escape || slash_run mod 2 = 0) in
    if eligible then begin
      let cursor = ref (index + 1) in
      while !cursor < Bytes.length source && Bytes.get source !cursor = 'u' do incr cursor done;
      match if !cursor > index + 1 then hex4 source !cursor else None with
      | Some value when value <= 0x7f ->
        add_origin index (!cursor + 4) (Char.chr value);
        if value = Char.code '\\' then loop (!cursor + 4) (slash_run + 1) true
        else loop (!cursor + 4) 0 false
      | Some value when value < 0xd800 || (value > 0xdfff && value <= 0x10ffff) ->
        add_codepoint index (!cursor + 4) value;
        loop (!cursor + 4) 0 false
      | Some _ when !cursor > index + 1 ->
        add_origin index (!cursor + 4) (Char.chr 0x80);
        loop (!cursor + 4) 0 false
      | _ ->
        if !cursor > index + 1 then
          invalid := { start = index; finish = min (Bytes.length source) (!cursor + 4) } :: !invalid;
        add_origin index (index + 1) (Bytes.get source index);
        loop (index + 1) (slash_run + 1) false
    end else begin
      let character = Bytes.get source index in
      add_origin index (index + 1) character;
      loop (index + 1) (if character = '\\' then slash_run + 1 else 0) false
    end
  in
  loop 0 0 false;
  ({ mapped = Bytes.of_string (Buffer.contents buffer);
    origins = Array.of_list (List.rev !origins); original_length = Bytes.length source },
   List.rev !invalid)

let cpp_raw_end source index =
  let prefixes = ["R\""; "u8R\""; "uR\""; "UR\""; "LR\""] in
  match List.find_opt (starts source index) prefixes with
  | None -> None
  | Some prefix ->
    let delimiter_start = index + String.length prefix in
    (match find_from source delimiter_start "(" with
    | None -> None
    | Some opening ->
      let delimiter = Bytes.sub_string source delimiter_start (opening - delimiter_start) in
      if String.length delimiter > 16 || String.exists
        (fun character -> String.contains " ()\\\t\011\012\n\r" character) delimiter
      then None
      else let closing = ")" ^ delimiter ^ "\"" in
        match find_from source (opening + 1) closing with
        | Some finish -> Some (finish + String.length closing, true)
        | None -> Some (Bytes.length source, false))

let cpp_raw_start_at_quote source quote =
  let prefixes = ["R\""; "u8R\""; "uR\""; "UR\""; "LR\""] in
  List.find_map (fun prefix ->
    let start = quote - String.length prefix + 1 in
    if start >= 0 && starts source start prefix &&
      (start = 0 || not (js_identifier_continue (Bytes.get source (start - 1))))
    then Some start else None) prefixes

let c_quote_start source index =
  let length = Bytes.length source in
  if index >= length then None
  else if Bytes.get source index = '"' || Bytes.get source index = '\'' then Some index
  else if String.contains "LuU" (Bytes.get source index) && index + 1 < length &&
    (Bytes.get source (index + 1) = '"' || Bytes.get source (index + 1) = '\'')
  then Some (index + 1)
  else if (starts source index "u8\"" || starts source index "u8'") then Some (index + 2)
  else None

let rust_raw_start_at_quote source quote =
  let cursor = ref quote in
  while !cursor > 0 && Bytes.get source (!cursor - 1) = '#' do decr cursor done;
  let hashes = quote - !cursor in
  if !cursor = 0 || Bytes.get source (!cursor - 1) <> 'r' then None
  else begin
    let start = ref (!cursor - 1) in
    if !start > 0 && (Bytes.get source (!start - 1) = 'b' || Bytes.get source (!start - 1) = 'c')
    then decr start;
    if !start > 0 && js_identifier_continue (Bytes.get source (!start - 1)) then None
    else Some (!start, hashes)
  end

let is_line_terminator character = character = '\r' || character = '\n'

let rust_char_start source index =
  let length = Bytes.length source in
  index + 1 < length &&
  let next = Bytes.get source (index + 1) in
  (not (is_line_terminator next)) &&
  if next = '\\' then
    index + 3 < length
    && (not (is_line_terminator (Bytes.get source (index + 2))))
    && Bytes.get source (index + 3) = '\''
  else if index + 2 < length && Bytes.get source (index + 2) = '\'' then true
  else Char.code next land 0x80 <> 0 &&
    (let limit = min length (index + 6) in
     let rec loop cursor =
       cursor < limit && (not (is_line_terminator (Bytes.get source cursor)))
       && (Bytes.get source cursor = '\'' || loop (cursor + 1)) in
     loop (index + 1))

let quoted_or_error ?lf_only source accumulator start multiline name =
  let finish, closed = quoted_end ?lf_only source start multiline in
  if not closed then
    add_error accumulator "unterminated-string" ("unterminated " ^ name) start finish;
  finish

let kotlin_dollar_width source start =
  let rec prefix index =
    if index > 0 && Bytes.get source (index - 1) = '$' then prefix (index - 1)
    else index in
  max 1 (start - prefix start)

let rec scan_kotlin_string source options accumulator start triple depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit" "Kotlin string-template nesting limit exceeded"
      start start;
    Bytes.length source
  end else
  let delimiter = if triple then "\"\"\"" else "\"" in
  let dollars = kotlin_dollar_width source start in
  let rec loop index =
    if index >= Bytes.length source then begin
      add_error accumulator "unterminated-string"
        (if triple then "unterminated Kotlin triple-quoted string"
          else "unterminated Kotlin string") start index;
      index
    end else if starts source index delimiter then
      if triple then index + count_run source index '"' else index + 1
    else if not triple && Bytes.get source index = '\\' then
      loop (min (Bytes.length source) (index + 2))
    else if Bytes.get source index = '$' then begin
      let run = count_run source index '$' in
      if run >= dollars && index + run < Bytes.length source
         && Bytes.get source (index + run) = '{'
      then loop (scan_kotlin_expression source options accumulator
                   (index + run + 1) (depth + 1))
      else loop (index + run)
    end
    else if not triple && (Bytes.get source index = '\r' || Bytes.get source index = '\n')
    then begin
      add_error accumulator "unterminated-string" "unterminated Kotlin string" start index;
      index
    end else loop (index + 1)
  in loop (start + String.length delimiter)

and scan_kotlin_expression source options accumulator index depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit" "Kotlin string-template nesting limit exceeded"
      index index;
    Bytes.length source
  end else
  let rec loop index braces =
    if index >= Bytes.length source then begin
      add_error accumulator "unterminated-template-expression"
        "unterminated Kotlin string-template expression" index index;
      index
    end else if starts source index "//" then begin
      let finish = line_end source (index + 2) in
      let kind = c_line_kind source index in
      add_comment accumulator source Kotlin options kind index finish;
      loop finish braces
    end else if starts source index "/*" then begin
      let finish, closed = block_end source index true in
      let kind = c_block_kind source index in
      add_comment accumulator source Kotlin options kind index finish;
      if not closed then add_error accumulator "unterminated-comment"
        "unterminated Kotlin block comment" index finish;
      loop finish braces
    end else if starts source index "\"\"\"" then
      loop (scan_kotlin_string source options accumulator index true (depth + 1)) braces
    else match Bytes.get source index with
    | '"' -> loop (scan_kotlin_string source options accumulator index false (depth + 1)) braces
    | '\'' ->
      let finish, closed = quoted_end source index false in
      if not closed then add_error accumulator "unterminated-string"
        "unterminated Kotlin character literal" index finish;
      loop finish braces
    | '{' -> loop (index + 1) (braces + 1)
    | '}' -> let remaining = braces - 1 in
      if remaining = 0 then index + 1 else loop (index + 1) remaining
    | _ -> loop (index + 1) braces
  in loop index 1

let is_css_identifier_part byte =
  (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z')
  || (byte >= '0' && byte <= '9') || byte = '-' || byte = '_'

let css_whitespace = function
  | ' ' | '\t' | '\r' | '\n' | '\012' -> true
  | _ -> false

let rec scan_scss_string source options accumulator language start =
  let length = Bytes.length source in
  let quote = Bytes.get source start in
  let rec loop index =
    if index >= length then begin
      add_error accumulator "unterminated-string" "unterminated Sass string" start length;
      length
    end else if Bytes.get source index = '\\' then
      loop (min length (index + 2))
    else if Bytes.get source index = quote then index + 1
    else if starts source index "#{" then
      loop (scan_scss_interpolation source options accumulator language (index + 2) 0)
    else loop (index + 1) in
  loop (start + 1)

and scan_scss_interpolation source options accumulator language index depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit"
      "SCSS interpolation nesting limit exceeded" index index;
    Bytes.length source
  end else begin
    let length = Bytes.length source in
    let rec loop cursor braces =
      if cursor >= length then begin
        add_error accumulator "unterminated-interpolation"
          "unterminated SCSS interpolation" cursor cursor;
        cursor
      end else if starts source cursor "//" then begin
        let finish = line_end source (cursor + 2) in
        add_comment accumulator source language options Line cursor finish;
        loop finish braces
      end else if starts source cursor "/*" then begin
        let finish, closed = block_end source cursor false in
        let kind = c_block_kind source cursor in
        add_comment accumulator source language options kind cursor finish;
        if not closed then add_error accumulator "unterminated-comment"
          "unterminated SCSS block comment" cursor finish;
        loop finish braces
      end else match scss_url_end source options accumulator language cursor with
        | Some finish -> loop finish braces
        | None -> (match Bytes.get source cursor with
          | '"' | '\'' ->
            loop (scan_scss_string source options accumulator language cursor) braces
          | '{' -> loop (cursor + 1) (braces + 1)
          | '}' ->
            if braces = 1 then cursor + 1 else loop (cursor + 1) (braces - 1)
          | _ -> loop (cursor + 1) braces)
    in loop index 1
  end

and scss_url_end source options accumulator language index =
  let length = Bytes.length source in
  let url_start index =
    index + 4 <= length
    && String.lowercase_ascii (Bytes.sub_string source index 3) = "url"
    && Bytes.get source (index + 3) = '(' in
  if not (url_start index) then None
  else if index > 0 && is_css_identifier_part (Bytes.get source (index - 1)) then None
  else begin
    let rec spaces cursor =
      if cursor < length && css_whitespace (Bytes.get source cursor)
      then spaces (cursor + 1) else cursor in
    let cursor = spaces (index + 4) in
    let cursor =
      if cursor < length
         && (Bytes.get source cursor = '"' || Bytes.get source cursor = '\'')
      then scan_scss_string source options accumulator language cursor
      else cursor in
    let cursor = spaces cursor in
    if cursor < length && Bytes.get source cursor = ')' then Some (cursor + 1)
    else begin
      let rec loop cursor =
        if cursor >= length then Some length
        else if Bytes.get source cursor = ')' then Some (cursor + 1)
        else if Bytes.get source cursor = '\\' then loop (min length (cursor + 2))
        else if starts source cursor "#{" then
          loop (scan_scss_interpolation source options accumulator language (cursor + 2) 0)
        else loop (cursor + 1) in
      loop cursor
    end
  end

let sass_indent_width bytes =
  let column = ref 0 in
  Bytes.iter (fun byte ->
    if byte = '\t' then column := !column + (8 - !column mod 8)
    else incr column) bytes;
  !column

let sass_line_start source index =
  let rec loop cursor =
    if cursor = 0 then 0
    else match Bytes.get source (cursor - 1) with
      | '\r' | '\n' -> cursor
      | _ -> loop (cursor - 1) in
  loop (min index (Bytes.length source))

let sass_consume_newline source index =
  let length = Bytes.length source in
  if index < length && Bytes.get source index = '\r'
     && index + 1 < length && Bytes.get source (index + 1) = '\n'
  then index + 2
  else if index < length
          && (Bytes.get source index = '\r' || Bytes.get source index = '\n')
  then index + 1
  else index

let sass_silent_comment_end source start =
  let length = Bytes.length source in
  let line_start = sass_line_start source start in
  let rec prefix_is_blank index =
    index >= start
    || ((Bytes.get source index = ' ' || Bytes.get source index = '\t')
        && prefix_is_blank (index + 1)) in
  if not (prefix_is_blank line_start) then line_end source (start + 2)
  else begin
    let base_indent = sass_indent_width (Bytes.sub source line_start (start - line_start)) in
    let first_finish = line_end source (start + 2) in
    let rec lines included next =
      if next >= length then included else
      let finish = line_end source next in
      let rec content cursor =
        if cursor < finish
           && (Bytes.get source cursor = ' ' || Bytes.get source cursor = '\t')
        then content (cursor + 1) else cursor in
      let content = content next in
      let blank = content = finish in
      let indentation = sass_indent_width (Bytes.sub source next (content - next)) in
      if not blank && indentation <= base_indent then included
      else if finish >= length then finish
      else lines finish (sass_consume_newline source finish) in
    if first_finish >= length then first_finish
    else lines first_finish (sass_consume_newline source first_finish)
  end

let scan_sass source language options accumulator =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then ()
    else if starts source index "//" then begin
      let finish = sass_silent_comment_end source index in
      let kind = c_line_kind source index in
      add_comment accumulator source language options kind index finish;
      loop finish
    end else if starts source index "/*" then begin
      let finish, closed = block_end source index false in
      let kind = c_block_kind source index in
      add_comment accumulator source language options kind index finish;
      if not closed then add_error accumulator "unterminated-comment"
        "unterminated Sass block comment" index finish;
      loop finish
    end else if starts source index "#{" then
      loop (scan_scss_interpolation source options accumulator language (index + 2) 0)
    else match scss_url_end source options accumulator language index with
      | Some finish -> loop finish
      | None -> (match Bytes.get source index with
        | '"' | '\'' -> loop (scan_scss_string source options accumulator language index)
        | _ -> loop (index + 1)) in
  loop 0

let scan_slash_unmapped source language options accumulator =
  let nested = language = Rust || language = Kotlin in
  let line_comments = language <> Css || options.dialect = Scss in
  let rec loop index =
    if index >= Bytes.length source then ()
    else if line_comments && starts source index "//" then begin
      let finish = line_end source (index + 2) in
      let kind = c_line_kind source index in
      add_comment accumulator source language options kind index finish; loop finish
    end else if starts source index "/*" then begin
      let finish, closed = block_end source index nested in
      let kind = c_block_kind source index in
      add_comment accumulator source language options kind index finish;
      if not closed then add_error accumulator "unterminated-comment" "unterminated block comment" index finish;
      loop finish
    end else
      let character = Bytes.get source index in
      match language with
      | Rust when character = '"' ->
        (match rust_raw_start_at_quote source index with
        | Some (raw_start, hashes) ->
          let ending = "\"" ^ String.make hashes '#' in
          (match find_from source (index + 1) ending with
          | Some close -> loop (close + String.length ending)
          | None ->
            add_error accumulator "unterminated-string" "unterminated Rust raw string"
              raw_start (Bytes.length source))
        | None -> loop (quoted_or_error source accumulator index true "string"))
      | Rust when character = '\'' && rust_char_start source index ->
        loop (quoted_or_error source accumulator index false "character literal")
      | Rust when character = '\'' -> loop (index + 1)
      | C | Cpp ->
        let raw =
          if language = Cpp && character = '"' then
            Option.bind (cpp_raw_start_at_quote source index) (fun start ->
              Option.map (fun (finish, closed) -> (start, finish, closed))
                (cpp_raw_end source start))
          else None in
        (match raw with
        | Some (start, finish, closed) ->
          if not closed then add_error accumulator "unterminated-string"
            "unterminated C++ raw string" start finish;
          loop finish
        | None -> (match c_quote_start source index with
          | Some quote ->
            loop (quoted_or_error source accumulator quote false "string or character literal")
          | None -> loop (index + 1)))
      | Kotlin when starts source index "\"\"\"" ->
        loop (scan_kotlin_string source options accumulator index true 0)
      | Kotlin when character = '"' ->
        loop (scan_kotlin_string source options accumulator index false 0)
      | Kotlin when character = '\'' ->
        loop (quoted_or_error source accumulator index false "Kotlin character literal")
      | Jsonc when character = '"' || character = '\'' ->
        loop (quoted_or_error source accumulator index false "JSON string")
      | Css when options.dialect = Scss && starts source index "#{" ->
        loop (scan_scss_interpolation source options accumulator language (index + 2) 0)
      | Css when options.dialect = Scss ->
        (match scss_url_end source options accumulator language index with
         | Some finish -> loop finish
         | None -> if character = '"' || character = '\'' then
             loop (scan_scss_string source options accumulator language index)
           else loop (index + 1))
      | Css when character = '"' || character = '\'' ->
        loop (quoted_or_error source accumulator index true "CSS string")
      | _ -> loop (index + 1)
  in loop 0

let scan_go source options accumulator =
  let size = Bytes.length source in
  let emit doc (start, finish, block) =
    let kind = match doc, block with
      | `Cgo, _ -> LoadBearing
      | `Ordinary, false -> Line | `Ordinary, true -> Block
      | (`Doc | `Function), false -> DocLine
      | (`Doc | `Function), true -> DocBlock in
    add_comment accumulator source Go options kind start finish in
  let export_marker start finish =
    let prefix = "//export " in
    let rec matches pos index =
      index = String.length prefix ||
      (pos < finish && match Bytes.get source pos with
        | '\r' -> matches (pos + 1) index
        | c -> c = prefix.[index] && matches (pos + 1) (index + 1)) in
    matches start 0 in
  let flush doc pending =
    let rec write doc = function
      | [] -> ()
      | ((start, finish, _) as span) :: rest ->
        let doc = if doc = `Function && export_marker start finish then `Cgo else doc in
        emit doc span;
        write doc rest in
    write doc (List.rev pending) in
  let letter = function
    | 'a'..'z' | 'A'..'Z' | '_' | '\128'..'\255' -> true
    | _ -> false in
  let rec word_end pos =
    if pos < size && (match Bytes.get source pos with '0'..'9' -> true | c -> letter c)
    then word_end (pos + 1) else pos in
  let rec trivia pos line attached =
    if pos >= size then pos, false else
    match Bytes.get source pos with
    | ' ' | '\t' | '\r' -> trivia (pos + 1) line attached
    | '\n' -> trivia (pos + 1) `Blank (line = `Leading)
    | '/' when starts source pos "//" || starts source pos "/*" ->
      let after = if Bytes.get source (pos + 1) = '/'
        then Lexeme.lf_line_end source (pos + 2) else fst (block_end source pos false) in
      trivia after (if line = `Code then `Code else `Leading) false
    | _ -> pos, attached in
  let skip pos = fst (trivia pos `Code false) in
  let cgo_header pos =
    let path = skip pos in
    if starts source path "\"C\"" then true
    else if not (starts source path "(") then false
    else
      let member, attached = trivia (path + 1) `Code false in
      if attached || not (starts source member "\"C\"") then false else
      let last = skip (member + 3) in
      let close = if starts source last ";" then skip (last + 1) else last in
      starts source close ")" in
  let rec read scope depth boundary line pending i =
    if i >= size then flush `Ordinary pending else
    match Bytes.get source i with
    | ' ' | '\t' | '\r' -> read scope depth boundary line pending (i + 1)
    | '\n' ->
      let pending = if line = `Empty then (flush `Ordinary pending; []) else pending in
      read scope depth boundary `Empty pending (i + 1)
    | '/' when starts source i "//" || starts source i "/*" ->
      let block = Bytes.get source (i + 1) = '*' in
      let finish, closed = if block then block_end source i false
        else (Lexeme.lf_line_end source (i + 2), true) in
      if not closed then add_error accumulator "unterminated-comment"
        "unterminated block comment" i finish;
      let span = (i, finish, block) in
      if boundary && depth = (if scope = `Group || scope = `Imports then 1 else 0) &&
         (line = `Empty || line = `Comment)
      then read scope depth boundary `Comment (span :: pending) finish
      else (
        emit `Ordinary span;
        let rec crosses_line j =
          j < finish && (Bytes.get source j = '\n' || crosses_line (j + 1)) in
        let line = if line = `Value && block && crosses_line i then `Comment else line in
        read scope depth boundary line [] finish)
    | ch ->
      let limit = word_end i in
      let limit = match ch with
        | '0'..'9' when limit < size && Bytes.get source limit = '.' -> limit + 1
        | _ -> limit in
      let token s = limit - i = String.length s && starts source i s in
      let spec = token "var" || token "const" || token "type" in
      let attached = if scope = `Group then letter ch
        else spec || token "func" || token "package" in
      let attachment =
        if line <> `Empty then `Ordinary
        else if scope = `Imports && starts source i "\"C\"" then `Cgo
        else if token "import" && depth = 0 && cgo_header limit
        then `Cgo
        else if token "func" && depth = 0 then `Function
        else if attached then `Doc else `Ordinary in
      flush attachment pending;
      let next = match ch with
        | '"' | '\'' -> quoted_or_error ~lf_only:true source accumulator i false "string or rune literal"
        | '`' ->
          (match find_from source (i + 1) "`" with
           | Some last -> last + 1
           | None ->
             add_error accumulator "unterminated-string" "unterminated raw string" i size;
             size)
        | _ -> max (i + 1) limit in
      let scope = if depth > 0 then scope else if spec then `Keyword
        else if token "import" then `Import
        else if scope = `Import && ch = '(' then `Imports
        else if scope = `Keyword && ch = '(' then `Group else `File in
      let boundary = match ch with
        | '(' when (scope = `Group || scope = `Imports) && depth = 0 -> true
        | ';' | '}' | ']' | ')' | '"' | '\'' | '`' -> true
        | _ -> limit > i && not spec && not (List.exists token
          ["func"; "import"; "package"; "map"; "chan"; "struct"; "interface"]) in
      let depth = match ch with
        | '(' | '[' | '{' -> depth + 1
        | ')' | ']' | '}' -> max 0 (depth - 1)
        | _ -> depth in
      let scope = if depth = 0 && (scope = `Group || scope = `Imports) then `File else scope in
      let line = if boundary && ch <> ';' && ch <> '(' then `Value else `Code in
      read scope depth boundary line [] next
  in read `File 0 true `Empty [] (byte_order_mark_width source)

let scan_slash source language options accumulator =
  if language = Go then scan_go source options accumulator else
  if (language = C || language = Cpp) &&
    (find_from source 0 "\\\n" <> None || find_from source 0 "\\\r\n" <> None)
  then begin
    let mapping = without_c_line_splices source in
    let child = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
    scan_slash_unmapped mapping.mapped language options child;
    let comments = List.rev child.comments_rev and diagnostics = List.rev child.diagnostics_rev in
    merge_mapped accumulator
      { language; comments; runs = [];  diagnostics;
        valid = not (List.exists (fun diagnostic -> diagnostic.severity = Error) diagnostics) }
      mapping
  end else scan_slash_unmapped source language options accumulator

let java_text_block_end source start =
  let length = Bytes.length source in
  let rec preceding_backslashes cursor count =
    if cursor > start + 3 && Bytes.get source (cursor - 1) = '\\'
    then preceding_backslashes (cursor - 1) (count + 1)
    else count in
  let rec loop index =
    if index + 2 >= length then (length, false)
    else if starts source index "\"\"\"" &&
      preceding_backslashes index 0 mod 2 = 0
    then (index + 3, true)
    else loop (index + 1) in
  loop (start + 3)

let scan_java source language options accumulator =
  let mapping, invalid_unicode = java_unicode source in
  List.iter (fun span -> add_error accumulator "invalid-unicode-escape"
    "invalid Java Unicode escape" span.start span.finish) invalid_unicode;
  let mapped = mapping.mapped and child = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
  let rec loop index =
    if index >= Bytes.length mapped then ()
    else if starts mapped index "//" then begin
      let finish = line_end mapped (index + 2) in
      add_comment child mapped language options
        (if starts mapped index "///" then DocLine else Line) index finish;
      loop finish
    end else if starts mapped index "/*" then begin
      let finish, closed = block_end mapped index false in
      add_comment child mapped language options
        (if starts mapped index "/**" then DocBlock else Block) index finish;
      if not closed then add_error child "unterminated-comment" "unterminated block comment" index finish;
      loop finish
    end else if starts mapped index "\"\"\"" then begin
      let finish, closed = java_text_block_end mapped index in
      if closed then loop finish
      else add_error child "unterminated-string" "unterminated Java text block" index finish
    end else if Bytes.get mapped index = '"' || Bytes.get mapped index = '\'' then begin
      let finish, closed = quoted_end mapped index false in
      if not closed then add_error child "unterminated-string" "unterminated Java literal" index finish;
      loop finish
    end else loop (index + 1)
  in
  loop 0;
  let comments = List.rev child.comments_rev and diagnostics = List.rev child.diagnostics_rev in
  merge_mapped accumulator
    { language; comments; runs = [];  diagnostics;
      valid = not (List.exists (fun diagnostic -> diagnostic.severity = Error) diagnostics) }
    mapping

let unicode_line_terminator_width source index =
  if starts source index "\r\n" then Some 2
  else if index < Bytes.length source &&
    (Bytes.get source index = '\r' || Bytes.get source index = '\n')
  then Some 1
  else if starts source index "\226\128\168" || starts source index "\226\128\169"
  then Some 3
  else None

let js_line_end source index =
  let rec loop cursor =
    if cursor >= Bytes.length source || unicode_line_terminator_width source cursor <> None
    then cursor else loop (cursor + 1) in
  loop index

let js_quoted_end source start =
  let quote = Bytes.get source start in
  let rec loop index =
    if index >= Bytes.length source then (index, false)
    else if Bytes.get source index = '\\' then
      let escaped = index + 1 in
      (match unicode_line_terminator_width source escaped with
      | Some width -> loop (escaped + width)
      | None -> loop (min (Bytes.length source) (index + 2)))
    else if Bytes.get source index = quote then (index + 1, true)
    else if unicode_line_terminator_width source index <> None then (index, false)
    else loop (index + 1)
  in loop (start + 1)

let js_html_close_comment source index =
  starts source index "-->" &&
  let rec line_start cursor =
    if cursor = 0 then 0 else
    match Bytes.get source (cursor - 1) with
    | '\r' | '\n' -> cursor
    | _ -> line_start (cursor - 1) in
  let rec whitespace cursor =
    cursor >= index ||
    (if starts source cursor "\xef\xbb\xbf" then whitespace (cursor + 3)
     else js_is_space (Bytes.get source cursor) && whitespace (cursor + 1)) in
  whitespace (line_start index)

let js_regex_end source start =
  let rec loop index in_class =
    if index >= Bytes.length source ||
      unicode_line_terminator_width source index <> None
    then None else
    match Bytes.get source index with
    | '\\' ->
      if unicode_line_terminator_width source (index + 1) <> None then None
      else loop (min (Bytes.length source) (index + 2)) in_class
    | '[' -> loop (index + 1) true
    | ']' -> loop (index + 1) false
    | '/' when not in_class ->
      let rec flags cursor =
        if cursor < Bytes.length source then
          let character = Bytes.get source cursor in
          if (character >= 'a' && character <= 'z') ||
            (character >= 'A' && character <= 'Z') || character = '_'
          then flags (cursor + 1) else cursor
        else cursor
      in Some (flags (index + 1))
    | _ -> loop (index + 1) in_class
  in loop (start + 1) false

let jsx_open source index =
  index + 1 < Bytes.length source && Bytes.get source index = '<' &&
  let next = Bytes.get source (index + 1) in
  (next >= 'a' && next <= 'z') || (next >= 'A' && next <= 'Z') ||
  next = '>' || next = '_'

type type_head_token =
  | HeadIdentifier | HeadConst | HeadExtends | HeadComma | HeadEquals
  | HeadCloseAngle | HeadSlash | HeadOther

let js_space_width source index =
  if index >= Bytes.length source then None
  else if js_is_space (Bytes.get source index) then Some 1
  else
    let tail = Bytes.sub_string source index (min 4 (Bytes.length source - index)) in
    let scalar, width = utf8_decode tail 0 in
    if scalar = 0xfeff || (scalar <> 0x85 && unicode_whitespace scalar)
    then Some width else None

let tsx_unicode_escape source start =
  if not (starts source start "\\u") then None
  else
    let length = Bytes.length source in
    let braced = start + 2 < length && Bytes.get source (start + 2) = '{' in
    let first = start + (if braced then 3 else 2) in
    let limit = if braced then length - first else 4 in
    let digit = function
      | '0' .. '9' as byte -> Some (Char.code byte - Char.code '0')
      | 'a' .. 'f' as byte -> Some (Char.code byte - Char.code 'a' + 10)
      | 'A' .. 'F' as byte -> Some (Char.code byte - Char.code 'A' + 10)
      | _ -> None in
    let rec digits index count value =
      if count = limit || index >= length || value > 0x10ffff then (index, count, value)
      else match digit (Bytes.get source index) with
        | None -> (index, count, value)
        | Some next -> digits (index + 1) (count + 1) (value * 16 + next) in
    let finish, count, scalar = digits first 0 0 in
    let valid = if braced then count > 0 && finish < length && Bytes.get source finish = '}'
      else count = 4 in
    if not valid || scalar > 0x10ffff || (scalar >= 0xd800 && scalar <= 0xdfff)
    then None
    else Some (finish + (if braced then 1 else 0), scalar)

let rec js_skip_trivia source index =
  match js_space_width source index with
  | Some width -> js_skip_trivia source (index + width)
  | None ->
    if starts source index "//" then js_skip_trivia source (js_line_end source (index + 2))
    else if starts source index "/*" then
      let finish, _ = block_end source index false in
      js_skip_trivia source finish
    else index

let tsx_head_token source start =
  let length = Bytes.length source in
  let index = js_skip_trivia source start in
  if index >= length then (HeadOther, index)
  else if js_identifier_start (Bytes.get source index) then
    let rec identifier finish =
      if finish < length && js_identifier_continue (Bytes.get source finish)
        && js_space_width source finish = None
      then identifier (finish + 1)
      else match tsx_unicode_escape source finish with
        | Some (next, scalar) when
            (scalar < 128 && js_identifier_continue (Char.chr scalar)) ||
            (scalar >= 128 && scalar <> 0xfeff &&
              (scalar = 0x85 || not (unicode_whitespace scalar))) -> identifier next
        | None | Some _ -> finish in
    let finish = identifier (index + 1) in
    let word_is word = String.length word = finish - index && starts source index word in
    let kind = if word_is "const" then HeadConst
      else if word_is "extends" then HeadExtends
      else if List.exists word_is
        ["break"; "case"; "catch"; "class"; "continue"; "debugger"; "default";
         "delete"; "do"; "else"; "enum"; "export"; "false"; "finally"; "for";
         "function"; "if"; "import"; "in"; "instanceof"; "new"; "null";
         "return"; "super"; "switch"; "this"; "throw"; "true"; "try";
         "typeof"; "var"; "void"; "while"; "with"]
      then HeadOther else HeadIdentifier in
    (kind, finish)
  else
    let kind = match Bytes.get source index with
      | ',' -> HeadComma | '=' -> HeadEquals | '>' -> HeadCloseAngle
      | '/' -> HeadSlash | _ -> HeadOther in
    (kind, index + 1)

let tsx_type_parameter_start source index =
  let first, after_first = tsx_head_token source (index + 1) in
  let name, after_name = if first = HeadConst then tsx_head_token source after_first
    else (first, after_first) in
  if name <> HeadIdentifier then false
  else let following, after_following = tsx_head_token source after_name in
    match following with
    | HeadComma | HeadEquals -> true
    | HeadExtends ->
      (match fst (tsx_head_token source after_following) with
       | HeadEquals | HeadCloseAngle | HeadSlash -> false
       | HeadIdentifier | HeadConst | HeadExtends | HeadComma | HeadOther -> true)
    | HeadIdentifier | HeadConst | HeadCloseAngle | HeadSlash | HeadOther -> false

let rec scan_js_code ?(expression = false) source language options accumulator index stop_brace depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit" "JavaScript lexical nesting limit exceeded" index index;
    Bytes.length source
  end else
  let rec loop index brace_depth regex_allowed control_parentheses pending_control
      brace_blocks statement_start pending_block =
    if index >= Bytes.length source then begin
      (match stop_brace with Some _ -> add_error accumulator
        "unterminated-template-expression" "unterminated JavaScript template expression"
        index index | None -> ());
      index
    end else if starts source index "//" then begin
      let finish = js_line_end source (index + 2) in
      add_comment accumulator source language options
        (c_line_kind source index)
        index finish;
      loop finish brace_depth regex_allowed control_parentheses pending_control
        brace_blocks statement_start pending_block
    end else if starts source index "/*" then begin
      let finish, closed = block_end source index false in
      add_comment accumulator source language options
        (c_block_kind source index)
        index finish;
      if not closed then add_error accumulator "unterminated-comment"
        "unterminated JavaScript block comment" index finish;
      loop finish brace_depth regex_allowed control_parentheses pending_control
        brace_blocks statement_start pending_block
    end else if starts source index "<!--" || js_html_close_comment source index then begin
      let finish = js_line_end source (index + 3) in
      add_comment accumulator source language options Line index finish;
      loop finish brace_depth regex_allowed control_parentheses pending_control
        brace_blocks statement_start pending_block
    end else if (options.dialect = Jsx || options.dialect = Tsx) && regex_allowed &&
      jsx_open source index &&
      not (language = TypeScript && options.dialect = Tsx && tsx_type_parameter_start source index)
    then loop (scan_jsx_element source language options accumulator index (depth + 1))
      brace_depth false control_parentheses false brace_blocks false false
    else match Bytes.get source index with
    | '\'' | '"' ->
      let finish, closed = js_quoted_end source index in
      if not closed then add_error accumulator "unterminated-string"
        "unterminated JavaScript string" index finish;
      loop finish brace_depth false control_parentheses false brace_blocks false false
    | '`' -> loop (scan_js_template source language options accumulator index (depth + 1))
        brace_depth false control_parentheses false brace_blocks false false
    | '/' when regex_allowed -> (match js_regex_end source index with
      | Some finish ->
        loop finish brace_depth false control_parentheses false brace_blocks false false
      | None ->
        loop (index + 1) brace_depth true control_parentheses false
          brace_blocks false false)
    | '{' ->
      let is_block = pending_block || not regex_allowed || statement_start in
      let new_depth = if stop_brace <> None then brace_depth + 1 else brace_depth in
      loop (index + 1) new_depth true control_parentheses false
        (is_block :: brace_blocks) is_block false
    | '}' ->
      let new_depth = if stop_brace <> None then max 0 (brace_depth - 1)
        else brace_depth in
      if stop_brace <> None && new_depth = 0 then index + 1
      else let is_block, tail = match brace_blocks with
        | value :: rest -> value, rest | [] -> true, [] in
        loop (index + 1) new_depth is_block control_parentheses false
          tail is_block false
    | character when js_identifier_start character ||
        (character >= '0' && character <= '9') ->
      let rec identifier_end cursor =
        if cursor < Bytes.length source && js_identifier_continue (Bytes.get source cursor)
        then identifier_end (cursor + 1) else cursor in
      let finish = identifier_end (index + 1) in
      let token = Bytes.sub_string source index (finish - index) in
      let control = List.mem token ["if"; "while"; "for"; "with"; "switch"; "catch"] in
      let allows = control || List.mem token
        ["return"; "throw"; "case"; "delete"; "void"; "typeof"; "yield";
         "await"; "new"; "in"; "of"; "else"; "do"] in
      let block = List.mem token ["else"; "do"; "try"; "finally"] in
      loop finish brace_depth allows control_parentheses control
        brace_blocks false block
    | '(' -> loop (index + 1) brace_depth true
        (pending_control :: control_parentheses) false brace_blocks false false
    | ')' -> let control, tail = match control_parentheses with
        | value :: rest -> value, rest | [] -> false, [] in
      loop (index + 1) brace_depth control tail false brace_blocks control control
    | ']' ->
      loop (index + 1) brace_depth false control_parentheses false
        brace_blocks false false
    | ('+' | '-' as character) when index + 1 < Bytes.length source &&
        Bytes.get source (index + 1) = character ->
      loop (index + 2) brace_depth false control_parentheses false
        brace_blocks false false
    | character when js_is_space character ->
      loop (index + 1) brace_depth regex_allowed control_parentheses pending_control
        brace_blocks statement_start pending_block
    | '=' when index + 1 < Bytes.length source && Bytes.get source (index + 1) = '>' ->
      loop (index + 2) brace_depth true control_parentheses false
        brace_blocks true true
    | ';' ->
      loop (index + 1) brace_depth true control_parentheses false
        brace_blocks true false
    | ':' ->
      let statement = match brace_blocks with value :: _ -> value | [] -> true in
      loop (index + 1) brace_depth true control_parentheses false
        brace_blocks statement false
    | _ -> loop (index + 1) brace_depth true control_parentheses false
        brace_blocks false false
  in loop index (match stop_brace with Some value -> value | None -> 0)
    true [] false [] (not expression && stop_brace = None) false

and scan_js_template source language options accumulator start depth =
  let rec loop index =
    if index >= Bytes.length source then begin
      add_error accumulator "unterminated-string" "unterminated JavaScript template literal"
        start index;
      index
    end else match Bytes.get source index with
    | '\\' -> loop (min (Bytes.length source) (index + 2))
    | '`' -> index + 1
    | '$' when index + 1 < Bytes.length source && Bytes.get source (index + 1) = '{' ->
      loop (scan_js_code source language options accumulator (index + 2) (Some 1) depth)
    | _ -> loop (index + 1)
  in loop (start + 1)

and scan_jsx_element source language options accumulator start depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit" "JSX lexical nesting limit exceeded" start start;
    Bytes.length source
  end else
  let rec loop index element_depth =
    if index >= Bytes.length source then begin
      add_error accumulator "unterminated-jsx-element" "unterminated JSX element"
        start (Bytes.length source);
      Bytes.length source
    end else if Bytes.get source index = '{' then
      loop (scan_js_code source language options accumulator (index + 1) (Some 1) (depth + 1))
        element_depth
    else if Bytes.get source index <> '<' then loop (index + 1) element_depth
    else
      let closing = index + 1 < Bytes.length source && Bytes.get source (index + 1) = '/' in
      if not closing && not (jsx_open source index) then loop (index + 1) element_depth
      else
        let rec tag cursor quote =
          if cursor >= Bytes.length source then None else match quote with
          | Some active ->
            if Bytes.get source cursor = '\\' then tag (min (Bytes.length source) (cursor + 2)) quote
            else if Bytes.get source cursor = active then tag (cursor + 1) None
            else tag (cursor + 1) quote
          | None -> (match Bytes.get source cursor with
            | '\'' | '"' as character -> tag (cursor + 1) (Some character)
            | '{' when not closing ->
              tag (scan_js_code source language options accumulator (cursor + 1)
                (Some 1) (depth + 1)) None
            | '>' ->
              let rec previous value =
                if value > index && js_is_space (Bytes.get source (value - 1))
                then previous (value - 1) else value in
              let before = previous cursor in
              Some (cursor + 1, before > index && Bytes.get source (before - 1) = '/')
            | _ -> tag (cursor + 1) None)
        in
        match tag (index + if closing then 2 else 1) None with
        | None ->
          add_error accumulator "unterminated-jsx-tag" "unterminated JSX tag"
            index (Bytes.length source);
          Bytes.length source
        | Some (finish, self_closing) ->
          if closing then let new_depth = max 0 (element_depth - 1) in
            if new_depth = 0 then finish else loop finish new_depth
          else if not self_closing then loop finish (element_depth + 1)
          else if element_depth = 0 then finish else loop finish element_depth
  in loop start 0

let scan_javascript ?(offset = 0) source language options accumulator =
  let start =
    if offset = 0 && starts source 0 "#!" then begin
      let finish = js_line_end source 2 in
      add_comment accumulator source language options Line 0 finish;
      finish
    end else 0 in
  ignore (scan_js_code source language options accumulator start None 0)

let ocaml_quoted_end source index =
  if Bytes.get source index <> '{' then None else
  match find_from source (index + 1) "|" with
  | Some pipe when
      let valid = ref true in
      for cursor = index + 1 to pipe - 1 do
        let character = Bytes.get source cursor in
        if not ((character >= 'a' && character <= 'z') || character = '_') then valid := false
      done;
      !valid ->
    let identifier = Bytes.sub_string source (index + 1) (pipe - index - 1) in
    let ending = "|" ^ identifier ^ "}" in
    (match find_from source (pipe + 1) ending with
    | Some finish -> Some (finish + String.length ending, true)
    | None -> Some (Bytes.length source, false))
  | _ -> None

let ocaml_char_start source index =
  let length = Bytes.length source in
  index + 1 < length &&
  let next = Bytes.get source (index + 1) in
  (not (is_line_terminator next)) &&
  ((index + 2 < length && Bytes.get source (index + 2) = '\'') ||
   (next = '\\' &&
     let rec has_quote cursor remaining =
       remaining > 0 && cursor < length
       && (not (is_line_terminator (Bytes.get source cursor)))
       && (Bytes.get source cursor = '\'' || has_quote (cursor + 1) (remaining - 1)) in
     has_quote (index + 2) 6))

let scan_ocaml source language options accumulator =
  let rec comment_end index depth =
    if index >= Bytes.length source then (index, false)
    else if starts source index "(*" then comment_end (index + 2) (depth + 1)
    else if starts source index "*)" then if depth = 1 then (index + 2, true) else comment_end (index + 2) (depth - 1)
    else if Bytes.get source index = '"' then
      let finish, _ = quoted_end source index true in comment_end finish depth
    else if Bytes.get source index = '{' then
      (match ocaml_quoted_end source index with
      | Some (finish, _) -> comment_end finish depth
      | None -> comment_end (index + 1) depth)
    else if Bytes.get source index = '\'' && ocaml_char_start source index then
      let finish, _ = quoted_end source index false in comment_end finish depth
    else comment_end (index + 1) depth in
  let rec loop index =
    if index >= Bytes.length source then ()
    else if starts source index "(*" then begin
      let finish, closed = comment_end (index + 2) 1 in
      add_comment accumulator source language options (if starts source index "(**" then DocBlock else Block) index finish;
      if not closed then add_error accumulator "unterminated-comment" "unterminated OCaml comment" index finish;
      loop finish
    end else if Bytes.get source index = '"' then begin
      let finish, closed = quoted_end source index true in
      if not closed then add_error accumulator "unterminated-string"
        "unterminated OCaml string" index finish;
      loop finish
    end
    else if Bytes.get source index = '\'' && ocaml_char_start source index then begin
      let finish, closed = quoted_end source index false in
      if not closed then add_error accumulator "unterminated-string"
        "unterminated OCaml character literal" index finish;
      loop finish
    end
    else if Bytes.get source index = '{' then
      (match ocaml_quoted_end source index with
      | Some (finish, closed) ->
        if not closed then add_error accumulator "unterminated-string"
          "unterminated OCaml quoted string" index finish;
        loop finish
      | None -> loop (index + 1))
    else loop (index + 1)
  in loop 0

let python_string_start source index =
  let length = Bytes.length source in
  let quote cursor = cursor < length && (Bytes.get source cursor = '\'' || Bytes.get source cursor = '"') in
  if quote index then
    let character = Bytes.get source index in
    Some (index, starts source index (String.make 3 character), false, false)
  else if index < length && String.contains "rRuUbBfFtT" (Bytes.get source index) &&
    (index = 0 || let previous = Bytes.get source (index - 1) in
      not (((previous >= 'a' && previous <= 'z') || (previous >= 'A' && previous <= 'Z')) ||
        (previous >= '0' && previous <= '9') || previous = '_'))
  then
    let cursor = ref index in
    while !cursor < length && !cursor - index < 3 && String.contains "rRuUbBfFtT" (Bytes.get source !cursor) do incr cursor done;
    if quote !cursor then
      let prefix = lowercase (Bytes.sub_string source index (!cursor - index)) in
      Some (!cursor, starts source !cursor (String.make 3 (Bytes.get source !cursor)),
        String.contains prefix 'f' || String.contains prefix 't', String.contains prefix 'r')
    else None else None

let rec scan_python_delimited source accumulator token_start quote_start triple =
  let delimiter_length = if triple then 3 else 1 in
  let delimiter = Bytes.sub_string source quote_start delimiter_length in
  let rec loop index =
    if index >= Bytes.length source then begin
      add_error accumulator "unterminated-string"
        (if triple then "unterminated Python triple-quoted string" else "unterminated Python string")
        token_start index;
      index
    end else if starts source index delimiter then index + delimiter_length
    else if Bytes.get source index = '\\' then loop (min (Bytes.length source) (index + 2))
    else if not triple && (Bytes.get source index = '\r' || Bytes.get source index = '\n') then begin
      add_error accumulator "unterminated-string" "unterminated Python string" token_start index;
      index
    end else loop (index + 1)
  in loop (quote_start + delimiter_length)

and scan_python_fstring source language options accumulator token_start quote_start triple _raw depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit" "Python f-string nesting limit exceeded"
      token_start token_start;
    Bytes.length source
  end else
  let delimiter_length = if triple then 3 else 1 in
  let delimiter = Bytes.sub_string source quote_start delimiter_length in
  let rec loop index =
    if index >= Bytes.length source then begin
      add_error accumulator "unterminated-string" "unterminated Python f-string"
        token_start index;
      index
    end else if starts source index delimiter then index + delimiter_length
    else if Bytes.get source index = '\\' then loop (min (Bytes.length source) (index + 2))
    else if starts source index "{{" || starts source index "}}" then loop (index + 2)
    else if Bytes.get source index = '{' then
      loop (scan_python_expression source language options accumulator (index + 1) (depth + 1))
    else if not triple && (Bytes.get source index = '\r' || Bytes.get source index = '\n') then begin
      add_error accumulator "unterminated-string" "unterminated Python f-string"
        token_start index;
      index
    end else loop (index + 1)
  in loop (quote_start + delimiter_length)

and scan_python_expression source language options accumulator index depth =
  let rec loop index braces =
    if index >= Bytes.length source then begin
      add_error accumulator "unterminated-fstring-expression"
        "unterminated Python f-string expression" index index;
      index
    end else if Bytes.get source index = '#' then begin
      let finish = line_end source (index + 1) in
      add_comment accumulator source language options Line index finish;
      loop finish braces
    end else match python_string_start source index with
    | Some (quote_start, triple, formatted, raw) ->
      let finish = if formatted then
        scan_python_fstring source language options accumulator index quote_start triple raw (depth + 1)
      else scan_python_delimited source accumulator index quote_start triple in
      loop finish braces
    | None -> (match Bytes.get source index with
      | '{' -> loop (index + 1) (braces + 1)
      | '}' -> let remaining = braces - 1 in
        if remaining = 0 then index + 1 else loop (index + 1) remaining
      | _ -> loop (index + 1) braces)
  in loop index 1

let scan_python source language options accumulator =
  let rec loop index =
    if index >= Bytes.length source then ()
    else if Bytes.get source index = '#' then let finish = line_end source (index + 1) in
      add_comment accumulator source language options Line index finish; loop finish
    else match python_string_start source index with
      | Some (quote_start, triple, formatted, raw) ->
        let finish = if formatted then
          scan_python_fstring source language options accumulator index quote_start triple raw 0
        else scan_python_delimited source accumulator index quote_start triple in
        loop finish
      | None -> loop (index + 1)
  in loop 0

let toml_quote_run source start quote =
  let rec loop index =
    if index < Bytes.length source && Bytes.get source index = quote then loop (index + 1)
    else index - start
  in loop start

let scan_toml_string source accumulator start =
  let quote = Bytes.get source start in
  let multiline = starts source start (String.make 3 quote) in
  let escapes = quote = '"' in
  let rec loop index =
    if index >= Bytes.length source then begin
      add_error accumulator "unterminated-string"
        (if multiline then "unterminated TOML multi-line string"
          else "unterminated TOML string") start index;
      index
    end else if escapes && Bytes.get source index = '\\' then
      loop (min (Bytes.length source) (index + 2))
    else if Bytes.get source index <> quote then begin
      if (not multiline) && (Bytes.get source index = '\r' || Bytes.get source index = '\n')
      then begin
        add_error accumulator "unterminated-string" "unterminated TOML string" start index;
        index
      end else loop (index + 1)
    end else if not multiline then index + 1
    else
      let run = toml_quote_run source index quote in
      if run >= 3 then index + min run 5 else loop (index + run)
  in loop (start + if multiline then 3 else 1)

let scan_toml source language options accumulator =
  let rec loop index =
    if index >= Bytes.length source then ()
    else match Bytes.get source index with
      | '#' -> let finish = line_end source (index + 1) in
        add_comment accumulator source language options Line index finish; loop finish
      | '"' | '\'' -> loop (scan_toml_string source accumulator index)
      | _ -> loop (index + 1)
  in loop 0

let long_bracket_level source index =
  let length = Bytes.length source in
  if index >= length || Bytes.get source index <> '[' then None
  else
    let rec loop cursor =
      if cursor < length && Bytes.get source cursor = '=' then loop (cursor + 1)
      else if cursor < length && Bytes.get source cursor = '[' then Some (cursor - index - 1)
      else None
    in loop (index + 1)

let long_bracket_end source content level =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then (length, false)
    else if Bytes.get source index = ']' then
      let rec equals cursor =
        if cursor < length && Bytes.get source cursor = '=' then equals (cursor + 1) else cursor in
      let cursor = equals (index + 1) in
      if cursor - index - 1 = level && cursor < length && Bytes.get source cursor = ']'
      then (cursor + 1, true) else loop (index + 1)
    else loop (index + 1)
  in loop (min content length)

let lua_is_space = function
  | ' ' | '\t' | '\n' | '\011' | '\012' | '\r' -> true
  | _ -> false

let lua_newline_width source index =
  let length = Bytes.length source in
  if index >= length then None
  else match Bytes.get source index with
    | '\r' -> Some (if index + 1 < length && Bytes.get source (index + 1) = '\n' then 2 else 1)
    | '\n' -> Some (if index + 1 < length && Bytes.get source (index + 1) = '\r' then 2 else 1)
    | _ -> None

let lua_line_kind source index =
  if starts source index "---" && not (starts source index "----") then DocLine else Line

let scan_lua_short_string source accumulator start =
  let length = Bytes.length source in
  let quote = Bytes.get source start in
  let rec loop index =
    if index >= length then begin
      add_error accumulator "unterminated-string" "unterminated Lua string" start index;
      index
    end else if Bytes.get source index = '\\' then
      let escaped = index + 1 in
      if escaped < length && Bytes.get source escaped = 'z' then
        let rec space cursor =
          if cursor < length && lua_is_space (Bytes.get source cursor) then space (cursor + 1)
          else cursor in
        loop (space (escaped + 1))
      else (match lua_newline_width source escaped with
        | Some width -> loop (escaped + width)
        | None -> loop (min length (escaped + 1)))
    else if Bytes.get source index = quote then index + 1
    else (match lua_newline_width source index with
      | Some _ ->
        add_error accumulator "unterminated-string" "unterminated Lua string" start index;
        index
      | None -> loop (index + 1))
  in loop (start + 1)

let scan_lua_comment source language options accumulator start =
  match long_bracket_level source (start + 2) with
  | Some level ->
    let finish, closed = long_bracket_end source (start + 2 + level + 2) level in
    add_comment accumulator source language options Block start finish;
    if not closed then
      add_error accumulator "unterminated-comment" "unterminated Lua long comment" start finish;
    finish
  | None ->
    let finish = line_end source (start + 2) in
    add_comment accumulator source language options (lua_line_kind source start) start finish;
    finish

let scan_lua_long_string source accumulator start =
  match long_bracket_level source start with
  | None -> start + 1
  | Some level ->
    let finish, closed = long_bracket_end source (start + level + 2) level in
    if not closed then
      add_error accumulator "unterminated-string" "unterminated Lua long string" start finish;
    finish

let scan_lua source language options accumulator =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then ()
    else if starts source index "--" then
      loop (scan_lua_comment source language options accumulator index)
    else match Bytes.get source index with
      | '"' | '\'' -> loop (scan_lua_short_string source accumulator index)
      | '[' -> loop (scan_lua_long_string source accumulator index)
      | _ -> loop (index + 1)
  in
  let preamble = byte_order_mark_width source in
  if length > preamble && Bytes.get source preamble = '#' then begin
    let finish = line_end source (preamble + 1) in
    add_comment accumulator source language options Line preamble finish;
    loop finish
  end else loop 0

let zig_line_kind source index =
  if starts source index "////" then Line
  else if starts source index "///" || starts source index "//!" then DocLine
  else Line

let scan_zig_quoted source accumulator start =
  let length = Bytes.length source in
  let quote = Bytes.get source start in
  let message =
    if quote = '"' then "unterminated Zig string"
    else "unterminated Zig character literal" in
  let carries index =
    Bytes.get source index = '\\' && index + 1 < length &&
    Bytes.get source (index + 1) <> '\r' && Bytes.get source (index + 1) <> '\n' in
  let rec loop index =
    if index >= length then begin
      add_error accumulator "unterminated-string" message start index;
      index
    end else if carries index then loop (index + 2)
    else if Bytes.get source index = quote then index + 1
    else if Bytes.get source index = '\r' || Bytes.get source index = '\n' then begin
      add_error accumulator "unterminated-string" message start index;
      index
    end else loop (index + 1)
  in loop (start + 1)

let scan_zig source language options accumulator =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then ()
    else if starts source index "//" then begin
      let finish = line_end source (index + 2) in
      add_comment accumulator source language options (zig_line_kind source index) index finish;
      loop finish
    end
    else if starts source index "\\\\" then loop (line_end source (index + 2))
    else match Bytes.get source index with
      | '"' | '\'' -> loop (scan_zig_quoted source accumulator index)
      | _ -> loop (index + 1)
  in loop 0

let r_line_kind source index = if starts source index "#'" then DocLine else Line

let is_r_name_byte character =
  (character >= 'a' && character <= 'z') || (character >= 'A' && character <= 'Z') ||
  (character >= '0' && character <= '9') || character = '.' || character = '_' ||
  Char.code character >= 0x80

let r_raw_string source quote =
  let length = Bytes.length source in
  if quote = 0 then None
  else
    let prefix = quote - 1 in
    let opener = Bytes.get source prefix in
    if opener <> 'r' && opener <> 'R' then None
    else if prefix > 0 && is_r_name_byte (Bytes.get source (prefix - 1)) then None
    else
      let rec dashes index =
        if index < length && Bytes.get source index = '-' then dashes (index + 1) else index in
      let bracket = dashes (quote + 1) in
      if bracket >= length then None
      else
        let closing = match Bytes.get source bracket with
          | '(' -> Some ')' | '[' -> Some ']' | '{' -> Some '}' | _ -> None in
        match closing with
        | None -> None
        | Some closing ->
          let close =
            String.make 1 closing ^
            Bytes.sub_string source (quote + 1) (bracket - quote - 1) ^
            String.make 1 (Bytes.get source quote) in
          Some (match find_from source (bracket + 1) close with
            | Some relative -> (relative + String.length close, true)
            | None -> (length, false))

let r_delimited_end source start close =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then (length, false)
    else match Bytes.get source index with
      | '\\' -> loop (min (index + 2) length)
      | character when character = close -> (index + 1, true)
      | _ -> loop (index + 1)
  in loop start

let scan_r source language options accumulator =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then ()
    else match Bytes.get source index with
      | '#' ->
        let finish = line_end source (index + 1) in
        add_comment accumulator source language options (r_line_kind source index) index finish;
        loop finish
      | '"' | '\'' ->
        let raw = r_raw_string source index in
        (match raw with
         | Some (finish, closed) ->
           if not closed then
             add_error accumulator "unterminated-string" "unterminated R raw string"
               (index - 1) finish;
           loop finish
         | None ->
           let finish, closed = r_delimited_end source (index + 1) (Bytes.get source index) in
           if not closed then
             add_error accumulator "unterminated-string" "unterminated R string" index finish;
           loop finish)
      | '`' ->
        let finish, closed = r_delimited_end source (index + 1) '`' in
        if not closed then
          add_error accumulator "unterminated-identifier" "unterminated R backquoted name"
            index finish;
        loop finish
      | '%' ->
        let stop = line_end source (index + 1) in
        let rec percent cursor =
          if cursor >= stop then None
          else if Bytes.get source cursor = '%' then Some cursor
          else percent (cursor + 1) in
        (match percent (index + 1) with
         | Some closing -> loop (closing + 1)
         | None ->
           add_error accumulator "unterminated-operator" "unterminated R special operator"
             index stop;
           loop stop)
      | _ -> loop (index + 1)
  in loop 0

let dart_line_kind source index = if starts source index "///" then DocLine else Line

let dart_block_kind source index = if starts source index "/**" then DocBlock else Block

let dart_unterminated_string raw triple =
  match raw, triple with
  | true, true -> "unterminated Dart raw multiline string"
  | true, false -> "unterminated Dart raw string"
  | false, true -> "unterminated Dart multiline string"
  | false, false -> "unterminated Dart string"

let dart_identifier_continue = function
  | 'a'..'z' | 'A'..'Z' | '0'..'9' | '_' | '$' -> true
  | _ -> false

let dart_raw_string_prefix source quote =
  quote > 0 && Bytes.get source (quote - 1) = 'r' &&
  let rec loop cursor =
    if cursor > 0 && dart_identifier_continue (Bytes.get source (cursor - 1)) then loop (cursor - 1)
    else cursor in
  let start = loop (quote - 1) in
  start = quote - 1 || (match Bytes.get source start with '0'..'9' -> true | _ -> false)

let rec scan_dart_string source language options accumulator quote depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit"
      "Dart string interpolation nesting limit exceeded" quote quote;
    Bytes.length source
  end else
  let length = Bytes.length source in
  let raw = dart_raw_string_prefix source quote in
  let start = if raw then quote - 1 else quote in
  let character = Bytes.get source quote in
  let triple = quote + 2 < length &&
    Bytes.get source (quote + 1) = character && Bytes.get source (quote + 2) = character in
  let width = if triple then 3 else 1 in
  let delimiter = String.make width character in
  let carries index =
    (not raw) && Bytes.get source index = '\\' && index + 1 < length &&
    Bytes.get source (index + 1) <> '\r' && Bytes.get source (index + 1) <> '\n' in
  let rec loop index =
    if index >= length then begin
      add_error accumulator "unterminated-string" (dart_unterminated_string raw triple)
        start index;
      index
    end else if starts source index delimiter then index + width
    else if carries index then loop (index + 2)
    else if (not raw) && starts source index "${" then
      loop (scan_dart_interpolation source language options accumulator (index + 2) (depth + 1))
    else if (not triple) && (Bytes.get source index = '\r' || Bytes.get source index = '\n')
    then begin
      add_error accumulator "unterminated-string" (dart_unterminated_string raw triple)
        start index;
      index
    end else loop (index + 1)
  in loop (quote + width)

and scan_dart_interpolation source language options accumulator index depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit"
      "Dart string interpolation nesting limit exceeded" index index;
    Bytes.length source
  end else
  let length = Bytes.length source in
  let rec loop index braces =
    if index >= length then begin
      add_error accumulator "unterminated-template-expression"
        "unterminated Dart string interpolation" index index;
      index
    end else if starts source index "//" then begin
      let finish = line_end source (index + 2) in
      add_comment accumulator source language options (dart_line_kind source index) index finish;
      loop finish braces
    end else if starts source index "/*" then begin
      let finish, closed = block_end source index true in
      add_comment accumulator source language options (dart_block_kind source index) index finish;
      if not closed then add_error accumulator "unterminated-comment"
        "unterminated Dart block comment" index finish;
      loop finish braces
    end else match Bytes.get source index with
      | '"' | '\'' ->
        loop (scan_dart_string source language options accumulator index (depth + 1)) braces
      | '{' -> loop (index + 1) (braces + 1)
      | '}' -> let remaining = braces - 1 in
        if remaining = 0 then index + 1 else loop (index + 1) remaining
      | _ -> loop (index + 1) braces
  in loop index 1

let scan_dart source language options accumulator =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then ()
    else if index = 0 && starts source index "#!" then begin
      let finish = line_end source (index + 2) in
      add_comment accumulator source language options Line index finish;
      loop finish
    end
    else if starts source index "//" then begin
      let finish = line_end source (index + 2) in
      add_comment accumulator source language options (dart_line_kind source index) index finish;
      loop finish
    end
    else if starts source index "/*" then begin
      let finish, closed = block_end source index true in
      add_comment accumulator source language options (dart_block_kind source index) index finish;
      if not closed then add_error accumulator "unterminated-comment"
        "unterminated Dart block comment" index finish;
      loop finish
    end
    else match Bytes.get source index with
      | '"' | '\'' -> loop (scan_dart_string source language options accumulator index 0)
      | _ -> loop (index + 1)
  in loop 0

let swift_line_kind source index = if starts source index "///" then DocLine else Line

let swift_block_kind source index =
  if starts source index "/**" && not (starts source index "/**/") then DocBlock else Block

let swift_unterminated_string delimiter raw multiline =
  if delimiter = '\'' then "unterminated Swift single-quoted string"
  else match raw, multiline with
  | true, true -> "unterminated Swift raw multiline string"
  | true, false -> "unterminated Swift raw string"
  | false, true -> "unterminated Swift multiline string"
  | false, false -> "unterminated Swift string"

let swift_hashes_at source index count =
  let length = Bytes.length source in
  let rec loop offset =
    offset >= count ||
    (index + offset < length && Bytes.get source (index + offset) = '#' && loop (offset + 1))
  in loop 0

let swift_string_close source index delimiter multiline hashes =
  let length = Bytes.length source in
  let width = if multiline then 3 else 1 in
  let rec quotes offset =
    offset >= width ||
    (index + offset < length && Bytes.get source (index + offset) = delimiter
     && quotes (offset + 1)) in
  if quotes 0 && swift_hashes_at source (index + width) hashes then begin
    let finish = index + width + hashes in
    Some (if hashes > 0 && finish < length && Bytes.get source finish = '#'
          then finish + 1 else finish)
  end else None

let swift_hash_run source index =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor < length && Bytes.get source cursor = '#' then loop (cursor + 1) else cursor in
  (loop index) - index

let swift_multiline_string source quote hashes =
  if not (starts source quote "\"\"\"") then false
  else if hashes = 0 then true
  else begin
    let length = Bytes.length source in
    let rec loop cursor =
      if cursor >= length || is_line_terminator (Bytes.get source cursor) then true
      else if Bytes.get source cursor = '"' && swift_hashes_at source (cursor + 1) hashes then false
      else loop (cursor + 1)
    in loop (quote + 2)
  end

let swift_is_left_bound source index =
  if index = 0 then false
  else match Bytes.get source (index - 1) with
    | ' ' | '\t' | '\r' | '\n' | '\000' -> false
    | '(' | '[' | '{' | ',' | ';' | ':' -> false
    | '/' -> not (index >= 2 && Bytes.get source (index - 2) = '*')
    | '\xa0' -> not (index >= 2 && Bytes.get source (index - 2) = '\xc2')
    | _ -> true

let swift_bare_regex source index =
  if swift_is_left_bound source index then None
  else begin
    let length = Bytes.length source in
    if index + 1 >= length then None
    else match Bytes.get source (index + 1) with
      | ' ' | '\t' | '\r' | '\n' -> None
      | _ ->
        let rec loop cursor blank =
          if cursor >= length then None
          else match Bytes.get source cursor with
            | '\\' ->
              if cursor + 1 >= length || is_line_terminator (Bytes.get source (cursor + 1))
              then None else loop (cursor + 2) false
            | '\r' | '\n' -> None
            | '/' ->
              if blank then None
              else if cursor + 1 < length &&
                      (Bytes.get source (cursor + 1) = '/' || Bytes.get source (cursor + 1) = '*')
              then None
              else Some (cursor + 1)
            | character -> loop (cursor + 1) (character = ' ' || character = '\t')
        in loop (index + 1) false
  end

let rec scan_swift_lexeme source language options accumulator index depth =
  let length = Bytes.length source in
  if starts source index "//" then begin
    let finish = line_end source (index + 2) in
    add_comment accumulator source language options (swift_line_kind source index) index finish;
    Some finish
  end
  else if starts source index "/*" then begin
    let finish, closed = block_end source index true in
    add_comment accumulator source language options (swift_block_kind source index) index finish;
    if not closed then add_error accumulator "unterminated-comment"
      "unterminated Swift block comment" index finish;
    Some finish
  end
  else match Bytes.get source index with
    | '/' -> swift_bare_regex source index
    | '#' ->
      let hashes = swift_hash_run source index in
      let opener = index + hashes in
      if opener < length && Bytes.get source opener = '/' then
        Some (scan_swift_extended_regex source accumulator index hashes)
      else if opener < length && Bytes.get source opener = '"' then
        Some (scan_swift_string source language options accumulator index hashes depth)
      else
        Some opener
    | '"' | '\'' -> Some (scan_swift_string source language options accumulator index 0 depth)
    | _ -> None

and scan_swift_extended_regex source accumulator start hashes =
  let length = Bytes.length source in
  let opener = start + hashes + 1 in
  let rec blanks cursor =
    if cursor < length && (Bytes.get source cursor = ' ' || Bytes.get source cursor = '\t')
    then blanks (cursor + 1) else cursor in
  let probe = blanks opener in
  let multiline = probe < length && is_line_terminator (Bytes.get source probe) in
  let rec pounds cursor =
    if cursor < length && Bytes.get source cursor = '#' then pounds (cursor + 1) else cursor in
  let rec loop index =
    if index >= length then (length, false)
    else if (not multiline) && is_line_terminator (Bytes.get source index) then (index, false)
    else if Bytes.get source index = '\\' then begin
      let escaped = index + 1 in
      if (not multiline) && escaped < length && is_line_terminator (Bytes.get source escaped)
      then (escaped, false)
      else loop (min (escaped + 1) length)
    end
    else if Bytes.get source index = '/' && swift_hashes_at source (index + 1) hashes then
      (pounds (index + 1), true)
    else loop (index + 1)
  in
  let stop, closed = loop (if multiline then probe else opener) in
  if closed then stop
  else begin
    let finish = if multiline then probe else stop in
    add_error accumulator "unterminated-regex"
      "unterminated Swift extended regular expression literal" start finish;
    finish
  end

and scan_swift_string source language options accumulator start hashes depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit"
      "Swift string interpolation nesting limit exceeded" start start;
    Bytes.length source
  end else begin
    let length = Bytes.length source in
    let quote = start + hashes in
    let delimiter = Bytes.get source quote in
    let multiline = delimiter = '"' && swift_multiline_string source quote hashes in
    let width = if multiline then 3 else 1 in
    let raw = hashes > 0 in
    let rec loop index =
      if index >= length then begin
        add_error accumulator "unterminated-string"
          (swift_unterminated_string delimiter raw multiline) start index;
        index
      end else match swift_string_close source index delimiter multiline hashes with
        | Some finish -> finish
        | None ->
          if Bytes.get source index = '\\' && swift_hashes_at source (index + 1) hashes then begin
            let escaped = index + 1 + hashes in
            if escaped < length && Bytes.get source escaped = '(' then
              loop (scan_swift_interpolation source language options accumulator
                      (escaped + 1) (depth + 1))
            else if escaped < length && not (is_line_terminator (Bytes.get source escaped)) then
              loop (escaped + 1)
            else ordinary index
          end else ordinary index
    and ordinary index =
      if (not multiline) && is_line_terminator (Bytes.get source index) then begin
        add_error accumulator "unterminated-string"
          (swift_unterminated_string delimiter raw multiline) start index;
        index
      end else loop (index + 1)
    in loop (quote + width)
  end

and scan_swift_interpolation source language options accumulator index depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit"
      "Swift string interpolation nesting limit exceeded" index index;
    Bytes.length source
  end else begin
    let length = Bytes.length source in
    let rec loop index parentheses =
      if index >= length then begin
        add_error accumulator "unterminated-interpolation"
          "unterminated Swift string interpolation" index index;
        index
      end else match scan_swift_lexeme source language options accumulator index depth with
        | Some finish -> loop finish parentheses
        | None ->
          match Bytes.get source index with
            | '(' -> loop (index + 1) (parentheses + 1)
            | ')' ->
              let remaining = parentheses - 1 in
              if remaining = 0 then index + 1 else loop (index + 1) remaining
            | _ -> loop (index + 1) parentheses
    in loop index 1
  end

let scan_swift source language options accumulator =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then ()
    else if index = 0 && starts source index "#!" then begin
      let finish = line_end source (index + 2) in
      add_comment accumulator source language options Line index finish;
      loop finish
    end
    else match scan_swift_lexeme source language options accumulator index 0 with
      | Some finish -> loop finish
      | None -> loop (index + 1)
  in loop 0

type heredoc = Lexeme.heredoc = { operator : int; delimiter : bytes; strip_tabs : bool }

let consume_newline = Lexeme.consume_newline

let csharp_line_terminator_width source index =
  if index >= Bytes.length source then None
  else match Lexeme.non_ascii_line_break_width source index with
    | Some width -> Some width
    | None ->
      if starts source index "\r\n" then Some 2
      else match Bytes.get source index with '\r' | '\n' -> Some 1 | _ -> None

let csharp_line_end source index =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor >= length then cursor
    else match csharp_line_terminator_width source cursor with
      | Some _ -> cursor
      | None -> loop (cursor + 1)
  in loop index

let is_csharp_blank = function ' ' | '\t' | '\011' | '\012' -> true | _ -> false

let csharp_directive_takes_a_message name =
  name = "error" || name = "warning" || name = "region" || name = "endregion"

let csharp_line_kind source index =
  if starts source index "///"
     && not (index + 3 < Bytes.length source && Bytes.get source (index + 3) = '/')
  then DocLine else Line

let csharp_block_kind source index =
  if starts source index "/**"
     && not (index + 3 < Bytes.length source
             && (Bytes.get source (index + 3) = '*'
                 || Bytes.get source (index + 3) = '/'))
  then DocBlock else Block

type csharp_string_form = CsharpPlain | CsharpVerbatim | CsharpRaw

type csharp_prefix = {
  csharp_start : int;
  csharp_quote : int;
  csharp_quotes : int;
  csharp_dollars : int;
  csharp_form : csharp_string_form;
}

let csharp_prefix_end source index =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor < length
       && (Bytes.get source cursor = '$' || Bytes.get source cursor = '@')
    then loop (cursor + 1) else cursor
  in loop index

let csharp_literal_prefix source index =
  let length = Bytes.length source in
  let rec prefix cursor dollars ats =
    if cursor >= length then (cursor, dollars, ats)
    else match Bytes.get source cursor with
      | '$' -> prefix (cursor + 1) (dollars + 1) ats
      | '@' -> prefix (cursor + 1) dollars (ats + 1)
      | _ -> (cursor, dollars, ats) in
  let cursor, dollars, ats = prefix index 0 0 in
  if cursor >= length || Bytes.get source cursor <> '"' then None
  else begin
    let rec run count =
      if cursor + count < length && Bytes.get source (cursor + count) = '"'
      then run (count + 1) else count in
    let quotes = run 0 in
    let form =
      if dollars >= 2 then CsharpRaw
      else if ats > 0 then CsharpVerbatim
      else if quotes >= 3 then CsharpRaw
      else CsharpPlain in
    Some { csharp_start = index; csharp_quote = cursor; csharp_quotes = quotes;
           csharp_dollars = dollars; csharp_form = form }
  end

let csharp_multiline_raw_string source content =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor >= length then false
    else match csharp_line_terminator_width source cursor with
      | Some _ -> true
      | None ->
        if is_csharp_blank (Bytes.get source cursor) then loop (cursor + 1) else false
  in loop content

let csharp_hole_close source index braces =
  let length = Bytes.length source in
  let rec loop run =
    if run - index < braces && run < length && Bytes.get source run = '}'
    then loop (run + 1) else run in
  let run = loop index in
  if run - index = braces then (index + braces, true) else (run, false)

let csharp_unterminated_string form interpolated =
  match form, interpolated with
  | CsharpPlain, false -> "unterminated C# string"
  | CsharpPlain, true -> "unterminated C# interpolated string"
  | CsharpVerbatim, false -> "unterminated C# verbatim string"
  | CsharpVerbatim, true -> "unterminated C# interpolated verbatim string"
  | CsharpRaw, false -> "unterminated C# raw string"
  | CsharpRaw, true -> "unterminated C# interpolated raw string"

let rec scan_csharp_lexeme source language options accumulator index depth =
  if starts source index "//" then begin
    let finish = csharp_line_end source (index + 2) in
    add_comment accumulator source language options (csharp_line_kind source index) index finish;
    Some finish
  end
  else if starts source index "/*" then begin
    let finish, closed = block_end source index false in
    add_comment accumulator source language options (csharp_block_kind source index) index finish;
    if not closed then add_error accumulator "unterminated-comment"
      "unterminated C# block comment" index finish;
    Some finish
  end
  else match Bytes.get source index with
    | '\'' -> Some (scan_csharp_character source accumulator index)
    | '"' | '@' | '$' ->
      (match csharp_literal_prefix source index with
       | Some prefix ->
         Some (scan_csharp_string source language options accumulator prefix depth)
       | None -> Some (csharp_prefix_end source index))
    | _ -> None

and scan_csharp_character source accumulator start =
  let length = Bytes.length source in
  let unterminated index =
    add_error accumulator "unterminated-string"
      "unterminated C# character literal" start index;
    index in
  let rec loop index =
    if index >= length then unterminated index
    else if Bytes.get source index = '\\' then loop (min length (index + 2))
    else if Bytes.get source index = '\'' then index + 1
    else match csharp_line_terminator_width source index with
      | Some _ -> unterminated index
      | None -> loop (index + 1)
  in loop (start + 1)

and scan_csharp_string source language options accumulator prefix depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit"
      "C# string interpolation nesting limit exceeded"
      prefix.csharp_start prefix.csharp_start;
    Bytes.length source
  end else match prefix.csharp_form with
    | CsharpRaw -> scan_csharp_raw_string source language options accumulator prefix depth
    | CsharpVerbatim -> scan_csharp_verbatim_string source language options accumulator prefix depth
    | CsharpPlain -> scan_csharp_plain_string source language options accumulator prefix depth

and scan_csharp_plain_string source language options accumulator prefix depth =
  let length = Bytes.length source in
  let interpolated = prefix.csharp_dollars > 0 in
  let unterminated index =
    add_error accumulator "unterminated-string"
      (csharp_unterminated_string prefix.csharp_form interpolated)
      prefix.csharp_start index;
    index in
  let rec loop index =
    if index >= length then unterminated index
    else match Bytes.get source index with
      | '\\' -> loop (min length (index + 2))
      | '"' -> index + 1
      | '{' when interpolated ->
        if index + 1 < length && Bytes.get source (index + 1) = '{' then loop (index + 2)
        else loop (scan_csharp_hole source language options accumulator (index + 1)
                     prefix.csharp_dollars (depth + 1))
      | '}' when interpolated && index + 1 < length
                 && Bytes.get source (index + 1) = '}' -> loop (index + 2)
      | _ ->
        (match csharp_line_terminator_width source index with
         | Some _ -> unterminated index
         | None -> loop (index + 1))
  in loop (prefix.csharp_quote + 1)

and scan_csharp_verbatim_string source language options accumulator prefix depth =
  let length = Bytes.length source in
  let interpolated = prefix.csharp_dollars > 0 in
  let rec loop index =
    if index >= length then begin
      add_error accumulator "unterminated-string"
        (csharp_unterminated_string prefix.csharp_form interpolated)
        prefix.csharp_start index;
      index
    end
    else match Bytes.get source index with
      | '"' when index + 1 < length && Bytes.get source (index + 1) = '"' -> loop (index + 2)
      | '"' -> index + 1
      | '{' when interpolated ->
        if index + 1 < length && Bytes.get source (index + 1) = '{' then loop (index + 2)
        else loop (scan_csharp_hole source language options accumulator (index + 1)
                     prefix.csharp_dollars (depth + 1))
      | '}' when interpolated && index + 1 < length
                 && Bytes.get source (index + 1) = '}' -> loop (index + 2)
      | _ -> loop (index + 1)
  in loop (prefix.csharp_quote + 1)

and scan_csharp_raw_string source language options accumulator prefix depth =
  let length = Bytes.length source in
  let interpolated = prefix.csharp_dollars > 0 in
  let multiline =
    csharp_multiline_raw_string source (prefix.csharp_quote + prefix.csharp_quotes) in
  let unterminated index =
    add_error accumulator "unterminated-string"
      (csharp_unterminated_string prefix.csharp_form interpolated)
      prefix.csharp_start index;
    index in
  let rec loop index =
    if index >= length then unterminated index
    else if Bytes.get source index = '"' then begin
      let rec run cursor =
        if cursor < length && Bytes.get source cursor = '"' then run (cursor + 1) else cursor in
      let finish = run index in
      if finish - index >= prefix.csharp_quotes then finish else loop finish
    end
    else if interpolated && Bytes.get source index = '{' then begin
      let rec run cursor =
        if cursor < length && Bytes.get source cursor = '{' then run (cursor + 1) else cursor in
      let finish = run index in
      if finish - index < prefix.csharp_dollars then loop finish
      else loop (scan_csharp_hole source language options accumulator finish
                   prefix.csharp_dollars (depth + 1))
    end
    else if (not multiline) && csharp_line_terminator_width source index <> None then
      unterminated index
    else loop (index + 1)
  in loop (prefix.csharp_quote + prefix.csharp_quotes)

and scan_csharp_hole source language options accumulator index braces depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit"
      "C# string interpolation nesting limit exceeded" index index;
    Bytes.length source
  end else begin
    let length = Bytes.length source in
    let rec loop index brackets =
      if index >= length then begin
        add_error accumulator "unterminated-interpolation"
          "unterminated C# string interpolation" index index;
        index
      end
      else match scan_csharp_lexeme source language options accumulator index depth with
        | Some finish -> loop finish brackets
        | None ->
          match Bytes.get source index with
            | '(' | '[' | '{' -> loop (index + 1) (brackets + 1)
            | ')' | ']' -> loop (index + 1) (max 0 (brackets - 1))
            | '}' ->
              if brackets > 0 then loop (index + 1) (brackets - 1)
              else begin
                let next, closed = csharp_hole_close source index braces in
                if closed then next else loop next brackets
              end
            | ':' when brackets = 0 -> scan_csharp_format source accumulator index braces
            | _ -> loop (index + 1) brackets
    in loop index 0
  end

and scan_csharp_format source accumulator index braces =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then begin
      add_error accumulator "unterminated-interpolation"
        "unterminated C# string interpolation" index index;
      index
    end
    else if Bytes.get source index = '}' then begin
      let next, closed = csharp_hole_close source index braces in
      if closed then next else loop next
    end
    else loop (index + 1)
  in loop index

let scan_csharp_directive source language options accumulator index line_initial =
  let finish = csharp_line_end source index in
  if not line_initial then finish
  else begin
    let rec blanks cursor =
      if cursor < finish && is_csharp_blank (Bytes.get source cursor)
      then blanks (cursor + 1) else cursor in
    let name_start = blanks (index + 1) in
    let rec letters cursor =
      if cursor < finish
         && (match Bytes.get source cursor with 'a' .. 'z' | 'A' .. 'Z' -> true | _ -> false)
      then letters (cursor + 1) else cursor in
    let name_end = letters name_start in
    let name = Bytes.sub_string source name_start (name_end - name_start) in
    if csharp_directive_takes_a_message name then begin
      let message = blanks name_end in
      if starts source message "//" then
        add_comment accumulator source language options Line message finish;
      finish
    end else begin
      let rec loop cursor =
        if cursor >= finish then finish
        else if starts source cursor "//" then begin
          add_comment accumulator source language options Line cursor finish;
          finish
        end
        else if Bytes.get source cursor = '"' then begin
          let rec quote scan =
            if scan < finish && Bytes.get source scan <> '"' then quote (scan + 1) else scan in
          loop (min finish (quote (cursor + 1) + 1))
        end
        else loop (cursor + 1)
      in loop (index + 1)
    end
  end

let scan_csharp source language options accumulator =
  let length = Bytes.length source in
  let rec loop index blank_line =
    if index >= length then ()
    else if index = 0 && starts source index "#!" then begin
      let finish = csharp_line_end source (index + 2) in
      add_comment accumulator source language options Line index finish;
      loop finish false
    end
    else if Bytes.get source index = '#' then
      loop (scan_csharp_directive source language options accumulator index blank_line) false
    else match scan_csharp_lexeme source language options accumulator index 0 with
      | Some finish -> loop finish false
      | None ->
        if is_line_terminator (Bytes.get source index) then
          loop (consume_newline source index) true
        else match Lexeme.non_ascii_line_break_width source index with
          | Some width -> loop (index + width) true
          | None ->
            loop (index + 1) (blank_line && is_csharp_blank (Bytes.get source index))
  in loop (byte_order_mark_width source) true

let yaml_flow_opener source index =
  index > 0 && (match Bytes.get source (index - 1) with
    | ',' | '[' | '{' -> true
    | _ -> false)

type chomping = Chomp_strip | Chomp_clip | Chomp_keep

let yaml_block_header source index =
  let length = Bytes.length source in
  let rec indicators cursor indentation chomping =
    if cursor >= length then (cursor, indentation, chomping)
    else match Bytes.get source cursor with
      | '1' .. '9' when indentation = None ->
        indicators (cursor + 1)
          (Some (Char.code (Bytes.get source cursor) - Char.code '0')) chomping
      | '+' when chomping = None -> indicators (cursor + 1) indentation (Some Chomp_keep)
      | '-' when chomping = None -> indicators (cursor + 1) indentation (Some Chomp_strip)
      | _ -> (cursor, indentation, chomping) in
  let cursor, indentation, chomping = indicators (index + 1) None None in
  let rec white cursor spaced =
    if cursor < length && (Bytes.get source cursor = ' ' || Bytes.get source cursor = '\t')
    then white (cursor + 1) true else (cursor, spaced) in
  let cursor, spaced = white cursor false in
  let comment =
    if spaced && cursor < length && Bytes.get source cursor = '#' then Some cursor else None in
  let cursor = match comment with Some start -> line_end source start | None -> cursor in
  if cursor >= length || Bytes.get source cursor = '\r' || Bytes.get source cursor = '\n'
  then Some (indentation,
             (match chomping with Some value -> value | None -> Chomp_clip),
             comment, cursor)
  else None

let yaml_property_end source index =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor >= length then cursor
    else match Bytes.get source cursor with
      | ' ' | '\t' | '\r' | '\n' | ',' | '[' | ']' | '{' | '}' -> cursor
      | _ -> loop (cursor + 1)
  in loop (index + 1)

let yaml_line_shape source start =
  let length = Bytes.length source in
  let rec spaces index =
    if index < length && Bytes.get source index = ' ' then spaces (index + 1) else index in
  let content = spaces start in
  let rec white index =
    if index < length && (Bytes.get source index = ' ' || Bytes.get source index = '\t')
    then white (index + 1) else index in
  let cursor = white content in
  let blank =
    cursor >= length || Bytes.get source cursor = '\r' || Bytes.get source cursor = '\n' in
  (content - start, blank, line_end source cursor)

let yaml_document_marker source line_start =
  (starts source line_start "---" || starts source line_start "...") &&
  (line_start + 3 >= Bytes.length source ||
   match Bytes.get source (line_start + 3) with
   | ' ' | '\t' | '\r' | '\n' -> true
   | _ -> false)

let yaml_block_body_end source header_end body_min =
  let length = Bytes.length source in
  if header_end >= length then (length, body_min)
  else
    let rec loop index content =
      if index >= length then (index, content)
      else
        let indent, blank, finish = yaml_line_shape source index in
        if (not blank) && (indent < body_min || yaml_document_marker source index) then (index, content)
        else
          let content = if blank || content <> None then content else Some indent in
          if finish >= length then (length, content)
          else loop (consume_newline source finish) content
    in
    let finish, content = loop (consume_newline source header_end) None in
    (finish, match content with Some value -> value | None -> body_min)

let rec only_blanks source index finish =
  index >= finish ||
  ((match Bytes.get source index with ' ' | '\t' -> true | _ -> false) &&
   only_blanks source (index + 1) finish)

let comment_alone_on_line source comments line_start line_finish =
  let rec loop index =
    if index >= Array.length comments then None
    else
      let span = (comments.(index) : comment).span in
      if span.start >= line_finish then None
      else if span.start < line_start then loop (index + 1)
      else if span.finish = line_finish && only_blanks source line_start span.start
      then Some index else None
  in loop 0

let past_terminator source line_finish =
  if line_finish >= Bytes.length source then line_finish
  else consume_newline source line_finish

let yaml_structural_trail = "structural in a YAML block scalar trail"

let yaml_structural_trail_keeps source blocks comments =
  let length = Bytes.length source in
  let keeps = ref [] in
  List.iter (fun block ->
    let rec loop probe shield =
      if probe >= length then ()
      else
        let indent, blank, finish = yaml_line_shape source probe in
        if blank then
          loop (past_terminator source finish) shield
        else
          match comment_alone_on_line source comments probe finish with
          | None -> ()
          | Some found ->
            if (comments.(found) : comment).disposition = Remove then
              let shield =
                if shield = None && indent < block.content_indent then Some found else shield in
              loop (past_terminator source finish) shield
            else if indent < block.content_indent then
              ()
            else match shield with
              | Some index -> keeps := index :: !keeps
              | None -> ()
    in loop block.body_end None) blocks;
  !keeps

let scan_yaml_quoted source accumulator start =
  let length = Bytes.length source in
  let quote = Bytes.get source start in
  let rec loop index =
    if index >= length then begin
      add_error accumulator "unterminated-string"
        (if quote = '"' then "unterminated YAML double-quoted scalar"
          else "unterminated YAML single-quoted scalar") start index;
      index
    end
    else if quote = '"' && Bytes.get source index = '\\' then loop (min length (index + 2))
    else if Bytes.get source index <> quote then loop (index + 1)
    else if quote = '\'' && index + 1 < length && Bytes.get source (index + 1) = '\''
    then loop (index + 2)
    else index + 1
  in loop (start + 1)

let scan_yaml source language options accumulator =
  let length = Bytes.length source in
  let boundary index =
    index >= length ||
    (match Bytes.get source index with ' ' | '\t' | '\r' | '\n' -> true | _ -> false) in
  let rec loop index line_start separated node_start token_column owner_column =
    if index >= length then ()
    else
      let byte = Bytes.get source index in
      if byte = '#' && separated then begin
        let finish = line_end source (index + 1) in
        add_comment accumulator source language options Line index finish;
        loop finish line_start separated node_start token_column owner_column
      end
      else if byte = '\r' || byte = '\n' then
        let next = consume_newline source index in
        loop next next true true None (if node_start then owner_column else None)
      else if byte = ' ' || byte = '\t' then
        loop (index + 1) line_start true node_start token_column owner_column
      else if (byte = '|' || byte = '>') && node_start && separated then
        (match yaml_block_header source index with
        | Some (indicator, chomping, comment, header_end) ->
          (match comment with
          | Some start -> add_comment accumulator source language options Line start header_end
          | None -> ());
          let base = match owner_column with Some column -> column + 1 | None -> 0 in
          let floor = base + (match indicator with Some value -> value | None -> 1) - 1 in
          let finish, detected = yaml_block_body_end source header_end floor in
          accumulator.yaml_blocks_rev <-
            { body_end = finish;
              content_indent = (match indicator with Some _ -> floor | None -> detected);
              keeps_empties = chomping = Chomp_keep }
            :: accumulator.yaml_blocks_rev;
          loop finish finish true true None None
        | None ->
          let token_column =
            match token_column with Some _ -> token_column | None -> Some (index - line_start) in
          loop (index + 1) line_start false false token_column owner_column)
      else if (byte = '!' || byte = '&') && node_start && separated then
        let token_column =
          match token_column with Some _ -> token_column | None -> Some (index - line_start) in
        loop (yaml_property_end source index) line_start false node_start token_column owner_column
      else if (byte = '"' || byte = '\'') && (separated || yaml_flow_opener source index) then
        let token_column =
          match token_column with
          | Some _ -> token_column
          | None -> if node_start then Some (index - line_start) else None in
        let finish = scan_yaml_quoted source accumulator index in
        loop finish line_start false false token_column owner_column
      else if (byte = '-' || byte = '?') && node_start && boundary (index + 1) then
        loop (index + 1) line_start false true None (Some (index - line_start))
      else if byte = ':' && boundary (index + 1) then
        let owner = match token_column with Some _ -> token_column | None -> owner_column in
        loop (index + 1) line_start false true None owner
      else
        let token_column =
          match token_column with
          | Some _ -> token_column
          | None -> if node_start then Some (index - line_start) else None in
        loop (index + 1) line_start false false token_column owner_column
  in
  loop 0 0 true true None None;
  if accumulator.yaml_blocks_rev <> [] then begin
    let comments = Array.of_list (List.rev accumulator.comments_rev) in
    let blocks = List.rev accumulator.yaml_blocks_rev in
    List.iter (fun index ->
      comments.(index) <- { (comments.(index)) with disposition = Keep yaml_structural_trail })
      (yaml_structural_trail_keeps source blocks comments);
    accumulator.comments_rev <- List.rev (Array.to_list comments)
  end

let parse_heredoc = Lexeme.parse_heredoc
let heredoc_body_end = Lexeme.heredoc_body_end

let shell_quote_end source start closing escapes =
  let rec loop index =
    if index >= Bytes.length source then (index, false)
    else if escapes && Bytes.get source index = '\\' then
      loop (min (Bytes.length source) (index + 2))
    else if Bytes.get source index = closing then (index + 1, true)
    else loop (index + 1)
  in loop (start + 1)

type shell_terminator = ShellParenthesis of int | ShellBacktick of int
type shell_case_state = CaseAwaitIn | CasePattern | CaseBody

let scala_line_kind _source _index = Line

let scala_block_kind source index =
  if starts source index "/**" then DocBlock else Block

let scala_identifier_start byte =
  (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z')
  || byte = '_' || byte = '$'

let scala_identifier_part byte =
  scala_identifier_start byte || (byte >= '0' && byte <= '9')

let scala_is_keyword word =
  List.mem word [
    "abstract"; "case"; "catch"; "class"; "def"; "do"; "else"; "enum";
    "export"; "extends"; "final"; "finally"; "for"; "given"; "if";
    "implicit"; "import"; "lazy"; "match"; "new"; "object"; "open";
    "override"; "package"; "private"; "protected"; "return"; "sealed";
    "then"; "throw"; "trait"; "transparent"; "try"; "type"; "val"; "var";
    "while"; "with"; "yield";
  ]

let scala_interpolator source quote =
  let rec backward index =
    if index > 0 && scala_identifier_part (Bytes.get source (index - 1))
    then backward (index - 1) else index in
  let start = backward quote in
  start < quote
  && scala_identifier_start (Bytes.get source start)
  && not (scala_is_keyword (Bytes.sub_string source start (quote - start)))

let xml_name_start byte =
  (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z')
  || byte = '_' || byte = ':' || Char.code byte >= 0x80

let xml_name_char byte =
  xml_name_start byte || (byte >= '0' && byte <= '9')
  || byte = '-' || byte = '.'

let scala_is_xml_start source index =
  let length = Bytes.length source in
  let before = if index > 0 then Bytes.get source (index - 1) else ' ' in
  (before = ' ' || before = '\t' || before = '\n' || before = '{'
   || before = '(' || before = '>')
  && (index + 1 < length
      && (let after = Bytes.get source (index + 1) in
          (after >= 'a' && after <= 'z') || (after >= 'A' && after <= 'Z')
          || after = '_' || after = '!' || after = '?' || Char.code after >= 0x80))

let scala_backquoted_identifier source accumulator start =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then (index, false)
    else match Bytes.get source index with
      | '`' -> (index + 1, true)
      | '\r' | '\n' -> (index, false)
      | _ -> loop (index + 1)
  in
  let finish, closed = loop (start + 1) in
  if not closed then add_error accumulator "unterminated-identifier"
    "unclosed quoted identifier" start finish;
  finish

let rec scan_scala_expression source language options accumulator index depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit"
      "Scala string interpolation nesting limit exceeded" index index;
    Bytes.length source
  end else begin
    let length = Bytes.length source in
    let rec loop cursor braces =
      if cursor >= length then begin
        add_error accumulator "unterminated-template-expression"
          "unterminated Scala string-template expression" cursor cursor;
        cursor
      end else match scan_scala_lexeme source language options accumulator cursor depth with
        | Some finish -> loop finish braces
        | None -> match Bytes.get source cursor with
          | '{' -> loop (cursor + 1) (braces + 1)
          | '}' ->
            if braces = 1 then cursor + 1
            else loop (cursor + 1) (braces - 1)
          | _ -> loop (cursor + 1) braces
    in loop index 1
  end

and scan_scala_string source language options accumulator start depth =
  if depth > 256 then begin
    add_error accumulator "nesting-limit"
      "Scala string interpolation nesting limit exceeded" start start;
    Bytes.length source
  end else begin
    let length = Bytes.length source in
    let interpolated = scala_interpolator source start in
    let triple = starts source start "\"\"\"" in
    let rec run cursor =
      if cursor < length && Bytes.get source cursor = '"' then run (cursor + 1) else cursor in
    let rec loop index =
      if index >= length then begin
        add_error accumulator "unterminated-string"
          (if triple then "unterminated Scala multi-line string"
           else "unterminated Scala string") start index;
        index
      end else if interpolated && Bytes.get source index = '$' then begin
        if index + 1 < length then
          match Bytes.get source (index + 1) with
          | '$' | '"' -> loop (index + 2)
          | '{' -> loop (scan_scala_expression source language options accumulator
                            (index + 2) (depth + 1))
          | byte when scala_identifier_start byte ->
            let rec identifier cursor =
              if cursor < length && scala_identifier_part (Bytes.get source cursor)
              then identifier (cursor + 1) else cursor in
            loop (identifier (index + 2))
          | _ -> loop (index + 1)
        else loop (index + 1)
      end else match Bytes.get source index with
        | '"' when triple ->
          let finish = run index in
          if finish - index >= 3 then finish else loop (index + 1)
        | '"' -> index + 1
        | '\\' when not triple -> loop (min length (index + 2))
        | ('\r' | '\n') when not triple -> begin
          add_error accumulator "unterminated-string" "unterminated Scala string"
            start index;
          index
        end
        | _ -> loop (index + 1)
    in loop (start + if triple then 3 else 1)
  end

and scala_xml_tag source language options accumulator start depth =
  let length = Bytes.length source in
  let name_start = start + 1 in
  if name_start >= length || not (xml_name_start (Bytes.get source name_start))
  then None
  else begin
    let rec name cursor =
      if cursor < length && xml_name_char (Bytes.get source cursor)
      then name (cursor + 1) else cursor in
    let name_finish = name name_start in
    let rec attributes index =
      if index >= length then None
      else match Bytes.get source index with
        | '>' -> Some (index + 1, false)
        | '/' when index + 1 < length && Bytes.get source (index + 1) = '>' ->
          Some (index + 2, true)
        | '"' | '\'' ->
          let quote = Bytes.get source index in
          let rec value cursor =
            if cursor >= length then None
            else if Bytes.get source cursor = quote then Some (cursor + 1)
            else value (cursor + 1) in
          (match value (index + 1) with
           | Some finish -> attributes finish
           | None -> None)
        | '{' ->
          attributes (scan_scala_expression source language options accumulator
                        (index + 1) (depth + 1))
        | _ -> attributes (index + 1)
    in
    match attributes name_finish with
    | Some (finish, self_closing) -> Some (finish, self_closing, name_start, name_finish)
    | None -> None
  end

and scan_scala_xml source language options accumulator start depth =
  let length = Bytes.length source in
  match scala_xml_tag source language options accumulator start depth with
  | None -> length
  | Some (after_root, root_self_closing, root_start, root_finish) ->
    if root_self_closing then after_root
    else begin
      let stack = ref [(root_start, root_finish)] in
      let rec loop index =
        if index >= length then length
        else if Bytes.get source index = '{' then
          loop (scan_scala_expression source language options accumulator
                  (index + 1) (depth + 1))
        else if Bytes.get source index <> '<' then loop (index + 1)
        else if starts source index "<!--" then begin
          match find_from source (index + 4) "-->" with
          | None -> length
          | Some finish ->
            add_comment accumulator source language options HtmlComment index
              (finish + 3);
            loop (finish + 3)
        end
        else if starts source index "<![CDATA[" then begin
          match find_from source (index + 9) "]]>" with
          | None -> length
          | Some finish -> loop (finish + 3)
        end
        else if starts source index "<?" then begin
          match find_from source (index + 2) "?>" with
          | None -> length
          | Some finish -> loop (finish + 2)
        end
        else if starts source index "</" then begin
          let name_start = index + 2 in
          if name_start < length && xml_name_start (Bytes.get source name_start)
          then begin
            let rec name cursor =
              if cursor < length && xml_name_char (Bytes.get source cursor)
              then name (cursor + 1) else cursor in
            let name_finish = name name_start in
            let rec tail cursor =
              if cursor < length && (Bytes.get source cursor = ' '
                                     || Bytes.get source cursor = '\t'
                                     || Bytes.get source cursor = '\r'
                                     || Bytes.get source cursor = '\n')
              then tail (cursor + 1) else cursor in
            let after_name = tail name_finish in
            if after_name < length && Bytes.get source after_name = '>' then begin
              let top_start, top_finish = List.hd !stack in
              if name_finish - name_start = top_finish - top_start
                 && Bytes.sub_string source name_start (name_finish - name_start)
                    = Bytes.sub_string source top_start (top_finish - top_start)
              then begin
                stack := List.tl !stack;
                if !stack = [] then after_name + 1
                else loop (after_name + 1)
              end else loop (index + 2)
            end else length
          end else loop (index + 2)
        end
        else if starts source index "<!" then begin
          match find_from source (index + 2) ">" with
          | None -> length
          | Some finish -> loop (finish + 1)
        end
        else if index + 1 < length
                && xml_name_start (Bytes.get source (index + 1)) then begin
          match scala_xml_tag source language options accumulator index depth with
          | None -> length
          | Some (finish, self_closing, nested_start, nested_finish) ->
            if not self_closing then stack := (nested_start, nested_finish) :: !stack;
            loop finish
        end
        else loop (index + 1)
      in loop after_root
    end

and scan_scala_lexeme source language options accumulator index depth =
  if starts source index "//" then begin
    let finish = line_end source (index + 2) in
    add_comment accumulator source language options (scala_line_kind source index) index finish;
    Some finish
  end
  else if starts source index "/*" then begin
    let finish, closed = block_end source index true in
    add_comment accumulator source language options (scala_block_kind source index) index finish;
    if not closed then add_error accumulator "unterminated-comment"
      "unterminated Scala block comment" index finish;
    Some finish
  end
  else match Bytes.get source index with
    | '"' -> Some (scan_scala_string source language options accumulator index depth)
    | '\'' -> scala_character_literal_end source index
    | '`' -> Some (scala_backquoted_identifier source accumulator index)
    | '<' when scala_is_xml_start source index ->
      Some (scan_scala_xml source language options accumulator index depth)
    | _ -> None

and scala_character_literal_end source start =
  let length = Bytes.length source in
  let content = start + 1 in
  if content >= length then None else
  let byte = Bytes.get source content in
  let continuation index =
    index < length && let code = Char.code (Bytes.get source index) in
      code >= 0x80 && code <= 0xbf in
  let utf8_end =
    let code = Char.code byte in
    if code >= 0xc2 && code <= 0xdf then
      if continuation (content + 1) then Some (content + 2) else None
    else if code >= 0xe0 && code <= 0xef then begin
      if content + 2 >= length then None else
      let second = Char.code (Bytes.get source (content + 1)) in
      let second_ok =
        if code = 0xe0 then second >= 0xa0 && second <= 0xbf
        else if code = 0xed then second >= 0x80 && second <= 0x9f
        else second >= 0x80 && second <= 0xbf in
      if second_ok && continuation (content + 2) then Some (content + 3) else None
    end else if code >= 0xf0 && code <= 0xf4 then begin
      if content + 3 >= length then None else
      let second = Char.code (Bytes.get source (content + 1)) in
      let second_ok =
        if code = 0xf0 then second >= 0x90 && second <= 0xbf
        else if code = 0xf4 then second >= 0x80 && second <= 0x8f
        else second >= 0x80 && second <= 0xbf in
      if second_ok && continuation (content + 2) && continuation (content + 3)
      then Some (content + 4) else None
    end else None in
  let end_of_content =
    match byte with
    | '\r' | '\n' | '\'' -> None
    | '\\' ->
      let escaped = content + 1 in
      if escaped >= length then None
      else if Bytes.get source escaped = 'u' then begin
        let rec us index =
          if index < length && Bytes.get source index = 'u' then us (index + 1)
          else index in
        let digits = us escaped in
        if digits + 4 > length then None else
        let hex character =
          (character >= '0' && character <= '9')
          || (character >= 'a' && character <= 'f')
          || (character >= 'A' && character <= 'F') in
        let rec all index =
          index = digits + 4 || (hex (Bytes.get source index) && all (index + 1)) in
        if all digits then Some (digits + 4) else None
      end else Some (escaped + 1)
    | character when Char.code character < 0x80 -> Some (content + 1)
    | _ -> utf8_end in
  match end_of_content with
  | Some finish when finish < length && Bytes.get source finish = '\'' -> Some (finish + 1)
  | _ -> None

let scan_scala source language options accumulator =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then ()
    else if index = 0 && starts source index "#!" then begin
      let finish = line_end source (index + 2) in
      add_comment accumulator source language options Line index finish;
      loop finish
    end
    else match scan_scala_lexeme source language options accumulator index 0 with
      | Some finish -> loop finish
      | None -> loop (index + 1)
  in loop 0

let scan_shell source language options accumulator =
  let rec consume_bodies index = function
    | [] -> Some index
    | heredoc :: tail -> (match heredoc_body_end source index heredoc with
      | Some finish -> consume_bodies finish tail
      | None ->
        add_error accumulator "unterminated-heredoc" "unterminated shell heredoc"
          heredoc.operator (Bytes.length source);
        None)
  in
  let rec region index terminator depth =
    if depth > 256 then begin
      add_error accumulator "nesting-limit" "shell lexical nesting limit exceeded" index index;
      Bytes.length source
    end else
    let initial_parentheses = match terminator with Some (ShellParenthesis _) -> 1 | _ -> 0 in
    let case_states = ref [] and command_position = ref true in
    let pattern_expected () = match !case_states with
      | CasePattern :: _ -> true | _ -> false in
    let case_body () = match !case_states with
      | CaseBody :: _ -> true | _ -> false in
    let rec loop index heredocs parentheses word_open =
      if index >= Bytes.length source then begin
        (match terminator with
        | Some (ShellParenthesis start) -> add_error accumulator
            "unterminated-command-substitution" "unterminated shell command substitution"
            start index
        | Some (ShellBacktick start) -> add_error accumulator
            "unterminated-string" "unterminated shell command substitution" start index
        | None -> ());
        index
      end else if (match terminator with Some (ShellBacktick _) -> true | _ -> false) &&
        Bytes.get source index = '`' then index + 1
      else if Bytes.get source index = '#' && not word_open then begin
      let finish = line_end source (index + 1) in
      add_comment accumulator source language options Line index finish;
      loop finish heredocs parentheses false
    end else if Bytes.get source index = '\'' then begin
      let finish, closed = shell_quote_end source index '\'' false in
      if not closed then add_error accumulator "unterminated-string"
        "unterminated shell single quote" index finish;
      command_position := false;
      loop finish heredocs parentheses true
    end else if Bytes.get source index = '"' then begin
      command_position := false;
      loop (double_quote index (depth + 1)) heredocs parentheses true
    end else if Bytes.get source index = '`' then begin
      command_position := false;
      loop (region (index + 1) (Some (ShellBacktick index)) (depth + 1))
        heredocs parentheses true
    end else if starts source index "$(" then begin
      command_position := false;
      loop (region (index + 2) (Some (ShellParenthesis index)) (depth + 1))
        heredocs parentheses true
    end else if starts source index "$'" &&
      (options.dialect = Bash53 || options.dialect = Zsh) then begin
      let finish, closed = shell_quote_end source (index + 1) '\'' true in
      if not closed then add_error accumulator "unterminated-string"
        "unterminated shell ANSI-C quoted string" (index + 1) finish;
      command_position := false;
      loop finish heredocs parentheses true
    end else if starts source index "<<<" then
      loop (index + 3) heredocs parentheses false
    else if starts source index "<<" then (match parse_heredoc source index with
      | Some (heredoc, finish) ->
        loop finish (heredoc :: heredocs) parentheses true
      | None -> loop (index + 1) heredocs parentheses false)
    else if (Bytes.get source index = '\r' || Bytes.get source index = '\n') && heredocs <> [] then
      (command_position := not (pattern_expected ());
      match consume_bodies (consume_newline source index) (List.rev heredocs) with
      | Some finish -> loop finish [] parentheses false | None -> Bytes.length source)
    else if Bytes.get source index = '\r' || Bytes.get source index = '\n' then begin
      command_position := not (pattern_expected ());
      loop (consume_newline source index) heredocs parentheses false
    end
    else if (match terminator with Some (ShellParenthesis _) -> true | _ -> false) &&
      Bytes.get source index = '(' then begin
      command_position := not (pattern_expected ());
      loop (index + 1) heredocs (parentheses + 1) false
    end
    else if (match terminator with Some (ShellParenthesis _) -> true | _ -> false) &&
      Bytes.get source index = ')' then begin
      if parentheses = 1 && pattern_expected () then begin
        (match !case_states with
        | CasePattern :: tail -> case_states := CaseBody :: tail
        | _ -> ());
        command_position := true;
        loop (index + 1) heredocs parentheses false
      end else
        let remaining = max 0 (parentheses - 1) in
        if remaining = 0 then index + 1
        else begin
          command_position := true;
          loop (index + 1) heredocs remaining false
        end
    end
    else if Bytes.get source index = ')' && pattern_expected () then begin
      (match !case_states with
      | CasePattern :: tail -> case_states := CaseBody :: tail
      | _ -> ());
      command_position := true;
      loop (index + 1) heredocs parentheses false
    end
    else if Bytes.get source index = ';' && case_body () &&
      (starts source index ";;" || starts source index ";&") then begin
      let width = if starts source index ";;&" then 3 else 2 in
      (match !case_states with
      | CaseBody :: tail -> case_states := CasePattern :: tail
      | _ -> ());
      command_position := false;
      loop (index + width) heredocs parentheses false
    end
    else if String.contains ";&|()" (Bytes.get source index) then begin
      command_position :=
        Bytes.get source index <> '|' || not (pattern_expected ());
      loop (index + 1) heredocs parentheses false
    end
    else if String.contains "<>" (Bytes.get source index) then
      loop (index + 1) heredocs parentheses false
    else if ascii_whitespace (Bytes.get source index) then
      loop (index + 1) heredocs parentheses false
    else if Bytes.get source index = '\\' then
      if starts source index "\\\r\n" then
        loop (index + 3) heredocs parentheses word_open
      else if index + 1 < Bytes.length source &&
        (Bytes.get source (index + 1) = '\r' || Bytes.get source (index + 1) = '\n')
      then loop (index + 2) heredocs parentheses word_open
      else begin
        command_position := false;
        loop (min (Bytes.length source) (index + 2)) heredocs parentheses true
      end
    else if not word_open &&
      let character = Bytes.get source index in
      (character >= 'a' && character <= 'z') ||
      (character >= 'A' && character <= 'Z') || character = '_'
    then begin
      let rec word_end cursor =
        if cursor < Bytes.length source then
          let character = Bytes.get source cursor in
          if (character >= 'a' && character <= 'z') ||
            (character >= 'A' && character <= 'Z') ||
            (character >= '0' && character <= '9') || character = '_'
          then word_end (cursor + 1) else cursor
        else cursor in
      let finish = word_end (index + 1) in
      let boundary = finish = Bytes.length source ||
        let character = Bytes.get source finish in
        ascii_whitespace character || String.contains ";&|()<>" character in
      let token = Bytes.sub_string source index (finish - index) in
      if boundary && token = "case" && !command_position then begin
        case_states := CaseAwaitIn :: !case_states;
        command_position := false
      end else if boundary && token = "in" &&
        (match !case_states with CaseAwaitIn :: _ -> true | _ -> false)
      then begin
        (match !case_states with
        | CaseAwaitIn :: tail -> case_states := CasePattern :: tail
        | _ -> ());
        command_position := false
      end else if boundary && token = "esac" &&
        (!command_position || pattern_expected ())
      then begin
        (match !case_states with _ :: tail -> case_states := tail | [] -> ());
        command_position := false
      end else
        command_position := !command_position &&
          finish < Bytes.length source && Bytes.get source finish = '=';
      loop finish heredocs parentheses true
    end
    else begin
      command_position := false;
      loop (index + 1) heredocs parentheses true
    end
    in loop index [] initial_parentheses false
  and double_quote start depth =
    let rec loop index =
      if index >= Bytes.length source then begin
        add_error accumulator "unterminated-string" "unterminated shell double quote"
          start index;
        index
      end else if Bytes.get source index = '\\' then
        loop (min (Bytes.length source) (index + 2))
      else if Bytes.get source index = '"' then index + 1
      else if starts source index "$(" then
        loop (region (index + 2) (Some (ShellParenthesis index)) (depth + 1))
      else if Bytes.get source index = '`' then
        loop (region (index + 1) (Some (ShellBacktick index)) (depth + 1))
      else loop (index + 1)
    in loop (start + 1)
  in ignore (region 0 None 0)

let scan_sql source language options accumulator =
  let rec quoted_end_sql quote backslash_escapes index =
    if index >= Bytes.length source then (index, false)
    else if Bytes.get source index = quote && index + 1 < Bytes.length source &&
      Bytes.get source (index + 1) = quote then
      quoted_end_sql quote backslash_escapes (index + 2)
    else if Bytes.get source index = quote then (index + 1, true)
    else if backslash_escapes && Bytes.get source index = '\\' then
      quoted_end_sql quote backslash_escapes (min (Bytes.length source) (index + 2))
    else quoted_end_sql quote backslash_escapes (index + 1) in
  let identifier_end start closing =
    let close = if Bytes.get source start = '[' then ']' else closing in
    let rec loop index =
      if index >= Bytes.length source then (index, false)
      else if Bytes.get source index = close && index + 1 < Bytes.length source &&
        Bytes.get source (index + 1) = close then loop (index + 2)
      else if Bytes.get source index = close then (index + 1, true)
      else loop (index + 1) in
    loop (start + 1) in
  let dollar_quote_end start =
    match find_from source (start + 1) "$" with
    | None -> None
    | Some second ->
      let valid =
        let result = ref true in
        if second > start + 1 then begin
          let first = Bytes.get source (start + 1) in
          if not ((first >= 'a' && first <= 'z') || (first >= 'A' && first <= 'Z') ||
            first = '_') then result := false
        end;
        for index = start + 2 to second - 1 do
          let character = Bytes.get source index in
          if not ((character >= 'a' && character <= 'z') ||
            (character >= 'A' && character <= 'Z') ||
            (character >= '0' && character <= '9') || character = '_') then result := false
        done;
        !result in
      if not valid then None else
      let delimiter = Bytes.sub_string source start (second - start + 1) in
      Some (match find_from source (second + 1) delimiter with
        | Some finish -> (finish + String.length delimiter, true)
        | None -> (Bytes.length source, false)) in
  let oracle_quote_end start =
    if start + 2 >= Bytes.length source || Bytes.get source (start + 1) <> '\'' then None
    else let opening = Bytes.get source (start + 2) in
      let closing = match opening with '[' -> ']' | '{' -> '}' | '(' -> ')' | '<' -> '>'
        | other -> other in
      let token = String.make 1 closing ^ "'" in
      Some (match find_from source (start + 3) token with
        | Some finish -> (finish + 2, true)
        | None -> (Bytes.length source, false)) in
  let mysql_dash_boundary index =
    index + 2 >= Bytes.length source ||
    let code = Char.code (Bytes.get source (index + 2)) in
    code <= 32 || code = 127 in
  let postgres_escape_string_start quote =
    quote > 0 && (Bytes.get source (quote - 1) = 'e' || Bytes.get source (quote - 1) = 'E') &&
    (quote = 1 || let previous = Bytes.get source (quote - 2) in
      not ((previous >= 'a' && previous <= 'z') || (previous >= 'A' && previous <= 'Z') ||
        (previous >= '0' && previous <= '9') || previous = '_' || previous = '$')) in
  let rec loop index =
    if index >= Bytes.length source then ()
    else if starts source index "--" &&
      (options.dialect <> MySql || mysql_dash_boundary index) then
      let finish = line_end source (index + 2) in
      add_comment accumulator source language options Line index finish; loop finish
    else if options.dialect = MySql && Bytes.get source index = '#' then let finish = line_end source (index + 1) in add_comment accumulator source language options Line index finish; loop finish
    else if starts source index "/*" then let finish, closed = block_end source index
      (options.dialect = PostgreSql || options.dialect = TSql) in
      add_comment accumulator source language options Block index finish;
      if not closed then add_error accumulator "unterminated-comment" "unterminated SQL block comment" index finish; loop finish
    else if Bytes.get source index = '\'' then
      let backslash_escapes = options.dialect = MySql ||
        (options.dialect = PostgreSql && postgres_escape_string_start index) in
      let finish, closed = quoted_end_sql '\'' backslash_escapes (index + 1) in
      if not closed then add_error accumulator "unterminated-string" "unterminated SQL string" index finish; loop finish
    else if Bytes.get source index = '"' || Bytes.get source index = '`' then
      let mysql_string = Bytes.get source index = '"' && options.dialect = MySql in
      let finish, closed = if mysql_string then quoted_end_sql '"' true (index + 1)
        else identifier_end index (Bytes.get source index) in
      if not closed then add_error accumulator
        (if mysql_string then "unterminated-string" else "unterminated-identifier")
        (if mysql_string then "unterminated MySQL quoted string"
          else "unterminated SQL quoted identifier") index finish;
      loop finish
    else if Bytes.get source index = '[' && options.dialect = TSql then
      let finish, closed = identifier_end index ']' in
      if not closed then add_error accumulator "unterminated-identifier"
        "unterminated T-SQL bracket identifier" index finish;
      loop finish
    else if Bytes.get source index = '$' && options.dialect = PostgreSql then
      (match dollar_quote_end index with
      | Some (finish, closed) ->
        if not closed then add_error accumulator "unterminated-string"
          "unterminated PostgreSQL dollar-quoted string" index finish;
        loop finish
      | None -> loop (index + 1))
    else if (Bytes.get source index = 'q' || Bytes.get source index = 'Q') &&
      options.dialect = Oracle then
      (match oracle_quote_end index with
      | Some (finish, closed) ->
        if not closed then add_error accumulator "unterminated-string"
          "unterminated Oracle q-quoted string" index finish;
        loop finish
      | None -> loop (index + 1))
    else loop (index + 1)
  in loop 0

let ascii_case_starts source index token =
  index + String.length token <= Bytes.length source &&
  lowercase (Bytes.sub_string source index (String.length token)) = lowercase token

let ascii_case_find source index token =
  let rec loop cursor =
    if cursor + String.length token > Bytes.length source then None
    else if ascii_case_starts source cursor token then Some cursor else loop (cursor + 1)
  in loop index

let php_open_tag source index =
  let length = Bytes.length source in
  if starts source index "<?=" then Some (index + 3)
  else if ascii_case_starts source index "<?php" &&
    (index + 5 >= length ||
     match Bytes.get source (index + 5) with
     | ' ' | '\t' | '\r' | '\n' -> true
     | _ -> false)
  then Some (index + 5) else None

let php_line_comment_end source index =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor >= length then cursor
    else match Bytes.get source cursor with
      | '\r' | '\n' -> cursor
      | _ -> if starts source cursor "?>" then cursor else loop (cursor + 1)
  in loop index

let php_block_kind source index =
  if starts source index "/**" && index + 3 < Bytes.length source &&
    (match Bytes.get source (index + 3) with
     | ' ' | '\t' | '\r' | '\n' -> true
     | _ -> false)
  then DocBlock else Block

let php_interpolation_end source brace =
  let length = Bytes.length source in
  let rec literal index quote =
    if index >= length || Bytes.get source index = quote then index
    else if Bytes.get source index = '\\' then literal (min length (index + 2)) quote
    else literal (index + 1) quote in
  let rec loop index depth =
    if index >= length then length
    else match Bytes.get source index with
      | '{' -> loop (index + 1) (depth + 1)
      | '}' -> if depth = 1 then index + 1 else loop (index + 1) (depth - 1)
      | ('\'' | '"' | '`') as quote -> loop (min length (literal (index + 1) quote + 1)) depth
      | '/' when starts source index "/*" ->
        let finish, _ = block_end source index false in loop finish depth
      | '/' when starts source index "//" ->
        loop (php_line_comment_end source (index + 2)) depth
      | '#' when not (starts source index "#[") ->
        loop (php_line_comment_end source (index + 1)) depth
      | _ -> loop (index + 1) depth
  in loop (brace + 1) 1

let php_label_start character =
  (character >= 'a' && character <= 'z') || (character >= 'A' && character <= 'Z') ||
  character = '_' || Char.code character >= 0x80

let php_label_continue character =
  php_label_start character || (character >= '0' && character <= '9')

let php_heredoc_header source start =
  let length = Bytes.length source in
  let rec blanks cursor =
    if cursor < length && (Bytes.get source cursor = ' ' || Bytes.get source cursor = '\t')
    then blanks (cursor + 1) else cursor in
  let opened = blanks (start + 3) in
  let quote =
    if opened < length && (Bytes.get source opened = '\'' || Bytes.get source opened = '"')
    then Some (Bytes.get source opened) else None in
  let label_start = match quote with Some _ -> opened + 1 | None -> opened in
  if label_start >= length || not (php_label_start (Bytes.get source label_start)) then None
  else
    let rec label cursor =
      if cursor < length && php_label_continue (Bytes.get source cursor)
      then label (cursor + 1) else cursor in
    let label_end = label label_start in
    let name = Bytes.sub_string source label_start (label_end - label_start) in
    let after = match quote with
      | None -> Some label_end
      | Some quote ->
        if label_end < length && Bytes.get source label_end = quote
        then Some (label_end + 1) else None in
    match after with
    | None -> None
    | Some after ->
      if after < length && (Bytes.get source after = '\r' || Bytes.get source after = '\n')
      then Some (name, consume_newline source after, quote = Some '\'')
      else None

let php_heredoc_end source body name =
  let length = Bytes.length source in
  let width = String.length name in
  let rec line index =
    let rec blanks cursor =
      if cursor < length && (Bytes.get source cursor = ' ' || Bytes.get source cursor = '\t')
      then blanks (cursor + 1) else cursor in
    let cursor = blanks index in
    if starts source cursor name &&
      (cursor + width >= length || not (php_label_continue (Bytes.get source (cursor + width))))
    then Some (cursor + width)
    else
      let finish = line_end source index in
      if finish >= length then None else line (consume_newline source finish)
  in line body

let scan_php_quoted source accumulator start =
  let length = Bytes.length source in
  let quote = Bytes.get source start in
  let interpolates = quote <> '\'' in
  let rec loop index =
    if index >= length then begin
      add_error accumulator "unterminated-string"
        (match quote with
         | '\'' -> "unterminated PHP single-quoted string"
         | '"' -> "unterminated PHP double-quoted string"
         | _ -> "unterminated PHP backtick string") start index;
      index
    end
    else if Bytes.get source index = '\\' then loop (min length (index + 2))
    else if Bytes.get source index = quote then index + 1
    else if interpolates && Bytes.get source index = '{' &&
      index + 1 < length && Bytes.get source (index + 1) = '$'
    then loop (php_interpolation_end source index)
    else if interpolates && Bytes.get source index = '$' &&
      index + 1 < length && Bytes.get source (index + 1) = '{'
    then loop (php_interpolation_end source (index + 1))
    else loop (index + 1)
  in loop (start + 1)

let scan_php_heredoc source accumulator start =
  match php_heredoc_header source start with
  | None -> start + 1
  | Some (name, body, nowdoc) ->
    (match php_heredoc_end source body name with
     | Some finish -> finish
     | None ->
       add_error accumulator "unterminated-string"
         (if nowdoc then "unterminated PHP nowdoc" else "unterminated PHP heredoc")
         start (Bytes.length source);
       Bytes.length source)

let scan_php_code source language options accumulator start =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then index
    else if starts source index "?>" then
      let finish = index + 2 in
      if finish < length && (Bytes.get source finish = '\r' || Bytes.get source finish = '\n')
      then consume_newline source finish else finish
    else if starts source index "//" then
      let finish = php_line_comment_end source (index + 2) in
      add_comment accumulator source language options Line index finish;
      loop finish
    else if starts source index "/*" then begin
      let finish, closed = block_end source index false in
      add_comment accumulator source language options (php_block_kind source index) index finish;
      if not closed then
        add_error accumulator "unterminated-comment" "unterminated PHP block comment" index finish;
      loop finish
    end
    else if starts source index "#[" then loop (index + 1)
    else if Bytes.get source index = '#' then
      let finish = php_line_comment_end source (index + 1) in
      add_comment accumulator source language options Line index finish;
      loop finish
    else match Bytes.get source index with
      | '\'' | '"' | '`' -> loop (scan_php_quoted source accumulator index)
      | '<' when starts source index "<<<" ->
        loop (scan_php_heredoc source accumulator index)
      | _ -> loop (index + 1)
  in loop start

let scan_php source language options accumulator =
  let length = Bytes.length source in
  let rec html index =
    if index >= length then ()
    else match Bytes.get source index with
      | '<' -> (match php_open_tag source index with
        | Some code -> html (scan_php_code source language options accumulator code)
        | None -> html (index + 1))
      | '\r' | '\n' -> html (consume_newline source index)
      | _ -> html (index + 1)
  in
  if starts source 0 "#!" then begin
    let finish = line_end source 2 in
    add_comment accumulator source language options Line 0 finish;
    html finish
  end else html 0

type ruby_state = RubyBegin | RubyArgument | RubyEnd | RubyFname

type ruby_percent = {
  percent_form : char;
  percent_open : char;
  percent_close : char;
  percent_content : int;
  percent_interpolates : bool;
}

type ruby_heredoc = {
  heredoc_operator : int;
  heredoc_label : string;
  heredoc_indented : bool;
  heredoc_interpolates : bool;
}

let ruby_identifier_start character =
  (character >= 'a' && character <= 'z') || (character >= 'A' && character <= 'Z') ||
  character = '_' || Char.code character land 0x80 <> 0

let ruby_identifier_continue character =
  ruby_identifier_start character || (character >= '0' && character <= '9')

let ruby_digit character = character >= '0' && character <= '9'

let ruby_alphanumeric character =
  (character >= 'a' && character <= 'z') || (character >= 'A' && character <= 'Z') ||
  ruby_digit character

let ruby_is_space = function ' ' | '\t' | '\011' | '\012' -> true | _ -> false

let ruby_identifier_end source index =
  let rec loop cursor =
    if cursor < Bytes.length source && ruby_identifier_continue (Bytes.get source cursor)
    then loop (cursor + 1) else cursor
  in loop index

let ruby_word_end source index =
  let finish = ruby_identifier_end source (index + 1) in
  if finish < Bytes.length source &&
    (Bytes.get source finish = '?' || Bytes.get source finish = '!') &&
    not (finish + 1 < Bytes.length source && Bytes.get source (finish + 1) = '=')
  then finish + 1 else finish

let ruby_number_end source index =
  let rec loop cursor =
    let finish = ruby_identifier_end source cursor in
    if finish + 1 < Bytes.length source && Bytes.get source finish = '.' &&
      ruby_digit (Bytes.get source (finish + 1))
    then loop (finish + 1) else finish
  in loop index

let ruby_state_after_word token =
  match token with
  | "end" | "self" | "nil" | "true" | "false" | "redo" | "retry" | "__FILE__"
  | "__LINE__" | "__ENCODING__" | "def" | "class" | "module" -> RubyEnd
  | "alias" | "undef" -> RubyFname
  | "if" | "unless" | "while" | "until" | "case" | "when" | "in" | "and" | "or"
  | "return" | "break" | "next" | "then" | "do" | "else" | "elsif" | "begin"
  | "ensure" | "rescue" | "for" -> RubyBegin
  | _ -> RubyArgument

let ruby_literal_opens state space_seen source index =
  match state with
  | RubyBegin -> true
  | RubyEnd | RubyFname -> false
  | RubyArgument ->
    space_seen && index + 1 < Bytes.length source &&
    (let byte = Bytes.get source (index + 1) in
     byte <> '=' && not (ruby_is_space byte) && byte <> '\r' && byte <> '\n')

let ruby_heredoc_may_open state space_seen =
  match state with
  | RubyBegin -> true | RubyArgument -> space_seen | RubyEnd | RubyFname -> false

let ruby_percent_opens state space_seen source index form =
  (state = RubyFname && form = 's') || ruby_literal_opens state space_seen source index

let ruby_at_line_start source index =
  if index = 0 || index = byte_order_mark_width source then true
  else match Bytes.get source (index - 1) with
    | '\n' -> true
    | '\r' -> not (index < Bytes.length source && Bytes.get source index = '\n')
    | _ -> false

let ruby_word_boundary source index =
  index >= Bytes.length source ||
  (let byte = Bytes.get source index in
   ruby_is_space byte || byte = '\r' || byte = '\n')

let ruby_embedded_document source index =
  starts source index "=begin" && ruby_word_boundary source (index + 6)

let ruby_embedded_document_end source start =
  let rec loop index =
    if index >= Bytes.length source then (Bytes.length source, false)
    else
      let next = consume_newline source index in
      if starts source next "=end" && ruby_word_boundary source (next + 4)
      then (line_end source (next + 4), true)
      else loop (line_end source next)
  in loop (line_end source start)

let ruby_data_marker source index =
  starts source index "__END__" &&
  (index + 7 >= Bytes.length source ||
   (let byte = Bytes.get source (index + 7) in byte = '\r' || byte = '\n'))

let ruby_symbol_operator = function
  | '+' | '-' | '*' | '/' | '%' | '<' | '>' | '=' | '!' | '~' | '^' | '&' | '|'
  | '[' | ']' | '@' -> true
  | _ -> false

let ruby_symbol_head character =
  ruby_identifier_start character || character = '@' || character = '$' ||
  ruby_symbol_operator character

let ruby_global_end source index =
  if index + 1 >= Bytes.length source then index + 1 else
  let byte = Bytes.get source (index + 1) in
  if ruby_identifier_start byte then ruby_identifier_end source (index + 2)
  else if ruby_digit byte then
    (let rec loop cursor =
       if cursor < Bytes.length source && ruby_digit (Bytes.get source cursor)
       then loop (cursor + 1) else cursor
     in loop (index + 2))
  else if byte = '-' then min (Bytes.length source) (index + 3)
  else if String.contains "~*$?!@/\\;,.=:<>\"&`'+" byte then index + 2
  else index + 1

let ruby_at_variable_end source index =
  let cursor =
    if index + 1 < Bytes.length source && Bytes.get source (index + 1) = '@'
    then index + 2 else index + 1 in
  ruby_identifier_end source cursor

let ruby_symbol_end source index =
  let cursor = index + 1 in
  if cursor >= Bytes.length source then cursor
  else match Bytes.get source cursor with
    | '$' -> ruby_global_end source cursor
    | '@' -> ruby_at_variable_end source cursor
    | byte when ruby_identifier_start byte -> ruby_word_end source cursor
    | _ ->
      let rec loop probe =
        if probe < Bytes.length source && ruby_symbol_operator (Bytes.get source probe)
        then loop (probe + 1) else probe
      in loop cursor

let ruby_character_width byte =
  let code = Char.code byte in
  if code >= 0xf0 && code <= 0xf7 then 4
  else if code >= 0xe0 && code <= 0xef then 3
  else if code >= 0xc0 && code <= 0xdf then 2
  else 1

let ruby_character_literal_end source question =
  let index = question + 1 in
  if index >= Bytes.length source then None else
  let byte = Bytes.get source index in
  if ruby_is_space byte || byte = '\r' || byte = '\n' then None
  else if Char.code byte land 0x80 <> 0 then
    Some (min (Bytes.length source) (index + ruby_character_width byte))
  else if byte = '\\' then
    (if index + 2 < Bytes.length source && Bytes.get source (index + 1) = 'u' &&
       Bytes.get source (index + 2) = '{'
     then
       let rec loop cursor =
         if cursor < Bytes.length source && Bytes.get source cursor <> '}'
         then loop (cursor + 1) else min (Bytes.length source) (cursor + 1)
       in Some (loop (index + 3))
     else Some (min (Bytes.length source) (index + 2)))
  else if ruby_identifier_continue byte && index + 1 < Bytes.length source &&
    ruby_identifier_continue (Bytes.get source (index + 1))
  then None
  else Some (index + 1)

let ruby_regexp_flags_end source index =
  let rec loop cursor =
    if cursor < Bytes.length source &&
      (let byte = Bytes.get source cursor in
       (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z'))
    then loop (cursor + 1) else cursor
  in loop index

let ruby_percent_header source start =
  if start + 1 >= Bytes.length source then None else
  let first = Bytes.get source (start + 1) in
  let header =
    if ruby_alphanumeric first then
      (if not (String.contains "qQwWiIsrx" first) then None
       else if start + 2 >= Bytes.length source then None
       else Some (first, Bytes.get source (start + 2), start + 3))
    else Some ('Q', first, start + 2) in
  match header with
  | None -> None
  | Some (form, delimiter, content) ->
    if ruby_alphanumeric delimiter || Char.code delimiter land 0x80 <> 0 then None
    else
      let close = match delimiter with
        | '(' -> ')' | '[' -> ']' | '{' -> '}' | '<' -> '>' | other -> other in
      Some { percent_form = form; percent_open = delimiter; percent_close = close;
             percent_content = content;
             percent_interpolates = String.contains "QWIrx" form }

let ruby_heredoc_header source index =
  let cursor = index + 2 in
  let indented = cursor < Bytes.length source &&
    (Bytes.get source cursor = '-' || Bytes.get source cursor = '~') in
  let cursor = if indented then cursor + 1 else cursor in
  let opener =
    if cursor >= Bytes.length source then `Absent
    else match Bytes.get source cursor with
      | ('\'' | '"' | '`') as quote -> `Quoted quote
      | byte when ruby_identifier_continue byte -> `Bare
      | _ -> `Absent in
  match opener with
  | `Absent -> None
  | `Quoted quote ->
    let start = cursor + 1 in
    let rec loop finish =
      if finish >= Bytes.length source then None
      else match Bytes.get source finish with
        | '\r' | '\n' -> None
        | byte when byte = quote ->
          Some (Bytes.sub_string source start (finish - start), finish + 1)
        | _ -> loop (finish + 1) in
    (match loop start with
     | None -> None
     | Some (label, finish) ->
       Some ({ heredoc_operator = index; heredoc_label = label;
               heredoc_indented = indented; heredoc_interpolates = quote <> '\'' }, finish))
  | `Bare ->
    let finish = ruby_identifier_end source (cursor + 1) in
    Some ({ heredoc_operator = index;
            heredoc_label = Bytes.sub_string source cursor (finish - cursor);
            heredoc_indented = indented; heredoc_interpolates = true }, finish)

let ruby_heredoc_terminates source index heredoc =
  let rec skip probe =
    if heredoc.heredoc_indented && probe < Bytes.length source &&
      ruby_is_space (Bytes.get source probe)
    then skip (probe + 1) else probe in
  let probe = skip index in
  let width = String.length heredoc.heredoc_label in
  starts source probe heredoc.heredoc_label &&
  (probe + width >= Bytes.length source ||
   (let byte = Bytes.get source (probe + width) in byte = '\r' || byte = '\n'))

let rec ruby_take count items =
  if count <= 0 then []
  else match items with [] -> [] | head :: tail -> head :: ruby_take (count - 1) tail

let scan_ruby source language options accumulator =
  let length = Bytes.length source in
  let pending = ref [] in
  let pending_push heredoc = pending := !pending @ [heredoc] in
  let pending_take () = let opened = !pending in pending := []; opened in
  let rec code index interpolation depth =
    if depth > 256 then begin
      add_error accumulator "nesting-limit" "Ruby lexical nesting limit exceeded" index index;
      length
    end else
    let base = List.length !pending in
    let rec loop index state space_seen braces =
      if index >= length then begin
        (match List.nth_opt !pending base with
         | Some heredoc ->
           add_error accumulator "unterminated-heredoc"
             "unterminated Ruby here document" heredoc.heredoc_operator length;
           pending := ruby_take base !pending
         | None -> ());
        if interpolation then
          add_error accumulator "unterminated-interpolation"
            "unterminated Ruby interpolation" index index;
        index
      end else
      match Bytes.get source index with
      | '#' ->
        let finish = line_end source (index + 1) in
        add_comment accumulator source language options Line index finish;
        loop finish state space_seen braces
      | '=' when ruby_at_line_start source index && ruby_embedded_document source index ->
        let finish, closed = ruby_embedded_document_end source index in
        add_comment accumulator source language options Block index finish;
        if not closed then add_error accumulator "unterminated-comment"
          "unterminated Ruby embedded document" index finish;
        loop finish RubyBegin false braces
      | '_' when ruby_at_line_start source index && ruby_data_marker source index ->
        loop length state space_seen braces
      | '\r' | '\n' ->
        let next = consume_newline source index in
        (match pending_take () with
         | [] -> loop next RubyBegin false braces
         | opened ->
           (match bodies next opened (depth + 1) with
            | Some finish -> loop finish RubyBegin false braces
            | None -> loop length state space_seen braces))
      | '\'' -> loop (string index false depth) RubyEnd false braces
      | '"' | '`' -> loop (string index true depth) RubyEnd false braces
      | ':' when starts source index "::" -> loop (index + 2) RubyEnd false braces
      | ':' when index + 1 < length &&
          (Bytes.get source (index + 1) = '\'' || Bytes.get source (index + 1) = '"') ->
        loop (string (index + 1) (Bytes.get source (index + 1) = '"') depth)
          RubyEnd false braces
      | ':' when index + 1 < length && ruby_symbol_head (Bytes.get source (index + 1)) ->
        loop (ruby_symbol_end source index) RubyEnd false braces
      | '?' ->
        (match ruby_character_literal_end source index with
         | Some finish when state <> RubyEnd && state <> RubyFname ->
           loop finish RubyEnd false braces
         | _ -> loop (index + 1) RubyBegin false braces)
      | '%' ->
        (match ruby_percent_header source index with
         | Some literal
           when ruby_percent_opens state space_seen source index literal.percent_form ->
           let next_state =
             if state = RubyFname && literal.percent_form = 's' then RubyFname else RubyEnd in
           loop (percent index literal depth) next_state false braces
         | _ -> loop (index + 1) RubyBegin false braces)
      | '/' ->
        if ruby_literal_opens state space_seen source index
        then loop (regexp index depth) RubyEnd false braces
        else loop (index + 1) RubyBegin false braces
      | '<' when starts source index "<<" ->
        (match ruby_heredoc_header source index with
         | Some (heredoc, finish) when ruby_heredoc_may_open state space_seen ->
           pending_push heredoc; loop finish RubyEnd false braces
         | _ -> loop (index + 2) RubyBegin false braces)
      | '$' -> loop (ruby_global_end source index) RubyEnd false braces
      | '@' -> loop (ruby_at_variable_end source index) RubyEnd false braces
      | '{' -> loop (index + 1) RubyBegin false (braces + 1)
      | '}' ->
        if interpolation && braces = 1 then index + 1
        else loop (index + 1) RubyEnd false
          (if interpolation then braces - 1 else braces)
      | '(' | '[' -> loop (index + 1) RubyBegin false braces
      | ')' | ']' -> loop (index + 1) RubyEnd false braces
      | '.' -> loop (index + 1) RubyEnd false braces
      | '\\' when index + 1 < length &&
          (Bytes.get source (index + 1) = '\r' || Bytes.get source (index + 1) = '\n') ->
        loop (consume_newline source (index + 1)) state true braces
      | '\\' -> loop (min length (index + 2)) RubyEnd false braces
      | byte when ruby_digit byte ->
        loop (ruby_number_end source index) RubyEnd false braces
      | byte when ruby_identifier_start byte ->
        let finish = ruby_word_end source index in
        loop finish (ruby_state_after_word (Bytes.sub_string source index (finish - index)))
          false braces
      | byte when ruby_is_space byte -> loop (index + 1) state true braces
      | _ -> loop (index + 1) RubyBegin false braces
    in loop index RubyBegin false (if interpolation then 1 else 0)

  and string start interpolates depth =
    let quote = Bytes.get source start in
    let rec loop index =
      if index >= length then begin
        add_error accumulator "unterminated-string"
          (match quote with
           | '\'' -> "unterminated Ruby single-quoted string"
           | '"' -> "unterminated Ruby double-quoted string"
           | _ -> "unterminated Ruby backtick string")
          start index;
        index
      end
      else if Bytes.get source index = '\\' then loop (min length (index + 2))
      else if Bytes.get source index = quote then index + 1
      else if interpolates && starts source index "#{" then
        loop (code (index + 2) true (depth + 1))
      else loop (index + 1)
    in loop (start + 1)

  and regexp start depth =
    let rec loop index in_class =
      if index >= length then begin
        add_error accumulator "unterminated-string"
          "unterminated Ruby regular expression" start index;
        index
      end
      else match Bytes.get source index with
        | '\\' -> loop (min length (index + 2)) in_class
        | '[' -> loop (index + 1) true
        | ']' -> loop (index + 1) false
        | '/' when not in_class -> ruby_regexp_flags_end source (index + 1)
        | '#' when starts source index "#{" -> loop (code (index + 2) true (depth + 1)) in_class
        | _ -> loop (index + 1) in_class
    in loop (start + 1) false

  and percent start literal depth =
    let rec loop index nesting =
      if index >= length then begin
        add_error accumulator "unterminated-string"
          "unterminated Ruby percent literal" start index;
        index
      end
      else if Bytes.get source index = '\\' then loop (min length (index + 2)) nesting
      else if literal.percent_interpolates && starts source index "#{" then
        loop (code (index + 2) true (depth + 1)) nesting
      else if literal.percent_open <> literal.percent_close &&
        Bytes.get source index = literal.percent_open
      then loop (index + 1) (nesting + 1)
      else if Bytes.get source index = literal.percent_close then
        (if nesting = 1 then
           (if literal.percent_form = 'r' then ruby_regexp_flags_end source (index + 1)
            else index + 1)
         else loop (index + 1) (nesting - 1))
      else loop (index + 1) nesting
    in loop literal.percent_content 1

  and bodies index heredocs depth =
    match heredocs with
    | [] -> Some index
    | heredoc :: tail ->
      (match body index heredoc depth with
       | Some finish -> bodies finish tail depth
       | None ->
         add_error accumulator "unterminated-heredoc" "unterminated Ruby here document"
           heredoc.heredoc_operator length;
         None)

  and body index heredoc depth =
    let rec line index =
      if index >= length then None
      else if ruby_heredoc_terminates source index heredoc then
        Some (min length (consume_newline source (line_end source index)))
      else
        let rec content cursor =
          if cursor >= length then cursor
          else match Bytes.get source cursor with
            | '\r' | '\n' -> cursor
            | '\\' when heredoc.heredoc_interpolates ->
              content (if starts source cursor "\\\r\n" then cursor + 3
                       else min length (cursor + 2))
            | '#' when heredoc.heredoc_interpolates && starts source cursor "#{" ->
              content (code (cursor + 2) true (depth + 1))
            | _ -> content (cursor + 1) in
        let finish = content index in
        if finish >= length then None
        else
          let next = consume_newline source finish in
          (match pending_take () with
           | [] -> line next
           | opened ->
             (match bodies next opened (depth + 1) with
              | Some resume -> line resume
              | None -> None))
    in line index
  in ignore (code 0 false 0)

let vue_script_language lang =
  match Option.map String.lowercase_ascii lang with
  | None | Some "js" | Some "javascript" -> Some (JavaScript, Standard)
  | Some "jsx" -> Some (JavaScript, Jsx)
  | Some "ts" | Some "typescript" -> Some (TypeScript, Standard)
  | Some "tsx" -> Some (TypeScript, Tsx)
  | Some _ -> None

let vue_style_language lang =
  match Option.map String.lowercase_ascii lang with
  | None | Some "css" -> Some (Css, Standard)
  | Some "scss" -> Some (Css, Scss)
  | Some "sass" -> Some (Css, Sass)
  | Some _ -> None

let haskell_symbol_width code index =
  let byte = Bytes.get code index in
  if Char.code byte < 128 then
    if String.contains "!#$%&*+./<=>?@\\^|-~:" byte then 1 else 0
  else
    let decoded = Bytes.get_utf_8_uchar code index in
    if not (Uchar.utf_decode_is_valid decoded) then 0
    else match Uucp.Gc.general_category (Uchar.utf_decode_uchar decoded) with
    | `Pc | `Pd | `Ps | `Pe | `Pi | `Pf | `Po | `Sm | `Sc | `Sk | `So ->
      Uchar.utf_decode_length decoded
    | _ -> 0

let unquote_flag inner =
  let len = String.length inner in
  if not (String.contains inner '\\') then inner
  else
    let result = Buffer.create len in
    let rec consume i =
      if i = len then Buffer.contents result
      else if inner.[i] <> '\\' then (Buffer.add_char result inner.[i]; consume (i + 1))
      else if i + 1 = len then inner
      else match inner.[i + 1] with
        | '&' -> consume (i + 2)
        | 'x' -> number 16 (i + 2) (i + 2) 0
        | 'o' -> number 8 (i + 2) (i + 2) 0
        | '0'..'9' -> number 10 (i + 1) (i + 1) 0
        | _ -> gap (i + 1) (i + 1)
    and gap start i =
      if i >= len then inner
      else if i > start && inner.[i] = '\\' then consume (i + 1)
      else
        let c = String.get_utf_8_uchar inner i in
        if unicode_whitespace (Uchar.to_int (Uchar.utf_decode_uchar c)) then
          gap start (i + Uchar.utf_decode_length c)
        else inner
    and number base start i n =
      if n > 127 then inner
      else match if i < len then hex_digit inner.[i] else None with
        | Some d when d < base -> number base start (i + 1) (n * base + d)
        | _ when i = start -> inner
        | _ -> Buffer.add_char result (Char.chr n); consume i in
    consume 0

let ghc_argument = function
      "-#include" | "-H" | "-ddump-file-prefix" | "-dep-makefile" | "-dep-suffix"
      | "-dinline-check" | "-drule-check" | "-dumpdir" | "-dylib-install-name" | "-dynhisuf"
      | "-dynload" | "-dyno" | "-dynohi" | "-dynosuf" | "-exclude-module"
      | "-fblock-layout-weights" | "-ffrontend-opt" | "-fghci-browser-host"
      | "-fghci-browser-playwright-browser-type" | "-fghci-browser-playwright-launch-opts"
      | "-fghci-browser-puppeteer-launch-opts" | "-fplugin" | "-fplugin-library"
      | "-fplugin-opt" | "-fprof-callers" | "-framework" | "-framework-path" | "-ghci-script"
      | "-ghcversion-file" | "-haddock-opts" | "-hcsuf" | "-hidir" | "-hiedir" | "-hiesuf"
      | "-hisuf" | "-hpcdir" | "-instantiated-with" | "-interactive-print" | "-jsem" | "-l"
      | "-main-is" | "-o" | "-odir" | "-ohi" | "-optCmmP" | "-optF" | "-optJSP" | "-optL"
      | "-optP" | "-opta" | "-optc" | "-optcxx" | "-opti" | "-optl" | "-optlas" | "-optlc"
      | "-optlm" | "-optlo" | "-optwindres" | "-osuf" | "-outputdir" | "-pgmCmmP" | "-pgmF"
      | "-pgmJSP" | "-pgmL" | "-pgmP" | "-pgma" | "-pgmar" | "-pgmc" | "-pgmcxx" | "-pgmi"
      | "-pgminstall_name_tool" | "-pgml" | "-pgmlas" | "-pgmlc" | "-pgmlm" | "-pgmlo"
      | "-pgmotool" | "-pgmranlib" | "-pgms" | "-pgmwindres" | "-stubdir"
      | "-this-component-id" | "-tmpdir" | "-with-rtsopts"
      -> true
  | _ -> false

let haskell_line_marker source start finish =
  let digit i = i < finish && match Bytes.get source i with '0'..'9' -> true | _ -> false in
  let rec loop i =
    i + 2 < finish &&
    ((Bytes.get source i = '\n' && Bytes.get source (i + 1) = '#' &&
      (digit (i + 2) || (Bytes.get source (i + 2) = ' ' && digit (i + 3)) ||
       (i + 6 <= finish && starts source (i + 2) "line")))
     || loop (i + 1)) in
  loop start

let scan_haskell_mode source language options ending ambiguous multiline_strings mode accumulator =
  let size = Bytes.length source in
  let error code message start = add_error accumulator code message start size in
  match Literate.project source options.dialect with
  | Error start ->
    error "lexical-ambiguity" "unmatched literate Haskell code delimiter" start
  | Ok (code, mask) ->
    let at = Bytes.get code and has = starts code in
    let add kind start finish =
      let literate_gaps = Literate.gaps mask start finish in
      add_comment ~literate_gaps accumulator source language options kind start finish in
    let rec skip predicate i =
      if i < size && predicate (at i) then skip predicate (i + 1) else i in
    let alnum = function '0'..'9' | 'a'..'z' | 'A'..'Z' -> true | _ -> false in
    let identifier c = alnum c || c = '_' || c = '\'' in
    let rec word_end i =
      if i >= size then i
      else if identifier (at i) then word_end (i + 1)
      else if Char.code (at i) < 128 then i
      else
        let decoded = Bytes.get_utf_8_uchar code i in
        match Uucp.Gc.general_category (Uchar.utf_decode_uchar decoded) with
        | `Ll | `Lu | `Lt | `Lm | `Lo | `Mn | `Mc | `Me | `Nd | `Nl | `No ->
          word_end (i + Uchar.utf_decode_length decoded)
        | _ -> i in
    let rec gap_end i =
      if i >= size then i
      else
        let decoded = Bytes.get_utf_8_uchar code i in
        if unicode_whitespace (Uchar.to_int (Uchar.utf_decode_uchar decoded)) then
          gap_end (i + Uchar.utf_decode_length decoded)
        else i in
    let multiline = ref multiline_strings in
    let quoted start =
      let delimiter = if !multiline && has start "\"\"\"" then "\"\"\"" else "\"" in
      let width = String.length delimiter in
      let rec read i =
        if i >= size then None
        else if has i delimiter then Some (i + width)
        else match at i with
          | '\\' when i + 2 < size && at (i + 1) = '^' && at (i + 2) >= '@' && at (i + 2) <= '_' ->
            read (i + 3)
          | '\\' ->
            let after = gap_end (i + 1) in
            if after = i + 1 then read (i + 2)
            else if has after "\\" then read (after + 1) else None
          | ('\r' | '\n' | '\012') when width = 1 -> None
          | _ -> read (i + 1)
      in read (start + width) in
    let character start =
      let i = start + 1 in
      if i >= size then i
      else
        let closing =
          if at i <> '\\' then i + Uchar.utf_decode_length (Bytes.get_utf_8_uchar code i)
          else if i + 1 < size && alnum (at (i + 1)) then skip alnum (i + 1)
          else if has (i + 1) "^" then i + 3 else i + 2 in
        if has closing "'" then closing + 1 else i in
    let rec pragma i =
      if i >= size then None
      else if has i "#-}" then Some (i + 3)
      else if at i = '"' then (match quoted i with None -> None | Some j -> pragma j)
      else pragma (i + 1) in
    let rec nested i depth =
      if i >= size then None
      else if has i "{-" then nested (i + 2) (depth + 1)
      else if has i "-}" then
        if depth = 1 then Some (i + 2) else nested (i + 2) (depth - 1)
      else nested (i + 1) depth in
    let template_quotes = ref (mode = `Template) in
    let quasi_quotes = ref (if mode = `List then Some false else None) in
    let pending_argument = ref false in
    let extension flag =
      if !pending_argument then (pending_argument := false; None)
      else if ghc_argument flag then (pending_argument := true; None)
      else if String.starts_with ~prefix:"-X" flag then Some (String.sub flag 2 (String.length flag - 2))
      else None in
    let read_extensions start finish =
      let limit = finish - 3 in
      let whitespace c = ascii_whitespace c || c = '\011' in
      let header = skip whitespace (start + 3) in
      let first = skip whitespace (skip (fun c -> not (whitespace c)) header) in
      let list = first < limit && at first = '[' in
      let separator c = whitespace c || (list && String.contains "[]," c) in
      let rec argument_end i =
        if i >= limit || separator (at i) then i
        else if at i = '"' then
          (match quoted i with Some j when j <= limit -> argument_end j | _ -> limit)
        else argument_end (i + 1) in
      let rec arguments acc i =
        let first = skip separator i in
        if first >= limit then List.rev acc
        else
          let last = argument_end first in
          let word =
            if last >= first + 2 && at first = '"' && at (last - 1) = '"' then
              unquote_flag (Bytes.sub_string code (first + 1) (last - first - 2))
            else Bytes.sub_string code first (last - first) in
          arguments (word :: acc) last in
      let names = match arguments [] (start + 3) with
        | name :: names when String.uppercase_ascii name = "LANGUAGE" ->
          List.concat_map (String.split_on_char ',') names
          |> List.filter_map (function "" -> None | name -> extension ("-X" ^ name))
        | name :: flags when List.mem (String.uppercase_ascii name) ["OPTIONS"; "OPTIONS_GHC"] ->
          List.filter_map extension flags
        | _ -> [] in
      List.iter (function
          | "TemplateHaskell" | "TemplateHaskellQuotes" -> template_quotes := true
          | "NoTemplateHaskellQuotes" -> template_quotes := false
          | "QuasiQuotes" -> quasi_quotes := Some true
          | "NoQuasiQuotes" -> quasi_quotes := Some false
          | "MultilineStrings" -> multiline := true
          | "NoMultilineStrings" -> multiline := false
          | _ -> ()) names in
    let quasiquote i =
      let lead = function 'A'..'Z' | 'a'..'z' | '_' | '\128'..'\255' -> true | _ -> false in
      if i >= size || not (lead (at i)) then None
      else
        let bar = skip (fun c -> identifier c || c = '.' || lead c) i in
        if has bar "|" then Some (bar + 1) else None in
    let rec operator i dashes =
      if i >= size then i, dashes
      else match haskell_symbol_width code i with
        | 0 -> i, dashes
        | n -> operator (i + n) (dashes && at i = '-') in
    let horizontal = function ' ' | '\t' -> true | _ -> false in
    let kind block header continuing start body finish =
      let rec first i = if i < finish && ascii_whitespace (at i) then first (i + 1) else i in
      let text = first (start + 2) in
      let doc = first body in
      if has start "{-#" || has start "{-@" || (block && haskell_line_marker code body finish) || (header &&
        ((block && (has text "cabal:" || has text "project:")) ||
          (has text "stack" && text + 5 < finish && ascii_whitespace (at (text + 5)))))
      then LoadBearing
      else if continuing || (doc < finish && String.contains "|^$*" (at doc))
      then if block then DocBlock else DocLine
      else if block then Block else Line in
    let brackets = ref [] in
    let open_bracket start quote = brackets := (start, quote) :: !brackets in
    let rec scan header continuing pos =
      if pos >= size then
        (match List.rev !brackets with
         | [] -> ()
         | (start, _) :: _ -> error "lexical-ambiguity" "uncertain Haskell quotation boundary" start)
      else if has pos "{-" then
        (match if has pos "{-#" then pragma (pos + 3) else nested (pos + 2) 1 with
         | None -> error "unterminated-comment" "unterminated Haskell block comment" pos
         | Some finish ->
           if header && has pos "{-#" then read_extensions pos finish;
           add (kind true header false pos (pos + 2) finish) pos finish;
           scan header false finish)
      else if ascii_whitespace (at pos) then scan header false (pos + 1)
      else match at pos with
      | '"' ->
        (match quoted pos with
         | None -> error "unterminated-string" "unterminated Haskell string" pos
         | Some finish -> scan false false finish)
      | '\'' -> scan false false (character pos)
      | ']' ->
        (match !brackets with
         | (start, quote) :: rest when not quote || (pos > start + 3 && at (pos - 1) = '|') ->
           brackets := rest
         | _ -> ());
        scan false false (pos + 1)
      | '[' ->
        (match quasiquote (pos + 1) with
         | None ->
           if !brackets <> [] then open_bracket pos false;
           scan false false (pos + 1)
         | Some body ->
           let named = body = pos + 3 && String.contains "edpt" (at (pos + 1)) in
           if named && !template_quotes then (open_bracket pos true; scan false false body)
           else if !quasi_quotes = Some false then (open_bracket pos false; scan false false (pos + 1))
           else begin
             ambiguous := true;
             match find_from code body "|]" with
             | None when !quasi_quotes = None && Bytes.contains_from code body ']' ->
               quasi_quotes := Some false;
               open_bracket pos false;
               scan false false (pos + 1)
             | None ->
               ambiguous := false;
               error "lexical-ambiguity" "uncertain Haskell quotation boundary" pos
             | Some closing -> scan false false (closing + 2)
           end)
      | _ ->
        let after, dashes = operator pos true in
        if dashes && after >= pos + 2 then begin
          let finish = match ending with
            | `Report -> skip (function '\n' | '\r' | '\012' -> false | _ -> true) after
            | `Ghc -> Lexeme.lf_line_end code after in
          let token = kind false header continuing pos after finish in
          add token pos finish;
          if token = DocLine && finish < size then
            scan header true (skip horizontal (consume_newline code finish))
          else scan header false finish
        end else if after > pos then scan false false after
        else scan false false (max (pos + 1) (word_end pos))
    in
    let first = byte_order_mark_width source in
    if has first "#!" then begin
      let finish = line_end code first in
      add Shebang first finish;
      scan true false finish
    end else scan true false first

let haskell_splices code =
  let size = Bytes.length code in
  let rec after i =
    if i < size && String.contains " \t\011\012" (Bytes.get code i) then after (i + 1) else i in
  let rec collect spans i =
    match Bytes.index_from_opt code i '\\' with
    | None -> List.rev spans
    | Some start ->
      let last = after (start + 1) in
      if last < size && String.contains "\r\n" (Bytes.get code last) then
        let finish = consume_newline code last in
        collect ({ start; finish } :: spans) finish
      else collect spans last in
  collect [] 0

let haskell_join_lines code splices =
  let output = Buffer.create (Bytes.length code) in
  let copy first last = Buffer.add_subbytes output code first (last - first) in
  let last = List.fold_left (fun cursor span ->
    copy cursor span.start; span.finish) 0 splices in
  copy last (Bytes.length code);
  Bytes.of_string (Buffer.contents output)

let shared_haskell_lines splices logical physical =
  let found = Hashtbl.create 32 in
  List.iter (fun (c : comment) -> Hashtbl.replace found (c.span, c.kind) ()) logical;
  let rec select gaps offset acc = function
    | [] -> acc
    | (c : comment) :: rest as pending ->
      match gaps with
      | gap :: tail when gap.finish <= c.span.start ->
        select tail (offset + gap.finish - gap.start) acc pending
      | _ ->
        let guarded = c.kind = LoadBearing && c.disposition <> Remove in
        let whole = match gaps with [] -> true | gap :: _ -> gap.start >= c.span.finish in
        let span = { start = c.span.start - offset; finish = c.span.finish - offset } in
        let keep = guarded || (whole && Hashtbl.mem found (span, c.kind)) in
        select gaps offset (if keep then c :: acc else acc) rest in
  select splices 0 [] (List.rev physical)

let scan_haskell source language options accumulator =
  let empty () = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
  let intersect primary alternative =
    let recognized = Hashtbl.create 32 in
    List.iter (fun (c : comment) -> Hashtbl.replace recognized c.span.start c) alternative.comments_rev;
    primary.comments_rev <- List.filter (fun (c : comment) ->
      Hashtbl.find_opt recognized c.span.start = Some c) primary.comments_rev in
  let combine primary alternative =
    if alternative.diagnostics_rev = [] then
      if primary.diagnostics_rev = [] then intersect primary alternative
      else begin
        primary.comments_rev <- alternative.comments_rev;
        primary.diagnostics_rev <- []
      end in
  let read source options ending multiline result =
    let ambiguous = ref false in
    let scan = scan_haskell_mode source language options ending ambiguous multiline in
    scan `Raw result;
    if !ambiguous then
      List.iter (fun mode ->
        let alternative = empty () in
        scan mode alternative;
        combine result alternative)
        [`Template; `List] in
  let read_lines source options ending result =
    read source options ending true result;
    if Option.is_some (find_from source 0 "\"\"\"") then begin
      let ordinary = empty () in
      read source options ending false ordinary;
      combine result ordinary
    end in
  let rec ambiguous_line i =
    if i >= Bytes.length source then false else
    match Bytes.get source i with
    | '\012' -> true
    | '\r' when i + 1 < Bytes.length source && Bytes.get source (i + 1) <> '\n' -> true
    | _ -> ambiguous_line (i + 1) in
  read_lines source options `Report accumulator;
  if accumulator.diagnostics_rev = [] && ambiguous_line 0 then begin
    let ghc = empty () in
    read_lines source options `Ghc ghc;
    intersect accumulator ghc;
    accumulator.diagnostics_rev <- ghc.diagnostics_rev
  end;
  if accumulator.diagnostics_rev = [] then
    match Literate.project source options.dialect with
    | Error _ -> ()
    | Ok (code, _) ->
      match haskell_splices code with
      | [] -> ()
      | gaps ->
        let logical = empty () in
        read_lines (haskell_join_lines code gaps) { options with dialect = Standard } `Ghc logical;
        accumulator.comments_rev <- shared_haskell_lines gaps logical.comments_rev accumulator.comments_rev

type perl_heredoc_declaration = { perl_terminator : string; perl_indented : bool }

let scan_perl source language options accumulator =
  let length = Bytes.length source in
  let alphabetic byte =
    (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z') in
  let digit byte = byte >= '0' && byte <= '9' in
  let word_byte byte = alphabetic byte || digit byte || byte = '_' in
  let perl_space byte = ascii_whitespace byte || byte = '\011' in
  let horizontal byte = perl_space byte && byte <> '\r' && byte <> '\n' in
  let at_line_start index =
    index = 0 || Bytes.get source (index - 1) = '\r'
              || Bytes.get source (index - 1) = '\n' in
  let rec blank_line_prefix index =
    if index = 0 then true
    else match Bytes.get source (index - 1) with
      | '\r' | '\n' -> true
      | ' ' | '\t' -> blank_line_prefix (index - 1)
      | _ -> false in
  let marker_line index marker =
    starts source index marker
    && (index + String.length marker >= length
        || perl_space (Bytes.get source (index + String.length marker))) in
  let pod_directive index name =
    index < length && Bytes.get source index = '=' && starts source (index + 1) name
    && (index + 1 + String.length name >= length
        || perl_space (Bytes.get source (index + 1 + String.length name))) in
  let variable_end start =
    let index = start + 1 in
    if index >= length then index
    else if Bytes.get source index = '{' then begin
      let rec loop cursor =
        if cursor >= length then cursor
        else if Bytes.get source cursor = '\\' then loop (min length (cursor + 2))
        else if Bytes.get source cursor = '}' then cursor + 1
        else loop (cursor + 1) in
      loop (index + 1)
    end else if Bytes.get source index = '#' && index + 1 < length
                && (alphabetic (Bytes.get source (index + 1))
                    || Bytes.get source (index + 1) = '_') then begin
      let rec loop cursor =
        if cursor < length && word_byte (Bytes.get source cursor)
        then loop (cursor + 1) else cursor in
      loop (index + 2)
    end else if Bytes.get source index = '^' then min length (index + 2)
    else if digit (Bytes.get source index) then begin
      let rec loop cursor =
        if cursor < length && digit (Bytes.get source cursor)
        then loop (cursor + 1) else cursor in
      loop (index + 1)
    end else if alphabetic (Bytes.get source index) || Bytes.get source index = '_' then begin
      let rec loop cursor =
        if cursor < length && word_byte (Bytes.get source cursor)
        then loop (cursor + 1) else cursor in
      loop (index + 1)
    end else min length (index + 1) in
  let quoted start =
    let quote = Bytes.get source start in
    let rec loop index =
      if index >= length then length
      else if Bytes.get source index = '\\' then loop (min length (index + 2))
      else if Bytes.get source index = quote then index + 1
      else loop (index + 1) in
    loop (start + 1) in
  let word_allows_regex word =
    match word with
    | "return" | "if" | "unless" | "while" | "until" | "for" | "foreach"
    | "and" | "or" | "not" | "print" | "printf" | "say" | "split" | "grep"
    | "map" | "join" | "sort" | "push" | "unshift" | "pop" | "shift"
    | "splice" | "index" | "length" | "substr" | "chomp" | "chop" | "lc"
    | "uc" -> true
    | _ -> false in
  let section_end start delimiter =
    let close = match delimiter with
      | '(' -> ')' | '[' -> ']' | '{' -> '}' | '<' -> '>' | other -> other in
    let rec loop index depth =
      if index >= length then None
      else if Bytes.get source index = '\\' then loop (min length (index + 2)) depth
      else if delimiter <> close && Bytes.get source index = delimiter
      then loop (index + 1) (depth + 1)
      else if Bytes.get source index = close then
        if depth = 1 then Some (index + 1) else loop (index + 1) (depth - 1)
      else loop (index + 1) depth in
    loop (start + 1) 1 in
  let unpaired_section_end index delimiter =
    let rec loop cursor =
      if cursor >= length then None
      else if Bytes.get source cursor = '\\' then loop (min length (cursor + 2))
      else if Bytes.get source cursor = delimiter then Some (cursor + 1)
      else loop (cursor + 1) in
    loop index in
  let modifiers_end index =
    let rec loop cursor =
      if cursor < length && alphabetic (Bytes.get source cursor)
      then loop (cursor + 1) else cursor in
    loop index in
  let quote_word start =
    let letter = Bytes.get source start in
    let cursor =
      if start + 1 < length
         && ((letter = 'q' && List.mem (Bytes.get source (start + 1)) ['q'; 'w'; 'x'; 'r'])
             || (letter = 't' && Bytes.get source (start + 1) = 'r'))
      then start + 2 else start + 1 in
    let rec spaces index =
      if index < length && horizontal (Bytes.get source index)
      then spaces (index + 1) else index in
    let cursor = spaces cursor in
    if cursor >= length || word_byte (Bytes.get source cursor)
       || perl_space (Bytes.get source cursor) then None
    else let delimiter = Bytes.get source cursor in
      match section_end cursor delimiter with
      | None -> None
      | Some first when letter = 's' || letter = 't' || letter = 'y' ->
        let paired = List.mem delimiter ['('; '['; '{'; '<'] in
        let second =
          if paired then begin
            let second_start = spaces first in
            if second_start >= length || word_byte (Bytes.get source second_start)
               || perl_space (Bytes.get source second_start) then None
            else section_end second_start (Bytes.get source second_start)
          end else unpaired_section_end first delimiter in
        Option.map modifiers_end second
      | Some first -> Some (modifiers_end first) in
  let heredoc_declaration operator header_finish =
    let rec spaces index =
      if index < header_finish && horizontal (Bytes.get source index)
      then spaces (index + 1) else index in
    let cursor = spaces (operator + 2) in
    let indented = cursor < header_finish && Bytes.get source cursor = '~' in
    let cursor = spaces (if indented then cursor + 1 else cursor) in
    if cursor >= header_finish then None
    else if List.mem (Bytes.get source cursor) ['\''; '"'; '`'] then begin
      let quote = Bytes.get source cursor in
      let rec close index =
        if index >= header_finish then None
        else if Bytes.get source index = quote then Some index
        else close (index + 1) in
      match close (cursor + 1) with
      | None -> None
      | Some finish when finish = cursor + 1 -> None
      | Some finish -> Some ({ perl_terminator = Bytes.sub_string source (cursor + 1)
                                (finish - cursor - 1); perl_indented = indented }, finish + 1)
    end else if alphabetic (Bytes.get source cursor) || Bytes.get source cursor = '_' then begin
      let rec word index =
        if index < header_finish && word_byte (Bytes.get source index)
        then word (index + 1) else index in
      let finish = word (cursor + 1) in
      Some ({ perl_terminator = Bytes.sub_string source cursor (finish - cursor);
              perl_indented = indented }, finish)
    end else None in
  let heredocs start =
    let header_finish = line_end source start in
    let rec declarations search found =
      if search >= header_finish then List.rev found
      else if List.mem (Bytes.get source search) ['\''; '"'; '`'] then
        declarations (min header_finish (quoted search)) found
      else if Bytes.get source search = '#' then begin
        if found <> [] then
          add_comment accumulator source language options Line search header_finish;
        List.rev found
      end else if List.mem (Bytes.get source search) ['$'; '@'; '%'] then
        declarations (min header_finish (variable_end search)) found
      else if starts source search "<<" then
        (match heredoc_declaration search header_finish with
         | Some (declaration, finish) -> declarations finish (declaration :: found)
         | None -> declarations (search + 2) found)
      else declarations (search + 1) found in
    match declarations start [] with
    | [] -> None
    | declarations ->
      let body_start =
        if header_finish >= length then length else consume_newline source header_finish in
      let body declaration start =
        let rec lines index =
          if index >= length then None else
          let finish = line_end source index in
          let rec content cursor =
            if declaration.perl_indented && cursor < finish
               && (Bytes.get source cursor = ' ' || Bytes.get source cursor = '\t')
            then content (cursor + 1) else cursor in
          let content = content index in
          if Bytes.sub_string source content (finish - content) = declaration.perl_terminator
          then Some (if finish >= length then finish else consume_newline source finish)
          else if finish >= length then None
          else lines (consume_newline source finish) in
        lines start in
      let rec bodies index = function
        | [] -> Some index
        | declaration :: tail ->
          (match body declaration index with
           | Some finish -> bodies finish tail
           | None -> Some length) in
      bodies body_start declarations in
  let pod start =
    let rec loop index =
      if index >= length then length else
      let finish = line_end source index in
      if index <> start && pod_directive index "cut" then
        if finish >= length then finish else consume_newline source finish
      else if finish >= length then length
      else loop (consume_newline source finish) in
    loop start in
  let format start =
    let header_finish = line_end source start in
    let rec has_equal index =
      index < header_finish && (Bytes.get source index = '=' || has_equal (index + 1)) in
    if not (has_equal (start + String.length "format")) then None else
    let rec lines index =
      if index >= length then Some length else
      let finish = line_end source index in
      let text = String.trim (Bytes.sub_string source index (finish - index)) in
      if text = "." then Some (if finish >= length then finish
                               else consume_newline source finish)
      else if finish >= length then Some length
      else lines (consume_newline source finish) in
    if header_finish >= length then Some length
    else lines (consume_newline source header_finish) in
  let regex start =
    let rec loop index =
      if index >= length then length
      else if Bytes.get source index = '\\' then loop (min length (index + 2))
      else if Bytes.get source index = '[' then begin
        let rec class_end cursor =
          if cursor >= length then length
          else if Bytes.get source cursor = '\\' then class_end (min length (cursor + 2))
          else if Bytes.get source cursor = ']' then cursor + 1
          else class_end (cursor + 1) in
        loop (class_end (index + 1))
      end else if Bytes.get source index = '/' then begin
        let rec modifiers cursor =
          if cursor < length && word_byte (Bytes.get source cursor)
          then modifiers (cursor + 1) else cursor in
        modifiers (index + 1)
      end else loop (index + 1) in
    loop (start + 1) in
  let braces = Stack.create () in
  let subscript_at = ref None in
  let mark pos = subscript_at := Some (Lexeme.advance source horizontal pos) in
  let rec arrow pos =
    if pos > 0 && horizontal (Bytes.get source (pos - 1)) then arrow (pos - 1)
    else starts source (pos - 2) "->" in
  let rec loop index regex_allowed =
    if index >= length then ()
    else if at_line_start index
            && (marker_line index "__DATA__" || marker_line index "__END__") then ()
    else if at_line_start index && Bytes.get source index = '='
            && index + 1 < length && word_byte (Bytes.get source (index + 1))
            && not (pod_directive index "cut")
    then loop (pod index) regex_allowed
    else if Bytes.get source index = '#' then begin
      let finish = line_end source (index + 1) in
      add_comment accumulator source language options Line index finish;
      loop finish (Some true)
    end else if List.mem (Bytes.get source index) ['\''; '"'; '`'] then
      loop (quoted index) (Some false)
    else if starts source index "<<" then
      (match heredocs index with
       | Some finish -> loop finish (Some false)
       | None -> loop (index + 1) regex_allowed)
    else if (index = 0 || not (word_byte (Bytes.get source (index - 1))))
            && List.mem (Bytes.get source index) ['q'; 'm'; 's'; 't'; 'y'] then
      (match quote_word index with
       | Some finish -> loop finish (Some false)
       | None ->
         let start = index in
         let rec ident cursor =
           if cursor < length && word_byte (Bytes.get source cursor)
           then ident (cursor + 1) else cursor in
         let finish = ident index in
         loop finish (Some (word_allows_regex
           (Bytes.sub_string source start (finish - start)))))
    else if Bytes.get source index = '/' then
      (match regex_allowed with
       | Some true -> loop (regex index) (Some false)
       | (None | Some false) when starts source index "//" &&
           (Option.is_some regex_allowed ||
            let rec after_value i = i > 0 && match Bytes.get source (i - 1) with
              | ')' | ']' -> true
              | c when ascii_whitespace c -> after_value (i - 1)
              | _ -> false in
            after_value index) -> loop (index + 2) (Some true)
       | Some false -> loop (index + 1) (Some true)
       | None ->
         let finish = regex index in
         add_error accumulator "lexical-ambiguity"
           "ambiguous `/` after a closing delimiter: a regex or a division" index finish;
         loop finish (Some false))
    else if Bytes.get source index = '}' then begin
      match Stack.pop_opt braces with
      | Some true -> mark (index + 1); loop (index + 1) (Some false)
      | _ -> loop (index + 1) None
    end else if List.mem (Bytes.get source index) [')'; ']'] then begin
      if Bytes.get source index = ']' then mark (index + 1);
      loop (index + 1) None
    end else if List.mem (Bytes.get source index) ['('; '['; '{'] then begin
      if Bytes.get source index = '{' then
        Stack.push (!subscript_at = Some index || arrow index) braces;
      loop (index + 1) (Some true)
    end else if List.mem (Bytes.get source index) ['$'; '@'; '%'] then begin
      let finish = variable_end index in
      mark finish;
      loop finish (Some false)
    end
    else if alphabetic (Bytes.get source index) || Bytes.get source index = '_' then begin
      let start = index in
      let rec ident cursor =
        if cursor < length && word_byte (Bytes.get source cursor)
        then ident (cursor + 1) else cursor in
      let finish = ident (index + 1) in
      if Bytes.sub_string source start (finish - start) = "format"
         && blank_line_prefix start then
        match format start with
        | Some after -> loop after (Some true)
        | None -> loop finish (Some false)
      else loop finish (Some (word_allows_regex
        (Bytes.sub_string source start (finish - start))))
    end else if digit (Bytes.get source index) then begin
      let rec number cursor =
        if cursor < length
           && (word_byte (Bytes.get source cursor) || Bytes.get source cursor = '.')
        then number (cursor + 1) else cursor in
      loop (number index) (Some false)
    end else if List.mem (Bytes.get source index)
      ['='; '+'; '-'; '*'; '%'; '!'; '~'; '&'; '|'; '?'; ':'; ','; ';'; '<'; '>']
    then loop (index + 1) (Some true)
    else if Bytes.get source index = '\r' || Bytes.get source index = '\n'
    then loop (consume_newline source index) (Some true)
    else loop (index + 1) regex_allowed in
  loop 0 (Some true)

let scan_proof source language options accumulator =
  try
    let code, mask =
      if not (Literate.applies language options.dialect) then source, Bytes.empty
      else match Literate.project source options.dialect with
        | Ok view -> view
        | Error first -> Lexeme.fail Lexeme.Uncertain first in
    let emit kind first last =
      let literate_gaps = Literate.gaps mask first last in
      add_comment ~literate_gaps accumulator source language options kind first last in
    if language = Idris && options.dialect = IdrisPackage then Proof.idris_package code emit
    else Proof.scan code language emit
  with Lexeme.Unclosed (why, start) ->
    let code, message = Lexeme.reason why in
    add_error accumulator code message start (Bytes.length source)

let adjacent_comments code (previous : comment) (next : comment) =
  let finish = next.span.start in
  let rec gap index lines =
    if lines > 1 then false
    else if index >= finish then lines = 1
    else match Bytes.get code index with
      | '\r' ->
        let width = if index + 1 < finish && Bytes.get code (index + 1) = '\n'
          then 2 else 1 in
        gap (index + width) (lines + 1)
      | '\n' -> gap (index + 1) (lines + 1)
      | ' ' | '\t' | '\012' -> gap (index + 1) lines
      | _ -> false in
  previous.kind = next.kind && previous.span.finish <= finish
  && gap previous.span.finish 0

let protect_jinja_line_starts source options accumulator =
  let rec visit next matched state complete = function
    | [] -> List.rev complete
    | (comment : comment) :: rest ->
      let { start; finish } = comment.span in
      let following = Option.map (fun (c : comment) -> c.span.start, state) next in
      let boundary = Markup.jinja_boundary source finish following in
      let comment =
        if Markup.needs_comment source start boundary then
          make_comment source Jinja options LoadBearing start finish
        else comment in
      let retained =
        options.keep_regex <> [] &&
        (regex_matches options.keep_regex (Bytes.sub_string source start (finish - start)) ||
         (matched && Option.fold ~none:false ~some:(adjacent_comments source comment) next)) in
      let state =
        if retained || comment.disposition <> Remove then Markup.BlockStart else boundary in
      visit (Some comment) retained state (comment :: complete) rest
  in
  accumulator.comments_rev <- visit None false Markup.Text [] accumulator.comments_rev

let scan_automation source language options accumulator =
  let emit = add_comment accumulator source language options in
  (try match language with
    | Dune when starts source 0 dune_script -> scan_ocaml source language options accumulator
    | Dotenv -> Manifest.dotenv source emit
    | Makefile -> Manifest.make source emit
    | Dockerfile -> Manifest.container source emit
    | Batch | Cabal | Ini | Ninja | Properties -> Manifest.records source language emit
    | Powershell -> Powershell.scan source emit
    | Bazelrc -> Manifest.bazelrc source emit
    | Xcconfig -> Manifest.xcconfig source ~line_end:js_line_end
                    ~terminator_width:unicode_line_terminator_width emit
    | Gotemplate -> Markup.gotemplate source emit
    | Jinja -> Markup.jinja source emit
    | Xml -> Markup.xml source emit
    | _ -> Automation.script source language emit
  with Lexeme.Unclosed (why, start) ->
    let code, message = Lexeme.reason why in
    add_error accumulator code message start (Bytes.length source));
  if language = Jinja then protect_jinja_line_starts source options accumulator

let preserves_layout = function
  | Haskell | Lean | Agda | Idris | Fstar | Cryptol | Saw | Cabal | Ninja | Properties
  | Ini | Batch | Dockerfile | Makefile | Just | Gitconfig | Dune | Dotenv | Earthly
  | Fish | Powershell | Puppet | Xml | Jinja | Gotemplate | Bazelrc | Xcconfig -> true
  | _ -> false

let preserves_doc_layout language kind =
  (language = Rocq || language = Easycrypt) && kind = DocBlock

let scan_markdown source language options accumulator =
  let length = Bytes.length source in
  let html_comment index =
    let finish, closed = match find_from source (index + 4) "-->" with
      | Some close -> (close + 3, true)
      | None -> (length, false) in
    add_comment accumulator source language options HtmlComment index finish;
    if not closed then add_error accumulator "unterminated-comment"
      "unterminated HTML comment" index finish;
    finish in
  let inline_code_end index =
    let run = count_run source index '`' in
    let rec loop cursor =
      if cursor >= length then index + run
      else if Bytes.get source cursor = '`' then
        let next = count_run source cursor '`' in
        if next = run then cursor + next else loop (cursor + next)
      else loop (cursor + 1) in
    loop (index + run) in
  let indent start finish =
    let rec loop cursor columns =
      if cursor >= finish then (cursor, columns)
      else match Bytes.get source cursor with
        | ' ' -> loop (cursor + 1) (columns + 1)
        | '\t' -> loop (cursor + 1) (columns + 4 - columns mod 4)
        | _ -> (cursor, columns) in
    loop start 0 in
  let fence_language info =
    let trimmed = String.trim info in
    let inner =
      if String.length trimmed > 0 && trimmed.[0] = '{' then
        match String.index_opt trimmed '}' with
        | Some finish -> String.sub trimmed 1 (finish - 1)
        | None -> ""
      else trimmed in
    let rec word_end index =
      if index >= String.length inner then index else
      let byte = inner.[index] in
      if ascii_whitespace byte || byte = '\011' || byte = ',' then index
      else word_end (index + 1) in
    let finish = word_end 0 in
    let word = String.sub inner 0 finish in
    if word = "" then None else match language_of_string word with
      | Ok found -> Some found
      | Error _ -> None in
  let fence opener marker run columns =
    let info_start = opener + run in
    let info_finish = line_end source info_start in
    let embedded = fence_language
      (Bytes.sub_string source info_start (info_finish - info_start)) in
    let rec find_closer cursor =
      if cursor >= length then None else
      let rec leading index spaces =
        if index < length && Bytes.get source index = ' ' && spaces < 3
        then leading (index + 1) (spaces + 1) else index in
      let line = leading cursor 0 in
      let found =
        if line < length && Bytes.get source line = marker then begin
          let closer_run = count_run source line marker in
          if closer_run < run then None else
          let rec tail index =
            if index < length
               && (Bytes.get source index = ' ' || Bytes.get source index = '\t')
            then tail (index + 1) else index in
          let after = tail (line + closer_run) in
          if after >= length || Bytes.get source after = '\r' || Bytes.get source after = '\n'
          then Some (line, min length (consume_newline source after))
          else None
        end else None in
      match found with
      | Some _ as result -> result
      | None ->
        let finish = line_end source cursor in
        if finish >= length then None
        else find_closer (consume_newline source finish) in
    let closer = find_closer info_finish in
    let content_finish = match closer with Some (line, _) -> line | None -> length in
    (match embedded with
     | Some (Html | Markdown | Vue | Svelte | Unknown) | None -> ()
     | Some embedded ->
       let mapping = without_fence_indentation
         (Bytes.sub source info_finish (content_finish - info_finish)) columns in
       let child_source = mapping.mapped in
       let child = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
       (match embedded with
        | Css when options.dialect = Sass -> scan_sass child_source embedded options child
        | Rust | C | Cpp | Go | Kotlin | Css | Jsonc -> scan_slash child_source embedded options child
        | Java -> scan_java child_source embedded options child
        | JavaScript | TypeScript -> scan_javascript child_source embedded options child
        | Ocaml -> scan_ocaml child_source embedded options child
        | Python -> scan_python child_source embedded options child
        | Shell -> scan_shell child_source embedded options child
        | Sql -> scan_sql child_source embedded options child
        | Toml -> scan_toml child_source embedded options child
        | Lua -> scan_lua child_source embedded options child
        | Yaml -> scan_yaml child_source embedded options child
        | Php -> scan_php child_source embedded options child
        | Ruby -> scan_ruby child_source embedded options child
        | Zig -> scan_zig child_source embedded options child
        | Dart -> scan_dart child_source embedded options child
        | Swift -> scan_swift child_source embedded options child
        | CSharp -> scan_csharp child_source embedded options child
        | Scala -> scan_scala child_source embedded options child
        | R -> scan_r child_source embedded options child
        | Perl -> scan_perl child_source embedded options child
        | Haskell -> scan_haskell child_source embedded options child
        | Lean | Rocq | Agda | Idris | Isabelle | Sml | Fstar | Whyml | Dafny | Boogie
        | Viper | Tla | Quint | Alloy | Smtlib | Pvs | Acl2 | Metamath | Mizar
        | Twelf | Tptp | Nusmv | Promela | Ada | Systemverilog | Cryptol | Saw
        | Dedukti | Lambdapi | Abella | Beluga | Easycrypt | Proverif | Tamarin
        | Prism | Bmethod | Vhdl | Dimacs -> scan_proof child_source embedded options child
        | Cabal | Ninja | Properties | Ini | Batch | Dockerfile | Makefile | Cmake
        | Meson | Gn | Starlark | Just | Gitconfig | Opam | Dune | Dotenv | Earthly | Fish
        | Nushell | Protobuf | Rego | Hcl | Nix | Dhall | Jsonnet | Cue | Bicep
        | Groovy | Powershell | Puppet | Xml | Jinja | Gotemplate | Bazelrc | Xcconfig ->
          scan_automation child_source embedded options child
        | Html | Markdown | Vue | Svelte | Unknown -> ());
       let place span =
         let span = mapped_span mapping span in
         { start = span.start + info_finish; finish = span.finish + info_finish } in
       List.iter (fun (comment : comment) ->
         let preserve = preserves_layout embedded ||
           (preserves_doc_layout embedded comment.kind && comment.disposition <> Remove) in
         accumulator.comments_rev <- { comment with span = place comment.span;
           embedded_layout = if preserve then Some embedded else None }
           :: accumulator.comments_rev)
         (List.rev child.comments_rev);
       List.iter (fun (diagnostic : diagnostic) ->
         accumulator.diagnostics_rev <- { diagnostic with span = place diagnostic.span }
           :: accumulator.diagnostics_rev)
         (List.rev child.diagnostics_rev));
    match closer with Some (_, resume) -> resume | None -> length in
  let indented start =
    let rec loop index =
      if index >= length then length else
      let line_finish = line_end source index in
      let cursor, columns = indent index line_finish in
      if cursor < line_finish && columns < 4 then index
      else if line_finish >= length then length
      else loop (consume_newline source line_finish) in
    loop start in
  let rec loop index =
    if index >= length then ()
    else if starts source index "<!--" then loop (html_comment index)
    else if index = 0 || Bytes.get source (index - 1) = '\r'
                       || Bytes.get source (index - 1) = '\n' then begin
      let line_finish = line_end source index in
      let cursor, columns = indent index line_finish in
      if columns >= 4 then loop (indented index)
      else if columns <= 3 && cursor < length
              && (Bytes.get source cursor = '`' || Bytes.get source cursor = '~')
      then begin
        let marker = Bytes.get source cursor in
        let run = count_run source cursor marker in
        let info_finish = line_end source (cursor + run) in
        let valid_info = marker <> '`'
          || not (String.contains
                    (Bytes.sub_string source (cursor + run) (info_finish - cursor - run)) '`') in
        if run >= 3 && valid_info then loop (fence cursor marker run columns)
        else if marker = '`' then loop (inline_code_end cursor)
        else loop (index + 1)
      end else if Bytes.get source index = '`' then loop (inline_code_end index)
      else if Bytes.get source index = '\r' || Bytes.get source index = '\n'
      then loop (consume_newline source index)
      else loop (index + 1)
    end else if Bytes.get source index = '`' then loop (inline_code_end index)
    else if Bytes.get source index = '\r' || Bytes.get source index = '\n'
    then loop (consume_newline source index)
    else loop (index + 1) in
  loop 0


type parsed_tag_attribute = {
  tag_name_start : int;
  tag_name_finish : int;
  tag_value : (int * int) option;
}

let parse_tag_attributes ~vue attrs =
  let length = Bytes.length attrs in
  let rec loop index parsed =
    let rec spaces cursor =
      if cursor < length && ascii_whitespace (Bytes.get attrs cursor)
      then spaces (cursor + 1) else cursor in
    let index = spaces index in
    if index >= length || Bytes.get attrs index = '>' then List.rev parsed
    else if Bytes.get attrs index = '/' then loop (index + 1) parsed
    else begin
      let name_start = index in
      let rec name cursor =
        if cursor < length && not (ascii_whitespace (Bytes.get attrs cursor))
           && not (List.mem (Bytes.get attrs cursor) ['='; '>'; '/'])
        then name (cursor + 1) else cursor in
      let name_finish = name index in
      if name_finish = name_start then loop (index + 1) parsed else
      let cursor = spaces name_finish in
      let value, next =
        if cursor >= length || Bytes.get attrs cursor <> '=' then (None, cursor)
        else begin
          let cursor = spaces (cursor + 1) in
          if cursor < length && List.mem (Bytes.get attrs cursor) ['"'; '\''] then begin
            let quote = Bytes.get attrs cursor in
            let rec close index =
              if index >= length || Bytes.get attrs index = quote then index
              else close (index + 1) in
            let finish = close (cursor + 1) in
            (Some (cursor + 1, finish), if finish < length then finish + 1 else finish)
          end else if not vue && cursor < length && Bytes.get attrs cursor = '{' then begin
            let rec braces index depth =
              if index >= length then index
              else match Bytes.get attrs index with
                | '{' -> braces (index + 1) (depth + 1)
                | '}' when depth = 1 -> index + 1
                | '}' -> braces (index + 1) (depth - 1)
                | _ -> braces (index + 1) depth in
            let finish = braces cursor 0 in
            (Some (cursor, finish), finish)
          end else begin
            let rec bare index =
              if index < length && not (ascii_whitespace (Bytes.get attrs index))
                 && Bytes.get attrs index <> '>'
              then bare (index + 1) else index in
            let finish = bare cursor in
            (Some (cursor, finish), finish)
          end
        end in
      loop next ({ tag_name_start = name_start; tag_name_finish = name_finish;
                   tag_value = value } :: parsed)
    end in
  loop 0 []

let tag_name_equals attrs attribute expected =
  let length = attribute.tag_name_finish - attribute.tag_name_start in
  length = String.length expected
  && String.lowercase_ascii
       (Bytes.sub_string attrs attribute.tag_name_start length)
     = String.lowercase_ascii expected

let tag_attr_value ~vue attrs name =
  let expected = Bytes.to_string name in
  List.find_map (fun attribute ->
    let matches = if vue then
        Bytes.sub_string attrs attribute.tag_name_start
          (attribute.tag_name_finish - attribute.tag_name_start) = expected
      else tag_name_equals attrs attribute expected in
    if matches then
      Option.map (fun (start, finish) -> Bytes.sub_string attrs start (finish - start))
        attribute.tag_value
    else None) (parse_tag_attributes ~vue attrs)

let javascript_mime_types =
  [ "application/ecmascript"; "application/javascript"; "application/x-ecmascript";
    "application/x-javascript"; "text/ecmascript"; "text/javascript";
    "text/javascript1.0"; "text/javascript1.1"; "text/javascript1.2";
    "text/javascript1.3"; "text/javascript1.4"; "text/javascript1.5";
    "text/jscript"; "text/livescript"; "text/x-ecmascript"; "text/x-javascript" ]

let mime_essence kind =
  let essence = match String.index_opt kind ';' with
    | Some at -> String.sub kind 0 at
    | None -> kind in
  match String.trim essence with "" -> None | value -> Some (String.lowercase_ascii value)

let html_script_language kind =
  match Option.bind kind mime_essence with
  | None -> Some JavaScript
  | Some essence ->
    if essence = "module" || List.mem essence javascript_mime_types then Some JavaScript
    else None

let html_style_language kind =
  match Option.bind kind mime_essence with
  | None -> Some Css
  | Some essence -> if essence = "text/css" then Some Css else None

let vue_has_pre_directive attrs =
  List.exists (fun attr ->
    let name = Bytes.sub_string attrs attr.tag_name_start (attr.tag_name_finish - attr.tag_name_start) in
    name = "v-pre" || String.starts_with ~prefix:"v-pre:" name || String.starts_with ~prefix:"v-pre." name)
    (parse_tag_attributes ~vue:true attrs)

let vue_directive_attribute name =
  String.starts_with ~prefix:"v-" name
  || (String.length name > 0 && List.mem name.[0] [':'; '@'; '#'; '.'])

let sfc_tag_boundary = function
  | None -> true
  | Some byte -> ascii_whitespace byte || byte = '>' || byte = '/'

let sfc_alphabetic byte =
  (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z')

let sfc_tag_candidate source start =
  let length = Bytes.length source in
  if start + 1 >= length then false else
  let next = Bytes.get source (start + 1) in
  sfc_alphabetic next || next = '!' || next = '?'
  || (next = '/' && start + 2 < length && sfc_alphabetic (Bytes.get source (start + 2)))

let sfc_html_tag_end source start =
  let length = Bytes.length source in
  let rec loop index quote =
    if index >= length then None else match quote with
      | Some active when Bytes.get source index = active -> loop (index + 1) None
      | Some _ -> loop (index + 1) quote
      | None when List.mem (Bytes.get source index) ['\''; '"'] ->
        loop (index + 1) (Some (Bytes.get source index))
      | None when Bytes.get source index = '>' -> Some (index + 1)
      | None -> loop (index + 1) None in
  loop (start + 1) None

let sfc_tag_name_end source start =
  let length = Bytes.length source in
  let rec loop index =
    if index < length && not (ascii_whitespace (Bytes.get source index))
       && not (List.mem (Bytes.get source index) ['>'; '/'])
    then loop (index + 1) else index in
  loop (start + 1)

let vue_close_end source start =
  let rec loop i =
    if i >= Bytes.length source then None else
    match Bytes.get source i with
    | '<' -> None
    | '>' -> Some (i + 1)
    | _ -> loop (i + 1) in
  loop (start + 2)

let rec vue_skip_whitespace source pos =
  if pos < Bytes.length source && ascii_whitespace (Bytes.get source pos)
  then vue_skip_whitespace source (pos + 1) else pos

let vue_text_boundary source after =
  after < Bytes.length source
  && (Bytes.get source after = '>' || ascii_whitespace (Bytes.get source after))

let sfc_find_close ~vue source start name =
  let length = Bytes.length source in
  let token = "</" ^ name in
  let rec loop cursor = match ascii_case_find source cursor token with
    | None -> None
    | Some candidate ->
      let after = candidate + String.length token in
      let boundary = if vue then vue_text_boundary source after
        else sfc_tag_boundary (if after < length then Some (Bytes.get source after) else None) in
      if boundary then Some candidate else loop after in
  loop start

let vue_self_closing attrs =
  let rec trim finish =
    if finish > 0 && ascii_whitespace (Bytes.get attrs (finish - 1))
    then trim (finish - 1) else finish in
  let finish = trim (Bytes.length attrs) in
  finish > 0 && Bytes.get attrs (finish - 1) = '/'
  && not (List.exists (fun attr ->
    match attr.tag_value with
    | Some (_, stop) -> stop = finish
    | None -> false) (parse_tag_attributes ~vue:true attrs))

let vue_closing_name source after_slash =
  let first = vue_skip_whitespace source after_slash in
  let rec stop i =
    if i = Bytes.length source || vue_text_boundary source i then i else stop (i + 1) in
  Bytes.sub_string source first (stop first - first)

let vue_void_tag = function
  | "area" | "base" | "br" | "col" | "embed" | "hr" | "img" | "input"
  | "link" | "meta" | "param" | "source" | "track" | "wbr" -> true
  | _ -> false

let vue_raw_text name =
  match String.lowercase_ascii name with
  | "script" -> String.starts_with ~prefix:"sc" name
  | "style" -> String.starts_with ~prefix:"st" name
  | _ -> false

let vue_rcdata name =
  match String.lowercase_ascii name with
  | "title" -> String.starts_with ~prefix:"ti" name
  | "textarea" -> String.starts_with ~prefix:"te" name
  | _ -> false

let merge_sfc_child accumulator offset child =
  List.iter (fun (comment : comment) ->
    accumulator.comments_rev <- { comment with span = {
      start = comment.span.start + offset; finish = comment.span.finish + offset } }
      :: accumulator.comments_rev) (List.rev child.comments_rev);
  List.iter (fun (diagnostic : diagnostic) ->
    accumulator.diagnostics_rev <- { diagnostic with span = {
      start = diagnostic.span.start + offset; finish = diagnostic.span.finish + offset } }
      :: accumulator.diagnostics_rev) (List.rev child.diagnostics_rev)

let vue_character_reference, vue_attribute_reference =
  let legacy = [
    "AElig"; "AMP"; "Aacute"; "Acirc"; "Agrave"; "Aring"; "Atilde"; "Auml"; "COPY";
    "Ccedil"; "ETH"; "Eacute"; "Ecirc"; "Egrave"; "Euml"; "GT"; "Iacute"; "Icirc";
    "Igrave"; "Iuml"; "LT"; "Ntilde"; "Oacute"; "Ocirc"; "Ograve"; "Oslash"; "Otilde";
    "Ouml"; "QUOT"; "REG"; "THORN"; "Uacute"; "Ucirc"; "Ugrave"; "Uuml"; "Yacute";
    "aacute"; "acirc"; "acute"; "aelig"; "agrave"; "amp"; "aring"; "atilde"; "auml";
    "brvbar"; "ccedil"; "cedil"; "cent"; "copy"; "curren"; "deg"; "divide"; "eacute";
    "ecirc"; "egrave"; "eth"; "euml"; "frac12"; "frac14"; "frac34"; "gt"; "iacute";
    "icirc"; "iexcl"; "igrave"; "iquest"; "iuml"; "laquo"; "lt"; "macr"; "micro";
    "middot"; "nbsp"; "not"; "ntilde"; "oacute"; "ocirc"; "ograve"; "ordf"; "ordm";
    "oslash"; "otilde"; "ouml"; "para"; "plusmn"; "pound"; "quot"; "raquo"; "reg";
    "sect"; "shy"; "sup1"; "sup2"; "sup3"; "szlig"; "thorn"; "times"; "uacute";
    "ucirc"; "ugrave"; "uml"; "uuml"; "yacute"; "yen"; "yuml";
  ] in
  let alpha = Re.alt [Re.rg 'A' 'Z'; Re.rg 'a' 'z'] in
  let alnum = Re.alt [alpha; Re.rg '0' '9'] in
  let named = Re.seq [alpha; Re.rep1 alnum; Re.char ';'] in
  let prefix = Re.alt (List.map Re.str legacy) in
  let pattern short =
    Re.compile (Re.seq [Re.char '&'; Re.alt [Re.char '#'; named; short]]) in
  let boundary = Re.alt [Re.eos; Re.compl [alnum; Re.char '=']] in
  pattern prefix, pattern (Re.seq [prefix; boundary])

let vue_tag_candidate source pos =
  if not (starts source pos "</") then sfc_tag_candidate source pos else
  let name = vue_skip_whitespace source (pos + 2) in
  name < Bytes.length source && sfc_alphabetic (Bytes.get source name)

let vue_terminal_markup source (comment : comment) =
  let span = comment.span in
  let rec tag pos seen =
    if pos >= span.finish then false else
    match Bytes.get source pos with
    | '>' when seen -> true
    | '<' -> tag (pos + 1) (seen || vue_tag_candidate source pos)
    | _ -> tag (pos + 1) seen in
  let ends_with_close =
    match Bytes.rindex_opt source '<' with
    | Some i when i >= span.finish && starts source i "</" && vue_tag_candidate source i ->
        (match vue_close_end source i with
         | Some stop -> vue_skip_whitespace source stop = Bytes.length source
         | None -> false)
    | _ -> false in
  ends_with_close ||
  (starts source span.start "//" && vue_skip_whitespace source span.finish = Bytes.length source
   && tag span.start false)

let vue_interpolation_crosses_block source comments =
  let length = Bytes.length source in
  let rec last_tag pos =
    if pos < 0 then -1 else
    let c = Bytes.get source (pos + 1) in
    if Bytes.get source pos = '<' && (sfc_alphabetic c || c = '!') then pos
    else last_tag (pos - 1) in
  let last = last_tag (length - 2) in
  let last_angle = Bytes.rindex_opt source '>' in
  let keyword pos word =
    let stop = pos + String.length word in
    starts source pos word &&
    (stop = length || not (js_identifier_continue (Bytes.get source stop))) in
  let relational pos = keyword pos "in" || keyword pos "instanceof" in
  let operand pos =
    let first = js_skip_trivia source pos in
    let rec word i =
      if i < length && js_identifier_continue (Bytes.get source i) then word (i + 1)
      else vue_skip_whitespace source i in
    first < length && (match Bytes.get source first with
      | '/' -> Option.is_some (js_regex_end source first)
      | '(' | '[' | '{' | '"' | '\'' | '`' | '!' | '~' | '-' | '+' | '.' -> true
      | other ->
        let next = word first in
        js_identifier_continue other &&
        (next = length || not (js_identifier_continue (Bytes.get source next))
         || List.exists (keyword first) ["new"; "typeof"; "void"; "delete"; "await"; "async"]
         || relational next)) in
  let rec comparison_continues pos =
    if pos < length && (js_identifier_continue (Bytes.get source pos) || Bytes.get source pos = '-')
    then comparison_continues (pos + 1)
    else let next = vue_skip_whitespace source pos in
      next < length &&
      (match Bytes.get source next with
       | '.' -> comparison_continues (vue_skip_whitespace source (next + 1))
       | '>' -> operand (next + 1)
       | '(' | '[' | '+' | '*' | '%' | '^' | '&' | '|' -> true
       | '/' -> not (starts source (vue_skip_whitespace source (next + 1)) ">")
       | '-' -> next > pos || vue_skip_whitespace source (next + 1) > next + 1
       | _ -> relational next) in
  let opens_tag start =
    let rec check pos =
      if pos >= length then false else
      match Bytes.get source pos with
      | '=' -> not (starts source pos "==") && Bytes.get source (pos - 1) <> '!'
      | '>' ->
          let width =
            if starts source pos ">>>" then 3
            else if starts source pos ">>" || starts source pos ">=" then 2
            else 0 in
          width = 0 || not (operand (pos + width))
      | '<' -> false
      | '?' when pos > start + 1 -> false
      | ('&' | '|') as op when pos + 1 < length && Bytes.get source (pos + 1) = op -> false
      | _ -> check (pos + 1) in
    Option.fold ~none:false ~some:(fun stop -> stop > start) last_angle
    && Bytes.get source start = '<' && sfc_tag_candidate source start
    && not (sfc_alphabetic (Bytes.get source (start + 1)) && comparison_continues (start + 1))
    && check (start + 1) in
  let closing_name pos =
    let name = vue_skip_whitespace source pos in
    ascii_case_starts source name "template" && vue_text_boundary source (name + 8) in
  let rec check pos stop =
    pos < stop && ((starts source pos "</" && closing_name (pos + 2)) || check (pos + 1) stop) in
  let crosses (comment : comment) =
    let span = comment.span in
    let next = vue_skip_whitespace source span.finish in
    let opener = opens_tag next in
    let quoted =
      (last < span.finish || not opener) && starts source span.start "/*" && starts source (span.finish - 2) "*/"
      && let raw = Bytes.sub source span.start (span.finish - span.start) in
         Option.is_none (find_from raw 2 "/*") in
    let rec after_angle pos =
      if pos <= span.start || Bytes.get source (pos - 1) = '>' then pos else after_angle (pos - 1) in
    let first =
      if not (starts source span.start "//") then span.start else
      if next = length || opener
      then span.start else after_angle span.finish in
    not quoted && check first (min span.finish last) in
  match comments with
  | [] -> false
  | last :: _ -> vue_terminal_markup source last || List.exists crosses comments

let scan_vue_javascript kind source options accumulator start finish =
  let attribute, statements = match kind with
    | `Interpolation -> false, false
    | `Binding -> true, false
    | `Handler -> true, true in
  let reference = if attribute then vue_attribute_reference else vue_character_reference in
  let child_source = Bytes.sub source start (finish - start) in
  let encoded = Bytes.contains child_source '&' && Re.execp reference (Bytes.to_string child_source) in
  if encoded && (attribute || not (Bytes.contains child_source '<')) then true else
  let child = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
  ignore (scan_js_code ~expression:(not statements) child_source JavaScript options child 0 None 0);
  if not attribute && child.comments_rev <> []
     && vue_interpolation_crosses_block child_source child.comments_rev then false else begin
    if not encoded then merge_sfc_child accumulator start child;
    true
  end

let scan_vue_attribute_code source _language options accumulator start finish =
  let attrs = Bytes.sub source start (finish - start) in
  List.iter (fun attribute ->
    let name = Bytes.sub_string attrs attribute.tag_name_start
      (attribute.tag_name_finish - attribute.tag_name_start) in
    if vue_directive_attribute name then match attribute.tag_value with
      | None -> ()
      | Some (value_start, value_finish) ->
        let value_start = start + value_start in
        let value_finish = start + value_finish in
        let statements =
          (String.starts_with ~prefix:"@" name || String.starts_with ~prefix:"v-on:" name)
          && Bytes.contains (Bytes.sub source value_start (value_finish - value_start)) ';' in
        let kind = if statements then `Handler else `Binding in
        ignore (scan_vue_javascript kind source options accumulator value_start value_finish))
    (parse_tag_attributes ~vue:true attrs)

let svelte_tag_end source language options accumulator start =
  let length = Bytes.length source in
  let comments_before = accumulator.comments_rev in
  let diagnostics_before = accumulator.diagnostics_rev in
  let rec loop index quote =
    if index >= length then None else match quote with
      | Some active when Bytes.get source index = active -> loop (index + 1) None
      | Some _ when Bytes.get source index = '{' ->
        loop (scan_js_code source language options accumulator (index + 1) (Some 1) 0) quote
      | Some _ -> loop (index + 1) quote
      | None -> (match Bytes.get source index with
        | '\'' | '"' as byte -> loop (index + 1) (Some byte)
        | '{' -> loop (scan_js_code source language options accumulator
                         (index + 1) (Some 1) 0) None
        | '>' -> Some (index + 1)
        | _ -> loop (index + 1) None) in
  match loop (start + 1) None with
  | Some _ as finish -> finish
  | None ->
    accumulator.comments_rev <- comments_before;
    accumulator.diagnostics_rev <- diagnostics_before;
    None

type vue_element = Vue_html | Vue_svg | Vue_math | Vue_integration | Vue_math_text | Vue_annotation

type vue_context = {
  mutable vue_stack : (string * vue_element) list;
  mutable vue_xml : bool;
}

let vue_token_matches value token =
  let length = String.length value in
  let number start =
    let hex = start < length && (value.[start] = 'x' || value.[start] = 'X') in
    let base = if hex then 16 else 10 in
    let first = if hex then start + 1 else start in
    let rec digits i n =
      if n > 127 then None else
      match (if i < length then hex_digit value.[i] else None) with
      | Some d when d < base -> digits (i + 1) (n * base + d)
      | _ when i = first -> None
      | _ -> Some (Char.chr n, if i < length && value.[i] = ';' then i + 1 else i) in
    digits first 0 in
  let rec loop i j =
    if j = String.length token then i = length
    else if i >= length then false
    else if value.[i] = token.[j] then loop (i + 1) (j + 1)
    else if value.[i] <> '&' then false
    else if i + 1 < length && value.[i + 1] = '#' then
      match number (i + 2) with
      | None -> false
      | Some (c, stop) -> c = token.[j] && loop stop (j + 1)
    else
      let rest = String.sub value i (length - i) in
      match token.[j] with
      | '/' when String.starts_with ~prefix:"&sol;" rest -> loop (i + 5) (j + 1)
      | '+' when String.starts_with ~prefix:"&plus;" rest -> loop (i + 6) (j + 1)
      | _ -> false in
  loop 0 0

let vue_html_encoding attrs =
  List.exists (fun prop ->
    let name = Bytes.sub_string attrs prop.tag_name_start (prop.tag_name_finish - prop.tag_name_start) in
    name = "encoding" && match prop.tag_value with
    | None -> false
    | Some (start, finish) ->
      let value = Bytes.sub_string attrs start (finish - start) in
      vue_token_matches value "text/html" || vue_token_matches value "application/xhtml+xml")
    (parse_tag_attributes ~vue:true attrs)

let vue_push context name attrs =
  let parent = match context.vue_stack with [] -> Vue_html | (_, kind) :: _ -> kind in
  let ns = match parent, name with
    | Vue_svg, _ | Vue_annotation, "svg" -> Vue_svg
    | (Vue_annotation | Vue_math), _
    | Vue_math_text, ("mglyph" | "malignmark") -> Vue_math
    | _, "svg" -> Vue_svg
    | _, "math" -> Vue_math
    | _ -> Vue_html in
  let kind = match ns, name with
    | Vue_svg, ("foreignObject" | "desc" | "title") -> Vue_integration
    | Vue_math, "annotation-xml" -> if vue_html_encoding attrs then Vue_integration else Vue_annotation
    | Vue_math, ("mi" | "mo" | "mn" | "ms" | "mtext") -> Vue_math_text
    | _ -> ns in
  context.vue_stack <- (name, kind) :: context.vue_stack;
  if ns <> Vue_html then context.vue_xml <- true

let vue_foreign_element context =
  match context.vue_stack with [] | (_, Vue_html) :: _ -> false | _ -> true

let vue_pop context name =
  match context.vue_stack with
  | (top, _) :: rest when String.lowercase_ascii top = String.lowercase_ascii name ->
    context.vue_stack <- rest;
    if not (vue_foreign_element context) then context.vue_xml <- false;
    true
  | _ -> false

let rec scan_vue source language options accumulator =
  scan_sfc true source language options accumulator
and scan_svelte source language options accumulator =
  scan_sfc false source language options accumulator
and scan_sfc vue source language options accumulator =
  let length = Bytes.length source in
  let html_comment index =
    let from = index + if vue then 2 else 4 in
    let finish, closed = match find_from source from "-->" with
      | Some close -> (close + 3, true) | None -> (length, false) in
    add_comment accumulator source language options HtmlComment index finish;
    if not closed then add_error accumulator "unterminated-comment"
      "unterminated HTML comment" index finish;
    finish in
  let block index =
    if vue then begin
      if index + 1 < length && sfc_alphabetic (Bytes.get source (index + 1)) then
        let stop = sfc_tag_name_end source index in
        let tag = Bytes.sub_string source (index + 1) (stop - index - 1) in
        if stop = length && not (List.mem tag ["script"; "style"; "template"]) then None
        else Some tag
      else None
    end else if ascii_case_starts source index "<script"
       && sfc_tag_boundary (if index + 7 < length then Some (Bytes.get source (index + 7)) else None)
    then Some "script"
    else if ascii_case_starts source index "<style"
            && sfc_tag_boundary (if index + 6 < length then Some (Bytes.get source (index + 6)) else None)
    then Some "style"
    else None in
  let resolve name lang = match name with
      | "script" -> vue_script_language lang
      | "style" -> vue_style_language lang
      | "template" ->
        (match lang with
         | None | Some "" -> Some (Html, Standard)
         | Some token when vue_token_matches token "html" -> Some (Html, Standard)
         | Some _ -> None)
      | _ -> None in
  let run_block resolved content_start content_finish =
    match resolved with
    | Some (embedded, dialect) ->
      let child_source = Bytes.sub source content_start (content_finish - content_start) in
      let child = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
      let child_options = { options with dialect } in
      if embedded = JavaScript || embedded = TypeScript then
        scan_javascript ~offset:content_start child_source embedded child_options child
      else if embedded = Css && dialect = Sass then
        scan_sass child_source embedded child_options child
      else scan_slash child_source embedded child_options child;
      merge_sfc_child accumulator content_start child
    | None -> () in
  let rec loop index =
    if index >= length then ()
    else if starts source index "<!--" then loop (html_comment index)
    else if not vue && Bytes.get source index = '{' then
      loop (scan_js_code source language options accumulator (index + 1) (Some 1) 0)
    else if vue && starts source index "</"
         && (let name = vue_skip_whitespace source (index + 2) in
             name < length && sfc_alphabetic (Bytes.get source name)) then
      (match vue_close_end source index with
       | Some finish when vue_void_tag (vue_closing_name source (index + 2)) -> loop finish
       | _ -> add_error accumulator "lexical-ambiguity" "unmatched single-file component end tag" index length)
    else if Bytes.get source index = '<' then begin
      match block index with
      | Some name ->
        let tag_finish = if vue then sfc_html_tag_end source index
          else svelte_tag_end source language options accumulator index in
        (match tag_finish with
         | None -> add_error accumulator "unterminated-html-tag"
             "unterminated single-file component start tag" index length
         | Some tag_finish ->
           let attrs_start = index + 1 + String.length name in
           let attrs = Bytes.sub source attrs_start (max 0 (tag_finish - 1 - attrs_start)) in
           if vue && vue_self_closing attrs then loop tag_finish else
           let lang = tag_attr_value ~vue attrs (Bytes.of_string "lang") in
           let resolved = resolve name lang in
           let close = match resolved with
             | Some (Html, _) ->
               let child = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
               let mode = if vue_has_pre_directive attrs
                 then `Literal else `Active in
               let context = { vue_stack = []; vue_xml = false } in
               let end_tag = scan_vue_template source language options child context mode false tag_finish name in
               let after = Option.bind end_tag (vue_close_end source) in
               Option.iter (fun _ -> merge_sfc_child accumulator 0 child) after;
               after
             | _ ->
               match sfc_find_close ~vue source tag_finish name with
               | None -> if vue && vue_void_tag name then Some length else None
               | Some pos ->
                 let after = if vue then vue_close_end source pos else Some pos in
                 Option.iter (fun _ -> run_block resolved tag_finish pos) after;
                 after in
           (match close with
            | None -> add_error accumulator "unterminated-embedded-language"
                "unterminated single-file component element" index length
            | Some after -> loop after))
      | None ->
        if not (sfc_tag_candidate source index) then loop (index + 1)
        else
          let finish = if vue then sfc_html_tag_end source index
            else svelte_tag_end source language options accumulator index in
          match finish with Some finish -> loop finish | None -> loop (index + 1)
    end else if Bytes.get source index = '\r' || Bytes.get source index = '\n'
    then loop (consume_newline source index)
    else loop (index + 1) in
  loop 0

and scan_vue_template source language options accumulator context mode text content_start name =
  let length = Bytes.length source in
  let terminator = "</" ^ name in
  let rec next i =
    if i >= length then None else
    if Bytes.get source i = '<' then begin
      let after = i + String.length terminator in
      if not text || (vue_text_boundary source after && ascii_case_starts source i terminator)
      then Some i else next (i + 1)
    end
    else if mode = `Active && starts source i "{{" then
      match find_from source (i + 2) "}}" with
      | None -> None
      | Some finish ->
        if scan_vue_javascript `Interpolation source options accumulator (i + 2) finish
        then next (finish + 2) else None
    else next (i + 1) in
  let rec loop index depth =
    match next index with
    | None -> None
    | Some tag when text -> Some tag
    | Some tag when vue_foreign_element context && starts source tag "<![CDATA[" ->
      (match find_from source (tag + 9) "]]>" with
       | None -> None
       | Some close -> loop (close + 3) depth)
    | Some tag when starts source tag "<!--" ->
      (match find_from source (tag + 2) "-->" with
       | None -> None
       | Some close ->
         if mode <> `Opaque then add_comment accumulator source language options HtmlComment tag (close + 3);
         loop (close + 3) depth)
    | Some tag when starts source tag "</" ->
      let elt = vue_closing_name source (tag + 2) in
      (match vue_close_end source tag with
       | None -> None
       | Some finish when vue_void_tag elt -> loop finish depth
       | Some _ when depth = 1 ->
         if String.lowercase_ascii elt = String.lowercase_ascii name then Some tag else None
       | Some finish -> if vue_pop context elt then loop finish (depth - 1) else None)
    | Some tag when not (sfc_tag_candidate source tag) -> loop (tag + 1) depth
    | Some tag ->
      match sfc_html_tag_end source tag with
      | None -> None
      | Some finish when not (sfc_alphabetic (Bytes.get source (tag + 1))) ->
        loop finish depth
      | Some finish ->
        let after_name = sfc_tag_name_end source tag in
        let elt = Bytes.sub_string source (tag + 1) (after_name - tag - 1) in
        let attrs = Bytes.sub source after_name (finish - 1 - after_name) in
        let verbatim = mode <> `Opaque && vue_has_pre_directive attrs in
        if mode = `Active && not verbatim then
          scan_vue_attribute_code source language options accumulator after_name (finish - 1);
        let raw = not context.vue_xml && vue_raw_text elt in
        let text = raw || (not context.vue_xml && vue_rcdata elt) in
        vue_push context elt attrs;
        if vue_void_tag elt || vue_self_closing attrs then begin
          if vue_pop context elt then loop finish depth else None
        end else begin
          if verbatim || text then
            let child_mode = if verbatim || raw then `Opaque else mode in
            let close = scan_vue_template source language options accumulator context child_mode text finish elt in
            Option.bind close (fun pos ->
              if not (vue_pop context elt) then None else
              Option.bind (vue_close_end source pos) (fun end_tag -> loop end_tag depth))
          else loop finish (depth + 1)
        end in
  loop content_start 1

let has_code_before_it source start =
  let limit = min start (Bytes.length source) in
  let rec line_start index =
    if index <= 0 then 0
    else if Bytes.get source (index - 1) = '\n' then index
    else line_start (index - 1)
  in
  let opening = line_start limit in
  let rec loop index =
    index < limit &&
    (not (ascii_whitespace (Bytes.get source index)) || loop (index + 1))
  in loop opening

let line_span source start finish =
  let limit = min finish (Bytes.length source) in
  let rec loop index total =
    if index >= limit then total
    else loop (index + 1) (if Bytes.get source index = '\n' then total + 1 else total)
  in loop (min start limit) 1

let bracket_comment_body raw =
  let start = if String.starts_with ~prefix:"#" raw then 1
    else if String.starts_with ~prefix:"--" raw then 2 else 0 in
  if start = 0 then None else
    let source = Bytes.of_string raw in
    match long_bracket_level source start with
    | None -> None
    | Some level ->
      let content = start + level + 2 in
      let finish, closed = long_bracket_end source content level in
      if closed && finish = String.length raw
      then Some (String.sub raw content (finish - content - level - 2))
      else None

let block_text raw =
  let pairs = ["#|", "|#"; "%{{", "}}%"; "%{", "}%"; "(;", ";)";
               "$(", "$)"; "<#", "#>"; "{{/*", "*/}}"; "{#", "#}"] in
  let body (prefix, suffix) =
    let start = String.length prefix in
    let length = String.length raw - start - String.length suffix in
    if length >= 0 && String.starts_with ~prefix raw && String.ends_with ~suffix raw
    then Some (String.sub raw start length) else None in
  match List.find_map body pairs with
  | Some text -> text
  | None ->
    match bracket_comment_body raw with
    | Some text -> text
    | None -> strip_comment_markers raw

let documentation_text raw text =
  let begins prefix = String.starts_with ~prefix raw in
  let skip s count = String.sub s count (String.length s - count) in
  if begins "|||" then skip raw 3
  else if (begins "(*&" || begins "(*^") && text <> "" then skip text 1
  else if begins "{-" || begins "--" then
    let trimmed = String.trim text in
    if trimmed <> "" && (trimmed.[0] = '|' || trimmed.[0] = '^') then skip trimmed 1
    else text
  else text

let matching_tag source (comment : comment) tags =
  let span = comment.span in
  let raw = Bytes.sub_string source span.start (span.finish - span.start) in
  let text = match comment.kind with
    | Block -> block_text raw
    | DocBlock -> documentation_text raw (block_text raw)
    | DocLine -> documentation_text raw (strip_comment_markers raw)
    | _ -> strip_comment_markers raw in
  let rec skip index =
    if index >= String.length text then index
    else match text.[index] with
      | ' ' | '\t' | '\r' | '\n' | '*' | '!' | '-' | '/' | '#' -> skip (index + 1)
      | _ -> index
  in
  let opening = skip 0 in
  let body = String.uppercase_ascii
      (String.sub text opening (String.length text - opening)) in
  let opens_with tag =
    let tag = String.uppercase_ascii tag in
    String.starts_with ~prefix:tag body
    && (String.length body = String.length tag
        || match body.[String.length tag] with
           | 'A' .. 'Z' | '0' .. '9' -> false
           | _ -> true)
  in
  List.find_opt opens_with tags

let documented (comment : comment) =
  match comment.kind with DocLine | DocBlock -> true | _ -> false

let joins_documentation (comment : comment) =
  documented comment || comment.disposition = Remove

let documentation_lines source run =
  let count (previous, total) (comment : comment) =
    if not (documented comment) then previous, total
    else
      let start = comment.span.start and finish = comment.span.finish in
      let overlap = match previous with
        | Some stop when line_span source stop start = 1 -> 1
        | _ -> 0 in
      Some finish, total + line_span source start finish - overlap in
  snd (List.fold_left count (None, 0) run)

let prose_runs ?(separate_docs = false) source (comments : comment list) : comment list list =
  let rec build last_doc (acc : comment list list) (current : comment list) = function
    | [] -> List.rev (if current = [] then acc else List.rev current :: acc)
    | (comment : comment) :: rest ->
      (match current with
       | [] -> build None acc [comment] rest
       | (previous : comment) :: _ ->
         let last_doc = if separate_docs && documented previous
           then Some previous.span.finish else last_doc in
         let adjacent = match last_doc with
           | Some stop when documented comment -> line_span source stop comment.span.start <= 2
           | _ -> true in
         let gap = comment.span.start - previous.span.finish in
         let between = if gap <= 0 then ""
           else Bytes.sub_string source previous.span.finish gap in
         let only_space = String.for_all ascii_whitespace between in
         let newlines = String.fold_left
             (fun total character -> if character = '\n' then total + 1 else total)
             0 between in
         if adjacent && only_space && newlines <= 1
            && (if separate_docs && (joins_documentation previous || joins_documentation comment)
                then joins_documentation previous && joins_documentation comment
                else not (has_code_before_it source comment.span.start))
         then build last_doc acc (comment :: current) rest
         else build None (List.rev current :: acc) [comment] rest)
  in build None [] [] comments

let marker_bounds_with raw openers closers =
  let longest matches candidates =
    List.fold_left (fun best marker ->
      if matches marker then max best (String.length marker) else best) 0 candidates in
  let start = longest (fun marker -> String.starts_with ~prefix:marker raw) openers in
  let finish = String.length raw
    - longest (fun marker -> String.ends_with ~suffix:marker raw) closers in
  (min start finish, finish)

let is_utf8 raw =
  let length = String.length raw in
  let continuation index =
    index < length && Char.code raw.[index] land 0xC0 = 0x80 in
  let rec loop index =
    if index >= length then true
    else
      let byte = Char.code raw.[index] in
      if byte < 0x80 then loop (index + 1)
      else if byte land 0xE0 = 0xC0 then
        byte >= 0xC2 && continuation (index + 1) && loop (index + 2)
      else if byte land 0xF0 = 0xE0 then
        continuation (index + 1) && continuation (index + 2) && loop (index + 3)
      else if byte land 0xF8 = 0xF0 then
        byte <= 0xF4 && continuation (index + 1) && continuation (index + 2)
        && continuation (index + 3) && loop (index + 4)
      else false
  in loop 0

let is_ascii_punctuation = function
  | '!' .. '/' | ':' .. '@' | '[' .. '`' | '{' .. '~' -> true
  | _ -> false

let space_after_marker raw openers closers =
  let (start, finish) = marker_bounds_with raw openers closers in
  if start = 0 || start >= finish then None
  else
    let first = raw.[start] in
    if ascii_whitespace first || is_ascii_punctuation first then None
    else Some (String.sub raw 0 start ^ " " ^ String.sub raw start (String.length raw - start))

let trailing_whitespace raw =
  let lines = String.split_on_char '\n' raw in
  let trim line =
    let carriage = String.ends_with ~suffix:"\r" line in
    let body = if carriage then String.sub line 0 (String.length line - 1) else line in
    let rec last index =
      if index <= 0 then 0
      else match body.[index - 1] with
        | ' ' | '\t' | '\011' | '\012' -> last (index - 1)
        | _ -> index
    in
    String.sub body 0 (last (String.length body)) ^ (if carriage then "\r" else "")
  in
  let rewritten = String.concat "\n" (List.map trim lines) in
  if rewritten = raw then None else Some rewritten

let code_point text index =
  let length = String.length text in
  if index >= length then None
  else
    let byte offset = Char.code text.[index + offset] in
    let first = byte 0 in
    let continuation value = value land 0xc0 = 0x80 in
    if first < 0x80 then Some (first, 1)
    else if first land 0xe0 = 0xc0 && index + 1 < length && continuation (byte 1) then
      Some (((first land 0x1f) lsl 6) lor (byte 1 land 0x3f), 2)
    else if first land 0xf0 = 0xe0 && index + 2 < length
            && continuation (byte 1) && continuation (byte 2) then
      Some (((first land 0x0f) lsl 12) lor ((byte 1 land 0x3f) lsl 6)
            lor (byte 2 land 0x3f), 3)
    else if first land 0xf8 = 0xf0 && index + 3 < length
            && continuation (byte 1) && continuation (byte 2) && continuation (byte 3) then
      Some (((first land 0x07) lsl 18) lor ((byte 1 land 0x3f) lsl 12)
            lor ((byte 2 land 0x3f) lsl 6) lor (byte 3 land 0x3f), 4)
    else Some (first, 1)

let code_points text =
  let rec loop index acc =
    match code_point text index with
    | None -> List.rev acc
    | Some (value, width) -> loop (index + width) ((index, value, width) :: acc)
  in loop 0 []

let is_sentence_ender = function
  | 0x2e | 0x21 | 0x3f
  | 0x3002 | 0xff0e | 0xff01 | 0xff1f | 0x2026 | 0x2025 -> true
  | _ -> false

let is_closer = function
  | 0x22 | 0x27 | 0x29 | 0x5d | 0x7d
  | 0xbb | 0x201d | 0x2019 | 0x300d | 0x300f | 0xff09 | 0x3011 -> true
  | _ -> false

let is_clause_ender = function
  | 0x2c | 0x3b | 0x3a
  | 0x3001 | 0xff0c | 0xff1b | 0xff1a
  | 0x2014 | 0x2013 -> true
  | _ -> false

let written_without_spaces value =
  (value >= 0x3000 && value <= 0x303f) || (value >= 0x3040 && value <= 0x30ff)
  || (value >= 0x3400 && value <= 0x4dbf) || (value >= 0x4e00 && value <= 0x9fff)
  || (value >= 0xac00 && value <= 0xd7af) || (value >= 0xf900 && value <= 0xfaff)
  || (value >= 0xff00 && value <= 0xffef)

let rec previous_scalar text index =
  if index <= 0 then None
  else
    let start = index - 1 in
    if Char.code text.[start] land 0xc0 = 0x80 then previous_scalar text start
    else Some (start, fst (utf8_decode text start))

let alphanumeric scalar =
  let character = Uchar.of_int scalar in
  Uucp.Alpha.is_alphabetic character ||
  match Uucp.Gc.general_category character with
  | `Nd | `Nl | `No -> true
  | _ -> false

let ends_a_word text offset =
  match previous_scalar text offset with
  | None -> false
  | Some (_, value) ->
    alphanumeric value || is_closer value || is_sentence_ender value
    || written_without_spaces value || value = 0x60

let abbreviations = [
  "e.g"; "i.e"; "etc"; "cf"; "vs"; "al"; "mr"; "mrs"; "ms"; "dr"; "prof";
  "fig"; "no"; "vol"; "ch"; "pp"; "st"; "approx" ]

let abbreviation_before text offset =
  let rec boundary index =
    match previous_scalar text index with
    | Some (start, scalar) when not (unicode_whitespace scalar) -> boundary start
    | _ -> index in
  let rec check index =
    if index >= offset then false
    else
      let scalar, width = utf8_decode text index in
      if not (alphanumeric scalar) then check (index + width)
      else index + width = offset ||
        List.mem (String.lowercase_ascii (String.sub text index (offset - index))) abbreviations in
  check (boundary offset)

let in_code_span text offset =
  let rec count index total =
    if index >= offset then total
    else count (index + 1) (if text.[index] = '`' then total + 1 else total) in
  count 0 0 mod 2 = 1

let sentences text =
  let points = Array.of_list (code_points text) in
  let out = ref [] and start = ref 0 and index = ref 0 in
  let emit cut =
    let piece = unicode_trim (String.sub text !start (cut - !start)) in
    if piece <> "" then out := piece :: !out;
    start := cut in
  while !index < Array.length points do
    let (offset, value, _) = points.(!index) in
    if in_code_span text offset || not (is_sentence_ender value)
       || not (ends_a_word text offset) then incr index
    else begin
      let finish = ref (!index + 1) in
      while !finish < Array.length points
            && (let (_, value, _) = points.(!finish) in is_closer value) do
        incr finish
      done;
      let after = if !finish < Array.length points
        then (let (_, value, _) = points.(!finish) in Some value) else None in
      let breaks = match value with
        | 0x2e | 0x21 | 0x3f ->
          (match after with
           | Some value -> unicode_whitespace value && not (abbreviation_before text offset)
           | None -> false)
        | _ -> after <> None in
      if not breaks then index := !finish
      else begin
        let cut = if !finish < Array.length points
          then (let (at, _, _) = points.(!finish) in at) else String.length text in
        emit cut;
        index := !finish
      end
    end
  done;
  let rest = unicode_trim (String.sub text !start (String.length text - !start)) in
  if rest <> "" then out := rest :: !out;
  match List.rev !out with [] -> [ "" ] | pieces -> pieces

let join held =
  let buffer = Buffer.create 128 in
  List.iter (fun piece ->
    let piece = unicode_trim piece in
    if piece <> "" then begin
      if Buffer.length buffer > 0 then begin
        let so_far = Buffer.contents buffer in
        let before = List.fold_left (fun _ (_, value, _) -> Some value) None
            (code_points so_far) in
        let after = match code_point piece 0 with Some (value, _) -> Some value | None -> None in
        let hug = match before, after with
          | Some before, Some after ->
            written_without_spaces before && written_without_spaces after
          | _ -> false in
        if not hug then Buffer.add_char buffer ' '
      end;
      Buffer.add_string buffer piece
    end) held;
  Buffer.contents buffer

let fence_marker line =
  let indent = ref 0 in
  while !indent < String.length line && line.[!indent] = ' ' do incr indent done;
  if !indent >= 4 || !indent >= String.length line then None
  else
    let marker = line.[!indent] in
    if marker <> '`' && marker <> '~' then None
    else
      let run = ref 0 in
      while !indent + !run < String.length line && line.[!indent + !run] = marker do incr run done;
      if !run >= 3 then Some marker else None

let opens_a_list_item trimmed =
  let length = String.length trimmed in
  if length > 0 && (trimmed.[0] = '-' || trimmed.[0] = '*' || trimmed.[0] = '+')
     && (length = 1 || trimmed.[1] = ' ') then true
  else
    let digits = ref 0 in
    while !digits < length && trimmed.[!digits] >= '0' && trimmed.[!digits] <= '9' do
      incr digits done;
    !digits > 0 && !digits < length
    && (trimmed.[!digits] = '.' || trimmed.[!digits] = ')')
    && (!digits + 1 = length || trimmed.[!digits + 1] = ' ')

let opens_a_link_reference trimmed =
  if not (String.starts_with ~prefix:"[" trimmed) then false
  else
    let rest = String.sub trimmed 1 (String.length trimmed - 1) in
    let rec find index =
      if index + 1 >= String.length rest then None
      else if rest.[index] = ']' && rest.[index + 1] = ':' then Some (index + 2)
      else find (index + 1) in
    match find 0 with
    | None -> false
    | Some at ->
      let destination = String.trim (String.sub rest at (String.length rest - at)) in
      destination <> "" && not (String.exists (fun c -> c = ' ' || c = '\t') destination)

let ends_in_a_drawn_run trimmed =
  let length = String.length trimmed in
  if length = 0 then false
  else
    let last = trimmed.[length - 1] in
    if not (last = '-' || last = '=' || last = '_' || last = '*' || last = '~' || last = '#')
    then false
    else
      let rec run index = if index >= 0 && trimmed.[index] = last then run (index - 1) else length - 1 - index in
      run (length - 1) >= 4

let is_rule trimmed =
  let marker = trimmed.[0] in
  ((marker = '-' || marker = '=' || marker = '_' || marker = '*')
   && String.length trimmed >= 3
   && String.for_all (fun c -> c = marker || c = ' ' || c = '\t') trimmed)
  || ends_in_a_drawn_run trimmed

let opens_a_named_section trimmed =
  match String.index_opt trimmed ':' with
  | None -> false
  | Some at ->
    at > 0 && at <= 12
    && String.for_all (fun c -> (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z'))
         (String.sub trimmed 0 at)
    && trimmed.[0] >= 'A' && trimmed.[0] <= 'Z'
    && String.trim (String.sub trimmed (at + 1) (String.length trimmed - at - 1)) = ""

let is_aligned trimmed =
  let rec loop index runs =
    if index + 1 >= String.length trimmed then runs
    else if trimmed.[index] = ' ' && trimmed.[index + 1] = ' ' then
      let rest = ref (index + 2) in
      while !rest < String.length trimmed && trimmed.[!rest] = ' ' do incr rest done;
      loop !rest (runs + 1)
    else loop (index + 1) runs
  in loop 0 0 >= 2

let reads_as_code trimmed =
  String.ends_with ~suffix:"{" trimmed || String.ends_with ~suffix:"}" trimmed

let reads_as_prose line =
  let leading = unicode_indent line in
  if leading >= 2 || leading = String.length line then false
  else
    let trimmed = String.sub line leading (String.length line - leading) in
    let first = trimmed.[0] in
    if first = '#' || first = '>' || first = '|' then false
    else if is_rule trimmed || opens_a_list_item trimmed then false
    else if first = '@' || first = '\\' || first = ':' then false
    else if opens_a_named_section trimmed then false
    else if opens_a_link_reference trimmed then false
    else if is_aligned trimmed then false
    else not (reads_as_code trimmed)

let ends_at_a_break line =
  let trimmed = String.trim line in
  let points = List.rev (code_points trimmed) in
  let rec loop = function
    | [] -> false
    | (_, value, _) :: rest ->
      if is_closer value then loop rest
      else is_sentence_ender value || is_clause_ender value
  in loop points

type marker = { first : string; rest : string }

let no_marker = { first = ""; rest = "" }
let is_item marker = marker.first <> ""

let opens_an_item line =
  let indent = unicode_indent line in
  let trimmed = String.sub line indent (String.length line - indent) in
  if not (opens_a_list_item trimmed) then None
  else match String.index_opt trimmed ' ' with
  | None -> None
  | Some at ->
    let width = at + unicode_indent (String.sub trimmed at (String.length trimmed - at)) in
    let marker = String.sub trimmed 0 width in
    let indentation = String.sub line 0 indent in
    Some { first = indentation ^ marker;
           rest = indentation ^ String.make (List.length (code_points marker)) ' ' }

let continues_an_item line under =
  let indent = unicode_indent line in
  let trimmed = String.sub line indent (String.length line - indent) in
  trimmed <> "" && reads_as_prose trimmed
  && indent >= 1 && indent <= List.length (code_points under.rest) + 1

let reflow lines wrap =
  if not (wrap_rewrites wrap) then None
  else begin
    let out = ref [] and held = ref [] and fenced = ref false in
    let under = ref no_marker in
    let flush () =
      if !held <> [] then begin
        let joined = join (List.rev !held) in
        held := [];
        let pieces = if wrap_breaks_sentences wrap then sentences joined else [ joined ] in
        List.iteri (fun index piece ->
          let prefix = if index = 0 then (!under).first else (!under).rest in
          out := (prefix ^ piece) :: !out) pieces
      end in
    let array = Array.of_list lines in
    Array.iteri (fun index line ->
      let opener = fence_marker line in
      if !fenced || opener <> None then begin
        flush (); under := no_marker;
        out := line :: !out;
        if opener <> None then fenced := not !fenced
      end else begin
        let handled =
          match opens_an_item line with
          | Some marker ->
            flush (); under := marker;
            held := String.sub line (String.length marker.first)
                      (String.length line - String.length marker.first) :: !held;
            true
          | None ->
            if is_item !under && continues_an_item line !under then begin
              held := String.trim line :: !held; true
            end else if reads_as_prose line then begin
              if is_item !under then begin flush (); under := no_marker end;
              held := line :: !held; true
            end else begin
              flush (); under := no_marker;
              out := line :: !out; false
            end in
        if handled then begin
          let carries_on =
            index + 1 < Array.length array
            && fence_marker array.(index + 1) = None
            && opens_an_item array.(index + 1) = None
            && (if is_item !under then continues_an_item array.(index + 1) !under
                else reads_as_prose array.(index + 1)) in
          if ends_at_a_break line || not carries_on then begin
            flush ();
            under := if carries_on && is_item !under
              then { first = (!under).rest; rest = (!under).rest }
              else no_marker
          end
        end
      end) array;
    flush ();
    let result = List.rev !out in
    if result = lines then None else Some result
  end

let restyle raw rules openers closers =
  if style_rules_empty rules || not (is_utf8 raw) then None
  else
    let apply (bytes, first) rule =
      if not (style_rule_asked_for rules rule) then (bytes, first)
      else
        let next = match rule with
          | Wrap -> None
          | SpaceAfterMarker -> space_after_marker bytes openers closers
          | TrailingWhitespace -> trailing_whitespace bytes
        in
        match next with
        | None -> (bytes, first)
        | Some bytes -> (bytes, (match first with None -> Some rule | some -> some))
    in
    match List.fold_left apply (raw, None) all_style_rules with
    | (_, None) -> None
    | (bytes, Some rule) -> Some (rule, bytes)

let subject_to_shape = function
  | Line | Block | HtmlComment -> true
  | DocLine | DocBlock | License | Directive | Shebang | Encoding
  | OptimizerHint | VersionComment | LoadBearing -> false

let named_outright options kind raw =
  mem_kind kind options.keep_kinds || regex_matches options.keep_regex raw

let unnamed source options (comment : comment) =
  let raw = Bytes.sub_string source comment.span.start
      (max 0 (comment.span.finish - comment.span.start)) in
  comment.kept_by_regex = None
  && not (named_outright options comment.kind raw)

let reachable source options (comment : comment) =
  subject_to_shape comment.kind && unnamed source options comment

let apply_keep_blocks source code options (comments : comment list) =
  if options.keep_regex = [] then comments else
  let raw (comment : comment) =
    Bytes.sub_string source comment.span.start
      (comment.span.finish - comment.span.start) in
  let keep run =
    let rec first_pattern index = function
      | [] -> None
      | pattern :: rest ->
        if List.exists (fun comment -> regex_matches [pattern] (raw comment)) run
        then Some (index, pattern)
        else first_pattern (index + 1) rest in
    match first_pattern 0 options.keep_regex with
    | None -> run
    | Some matched ->
      List.map (fun (comment : comment) ->
        if named_outright options comment.kind (raw comment) then comment
        else { comment with disposition = Keep "kept by keep_regex";
          kept_by_regex = Some matched }) run in
  let rec blocks current complete = function
    | [] -> List.concat (List.rev (keep (List.rev current) :: complete))
    | comment :: rest ->
      (match current with
       | previous :: _ when adjacent_comments code previous comment ->
         blocks (comment :: current) complete rest
       | [] -> blocks [comment] complete rest
       | _ -> blocks [comment] (keep (List.rev current) :: complete) rest) in
  blocks [] [] comments

let apply_allow_rules source options (comments : comment list) : comment list =
  let rules = options.allow in
  let code =
    if options.keep_regex = [] && rules.trailing <> Some false
       && rules.max_lines = None && rules.max_doc_lines = None then source
    else match Literate.project source options.dialect with
      | Ok (_, mask) when Bytes.length mask = 0 -> source
      | Ok (visible, _) ->
        Bytes.fill visible 0 (byte_order_mark_width source) ' ';
        Bytes.iteri (fun i c ->
          if c = '\r' && not (starts source i "\r\n") then Bytes.set visible i '\n') visible;
        visible
      | Error _ -> source in
  let comments = apply_keep_blocks source code options comments in
  let tags = rules.tags @ rules.expiring_tags in
  if options.policy = RemoveNothing then comments
  else if tags = [] && rules.max_lines = None && rules.max_doc_lines = None
          && rules.trailing = None then comments
  else
    let tagged comment =
      if comment.disposition <> Remove then comment
      else match matching_tag source comment tags with
        | Some tag -> decide comment (Tagged tag)
        | None -> comment
    in
    let comments = if tags = [] then comments else List.map tagged comments in
    let untrailing comment =
      if rules.trailing = Some false
         && comment.disposition <> Remove
         && reachable source options comment
         && has_code_before_it code comment.span.start
      then decide comment Trailing
      else comment
    in
    let comments = List.map untrailing comments in
    let limit_runs ~separate_docs applies bound input =
      match bound with
      | None -> input
      | Some limit ->
        prose_runs ~separate_docs code input
        |> List.concat_map (function
          | [] -> []
          | ((first : comment) :: _ as run) ->
            let last : comment = List.nth run (List.length run - 1) in
            let lines = if separate_docs then documentation_lines code run
              else line_span code first.span.start last.span.finish in
            if lines <= limit then run
            else List.map (fun (comment : comment) ->
              if applies comment && unnamed source options comment
              then decide comment (TooLong (lines, limit))
              else comment) run)
    in
    comments
    |> limit_runs ~separate_docs:false
      (fun (comment : comment) -> subject_to_shape comment.kind) rules.max_lines
    |> limit_runs ~separate_docs:true documented rules.max_doc_lines

let run_terminator source (first : comment) =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then "\n"
    else if Bytes.get source index = '\n' then
      if index > 0 && Bytes.get source (index - 1) = '\r' then "\r\n" else "\n"
    else loop (index + 1) in
  loop first.span.finish

let take_run_apart source openers (run : comment list) =
  let line_start index =
    let rec back at = if at <= 0 then 0
      else if Bytes.get source (at - 1) = '\n' then at else back (at - 1) in
    back (min index (Bytes.length source)) in
  let rec loop opener indent bodies = function
    | [] -> (match opener, indent with
      | Some opener, Some indent -> Some (opener, indent, List.rev bodies)
      | _ -> None)
    | (comment : comment) :: rest ->
      let raw = Bytes.sub_string source comment.span.start
          (max 0 (comment.span.finish - comment.span.start)) in
      if String.contains raw '\n' then None
      else
        let found = List.fold_left (fun best marker ->
          if String.starts_with ~prefix:marker raw
          then (match best with
            | Some (current : string) when String.length current >= String.length marker -> best
            | _ -> Some marker)
          else best) None openers in
        match found with
        | None -> None
        | Some found when String.length raw > String.length found
                          && raw.[String.length found] = found.[String.length found - 1] -> None
        | Some found when opener <> None && opener <> Some found -> None
        | Some found ->
          let start = line_start comment.span.start in
          let here = Bytes.sub_string source start (comment.span.start - start) in
          if not (String.for_all (fun c -> c = ' ' || c = '\t') here) then None
          else if indent <> None && indent <> Some here then None
          else
            let rest_of = String.sub raw (String.length found)
                (String.length raw - String.length found) in
            let body =
              if String.length rest_of > 0 && (rest_of.[0] = ' ' || rest_of.[0] = '\t')
              then String.sub rest_of 1 (String.length rest_of - 1)
              else rest_of in
            let body = unicode_trim_from body 0 in
            loop (Some found) (match indent with None -> Some here | some -> some)
              (body :: bodies) rest
  in loop None None [] run

let label body =
  match String.index_opt body ':' with
  | None -> []
  | Some at ->
    let word = String.sub body 0 at in
    let next_is_space =
      at + 1 >= String.length body || body.[at + 1] = ' ' in
    if String.length word >= 2 && String.length word <= 16
       && String.for_all (fun c ->
            (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c = '_') word
       && next_is_space
    then [ word ] else []

let shared_tag bodies tags =
  let opening body =
    List.fold_left (fun best tag ->
      let length = String.length tag in
      if String.length body >= length
         && String.lowercase_ascii (String.sub body 0 length) = String.lowercase_ascii tag
      then
        let rest = ref length in
        if !rest < String.length body && body.[!rest] = '(' then begin
          while !rest < String.length body && body.[!rest] <> ')' do incr rest done;
          if !rest < String.length body then incr rest
        end;
        if !rest < String.length body
           && (body.[!rest] = ':' || body.[!rest] = '-' || body.[!rest] = '.')
        then incr rest;
        while !rest < String.length body && body.[!rest] = ' ' do incr rest done;
        let found = String.sub body 0 !rest in
        (match best with
         | Some (current : string) when String.length current >= String.length found -> best
         | _ -> Some found)
      else best) None (tags @ label body) in
  match bodies with
  | [] -> None
  | first :: _ ->
    match opening first with
    | None ->
      if List.for_all (fun body -> opening body = None) bodies then Some "" else None
    | Some tag ->
      if List.for_all (fun body -> opening body = Some tag) bodies then Some tag else None

let is_block kind raw closers =
  (match kind with Block | DocBlock | HtmlComment -> true | _ -> false)
  || String.contains raw '\n'
  || List.exists (fun closer -> String.ends_with ~suffix:closer raw) closers

let continuation_prefix interior star =
  let carrying = List.filter (fun row -> String.trim row <> "") interior in
  match carrying with
  | [] -> None
  | first :: rest ->
    let shared = List.fold_left (fun shared row ->
      let limit = min (String.length shared) (String.length row) in
      let common = ref 0 in
      while !common < limit && shared.[!common] = row.[!common] do incr common done;
      String.sub shared 0 !common) first rest in
    let cut = ref 0 in
    while !cut < String.length shared
          && (shared.[!cut] = ' ' || shared.[!cut] = '\t' || shared.[!cut] = star) do
      incr cut done;
    Some (String.sub shared 0 !cut)

let strip_one_space text =
  if String.length text > 0 && text.[0] = ' '
  then String.sub text 1 (String.length text - 1) else text

let trim_end text =
  let stop = ref (String.length text) in
  while !stop > 0 && (text.[!stop - 1] = ' ' || text.[!stop - 1] = '\t') do decr stop done;
  String.sub text 0 !stop

let reflow_block raw rules openers closers =
  let rec lone_carriage_return start =
    match String.index_from_opt raw start '\r' with
    | None -> false
    | Some at -> at + 1 = String.length raw || raw.[at + 1] <> '\n'
                 || lone_carriage_return (at + 2) in
  if not (String.contains raw '\n') || lone_carriage_return 0 then None
  else
    let longest candidates matches = List.fold_left (fun best marker ->
      if matches marker then
        match best with
        | Some (current : string) when String.length current >= String.length marker -> best
        | _ -> Some marker
      else best) None candidates in
    match longest openers (fun m -> String.starts_with ~prefix:m raw),
          longest closers (fun m -> String.ends_with ~suffix:m raw) with
    | Some opener, Some _
      when String.length raw > String.length opener
           && raw.[String.length opener] = opener.[String.length opener - 1] -> None
    | Some opener, Some closer ->
      let star = if opener = "/*!" then '*' else opener.[String.length opener - 1] in
      let inner = String.sub raw (String.length opener)
          (String.length raw - String.length opener - String.length closer) in
      let rows = String.split_on_char '\n' inner
                 |> List.map (fun row ->
                   if String.ends_with ~suffix:"\r" row
                   then String.sub row 0 (String.length row - 1) else row) in
      (match rows with
       | [] | [ _ ] -> None
       | first :: interior ->
         let last = List.nth interior (List.length interior - 1) in
         let closer_alone =
           String.trim (String.concat "" (String.split_on_char star (String.trim last))) = "" in
         let carrying = if closer_alone
           then List.filteri (fun index _ -> index < List.length interior - 1) interior
           else interior in
         (match continuation_prefix carrying star with
          | None -> None
          | Some prefix ->
            let bodies = trim_end (strip_one_space first)
              :: List.map (fun row ->
                let body = if String.starts_with ~prefix row
                  then String.sub row (String.length prefix) (String.length row - String.length prefix)
                  else String.trim row in
                trim_end (strip_one_space body)) carrying in
            (match reflow bodies rules.wrap with
             | None -> None
             | Some rewritten ->
               let terminator = if contains raw "\r\n" then "\r\n" else "\n" in
               let buffer = Buffer.create (String.length raw + 16) in
               List.iteri (fun index body ->
                 if index = 0 then begin
                   Buffer.add_string buffer opener;
                   if body <> "" then Buffer.add_char buffer ' '
                 end else begin
                   Buffer.add_string buffer terminator;
                   if body = "" then Buffer.add_string buffer (trim_end prefix)
                   else begin
                     Buffer.add_string buffer prefix;
                     if not (String.ends_with ~suffix:" " prefix) then Buffer.add_char buffer ' '
                   end
                 end;
                 Buffer.add_string buffer body) rewritten;
               if closer_alone then begin
                 Buffer.add_string buffer terminator;
                 let indent = ref 0 in
                 while !indent < String.length prefix
                       && (prefix.[!indent] = ' ' || prefix.[!indent] = '\t') do
                   incr indent done;
                 Buffer.add_string buffer (String.sub prefix 0 !indent);
                 Buffer.add_string buffer closer
               end else begin
                 Buffer.add_char buffer ' ';
                 Buffer.add_string buffer closer
               end;
               let after = Buffer.contents buffer in
               if after = raw then None else Some (Bytes.of_string after))))
    | _ -> None

let reflow_run source (run : comment list) rules openers closers tags =
  if not (wrap_rewrites rules.wrap) then None
  else match run with
  | [] -> None
  | [ only ] when is_block only.kind (Bytes.sub_string source only.span.start
      (max 0 (only.span.finish - only.span.start))) closers ->
    let raw = Bytes.sub_string source only.span.start
        (max 0 (only.span.finish - only.span.start)) in
    (match reflow_block raw rules openers closers with
     | Some after when Option.is_none
         (reflow_block (Bytes.to_string after) rules openers closers) -> Some after
     | _ -> None)
  | first :: _ ->
    match take_run_apart source openers run with
    | None -> None
    | Some (opener, indent, bodies) ->
      match shared_tag bodies tags with
      | None -> None
      | Some tag ->
      let bodies = List.map (fun body ->
        String.sub body (String.length tag) (String.length body - String.length tag)) bodies in
      match reflow bodies rules.wrap with
      | None -> None
      | Some rewritten ->
        let terminator = run_terminator source first in
        let buffer = Buffer.create 256 in
        List.iteri (fun index body ->
          if index > 0 then begin
            Buffer.add_string buffer terminator;
            Buffer.add_string buffer indent
          end;
          Buffer.add_string buffer opener;
          if body <> "" || tag <> "" then Buffer.add_char buffer ' ';
          Buffer.add_string buffer tag;
          Buffer.add_string buffer body) rewritten;
        let last = List.nth run (List.length run - 1) in
        let before = Bytes.sub_string source first.span.start
            (max 0 (last.span.finish - first.span.start)) in
        let after = Buffer.contents buffer in
        if after = before then None else Some (Bytes.of_string after)

let reads_a_preamble = function
  | Python | Ruby -> true
  | Rust | Ocaml | C | Cpp | Go | Java | JavaScript | TypeScript | Shell | Html
  | Css | Jsonc | Sql | Kotlin | Toml | Lua | Yaml | Php | Zig | R | Dart
  | Swift | CSharp | Scala | Vue | Svelte | Markdown | Perl | Haskell | Lean | Rocq
  | Agda | Idris | Isabelle | Sml | Fstar | Whyml | Dafny | Boogie | Viper | Tla
  | Quint | Alloy | Smtlib | Pvs | Acl2 | Metamath | Mizar | Twelf | Tptp | Nusmv
  | Promela | Ada | Systemverilog | Cryptol | Saw | Dedukti | Lambdapi | Abella
  | Beluga | Easycrypt | Proverif | Tamarin | Prism | Bmethod | Vhdl | Dimacs | Cabal
  | Ninja | Properties | Ini | Batch | Dockerfile | Makefile | Cmake | Meson | Gn
  | Starlark | Just | Gitconfig | Opam | Dune | Dotenv | Earthly | Fish | Nushell | Protobuf
  | Rego | Hcl | Nix | Dhall | Jsonnet | Cue | Bicep | Groovy | Powershell | Puppet
  | Xml | Jinja | Gotemplate | Bazelrc | Xcconfig | Unknown -> false

let safe_to_reflow source language (run : comment list) =
  match run with
  | [] -> false
  | first :: _ ->
    not (preserves_doc_layout language first.kind) &&
    not (List.exists (fun (comment : comment) ->
      comment.disposition = Keep yaml_structural_trail) run)
    && (not (reads_a_preamble language) || line_span source 0 first.span.start > 2)

let rust_summary_breaks source (run : comment list) rules openers closers =
  let separator (comment : comment) =
    let span = comment.span in
    comment.kind = DocLine && span.finish - span.start >= 3 &&
    String.trim (Bytes.sub_string source (span.start + 3) (span.finish - span.start - 3)) = "" in
  match run with
  | first :: tail when first.kind = DocLine && first.span.finish - first.span.start >= 3 &&
      (match tail with [] -> true | next :: _ -> separator next) ->
    let start = first.span.start + 3 in
    let length = max 0 (first.span.finish - start) in
    let text = String.trim (Bytes.sub_string source start length) in
    let rec exceeds offset left =
      if offset >= String.length text then false
      else if left = 0 then true
      else
        let decoded = String.get_utf_8_uchar text offset in
        Uchar.utf_decode_is_valid decoded &&
        exceeds (offset + Uchar.utf_decode_length decoded) (left - 1)
    in if is_utf8 text && exceeds 0 200 then
      match reflow_run source [first] rules openers closers [] with
      | Some replacement -> line_span replacement 0 (Bytes.length replacement) - 1
      | None -> 0
    else 0
  | _ -> 0

let apply_style_rules_with ?(warn = fun _ -> ()) source language options openers closers (comments : comment list)
    : comment list * prose_run list =
  if style_rules_empty options.style then (comments, [])
  else begin
    let eligible run =
      let reachable (comment : comment) =
        (match comment.disposition with Keep _ -> true | Remove | Rewrite _ -> false)
        && Option.is_none comment.embedded_layout && subject_to_style comment.kind in
      let alone (comment : comment) =
        is_block comment.kind (Bytes.sub_string source comment.span.start
          (max 0 (comment.span.finish - comment.span.start))) closers in
      let stretches, open_ = List.fold_left (fun (stretches, open_) comment ->
        if not (reachable comment) then
          ((if open_ = [] then stretches else List.rev open_ :: stretches), [])
        else if alone comment then
          ([ comment ] :: (if open_ = [] then stretches else List.rev open_ :: stretches), [])
        else (stretches, comment :: open_)) ([], []) run in
      List.rev (if open_ = [] then stretches else List.rev open_ :: stretches) in
    let candidate defer run =
      if preserves_layout language || run = [] || not (safe_to_reflow source language run) then None
      else
        let tags = if subject_to_shape (List.hd run).kind
          then options.allow.tags @ options.allow.expiring_tags else [] in
        let breaks = if language = Rust && options.style.wrap = Sentence
          then rust_summary_breaks source run options.style openers closers
          else 0 in
        let run = if breaks > 0 then begin
            defer (List.hd run).span breaks;
            match run with _ :: _ :: body -> body | _ -> []
          end else run in
        if run = [] then None else
        match reflow_run source run options.style openers closers tags with
        | None -> None
        | Some replacement ->
          let first = List.hd run and last = List.nth run (List.length run - 1) in
          Some { run_span = { start = first.span.start; finish = last.span.finish };
                 run_origin = Comments; run_rule = Wrap;
                 run_replacement = replacement } in
    let bound = if options.policy = RemoveNothing then None else options.allow.max_doc_lines in
    let separate_docs = Option.is_some bound in
    let reflow_group group =
      let summaries = ref [] in
      let defer span breaks = summaries := (span, breaks) :: !summaries in
      let report () = List.iter (fun (span, _) ->
        warn { code = "rust-summary"; message = "Choose where the Rust summary ends before wrapping the first paragraph.";
               severity = Warning; span }) (List.rev !summaries) in
      let runs = List.filter_map (candidate defer) (eligible group) in
      match bound, group with
      | Some limit, first :: _ when joins_documentation first && (runs <> [] || !summaries <> []) ->
        let original = documentation_lines source group in
        let updated = List.fold_left (fun count run ->
          let span = run.run_span and bytes = run.run_replacement in
          count - line_span source span.start span.finish + line_span bytes 0 (Bytes.length bytes)
        ) original runs in
        let allowed = max original limit in
        let proposed = List.fold_left (fun n (_, breaks) -> n + breaks) updated !summaries in
        if proposed <= allowed then report ();
        if updated > allowed then [] else runs
      | _ -> report (); runs in
    let runs = List.concat_map reflow_group (prose_runs ~separate_docs source comments) in
    let covered (span : byte_span) =
      List.exists (fun run ->
        run.run_span.start <= span.start && span.finish <= run.run_span.finish) runs in
    let comments = List.map (fun (comment : comment) ->
      match comment.disposition with
      | Remove | Rewrite _ -> comment
      | Keep _ ->
        if Option.is_some comment.embedded_layout || (preserves_layout language && comment.kind <> Line) ||
           preserves_doc_layout language comment.kind ||
           not (subject_to_style comment.kind) || covered comment.span then comment
        else
          let raw = Bytes.sub_string source comment.span.start
              (max 0 (comment.span.finish - comment.span.start)) in
          match restyle raw options.style openers closers with
          | None -> comment
          | Some (rule, replacement) ->
            { comment with disposition = Rewrite (rule, Bytes.of_string replacement) })
      comments in
    let document_runs =
      if language <> Markdown || not (wrap_rewrites options.style.wrap) then []
      else begin
        let text = Bytes.to_string source in
        let terminator = if contains text "\r\n" then "\r\n" else "\n" in
        let runs = ref [] and block = ref [] in
        let fenced = ref false and front_matter = ref false and offset = ref 0 in
        let flush () =
          match List.rev !block with
          | [] -> ()
          | held ->
            block := [];
            let lines = List.map snd held in
            (match reflow lines options.style.wrap with
             | None -> ()
             | Some rewritten ->
               let start = fst (List.hd held) in
               let last_offset, last_line = List.nth held (List.length held - 1) in
               runs := { run_span = { start; finish = last_offset + String.length last_line };
                         run_origin = Document; run_rule = Wrap;
                         run_replacement = Bytes.of_string (String.concat terminator rewritten) }
                       :: !runs) in
        List.iteri (fun number raw ->
          let line = if String.ends_with ~suffix:"\r" raw
            then String.sub raw 0 (String.length raw - 1) else raw in
          let start = !offset in
          offset := !offset + String.length raw + 1;
          if number = 0 && String.trim line = "---" then front_matter := true
          else if !front_matter then
            front_matter := not (String.trim line = "---" || String.trim line = "...")
          else begin
            let fence = fence_marker line <> None in
            let inside_a_comment = List.exists (fun (comment : comment) ->
              comment.span.start < start + String.length line
              && start < comment.span.finish) comments in
            if fence || !fenced || inside_a_comment || String.trim line = "" then begin
              flush ();
              if fence then fenced := not !fenced
            end else block := (start, line) :: !block
          end) (String.split_on_char '\n' text);
        flush ();
        List.rev !runs
      end in
    let runs = List.stable_sort (fun left right ->
      compare left.run_span.start right.run_span.start) (runs @ document_runs) in
    (comments, runs)
  end

let apply_style_rules source language options comments warn =
  apply_style_rules_with ~warn source language options comment_openers comment_closers comments

let rec scan_html source language options accumulator =
  let tag_boundary = function None -> true | Some character ->
    ascii_whitespace character || character = '>' || character = '/' in
  let rec tag_end index quote =
    if index >= Bytes.length source then None else
    let character = Bytes.get source index in
    match quote with Some active when character = active -> tag_end (index + 1) None
    | Some _ -> tag_end (index + 1) quote
    | None when character = '\'' || character = '"' -> tag_end (index + 1) (Some character)
    | None when character = '>' -> Some (index + 1) | None -> tag_end (index + 1) None in
  let embedded_start index =
    if ascii_case_starts source index "<script" &&
      tag_boundary (if index + 7 < Bytes.length source then Some (Bytes.get source (index + 7)) else None)
    then Some "script"
    else if ascii_case_starts source index "<style" &&
      tag_boundary (if index + 6 < Bytes.length source then Some (Bytes.get source (index + 6)) else None)
    then Some "style"
    else None in
  let find_close start name =
    let token = "</" ^ name in
    let rec loop cursor = match ascii_case_find source cursor token with
      | None -> None
      | Some candidate ->
        let after = candidate + String.length token in
        if tag_boundary (if after < Bytes.length source then Some (Bytes.get source after) else None)
        then Some candidate else loop after in
    loop start in
  let tag_candidate index =
    if index + 1 >= Bytes.length source || Bytes.get source index <> '<' then false else
    let next = Bytes.get source (index + 1) in
    (next >= 'a' && next <= 'z') || (next >= 'A' && next <= 'Z') ||
    next = '!' || next = '?' ||
    (next = '/' && index + 2 < Bytes.length source &&
      let after = Bytes.get source (index + 2) in
      (after >= 'a' && after <= 'z') || (after >= 'A' && after <= 'Z')) in
  let merge offset report =
    List.iter (fun (comment : comment) -> accumulator.comments_rev <- { comment with span = { start = comment.span.start + offset; finish = comment.span.finish + offset } } :: accumulator.comments_rev) report.comments;
    List.iter (fun (diagnostic : diagnostic) -> accumulator.diagnostics_rev <- { diagnostic with span = { start = diagnostic.span.start + offset; finish = diagnostic.span.finish + offset } } :: accumulator.diagnostics_rev) report.diagnostics in
  let rec loop index =
    if index >= Bytes.length source then ()
    else if starts source index "<!--" then begin
      let finish, closed = match find_from source (index + 4) "-->" with Some close -> (close + 3, true) | None -> (Bytes.length source, false) in
      add_comment accumulator source language options HtmlComment index finish;
      if not closed then add_error accumulator "unterminated-comment" "unterminated HTML comment" index finish; loop finish
    end else match embedded_start index with
    | Some name -> (match tag_end (index + 1) None with
      | None -> add_error accumulator "unterminated-html-tag"
          "unterminated HTML raw-text start tag" index (Bytes.length source)
      | Some content_start ->
        let attrs = Bytes.sub source (index + 1 + String.length name)
          (max 0 (content_start - 1 - (index + 1 + String.length name))) in
        let kind = tag_attr_value ~vue:false attrs (Bytes.of_string "type") in
        let embedded =
          if name = "script" then html_script_language kind else html_style_language kind in
        let closing = find_close content_start name in
        let content_finish = match closing with Some value -> value | None -> Bytes.length source in
        (match embedded with
        | None -> ()
        | Some embedded ->
          let child_source = Bytes.sub source content_start (content_finish - content_start) in
          let child = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
          if embedded = JavaScript
          then scan_javascript ~offset:content_start child_source embedded options child
          else scan_slash child_source embedded options child;
          merge content_start { language = embedded; comments = List.rev child.comments_rev; runs = [];
            diagnostics = List.rev child.diagnostics_rev; valid = true });
        (match closing with
        | None -> add_error accumulator "unterminated-embedded-language"
            "unterminated HTML script or style element" index (Bytes.length source)
        | Some closing -> (match tag_end closing None with
          | Some finish -> loop finish
          | None -> add_error accumulator "unterminated-html-tag"
              "unterminated HTML raw-text end tag" closing (Bytes.length source))))
    | None ->
      if not (tag_candidate index) then loop (index + 1)
      else match tag_end (index + 1) None with
        | Some finish -> loop finish
        | None -> add_error accumulator "unterminated-html-tag" "unterminated HTML tag"
            index (Bytes.length source)
  in loop 0

and scan source language options =
  let accumulator = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
  (match language with
  | Css when options.dialect = Sass -> scan_sass source language options accumulator
  | Rust | C | Cpp | Go | Kotlin | Css | Jsonc -> scan_slash source language options accumulator
  | Java -> scan_java source language options accumulator
  | JavaScript | TypeScript -> scan_javascript source language options accumulator
  | Ocaml -> scan_ocaml source language options accumulator
  | Python -> scan_python source language options accumulator
  | Shell -> scan_shell source language options accumulator
  | Sql -> scan_sql source language options accumulator
  | Toml -> scan_toml source language options accumulator
  | Lua -> scan_lua source language options accumulator
  | Yaml -> scan_yaml source language options accumulator
  | Php -> scan_php source language options accumulator
  | Ruby -> scan_ruby source language options accumulator
  | Zig -> scan_zig source language options accumulator
  | Dart -> scan_dart source language options accumulator
  | Swift -> scan_swift source language options accumulator
  | CSharp -> scan_csharp source language options accumulator
  | Scala -> scan_scala source language options accumulator
  | Vue -> scan_vue source language options accumulator
  | Svelte -> scan_svelte source language options accumulator
  | Markdown -> scan_markdown source language options accumulator
  | Perl -> scan_perl source language options accumulator
  | Haskell -> scan_haskell source language options accumulator
  | Lean | Rocq | Agda | Idris | Isabelle | Sml | Fstar | Whyml | Dafny | Boogie | Viper
  | Tla | Quint | Alloy | Smtlib | Pvs | Acl2 | Metamath | Mizar | Twelf | Tptp
  | Nusmv | Promela | Ada | Systemverilog | Cryptol | Saw | Dedukti | Lambdapi
  | Abella | Beluga | Easycrypt | Proverif | Tamarin | Prism | Bmethod | Vhdl | Dimacs -> scan_proof source language options accumulator
  | Cabal | Ninja | Properties | Ini | Batch | Dockerfile | Makefile | Cmake | Meson
  | Gn | Starlark | Just | Gitconfig | Opam | Dune | Dotenv | Earthly | Fish | Nushell
  | Protobuf | Rego | Hcl | Nix | Dhall | Jsonnet | Cue | Bicep | Groovy | Powershell
  | Puppet | Xml | Jinja | Gotemplate | Bazelrc | Xcconfig ->
    scan_automation source language options accumulator
  | R -> scan_r source language options accumulator
  | Html -> scan_html source language options accumulator
  | Unknown -> add_error accumulator "unknown-language" "a language is required" 0 0);
  let length = Bytes.length source in
  let clamp span =
    let start = max 0 (min span.start length) in
    { start; finish = max start (min span.finish length) } in
  let comments = List.rev accumulator.comments_rev
    |> List.map (fun (comment : comment) -> { comment with span = clamp comment.span }) in
  let comments = apply_allow_rules source options comments in
  let comments, runs = apply_style_rules source language options comments
    (fun warning -> accumulator.diagnostics_rev <- warning :: accumulator.diagnostics_rev) in
  let diagnostics = List.rev accumulator.diagnostics_rev
    |> List.map (fun (diagnostic : diagnostic) -> { diagnostic with span = clamp diagnostic.span }) in
  { language; comments; runs; diagnostics; valid = not (List.exists (fun diagnostic -> diagnostic.severity = Error) diagnostics) }

let validate_profile profile =
  let token name value =
    if value = "" then Result.Error (name ^ " delimiter must not be empty")
    else if String.contains value '\r' || String.contains value '\n' then
      Result.Error "delimiter contains a newline"
    else Result.Ok () in
  let rec all = function
    | [] -> Result.Ok ()
    | result :: tail -> (match result with Result.Ok () -> all tail | Result.Error _ as error -> error) in
  if String.trim profile.name = "" then Result.Error "profile name must not be empty"
  else if profile.line_comments = [] && profile.block_comments = [] then
    Result.Error "profile must define at least one comment delimiter"
  else
  match all (List.concat [
    List.map (fun delimiter -> token "line start" delimiter.line_start) profile.line_comments;
    List.concat_map (fun delimiter -> [token "block start" delimiter.block_start;
      token "block end" delimiter.block_end_token]) profile.block_comments;
    List.concat_map (fun delimiter -> [token "string start" delimiter.string_start;
      token "string end" delimiter.string_end] @
      (match delimiter.escape with Some value -> [token "string escape" value] | None -> []))
      profile.strings]) with
  | Result.Error _ as error -> error
  | Result.Ok () ->
    let comment_starts = List.map (fun item -> item.line_start) profile.line_comments @
      List.map (fun item -> item.block_start) profile.block_comments in
    let string_starts = List.map (fun item -> item.string_start) profile.strings in
    let rec prefixes = function
      | [] -> Result.Ok ()
      | first :: tail ->
        (match List.find_opt (fun second -> String.starts_with ~prefix:first second ||
          String.starts_with ~prefix:second first) tail with
        | Some second -> Result.Error (Printf.sprintf "ambiguous delimiter prefix: `%s` and `%s`"
            first second)
        | None -> prefixes tail) in
    let rec duplicates = function
      | [] -> Result.Ok ()
      | first :: tail ->
        (match List.find_opt (fun second -> first = second) tail with
        | Some second -> Result.Error (Printf.sprintf "ambiguous delimiter prefix: `%s` and `%s`"
            first second)
        | None -> duplicates tail) in
    (match duplicates comment_starts with
    | Result.Error _ as error -> error
    | Result.Ok () -> match List.find_map (fun left ->
        List.find_opt (fun right -> String.starts_with ~prefix:left right ||
          String.starts_with ~prefix:right left) string_starts |>
        Option.map (fun right -> (left, right))) comment_starts with
      | Some (left, right) -> Result.Error (Printf.sprintf
          "ambiguous comment/string delimiter prefix: `%s` and `%s`" left right)
      | None -> match prefixes string_starts with
        | Result.Error message -> Result.Error
            (String.concat "" ["ambiguous string delimiter prefix";
              String.sub message (String.length "ambiguous delimiter prefix")
                (String.length message - String.length "ambiguous delimiter prefix")])
        | Result.Ok () -> match List.find_opt (fun delimiter -> delimiter.nested &&
          (delimiter.block_start = delimiter.block_end_token ||
           contains delimiter.block_start delimiter.block_end_token ||
           contains delimiter.block_end_token delimiter.block_start)) profile.block_comments with
        | Some _ -> Result.Error "nested block delimiters require distinct non-overlapping start and end tokens"
        | None -> if List.exists (fun item -> item.pattern = "" || String.trim item.reason = "")
            profile.protected_patterns
          then Result.Error "protected patterns need non-empty `contains` and `reason` values"
          else Result.Ok ())

let profile_comment source profile options start finish kind =
  let kind = classify source Unknown kind start finish in
  let raw = Bytes.sub_string source start (finish - start) in
  match List.find_opt (fun item -> contains raw item.pattern) profile.protected_patterns with
  | None -> { span = { start; finish }; kind; disposition = disposition options kind raw; shape = None; kept_by_regex = None; literate_gaps = []; embedded_layout = None }
  | Some protected ->
    let kind = match protected.tier with
      | Tool -> Directive
      | ProfileLoadBearing -> LoadBearing in
    let selected = disposition options kind raw in
    let disposition = match selected with
      | Keep _ | Rewrite _ -> Keep protected.reason | Remove -> Remove in
    { span = { start; finish }; kind; disposition; shape = None; kept_by_regex = None; literate_gaps = []; embedded_layout = None }

let scan_profile source profile options =
  match validate_profile profile with
  | Result.Error _ as error -> error
  | Result.Ok () ->
    let accumulator = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
    let rec scan_string token_start delimiter index =
      if index >= Bytes.length source then (index, false)
      else if starts source index delimiter.string_end then
        (index + String.length delimiter.string_end, true)
      else match delimiter.escape with
      | Some escape when starts source index escape ->
        scan_string token_start delimiter
          (min (Bytes.length source) (index + String.length escape + 1))
      | _ when not delimiter.multiline &&
          (Bytes.get source index = '\r' || Bytes.get source index = '\n') -> (index, false)
      | _ -> scan_string token_start delimiter (index + 1) in
    let nested_opener_len delimiter index =
      List.fold_left (fun best other ->
        if other.block_end_token = delimiter.block_end_token
           && starts source index other.block_start
        then max best (String.length other.block_start) else best) 0 profile.block_comments in
    let rec scan_block delimiter index depth =
      if index >= Bytes.length source then (index, depth)
      else if delimiter.nested && nested_opener_len delimiter index > 0 then
        scan_block delimiter (index + nested_opener_len delimiter index) (depth + 1)
      else if starts source index delimiter.block_end_token then
        let remaining = depth - 1 in
        if remaining = 0 then (index + String.length delimiter.block_end_token, 0)
        else scan_block delimiter (index + String.length delimiter.block_end_token) remaining
      else scan_block delimiter (index + 1) depth in
    let opens_past_its_run delimiter index =
      if delimiter.forbidden_after = "" then true
      else
        let last = delimiter.line_start.[String.length delimiter.line_start - 1] in
        let rec run cursor =
          if cursor < Bytes.length source && Bytes.get source cursor = last
          then run (cursor + 1) else cursor in
        let cursor = run (index + String.length delimiter.line_start) in
        cursor >= Bytes.length source
        || not (String.contains delimiter.forbidden_after (Bytes.get source cursor)) in
    let longest current length best =
      match best with
      | Some (_, other) when other >= length -> best
      | _ -> Some (current, length) in
    let rec first_nonblank index =
      index = 0 ||
      match Bytes.get source (index - 1) with
      | ' ' | '\t' -> first_nonblank (index - 1)
      | '\n' -> true
      | _ -> false in
    let line_opener index =
      List.fold_left (fun best delimiter ->
        if starts source index delimiter.line_start &&
          (not delimiter.requires_boundary || index = 0 ||
            ascii_whitespace (Bytes.get source (index - 1))) &&
          (not delimiter.requires_line_start || index = 0 ||
            Bytes.get source (index - 1) = '\n') &&
          opens_past_its_run delimiter index &&
          (not delimiter.requires_first_nonblank || first_nonblank index)
        then longest delimiter (String.length delimiter.line_start) best
        else best) None profile.line_comments in
    let block_opener index =
      List.fold_left (fun best delimiter ->
        if starts source index delimiter.block_start
        then longest delimiter (String.length delimiter.block_start) best
        else best) None profile.block_comments in
    let rec loop index =
      if index >= Bytes.length source then () else
      match List.find_opt (fun delimiter -> starts source index delimiter.string_start)
        profile.strings with
      | Some delimiter ->
        let finish, closed = scan_string index delimiter
          (index + String.length delimiter.string_start) in
        if not closed then add_error accumulator "unterminated-profile-string"
          (Printf.sprintf "unterminated string in profile `%s`" profile.name) index finish;
        loop finish
      | None ->
        let line = line_opener index and block = block_opener index in
        let line_length = match line with Some (_, length) -> length | None -> 0 in
        let block_length = match block with Some (_, length) -> length | None -> 0 in
        if line_length > 0 && line_length >= block_length then
          match line with
          | None -> loop (index + 1)
          | Some (delimiter, _) ->
            let start = index + String.length delimiter.line_start in
            let finish =
              if not delimiter.ends_at_lf then line_end source start
              else match Bytes.index_from_opt source start '\n' with
                | None -> Bytes.length source
                | Some stop when stop > start && Bytes.get source (stop - 1) = '\r' -> stop - 1
                | Some stop -> stop in
            let ambiguous =
              (delimiter.requires_line_start || delimiter.requires_first_nonblank) &&
              finish + 1 < Bytes.length source &&
              Bytes.get source finish = '\r' && Bytes.get source (finish + 1) <> '\n' in
            if not ambiguous then
              accumulator.comments_rev <- profile_comment source profile options index finish
                delimiter.line_kind :: accumulator.comments_rev;
            loop finish
        else if block_length > 0 then
          match block with
          | None -> loop (index + 1)
          | Some (delimiter, _) ->
            let finish, depth = scan_block delimiter
              (index + String.length delimiter.block_start) 1 in
            accumulator.comments_rev <- profile_comment source profile options index finish
              delimiter.block_kind :: accumulator.comments_rev;
            if depth <> 0 then add_error accumulator "unterminated-profile-comment"
              (Printf.sprintf "unterminated block comment in profile `%s`" profile.name)
              index finish;
            loop finish
        else loop (index + 1)
    in
    loop 0;
    let comments = List.rev accumulator.comments_rev and diagnostics = List.rev accumulator.diagnostics_rev in
    let comments =
      if not profile.doc_continuation then comments
      else
        prose_runs source comments
        |> List.concat_map (fun run ->
          let carrying = ref false in
          List.map (fun (comment : comment) ->
            match comment.kind with
            | DocLine -> carrying := true; comment
            | Line when !carrying ->
              profile_comment source profile options comment.span.start comment.span.finish DocLine
            | _ -> carrying := false; comment) run) in
    let comments = apply_allow_rules source options comments in
    let openers = List.map (fun (d : line_delimiter) -> d.line_start) profile.line_comments
      @ List.map (fun (d : block_delimiter) -> d.block_start) profile.block_comments in
    let closers = List.map (fun (d : block_delimiter) -> d.block_end_token)
      profile.block_comments in
    let comments, runs = apply_style_rules_with source Unknown options openers closers comments in
    Result.Ok { language = Unknown; comments; runs; diagnostics;
      valid = not (List.exists (fun diagnostic -> diagnostic.severity = Error) diagnostics) }

let newline_bytes source span =
  let buffer = Buffer.create (span.finish - span.start) in
  let rec loop index =
    if index < span.finish then
      match unicode_line_terminator_width source index with
      | Some width when index + width <= span.finish ->
        Buffer.add_string buffer (Bytes.sub_string source index width);
        loop (index + width)
      | _ -> loop (index + 1) in
  loop span.start;
  Bytes.of_string (Buffer.contents buffer)

let utf8_character source index finish =
  let byte offset = Char.code (Bytes.get source (index + offset)) in
  let continuation value = value land 0xc0 = 0x80 in
  if index >= finish then None else
  let first = byte 0 in
  if first < 0x80 then Some (first, 1)
  else if first >= 0xc2 && first <= 0xdf && index + 1 < finish && continuation (byte 1)
  then Some (((first land 0x1f) lsl 6) lor (byte 1 land 0x3f), 2)
  else if first >= 0xe0 && first <= 0xef && index + 2 < finish &&
    continuation (byte 1) && continuation (byte 2) &&
    (first <> 0xe0 || byte 1 >= 0xa0) && (first <> 0xed || byte 1 < 0xa0)
  then Some (((first land 0x0f) lsl 12) lor ((byte 1 land 0x3f) lsl 6) lor
    (byte 2 land 0x3f), 3)
  else if first >= 0xf0 && first <= 0xf4 && index + 3 < finish &&
    continuation (byte 1) && continuation (byte 2) && continuation (byte 3) &&
    (first <> 0xf0 || byte 1 >= 0x90) && (first <> 0xf4 || byte 1 < 0x90)
  then Some (((first land 0x07) lsl 18) lor ((byte 1 land 0x3f) lsl 12) lor
    ((byte 2 land 0x3f) lsl 6) lor (byte 3 land 0x3f), 4)
  else None

let prepended_concatenation_mark value =
  (value >= 0x0600 && value <= 0x0605) || value = 0x06dd || value = 0x070f ||
  value = 0x0890 || value = 0x0891 || value = 0x08e2 || value = 0x110bd ||
  value = 0x110cd

let unicode_width value =
  let character = Uchar.of_int value in
  if value < 0x20 || (value >= 0x7f && value < 0xa0) then 0
  else if value = 0x17d8 then 3
  else if value = 0x2d7f then 1
  else if value = 0x115f || value = 0x17a4 then 2
  else if Uucp.Gen.is_default_ignorable character ||
    Uucp.Func.is_grapheme_extend character ||
    (match Uucp.Hangul.syllable_type character with `V | `T -> true | _ -> false) ||
    value = 0x0605 || value = 0x070f || value = 0x0890 || value = 0x0891 ||
    value = 0x08e2 || value = 0xa8fa ||
    (Uucp.Break.grapheme_cluster character = `PP &&
      not (prepended_concatenation_mark value))
  then 0
  else match Uucp.Break.east_asian_width character with
  | `F | `W -> 2
  | _ -> 1

let advance_display_column source start finish initial_column =
  let rec loop index column =
    if index >= finish then column
    else match unicode_line_terminator_width source index with
    | Some width when index + width <= finish -> loop (index + width) 0
    | _ ->
    if Bytes.get source index = '\t' then
      loop (index + 1) (column + 8 - column mod 8)
    else if Char.code (Bytes.get source index) < 0x80 then loop (index + 1) (column + 1)
    else match utf8_character source index finish with
      | Some (value, length) -> loop (index + length) (column + unicode_width value)
      | None -> loop (index + 1) (column + 1)
  in loop start initial_column

let column_replacement source span initial_column =
  let output = Buffer.create (span.finish - span.start) in
  let rec loop index column =
    if index >= span.finish then (Bytes.of_string (Buffer.contents output), column)
    else match unicode_line_terminator_width source index with
    | Some width when index + width <= span.finish ->
      Buffer.add_string output (Bytes.sub_string source index width);
      loop (index + width) 0
    | _ -> match Bytes.get source index with
    | '\t' ->
      let width = 8 - column mod 8 in
      Buffer.add_string output (String.make width ' ');
      loop (index + 1) (column + width)
    | character when Char.code character < 0x80 ->
      Buffer.add_char output ' '; loop (index + 1) (column + 1)
    | _ -> (match utf8_character source index span.finish with
      | Some (value, length) ->
        let width = unicode_width value in
        Buffer.add_string output (String.make width ' ');
        loop (index + length) (column + width)
      | None -> Buffer.add_char output ' '; loop (index + 1) (column + 1))
  in loop span.start initial_column

let has_non_whitespace_neighbors source span =
  span.start > 0 && span.finish < Bytes.length source &&
  not (ascii_whitespace (Bytes.get source (span.start - 1))) &&
  not (ascii_whitespace (Bytes.get source span.finish))

let line_replacement source kind span =
  if kind = HtmlComment then Bytes.empty else
  let output = newline_bytes source span in
  if Bytes.length output > 0 then output
  else if has_non_whitespace_neighbors source span then Bytes.of_string " "
  else Bytes.empty

let first_line_terminator source span =
  let rec loop index =
    if index >= span.finish then None
    else match unicode_line_terminator_width source index with
    | Some width when index + width <= span.finish -> Some (Bytes.sub source index width)
    | _ -> loop (index + 1)
  in loop span.start

let line_tail source from =
  let rec loop index =
    match unicode_line_terminator_width source index with
    | Some width -> Some (index, width)
    | None ->
      if index >= Bytes.length source then Some (index, 0)
      else if ascii_whitespace (Bytes.get source index) then loop (index + 1)
      else None
  in loop from

let blank_start source at floor =
  let rec loop index =
    if index > floor && ascii_whitespace (Bytes.get source (index - 1)) &&
      unicode_line_terminator_width source (index - 1) = None
    then loop (index - 1) else index
  in loop at

let rec has_code source index finish =
  index < finish &&
  (not (ascii_whitespace (Bytes.get source index)) || has_code source (index + 1) finish)

let compact_edit source (comment : comment) line_start floor ceiling =
  let span = comment.span in
  let html = comment.kind = HtmlComment in
  let interior = first_line_terminator source span in
  let tail = line_tail source span.finish in
  let head_code = has_code source line_start span.start in
  let ends_the_line = tail <> None || (interior <> None && not html) in
  let start =
    if ends_the_line then blank_start source span.start (max floor line_start)
    else span.start in
  let eats_the_terminator =
    if html then not head_code else interior <> None || not head_code in
  let finish = match tail with
    | Some (blanks, terminator) ->
      blanks + (if eats_the_terminator then terminator else 0)
    | None -> span.finish in
  let finish =
    if ends_the_line || html then finish
    else
      let before = span.start - blank_start source span.start (max floor line_start) in
      let rec scan index =
        if index < ceiling && index < Bytes.length source
           && unicode_line_terminator_width source index = None
           && (match Bytes.get source index with
               | ' ' | '\t' | '\n' | '\r' | '\012' -> true
               | _ -> false)
        then scan (index + 1) else index in
      finish + min before (scan span.finish - span.finish) in
  let replacement =
    if html then Bytes.empty
    else if not ends_the_line then line_replacement source comment.kind span
    else match interior with
    | Some terminator when head_code -> terminator
    | _ -> Bytes.empty in
  { span = { start; finish = min finish ceiling }; replacement }

let line_starts source =
  let length = Bytes.length source in
  let rec loop index acc =
    if index >= length then List.rev acc
    else match unicode_line_terminator_width source index with
      | Some width -> loop (index + width) ((index + width) :: acc)
      | None -> loop (index + 1) acc in
  Array.of_list (loop 0 [0])

let line_of starts offset =
  let rec loop low high =
    if low >= high then low
    else
      let mid = (low + high + 1) / 2 in
      if starts.(mid) <= offset then loop mid high else loop low (mid - 1) in
  loop 0 (Array.length starts - 1)

let line_is_blank source starts line =
  if line < 0 || line >= Array.length starts then false
  else
    let start = starts.(line) in
    let finish =
      if line + 1 < Array.length starts then starts.(line + 1) else Bytes.length source in
    if start >= finish then false
    else
      let rec loop index =
        if index >= finish then true
        else match unicode_line_terminator_width source index with
          | Some width -> loop (index + width)
          | None ->
            match Bytes.get source index with
            | ' ' | '\t' | '\012' -> loop (index + 1)
            | _ -> false in
      loop start

let collapse_created_blank_runs source edits =
  let array = Array.of_list edits in
  let count = Array.length array in
  if count = 0 then []
  else begin
    let starts = line_starts source in
    let source_length = Bytes.length source in
    let at_line_start offset = starts.(line_of starts offset) = offset in
    let span_of index = (fst array.(index) : edit).span in
    let rec walk index =
      if index >= count then ()
      else
        let edit, collapsible = array.(index) in
        if (not collapsible) || Bytes.length edit.replacement > 0
           || not (at_line_start edit.span.start)
        then walk (index + 1)
        else begin
          let rec extend last =
            if last + 1 >= count then last
            else
              let next, next_collapsible = array.(last + 1) in
              if next_collapsible && Bytes.length next.replacement = 0
                 && (span_of last).finish = next.span.start
              then extend (last + 1) else last in
          let last = extend index in
          let last_edit = fst array.(last) in
          let run_end = last_edit.span.finish in
          if at_line_start run_end then begin
            let rec count_before line acc =
              if line > 0 && line_is_blank source starts (line - 1)
              then count_before (line - 1) (acc + 1) else acc in
            let before = count_before (line_of starts edit.span.start) 0 in
            let rec count_after line acc =
              if line_is_blank source starts line
              then count_after (line + 1) (acc + 1) else acc in
            let after = count_after (line_of starts run_end) 0 in
            let rec advance offset remaining =
              if remaining = 0 then offset
              else
                let next = line_of starts offset + 1 in
                if next < Array.length starts then advance starts.(next) (remaining - 1)
                else offset in
            let stop = advance run_end (min before after) in
            let ceiling =
              if last + 1 < count then (span_of (last + 1)).start else source_length in
            let finish = max run_end (min stop ceiling) in
            array.(last) <- ({ last_edit with span = { last_edit.span with finish } }, true)
          end;
          walk (last + 1)
        end in
    walk 0;
    Array.to_list array |> List.map fst
  end

let preserve_documentation_gaps source comments (edits : edit list) =
  if edits = [] || not (List.exists documented comments) then edits
  else
    let changes = Array.of_list edits in
    let length = Array.length changes in
    let cursor = ref 0 in
    let advance limit =
      while !cursor < length && changes.(!cursor).span.start < limit do
        incr cursor
      done in
    let preserve start finish =
      advance start;
      let first = !cursor in
      advance finish;
      if first < !cursor && line_span source start finish > 2 then begin
        let missing = ref 2 in
        let scan bytes lo hi =
          let index = ref lo in
          while !missing > 0 && !index < hi do
            let c = Bytes.get bytes !index in
            if c = '\n' then decr missing
            else if not (ascii_whitespace c) then missing := 0;
            incr index
          done in
        let offset = ref start in
        for i = first to !cursor - 1 do
          let edit = changes.(i) in
          scan source !offset edit.span.start;
          scan edit.replacement 0 (Bytes.length edit.replacement);
          offset := edit.span.finish
        done;
        scan source !offset finish;
        for i = first to !cursor - 1 do
          if !missing > 0 then begin
            let edit = changes.(i) in
            let kept = ref (line_span edit.replacement 0 (Bytes.length edit.replacement) - 1) in
            let index = ref edit.span.start in
            while !missing > 0 && !index < edit.span.finish do
              if Bytes.get source !index = '\n' then begin
                if !kept > 0 then decr kept
                else begin
                  let cr = !index > edit.span.start && Bytes.get source (!index - 1) = '\r' in
                  let ending = Bytes.of_string (if cr then "\r\n" else "\n") in
                  let replacement = Bytes.cat changes.(i).replacement ending in
                  changes.(i) <- { edit with replacement };
                  decr missing
                end
              end;
              incr index
            done
          end
        done
      end in
    let previous = ref None in
    let visit run =
      let first = ref true in
      List.iter (fun (comment : comment) ->
        if documented comment && comment.disposition <> Remove then begin
          if !first then
            Option.iter (fun start -> preserve start comment.span.start) !previous;
          first := false;
          previous := Some comment.span.finish
        end) run in
    List.iter visit (prose_runs ~separate_docs:true source comments);
    Array.to_list changes

let compact_edits source comments swallowed =
  let rec loop index scan line_start floor edits = function
    | [] -> preserve_documentation_gaps source comments (collapse_created_blank_runs source (List.rev edits))
    | (comment : comment) :: tail -> match comment.disposition with
      | Keep _ -> loop (index + 1) scan line_start floor edits tail
      | Rewrite (_, replacement) ->
        loop (index + 1) scan line_start comment.span.finish
          (({ span = comment.span; replacement }, false) :: edits)
          tail
      | Remove -> match swallowed index with
      | Some (line : byte_span) ->
        let span = { start = max line.start floor; finish = max line.finish floor } in
        loop (index + 1) span.finish span.finish span.finish
          (({ span; replacement = Bytes.empty }, false) :: edits) tail
      | None ->
        let rec advance scan line_start =
          if scan >= comment.span.start then (scan, line_start)
          else match unicode_line_terminator_width source scan with
          | Some width when scan + width <= comment.span.start ->
            advance (scan + width) (scan + width)
          | _ -> advance (scan + 1) line_start in
        let scan, line_start = advance scan line_start in
        let ceiling = max comment.span.finish
          (match tail with next :: _ -> next.span.start | [] -> Bytes.length source) in
        let edit = compact_edit source comment line_start floor ceiling in
        loop (index + 1) scan line_start edit.span.finish ((edit, true) :: edits) tail
  in loop 0 0 0 0 [] comments

let column_edit source cursor column (comment : comment) =
  let column = advance_display_column source cursor comment.span.start column in
  if comment.kind = HtmlComment then
    ({ span = comment.span; replacement = Bytes.empty }, column)
  else
    let replacement, column = column_replacement source comment.span column in
    ({ span = comment.span; replacement }, column)

let apply_edits source edits =
  let output_length = List.fold_left (fun length edit -> length - (edit.span.finish - edit.span.start) + Bytes.length edit.replacement) (Bytes.length source) edits in
  let output = Bytes.create output_length in
  let source_cursor = ref 0 and output_cursor = ref 0 in
  List.iter (fun edit ->
    if edit.span.start < !source_cursor || edit.span.finish < edit.span.start || edit.span.finish > Bytes.length source then invalid_arg "invalid edit contract";
    let unchanged = edit.span.start - !source_cursor in
    Bytes.blit source !source_cursor output !output_cursor unchanged; output_cursor := !output_cursor + unchanged;
    Bytes.blit edit.replacement 0 output !output_cursor (Bytes.length edit.replacement);
    output_cursor := !output_cursor + Bytes.length edit.replacement; source_cursor := edit.span.finish
  ) edits;
  Bytes.blit source !source_cursor output !output_cursor (Bytes.length source - !source_cursor); output

let source_map source_length edits =
  let rec loop original output segments = function
    | [] ->
      if original < source_length || segments = [] then
        List.rev ({ original = { start = original; finish = source_length };
          output = { start = output; finish = output + source_length - original }; exact = true } :: segments)
      else List.rev segments
    | edit :: tail ->
      let segments, output = if original < edit.span.start then
        ({ original = { start = original; finish = edit.span.start };
           output = { start = output; finish = output + edit.span.start - original }; exact = true } :: segments,
         output + edit.span.start - original) else (segments, output) in
      let replacement_finish = output + Bytes.length edit.replacement in
      loop edit.span.finish replacement_finish
        ({ original = edit.span; output = { start = output; finish = replacement_finish }; exact = false } :: segments) tail
  in loop 0 0 [] edits

let yaml_block_scalars source =
  let accumulator = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
  scan_yaml source Yaml default_scan_options accumulator;
  List.rev accumulator.yaml_blocks_rev

let starts_its_line source start =
  let rec loop index =
    if index <= 0 then true
    else match Bytes.get source (index - 1) with
      | ' ' | '\t' -> loop (index - 1)
      | '\r' | '\n' -> true
      | _ -> false
  in loop start

let holds_a_block_indicator source =
  let length = Bytes.length source in
  let rec loop index =
    index < length &&
    (match Bytes.get source index with '|' | '>' -> true | _ -> loop (index + 1))
  in loop 0

let lines_a_removal_must_swallow source language comments =
  if language <> Yaml || comments = [] then [||]
  else if not (holds_a_block_indicator source) then [||]
  else if not (List.exists (fun (comment : comment) ->
    comment.disposition = Remove && starts_its_line source comment.span.start) comments)
  then [||]
  else
    let blocks = yaml_block_scalars source in
    if blocks = [] then [||]
    else begin
      let comments = Array.of_list comments in
      let answers = Array.make (Array.length comments) None in
      let length = Bytes.length source in
      List.iter (fun block ->
        let rec loop probe =
          if probe >= length then ()
          else
            let _, blank, finish = yaml_line_shape source probe in
            if blank then
              loop (past_terminator source finish)
            else
              match comment_alone_on_line source comments probe finish with
              | None -> ()
              | Some found ->
                (if (comments.(found) : comment).disposition = Remove then begin
                   let rec run taken =
                     if not block.keeps_empties || taken >= length then taken
                     else
                       let _, blank, run_finish = yaml_line_shape source taken in
                       if blank then run (past_terminator source run_finish) else taken in
                   let taken = run (past_terminator source finish) in
                   answers.(found) <- Some { start = probe; finish = taken }
                 end);
                loop (past_terminator source finish)
        in loop block.body_end) blocks;
      answers
    end

let keep_yaml_structural_trails source language comments =
  if language <> Yaml || comments = [] then comments
  else if not (holds_a_block_indicator source) then comments
  else if not (List.exists (fun (comment : comment) ->
    comment.disposition = Remove && starts_its_line source comment.span.start) comments)
  then comments
  else
    let comments = Array.of_list comments in
    List.iter (fun index ->
      comments.(index) <- { (comments.(index)) with disposition = Keep yaml_structural_trail })
      (yaml_structural_trail_keeps source (yaml_block_scalars source) comments);
    Array.to_list comments

let span_damage_error_codes =
  [ "invalid-unicode-escape"; "unterminated-comment"; "unterminated-embedded-language";
    "unterminated-fstring-expression"; "unterminated-heredoc"; "unterminated-html-tag";
    "unterminated-identifier"; "unterminated-interpolation"; "unterminated-jsx-element";
    "unterminated-jsx-tag"; "unterminated-operator"; "unterminated-profile-comment";
    "unterminated-profile-string"; "unterminated-regex"; "unterminated-string";
    "unterminated-template-expression" ]

let established report span =
  List.for_all (fun (diagnostic : diagnostic) ->
    if diagnostic.severity <> Error then true
    else if List.mem diagnostic.code span_damage_error_codes then
      span.finish <= diagnostic.span.start || span.start >= diagnostic.span.finish
    else span.finish <= diagnostic.span.start)
    report.diagnostics

let established_everything report =
  List.for_all (fun (diagnostic : diagnostic) -> diagnostic.severity <> Error)
    report.diagnostics

let layout_edits source language options comments =
  let blank selected lf_only pad start finish =
    let result = Buffer.create (finish - start) in
    let rec write i =
      if i < finish then begin
        let width = match utf8_character source i finish with
          | Some (_, width) -> width | None -> 1 in
        (match Bytes.get source i with
         | _ when selected = Agda && Lexeme.non_ascii_line_break_width source i = Some width ->
            Buffer.add_subbytes result source i width
         | '\n' -> Buffer.add_char result '\n'
         | '\r' when not lf_only || starts source i "\r\n" -> Buffer.add_char result '\r'
         | '\012' when not lf_only -> Buffer.add_char result '\012'
         | '\t' when pad && selected <> Lean && selected <> Agda -> Buffer.add_char result '\t'
         | _ when pad -> Buffer.add_char result ' '
         | _ -> ());
        write (i + width)
      end in
    write start;
    Buffer.to_bytes result in
  let add edits (comment : comment) = match comment.disposition with
    | Keep _ -> edits
    | Rewrite (_, replacement) -> { span = comment.span; replacement } :: edits
    | Remove ->
      let selected = Option.value comment.embedded_layout ~default:language in
      let lf_only = selected = Lean ||
        (selected = Idris && List.exists (starts source comment.span.start) ["--"; "|||"]) in
      let pad = options.layout = Columns ||
        List.exists (starts source comment.span.start) ["{-"; "/-"; "(*"; "/*"; "<#"] in
      let segment edits start finish =
        if start >= finish then edits
        else
          let replacement =
            if selected = Xml || selected = Jinja || selected = Gotemplate then Bytes.empty
            else if selected = Bazelrc && options.layout <> Columns then
              if starts source (start - 1) "\\" then Bytes.of_string " " else Bytes.empty
            else if selected = Makefile then begin
              let lines = Buffer.create 16 in
              for i = start to finish - 1 do
                match Bytes.get source i with
                | ('\r' | '\n') as c -> Buffer.add_char lines c
                | _ -> ()
              done;
              Buffer.to_bytes lines
            end else blank selected lf_only pad start finish in
          { span = { start; finish }; replacement } :: edits in
      let base = comment.span.start in
      let edits, last = List.fold_left (fun (edits, first) (gap : byte_span) ->
          segment edits first (base + gap.start), base + gap.finish)
          (edits, base) comment.literate_gaps in
      segment edits last comment.span.finish in
  List.rev (List.fold_left add [] comments)

let transform_report source report options =
  let planned =
    if established_everything report then report.comments
    else List.filter (fun (comment : comment) -> established report comment.span) report.comments
  in
  let edits =
    if not report.valid && not options.scan.force_invalid then []
    else if preserves_layout report.language then layout_edits source report.language options planned
    else
    let embedded, planned =
      if report.language = Markdown || report.language = Unknown then
        List.partition (fun c -> Option.is_some c.embedded_layout) planned
      else [], planned in
    let swallow = lines_a_removal_must_swallow source report.language planned in
    let swallowed index = if index < Array.length swallow then swallow.(index) else None in
    let ordinary = match options.layout with
    | Columns ->
      let rec loop index cursor column edits = function
        | [] -> List.rev edits
        | (comment : comment) :: tail -> (match comment.disposition with
          | Keep _ -> loop (index + 1) cursor column edits tail
          | Rewrite (_, replacement) ->
            loop (index + 1) cursor column
              ({ span = comment.span; replacement } :: edits) tail
          | Remove -> match swallowed index with
            | Some line ->
              let span = { start = max line.start cursor; finish = line.finish } in
              loop (index + 1) span.finish 0 ({ span; replacement = Bytes.empty } :: edits) tail
            | None ->
              let edit, column = column_edit source cursor column comment in
              loop (index + 1) comment.span.finish column (edit :: edits) tail)
      in loop 0 0 0 [] planned
    | Lines ->
      let rec loop index floor edits = function
        | [] -> List.rev edits
        | (comment : comment) :: tail -> (match comment.disposition with
          | Keep _ -> loop (index + 1) floor edits tail
          | Rewrite (_, replacement) ->
            let edit =
              { span = comment.span; replacement } in
            loop (index + 1) edit.span.finish (edit :: edits) tail
          | Remove ->
            let edit = match swallowed index with
              | Some line ->
                { span = { start = max line.start floor; finish = line.finish };
                  replacement = Bytes.empty }
              | None ->
                { span = comment.span;
                  replacement = line_replacement source comment.kind comment.span } in
            loop (index + 1) edit.span.finish (edit :: edits) tail)
      in loop 0 0 [] planned
    | Compact -> compact_edits source planned swallowed in
    layout_edits source report.language options embedded @ ordinary
  in
  let edits =
    if not report.valid && not options.scan.force_invalid then edits
    else
      let run_edits = List.filter_map (fun run ->
        if established report run.run_span
        then Some { span = run.run_span; replacement = run.run_replacement }
        else None) report.runs in
      List.stable_sort (fun (left : edit) (right : edit) ->
        compare left.span.start right.span.start) (edits @ run_edits)
  in
  { output = apply_edits source edits; edits; report; source_map = source_map (Bytes.length source) edits }

let transform source language options =
  transform_report source (scan source language options.scan) options

let transform_profile source profile options =
  match scan_profile source profile options.scan with
  | Result.Error _ as error -> error
  | Result.Ok report -> Result.Ok (transform_report source report options)

let transform_spans source language spans options =
  let mask =
    if not (Literate.applies language options.scan.dialect) then Bytes.empty
    else match Literate.project source options.scan.dialect with
      | Ok (_, mask) -> mask
      | Error _ -> Bytes.make (Bytes.length source) '\001' in
  let rec validate cursor index comments = function
    | [] -> Result.Ok (List.rev comments)
    | (span, kind) :: tail ->
      if span.start > span.finish || span.finish > Bytes.length source then
        Result.Error (Printf.sprintf "external comment #%d is outside the %d-byte source"
          index (Bytes.length source))
      else if span.start = span.finish then
        Result.Error (Printf.sprintf "external comment #%d has an empty span" index)
      else if index > 0 && span.start < cursor then
        Result.Error (Printf.sprintf "external comment #%d is out of order or overlaps its predecessor" index)
      else let raw = Bytes.sub_string source span.start (span.finish - span.start) in
        let kind = if dune_script_marker language span.start raw ||
          (language = Haskell &&
          (haskell_guards_splice source span.start span.finish raw ||
           (String.starts_with ~prefix:"{-" raw &&
            haskell_line_marker source span.start span.finish)))
          then LoadBearing else kind in
        let literate_gaps = Literate.gaps mask span.start span.finish in
        let comment = { span; kind; disposition = disposition options.scan kind raw; shape = None; kept_by_regex = None; literate_gaps; embedded_layout = None } in
        validate span.finish (index + 1) (comment :: comments) tail
  in
  match validate 0 0 [] spans with
  | Result.Error _ as error -> error
  | Result.Ok comments ->
    let comments = keep_yaml_structural_trails source language comments in
    Result.Ok (transform_report source
      { language; comments; runs = []; diagnostics = []; valid = true } options)
