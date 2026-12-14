type language =
  | Rust | Ocaml | C | Cpp | Go | Java | JavaScript | TypeScript | Python
  | Shell | Html | Css | Jsonc | Sql | Kotlin | Toml | Lua | Yaml | Php | Ruby
  | Zig | R | Dart | Swift | CSharp | Scala | Vue | Svelte | Markdown | Perl | Haskell | Unknown

(** Defined before `dialect` because both carry a `Standard`, and OCaml resolves a bare constructor to the last type that declares it.
   The dialect's is used throughout this file and the policy's is used once, so the dialect is the one worth leaving unannotated; the single policy use is written `(Standard : policy)`.

   The mode that removes nothing is spelled `RemoveNothing` rather than `None`,
   which is taken: a constructor by that name shadows `option`'s in every scope this type is open in, and the two would then be told apart by inference rather than by reading.
   The name on the wire is still `none`. *)
type policy = RemoveNothing | Conservative | Standard | All

type dialect =
  | Standard | Jsx | Tsx | ObjectiveC | ObjectiveCpp | GnuC | GnuCpp | Cuda
  | PosixSh | Bash53 | Zsh | PostgreSql | MySql | Sqlite | TSql | Oracle | Scss
  | Sass | LiterateHaskell

type byte_span = { start : int; finish : int }

type comment_kind =
  | Line | Block | DocLine | DocBlock | Directive | License | HtmlComment
  | Shebang | Encoding | OptimizerHint | VersionComment | LoadBearing

(** How strongly a kind is held back from every policy.
   A property of the kind rather than a decision any run makes: a shebang is required by the file's own syntax whatever anyone configures.
   The only way past it is force_protected. *)
type protection = NoProtection | Preamble | LoadBearingTier

let protection_of = function
  | Shebang | Encoding -> Preamble
  | LoadBearing | OptimizerHint | VersionComment -> LoadBearingTier
  | Line | Block | DocLine | DocBlock | Directive | License | HtmlComment -> NoProtection

let protection_reason = function
  | NoProtection -> None
  | Preamble -> Some "required source preamble"
  | LoadBearingTier -> Some "required by the language or its build"

(** A rule about how a comment is written, as opposed to whether it stays.
   Every rule here reaches the same verdict: a style rule never removes a comment and never leaves one alone, because a rule with nothing to change is never recorded. *)
type style_rule = Wrap | SpaceAfterMarker | TrailingWhitespace

let style_rule_name = function
  | Wrap -> "wrap"
  | SpaceAfterMarker -> "space-after-marker"
  | TrailingWhitespace -> "trailing-whitespace"

(** Where the line breaks in a paragraph of comment prose go.
   The rule is about a run of comments rather than about one of them: four consecutive "///" lines are four comments to a scanner and one paragraph to a reader. *)
type wrap = Preserve | Unwrap | Sentence

let wrap_name = function
  | Preserve -> "preserve" | Unwrap -> "unwrap" | Sentence -> "sentence"

let wrap_rewrites = function Preserve -> false | Unwrap | Sentence -> true
let wrap_breaks_sentences = function Sentence -> true | Preserve | Unwrap -> false

(** Every style rule, in the order they are applied.
   The order is part of the answer: where two rules both find something, the first one is the one the comment records. *)
let all_style_rules = [ Wrap; SpaceAfterMarker; TrailingWhitespace ]

(** What the run decided about one comment.
   Three-valued rather than two: a comment that stays and a comment that stays spelled differently are not the same outcome, and only one of them leaves the bytes alone.

   `Rewrite` carries the replacement rather than leaving it to be recomputed.
   A verdict whose bytes are worked out again somewhere else is a verdict that can disagree with what is written to the file. *)
type disposition = Remove | Keep of string | Rewrite of style_rule * bytes
type severity = Error | Warning | Info | Hint
type diagnostic = { code : string; message : string; severity : severity; span : byte_span }

(** A rule about a comment's shape rather than its kind, and the verdict it reached.
   Decided over the whole file -- how many lines a run covers, whether code sits before one -- so unlike every other rule it cannot be re-derived from a comment's own bytes, and is recorded rather than guessed at. *)
type shape_rule = Tagged of string | Trailing | TooLong of int * int

(** What a comment has to be to be worth a style rule's attention.
   Very nearly the mirror of `subject_to_shape`, and the one place they disagree is the point of the axis: a documentation comment is exempt from the length rule because it is documentation, and that is exactly why it is the first thing the style rules should reach.
   A licence notice is out, and out more firmly than anything else: it is quoted verbatim and verbatim is the whole of its value. *)
let subject_to_style = function
  | Line | Block | DocLine | DocBlock | HtmlComment -> true
  | License | Directive | Shebang | Encoding | OptimizerHint | VersionComment
  | LoadBearing -> false

type comment =
  { span : byte_span; kind : comment_kind; disposition : disposition;
    shape : shape_rule option; kept_by_regex : (int * string) option;
    literate_gaps : byte_span list;
    embedded_haskell : bool }

(** The verdict a shape rule reaches, which is fixed per rule.
   Both fields of a comment a rule settled are written from this one value, so they cannot drift apart. *)
let shape_disposition = function
  | Tagged tag -> Keep (Printf.sprintf "tagged `%s`" tag)
  | Trailing | TooLong _ -> Remove

let decide (comment : comment) rule =
  { comment with disposition = shape_disposition rule; shape = Some rule }
type layout = Lines | Columns | Compact

(** How a comment that survives is written.
   Not a corner of `allow_rules`:
   those are the conditions of survival and a comment that fails one is removed, while a comment that fails one of these is rewritten.
   One table whose entries have two different consequences is a table nobody can add to safely. *)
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
  trailing : bool option;
  (* NOTE: Tags that carry a deadline.
     Allowed here exactly as `tags` are:
     measuring the age of a line means reading a repository, and neither this implementation nor the Rust scanner does any I/O, so the verdict that takes one back is reached by a caller with a clock.
     The names are still needed, because until the deadline passes these are ordinary allowed tags and the two implementations have to agree about that. *)
  expiring_tags : string list;
}

(** How strongly a protected pattern asks for its comment.
   The weaker tier records it as a directive that every policy but `all` keeps; the stronger one records it as a comment no policy reaches. *)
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
  (* NOTE: Markers this project's own tools read.
     A keep pattern preserves comments without changing their kinds, while a protected pattern assigns their kinds. *)
  protected : protected_pattern list;
}

type transform_options = { scan : scan_options; layout : layout }
(* NOTE: A run of comments on consecutive lines, and the bytes a style rule makes of it.
   Recorded against the run rather than against a comment because the bytes it replaces are not any one comment's: joining two comment lines moves the newline and the indentation between them, and those belong to neither. *)
(* NOTE: Where a stretch of prose was found.
   A source file keeps its prose in comments and a Markdown document is prose, and the rule about where a paragraph breaks is the same rule for both. *)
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
  (* NOTE: Characters that, coming directly after the token, mean it does not open a comment after all -- the mirror of `requires_boundary`, which looks at the byte before.
     The token's final character may repeat before the test, because that is how a language needing this rule spells the token:
     Haskell's opener is a run of dashes, so `-- x` is a comment while `-->` and `---->` are operators and `---x` is a comment again (Haskell 2010 section 2.2). *)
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

(* NOTE: `tier` is how strongly the pattern asks for the comment.
   A profile describes a syntax with no built-in scanner, and its author knows something the policy cannot: a marker their toolchain reads is not a marker their linter reads.
   Without it every profile protection was the weaker one and `all` took a marker a build depended on. *)

type declarative_profile = {
  name : string;
  extensions : string list;
  line_comments : line_delimiter list;
  block_comments : block_delimiter list;
  strings : string_delimiter list;
  protected_patterns : protected_pattern list;
  (* NOTE: Whether an ordinary line comment directly below a documentation one continues it.
     Haddock marks only the first line and continues with the ordinary opener, so read one token at a time the rest is a remark and a policy that removes remarks would take half a published page away.
     A run is what continues, and a blank line ends it.
     Off for a language whose documentation comment marks every line, where a plain comment under a doc comment is a remark the author meant. *)
  doc_continuation : bool;
}

let default_scan_options = {
  policy = Conservative; dialect = Standard; force_invalid = false; force_protected = false;
  keep_kinds = []; remove_kinds = []; keep_regex = []; remove_regex = [];
  allow = { tags = []; max_lines = None; trailing = None; expiring_tags = [] };
  style = no_style_rules;
  protected = [];
}

let default_transform_options = { scan = default_scan_options; layout = Lines }

let lowercase value = String.lowercase_ascii value

let language_of_string value =
  match lowercase value with
  | "rust" | "rs" -> Ok Rust | "ocaml" | "ml" -> Ok Ocaml | "c" -> Ok C
  | "cpp" | "c++" | "cxx" -> Ok Cpp | "go" -> Ok Go | "java" -> Ok Java
  | "javascript" | "js" | "jsx" -> Ok JavaScript
  | "typescript" | "ts" | "tsx" -> Ok TypeScript | "python" | "py" -> Ok Python
  | "shell" | "sh" | "bash" | "zsh" -> Ok Shell | "html" | "htm" -> Ok Html
  | "css" -> Ok Css | "jsonc" | "json5" -> Ok Jsonc | "sql" -> Ok Sql
  | "kotlin" | "kt" | "kts" -> Ok Kotlin | "toml" -> Ok Toml | "lua" -> Ok Lua
  | "yaml" | "yml" -> Ok Yaml | "php" -> Ok Php | "ruby" | "rb" -> Ok Ruby
  | "zig" -> Ok Zig | "r" | "rscript" -> Ok R | "dart" -> Ok Dart
  | "swift" -> Ok Swift
  | "csharp" | "cs" | "c#" | "c-sharp" -> Ok CSharp
  | "scala" -> Ok Scala
  | "vue" -> Ok Vue
  | "svelte" -> Ok Svelte
  | "markdown" -> Ok Markdown
  | "perl" -> Ok Perl
  | "haskell" -> Ok Haskell
  | other -> Error ("unsupported language `" ^ other ^ "`")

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
  | Unknown -> "unknown"

let string_of_comment_kind = function
  | Line -> "line" | Block -> "block" | DocLine -> "doc-line" | DocBlock -> "doc-block"
  | Directive -> "directive" | License -> "license" | HtmlComment -> "html-comment"
  | Shebang -> "shebang" | Encoding -> "encoding" | OptimizerHint -> "optimizer-hint"
  | VersionComment -> "version-comment" | LoadBearing -> "load-bearing"

let starts source index token =
  let source_length = Bytes.length source and token_length = String.length token in
  index >= 0 && index + token_length <= source_length &&
  let rec loop offset = offset = token_length ||
    (Bytes.get source (index + offset) = String.get token offset && loop (offset + 1)) in
  loop 0

(** "///" opens a documentation comment and "////" does not: a fourth slash makes the divider people rule a file with, and it documents nothing.
   rustc's lexer draws the line there, and Doxygen, JSDoc and KDoc agree by recognising no documentation in one either.
   "//!"
   carries its own boundary in the "!".

   Getting this wrong is the error a user cannot see: a comment wrongly called ordinary is removed and appears in a diff they can reject, while one wrongly called documentation is kept, and a remover quietly leaves it behind. *)
let c_line_kind source index =
  if starts source index "//!" then DocLine
  else if starts source index "///" && not (starts source index "////") then DocLine
  else Line

(** "/**" opens a documentation comment; "/***" and "/**/" do not.
   rustc reads the two bytes after the "/*" and takes a doc comment only when the first is "*" and the second is neither "*" nor "/", which is what makes "/**/" the empty block comment and "/***/" an ordinary one. *)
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

(** the length of the run of "byte" beginning at "index". *)
let count_run source index byte =
  let rec loop cursor =
    if cursor < Bytes.length source && Bytes.get source cursor = byte then loop (cursor + 1)
    else cursor in
  loop index - index

let line_end source index =
  let rec loop cursor =
    if cursor >= Bytes.length source then cursor else
    match Bytes.get source cursor with '\r' | '\n' -> cursor | _ -> loop (cursor + 1)
  in loop index

(** ASCII whitespace as `u8::is_ascii_whitespace` defines it: space, tab,
   line feed, form feed, carriage return.
   The vertical tab is deliberately not in it, which is what several rules below turn on. *)
let ascii_whitespace = function
  | ' ' | '\t' | '\n' | '\r' | '\012' -> true
  | _ -> false

(** ECMAScript WhiteSpace and LineTerminator, as far as one byte can say (ECMA-262 12.2, 12.3).
   <VT> is whitespace to JavaScript, so a comparison written `a<VT><div>` is a comparison and not a JSX element.
   The non-ASCII members -- U+00A0, U+FEFF, and the Zs category -- take more than one byte and are not decided here. *)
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
  (* NOTE: One table.
     The tier is a property of the kind and this reads it,
     rather than restating which kinds are in which tier -- which is how the two sides of that question drifted apart on the Rust side twice. *)
  else if protection_of kind <> NoProtection && not options.force_protected then
    (match protection_reason (protection_of kind) with
     | Some reason -> Keep reason
     | None -> Remove)
  else if mem_kind kind options.remove_kinds || regex_matches options.remove_regex raw then Remove
  else if options.policy = All then Remove
  else if kind = HtmlComment then Keep "HTML comments are DOM-observable"
  else if kind = Directive then Keep "tool or language directive"
  (* NOTE: A documentation comment is the API documentation and it ships, so removing one empties a published page.
     That is a loss of the same kind as removing a licence notice, and this policy already declined that kind. *)
  else if (kind = License || kind = DocLine || kind = DocBlock)
          && options.policy = Conservative then Keep "conservative policy"
  (* NOTE: Last, where a policy default belongs.
     `none` keeps what reaches it for a different reason from the one `conservative` keeps documentation for, and a reader deciding whether to change the mode or the kind lists needs to be told which. *)
  else if options.policy = RemoveNothing then Keep "policy none removes nothing"
  else Remove

let contains text needle =
  let text_length = String.length text and needle_length = String.length needle in
  let rec loop index =
    index + needle_length <= text_length &&
    (String.sub text index needle_length = needle || loop (index + 1))
  in needle_length = 0 || loop 0

(** The kind and the verdict, with `options.protected` given the first word: a configured marker decides what the comment *is* and not merely what happens to it.
   The reason on the keep is the project's own words, as a declarative profile's is. *)
let claim options kind raw =
  match List.find_opt (fun item -> contains raw item.pattern) options.protected with
  | None -> (kind, disposition options kind raw)
  | Some protected ->
    let kind = match protected.tier with
      | Tool -> Directive
      | ProfileLoadBearing -> LoadBearing in
    let decided = match disposition options kind raw with
      (* NOTE: A pattern decides what the comment *is*, which is a question about whether it stays.
         A rewrite answers how it is spelled and is reached later, so it cannot arrive here. *)
      | Keep _ | Rewrite _ -> Keep protected.reason
      | Remove -> Remove in
    (kind, decided)

(** The scalars Unicode gives the White_Space property.
   Rust's `str::trim` removes every one of them and OCaml's `String.trim` removes five ASCII bytes, so a comment whose body opens with a no-break space or a line separator would classify differently on the two sides: `region` behind one is still the folding directive an editor reads, and keeping it is the conservative half of that disagreement. *)
let unicode_whitespace = function
  | 0x09 | 0x0a | 0x0b | 0x0c | 0x0d | 0x20 | 0x85 | 0xa0 | 0x1680
  | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 -> true
  | value -> value >= 0x2000 && value <= 0x200a

(** One UTF-8 scalar at `index`, as (scalar, width).
   A byte that opens no well-formed sequence comes back on its own as U+FFFD, which is what `String.from_utf8_lossy` hands the Rust trim; the widths the two assign to a malformed run may differ, and cannot matter, because neither side calls U+FFFD whitespace.
   Overlong encodings and surrogates are rejected for the same reason: `\xc0\xa0` is not a space to either lexer. *)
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

let unicode_trim text =
  let length = String.length text in
  let rec front index =
    if index >= length then index
    else let scalar, width = utf8_decode text index in
      if unicode_whitespace scalar then front (index + width) else index in
  let start = front 0 in
  let rec back index finish =
    if index >= length then finish
    else let scalar, width = utf8_decode text index in
      back (index + width) (if unicode_whitespace scalar then finish else index + width) in
  String.sub text start (back start start - start)

(** What opens and closes a comment, in one place.

   Two lists said this and they drifted: the one [classify] reads had no ";;",
   ";" or "%", so a rule written against the text of a comment worked in some languages and not in others -- a licence header in a file a declarative profile reads with ";;" was an ordinary comment, and the same bytes in a Python file were a licence.
   Lisp's, SQL's and Lua's openers were added to the other list when that was found and not to this one.
   One definition is the only arrangement in which they cannot part again. *)
let comment_openers =
  ["<!--"; "///"; "//!"; "//"; "/**"; "/*"; "(**"; "(*"; "{-"; ";;"; ";"; "--"; "%"; "#"]

let comment_closers = ["-->"; "*/"; "*)"; "-}"]

let trim_markers raw =
  let start = match List.find_opt (fun marker -> String.starts_with ~prefix:marker raw) comment_openers with
    | Some marker -> String.length marker | None -> 0 in
  let finish = match List.find_opt (fun marker -> String.ends_with ~suffix:marker raw) comment_closers with
    | Some marker -> String.length raw - String.length marker | None -> String.length raw in
  String.sub raw start (max 0 (finish - start)) |> unicode_trim |> lowercase

let is_legal text =
  List.exists (contains text) ["spdx-license-identifier"; "copyright"; "licensed under";
    "permission is hereby granted"; "all rights reserved"; "@license"; "@preserve"]

(** A directive named after the tool that reads it is followed by the argument that tool takes, and whitespace of the writer's choosing separates the two, so the keyword ends at a boundary rather than at one particular byte.
   Matching the bare prefix would read prose that merely opens with those letters -- "# shellcheckish note" -- as an instruction as well.

   The end of the comment ends the keyword too: "#:schema" with its URL still to be typed is the directive it is about to be, and the text arrives trimmed, so refusing the empty remainder would protect the directive or not depending on a trailing space. *)
let opens_with_keyword compact keyword =
  let length = String.length keyword in
  String.starts_with ~prefix:keyword compact &&
  (String.length compact = length ||
   (match compact.[length] with
    | ' ' | '\t' | '\n' | '\012' | '\r' -> true
    | _ -> false))

(** trim_markers takes the "--" off a Lua comment and leaves the third dash of "---@diagnostic" behind, which this is what removes. *)
let trim_dashes text =
  let length = String.length text in
  let rec loop index = if index < length && text.[index] = '-' then loop (index + 1) else index in
  let start = loop 0 in
  String.sub text start (length - start)

(** ASCII whitespace as u8::is_ascii_whitespace defines it, taken off the end alone: dart_style compares a comment's text, which is trimmed there and not at the front. *)
let trim_ascii_end text =
  let rec loop finish =
    if finish > 0 && ascii_whitespace text.[finish - 1] then loop (finish - 1) else finish in
  String.sub text 0 (loop (String.length text))

(** Dart's language version comment, which the scanner itself reads rather than a tool: "tokenizeLanguageVersionOrSingleLineComment" accepts exactly two slashes -- a third sends it to tokenizeSingleLineComment instead -- then spaces, "@dart" in lower case, spaces, "=", spaces, a run of digits, ".", a second run of digits, spaces, and the end of the line.
   Only the space is skipped and not the tab: the scanner compares against $SPACE.

   The comment is honoured only ahead of the first real token of a file, and this is asked of every comment in one.
   Reading a later one as an instruction keeps a comment a removal would otherwise take, which is the direction to be wrong in. *)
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

(** The comment with the punctuation that opens it dropped, which is what every directive rule below is asked of.
   It is shared with is_load_bearing so that the two predicates cannot disagree about where a marker begins. *)
let directive_compact text =
  text |> String.to_seq |>
    Seq.drop_while (fun character -> String.contains "!/*#@ " character) |> String.of_seq

(** The bundler instructions, which decide what a build emits rather than what a tool reports.
   Every webpack option is the word followed by one more word and a colon -- "webpackChunkName: \"x\"" -- and the colon is the boundary; the capital that spells the option is gone, because this text has already been folded to lower case.
   Without the boundary the prefix claims "webpackish prose". *)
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

(** A mise file task's header line: "#" or "//", optional whitespace, then "MISE" or "USAGE", bare or in square brackets, ending at whitespace or at the end of the comment.
   mise and the usage library it hands argument lines to both match the raw line case-sensitively, so this is asked of [raw] rather than of the folded text, and "# mise installs the runtime" stays prose.
   A file task is any executable file, so every language is asked. *)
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

let is_directive language text raw =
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
  (* NOTE: "NOSONAR" is a whole word for the same reason as "shellcheck", and is asked of every language because SonarQube analyses most of them and reads the same word in each. *)
  opens_with_keyword compact "nosonar" ||
  match language with
  (* NOTE: The compiler's two have to begin at the marker: "// go:generate" is prose that opens with the same word and Go ignores it.
     Read from [raw],
     because [compact] has had the leading whitespace trimmed and cannot tell them apart.
     The other three stay on [compact]: "// +build" is the older constraint, where the space is part of the form, and staticcheck's two are a tool's directives rather than the compiler's -- which is the distinction this is about.
     They are named in full because "lint:" alone is also how somebody writes a note to themselves about linting. *)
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
  (* NOTE: Eclipse reads "$NON-NLS-n$" at the end of the line it is on and stops reporting the string literal there as one that was never externalised;
     Checkstyle's suppression filter reads "CHECKSTYLE:OFF" and ":ON" as the ends of a region it says nothing about. *)
  | Java -> List.exists (fun prefix -> String.starts_with ~prefix compact)
      ["$non-nls"; "checkstyle:"]
  (* NOTE: Perl::Critic is addressed as "## no critic" and released as "## use critic", both followed by a policy list or by nothing, and both matched to the end of the phrase so that prose opening "no criticism" is not read as one. *)
  | Perl -> List.exists (opens_with_keyword compact) ["no critic"; "use critic"]
  | Shell -> opens_with_keyword compact "hadolint" ||
      String.starts_with ~prefix:"syntax=" compact
  | Toml -> opens_with_keyword compact ":schema" ||
      String.starts_with ~prefix:"taplo:" compact
  (* NOTE: The language server's annotations are the only Lua comments that open with "---@", and "diagnostic" is the only one of them that instructs a tool rather than describing a type, so "raw" is what tells the annotation from prose about it.
     The four checkers below are addressed as "-- <tool>:",
     which carries its own boundary in the colon. *)
  | Lua -> (String.starts_with ~prefix:"---@" raw &&
      String.starts_with ~prefix:"@diagnostic" (trim_dashes text)) ||
      List.exists (fun prefix -> String.starts_with ~prefix compact)
        ["luacheck:"; "selene:"; "stylua:"; "luacov:"]
  (* NOTE: "@schema" is asked of the trimmed text rather than of "compact",
     because "compact" is what takes the "@" off: the annotation the Helm schema generator reads is spelled with it, and "schema" on its own is a word any comment about a schema opens with.
     The three keywords after it are the whole word their tool answers to and end at a boundary; the four prefixes carry their own in a colon. *)
  | Yaml -> opens_with_keyword text "@schema" ||
      List.exists (opens_with_keyword compact) ["yamllint"; "nosec"; "kics-scan"] ||
      List.exists (fun prefix -> String.starts_with ~prefix compact)
        ["yaml-language-server:"; "renovate:"; "checkov:skip"; "trivy:ignore"]
  (* NOTE: Three are asked of the trimmed text, because "compact" takes off the "@" that tells the annotation from prose about it.
     "@phpstan-ignore" and "@codeCoverageIgnore" are namespaces, so a prefix is the rule;
     "phpcs:" carries its boundary in the colon. *)
  | Php -> opens_with_keyword text "@psalm-suppress" ||
      String.starts_with ~prefix:"@phpstan-ignore" text ||
      String.starts_with ~prefix:"@codecoverageignore" text ||
      String.starts_with ~prefix:"phpcs:" compact
  (* NOTE: Three are Ruby's magic comments, which the interpreter reads out of the head of a file; three are the tools a project runs.
     Each carries its boundary in the colon and covers the namespace behind it.
     The encoding declaration is a kind of its own, classified before this runs. *)
  | Ruby -> List.exists (fun prefix -> String.starts_with ~prefix compact)
      ["frozen_string_literal:"; "warn_indent:"; "shareable_constant_value:";
       "rubocop:"; "standard:"; "typed:"]
  (* NOTE: The two comments an R tool reads rather than a reader.
     styler turns its formatter off between "# styler: off" and "# styler: on", and the colon carries the marker's own boundary; covr excludes the lines between "# nocov start" and "# nocov end", and "nocov" is the whole word it looks for -- "start", "end" and nothing at all all follow it -- so that one ends at a boundary instead.
     lintr's "# nolint" is protected for every language already and is deliberately absent here. *)
  | R -> opens_with_keyword compact "nocov" ||
      String.starts_with ~prefix:"styler:" compact
  (* NOTE: "zig fmt" matches by equality, not prefix (Render.zig), so "// zig fmt: off please" and "/// zig fmt: off" turn nothing off.
     Asked of "raw" because trim_markers takes a "///" off whole, and folded to lower case where "zig fmt" is not -- folding can only keep a comment. *)
  | Zig ->
    String.starts_with ~prefix:"//" raw &&
    not (String.length raw > 2 && (raw.[2] = '/' || raw.[2] = '!')) &&
    (text = "zig fmt: off" || text = "zig fmt: on")
  (* NOTE: "// @dart = 2.12" is read by the Dart scanner itself and decides which language version the file is written in, so a removal would change what the rest means.
     "dart format" is matched by equality (piece_writer.dart, measured on SDK 3.13.2), asked of "raw" for the reason Zig's is.
     The analyzer's two carry their boundary in the colon. *)
  | Dart ->
    dart_language_version raw ||
    (let phrase = trim_ascii_end raw in
     phrase = "// dart format off" || phrase = "// dart format on") ||
    List.exists (fun prefix -> String.starts_with ~prefix compact)
      ["ignore:"; "ignore_for_file:"]
  (* NOTE: "// swift-tools-version:" is read by SwiftPM before the manifest, so a removal leaves a package that no longer builds.
     The other three carry their own boundary -- a colon, or for "swift-format-ignore" the comment's end or "-file" (measured on swift-format 6.3.3).
     "// MARK:" is absent:
     Xcode reads it for a jump bar, so it is addressed to a reader. *)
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
  (* NOTE: "<auto-generated" exempts a file from every analyzer that opts out of generated code, so a removal lights up the diagnostics it was written to escape.
     Roslyn searches by containment, in leading trivia and case-sensitively; both of the last two are widened here, because a comment that merely reads like the marker is one a reader meant as one.
     ReSharper's two verbs are told from prose by the white space after the tool name, and "csharpier-ignore" is matched on the whole comment (measured on csharpier 1.3.0). *)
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
  (* NOTE: scala-cli reads "//>" followed by a space and a name before it reads the manifest at all, and "using" is the one that configures the build.
     "compact" is the comment with its markers stripped, so "//> using" is "> using", and the boundary keeps "//> usingless" and "//>> using" out.
     scalafmt's pair is read by equality, so "// format: off for now" turns nothing off. *)
  | Scala ->
    compact = "format: off" || compact = "format: on"
    || compact = "> using" || String.starts_with ~prefix:"> using " compact
    || String.starts_with ~prefix:"> using\t" compact
  | _ -> false

(** Which of the bundler instructions decide what the build emits.
   All of them do: "webpackChunkName" names the file a dynamic import becomes,
   "@vite-ignore" keeps an import expression out of the graph, and "#__PURE__" is what lets a call be dropped as dead, so removing it leaves the call and everything it reaches in the bundle. *)
let bundler_is_load_bearing compact =
  bundler_directive compact ||
  List.exists (fun prefix -> String.starts_with ~prefix compact)
    ["#__pure__"; "@__pure__"; "__pure__"; "#__no_side_effects__";
     "__no_side_effects__"]

let is_load_bearing language text raw =
  let compact = directive_compact text in
  (* NOTE: A mise task's header decides what the task runs and which arguments it takes, so removing one changes the task rather than a report about it; asked of every language, as [is_directive] asks it. *)
  mise_task_header raw ||
  match language with
  (* NOTE: The same distinction as in [directive_name], and it has to be made again here because this decides load-bearing from the text rather than from the directive name the other one returned.
     A spaced "// go:generate" is prose, and prose no policy can reach is worse than prose that stays. *)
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

(** How many bytes of UTF-8 byte order mark the source opens with: three,
   or none.
   A BOM is consumed before the first line is read -- CPython's `check_bom`, Lua's `skipBOM` -- so the line behind one is still the first line, and a preamble rule that asked for byte 0 alone would miss it.
   The bytes stay where they are; only the question "is this the first line?"
   skips them. *)
let byte_order_mark_width source = if starts source 0 "\xef\xbb\xbf" then 3 else 0

(** Python and Ruby share the phrase, down to the spelling: PEP 263 asks for "coding[:=]\s*([-\w.]+)" in one of the first two lines, and Ruby's magic_comment reads the same phrase out of the same two lines.
   The Emacs form "# -*- coding: utf-8 -*-" satisfies both, which is why both languages are written with it.

   What the two do not share is which second line counts, and the rule here is neither of theirs: any "coding:" comment on either of the first two lines is a declaration, whatever stands on the line above it.
   Ruby reads the second line only behind a "#!"
   line, and Python only behind a line that is itself a comment or blank -- so "x = 1\n# coding: us-ascii\n" names an encoding to neither of them (Ruby 3.3.12 reports __ENCODING__ as UTF-8, and tokenize.detect_encoding reports utf-8), and this function calls it a declaration all the same.
   Saying yes only ever keeps a comment "safe" would otherwise remove, and the two ways to be wrong are not the same size: a missed declaration removes the line a file's encoding is written on, an invented one leaves an ordinary comment in place. *)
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

let classify source language lexical start finish =
  let raw = Bytes.sub_string source start (finish - start) in
  let text = trim_markers raw in
  if start = byte_order_mark_width source && String.starts_with ~prefix:"#!" raw then Shebang
  else if (language = Python || language = Ruby) &&
    encoding_declaration source start raw then Encoding
  else if language = Haskell && haskell_guards_splice source start finish raw then LoadBearing
  else if language = Sql && String.starts_with ~prefix:"/*+" raw then OptimizerHint
  else if language = Sql && String.starts_with ~prefix:"/*!" raw then VersionComment
  else if language = Haskell && lexical = LoadBearing then LoadBearing
  else if is_legal text then License
  else if language = Haskell && (lexical = DocLine || lexical = DocBlock) then lexical
  else if language = Yaml && action_pin_line source start raw then Directive
  else if is_directive language text raw then
    (if is_load_bearing language text raw then LoadBearing else Directive)
  else lexical

(** One YAML block scalar, as the two things the lines below it depend on:
   where its body stopped, and whether its header asked to keep the empty lines trailing it.
   Where a body ends is decided by the column of the node the header hangs off, which is not written on the header's own line -- "key:" on one line and "|" on the next is the same scalar as "key: |" -- so only a scan knows it.
   The chomping indicator is carried as a bool rather than as the "chomping" type, which the YAML section further down defines: "keep" is the only one of the three these lines can tell apart.
   The content indentation is the other half a trail needs: the explicit indication indicator counted from the owner, or the indentation of the first non-empty line where the header spelled none out (8.1.1.1).
   A line under the body that reaches that depth is content of it and one that does not is outside it, which is the difference between a trail comment a removal may take and one it may not. *)
type yaml_block_scalar = { body_end : int; content_indent : int; keeps_empties : bool }

type accumulator = {
  mutable comments_rev : comment list;
  mutable diagnostics_rev : diagnostic list;
  mutable yaml_blocks_rev : yaml_block_scalar list;
}

let add_comment ?(literate_gaps = []) accumulator source language options lexical start finish =
  let start = max 0 (min start (Bytes.length source)) in
  let finish = max start (min finish (Bytes.length source)) in
  let kind = classify source language lexical start finish in
  let raw = Bytes.sub_string source start (finish - start) in
  let kind, decided = claim options kind raw in
  accumulator.comments_rev <- { span = { start; finish }; kind; disposition = decided; shape = None; kept_by_regex = None; literate_gaps; embedded_haskell = false } :: accumulator.comments_rev

let add_error accumulator code message start finish =
  accumulator.diagnostics_rev <- { code; message; severity = Error; span = { start; finish } } :: accumulator.diagnostics_rev

let quoted_end source start multiline =
  let quote = Bytes.get source start in
  let rec loop index =
    if index >= Bytes.length source then (index, false)
    else match Bytes.get source index with
      | '\\' -> loop (min (Bytes.length source) (index + 2))
      | character when character = quote -> (index + 1, true)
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

(** The body of a fenced code block whose opener is indented [indent] columns, with up to that many columns taken off the start of each line (CommonMark 4.5).
    The body starts at the line break that ends the opener, so its first line is not a line of the block and keeps what it has.
    A tab reaches the next multiple of four (CommonMark 2.2); when it crosses [indent] it is replaced by the spaces that remain past [indent], each of which maps back to the tab. *)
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
      (* NOTE: [lex.string]: a d-char is any member of the basic source character set except space, "(", ")", "\\", and the control characters horizontal tab, vertical tab, form feed and new-line. *)
      if String.length delimiter > 16 || String.exists
        (fun character -> String.contains " ()\\\t\011\012\n\r" character) delimiter
      then None
      else let closing = ")" ^ delimiter ^ "\"" in
        match find_from source (opening + 1) closing with
        | Some finish -> Some (finish + String.length closing, true)
        | None -> Some (Bytes.length source, false))

(** The C++ raw string literal a '"' opens, as the offset of its prefix, or None when the quote opens an ordinary one.
   The question is asked at the quote and answered backwards, because a prefix is only a prefix where no identifier runs into it: `aR"(x)"` is the identifier `aR` and then a plain string, not a raw string beginning in the middle of a name. *)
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

(** The raw string literal a '"' closes the opener of, as (start, hashes),
   or None when the quote opens an ordinary one.
   The question is asked at the quote and answered backwards, because that is where the lexer stands: the run of '#' before it, then the 'r', then an optional 'b' or 'c' prefix, and then a byte that must not continue an identifier -- `bar"x"` is a call on a string, not a raw string starting in the middle of a name. *)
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

(* INVARIANT: The two bytes that end a line everywhere a checkpoint may be offered.
   A bounded lookahead that decides a token asks this before it reads one byte further: a checkpoint sits at the line start behind a terminator,
   and it promises that nothing decided before it depends on bytes after it. *)
let is_line_terminator character = character = '\r' || character = '\n'

(** Rust Reference, Lifetimes and loop labels: an apostrophe followed by an identifier that no second apostrophe closes is a lifetime, so it opens no literal at all and a `//` behind it on the same line is a comment.
   What tells the two apart is the shape after the quote: an escape closed four bytes on, a single byte closed two bytes on, or a non-ASCII character with a quote near enough behind it to be the closing one.
   INVARIANT: none of those windows may run past a line terminator.
   A Rust character literal ends at the line (Rust Reference, Tokens) and `\` before a line terminator is a string continuation rather than a character escape, so every shape a crossing window would have caught is invalid Rust -- and `rustc` 1.97 reads `'<non-ASCII>` with the closing quote on the next line as a lifetime, reporting E0762 against that next line instead. *)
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

(** One quoted literal, with the diagnostic the language spells for it when nothing closes it.
   The construct is named -- "unterminated Rust raw string",
   "unterminated string or rune literal" -- because the message is what a user reads, and "literal" tells them nothing they did not already know. *)
let quoted_or_error source accumulator start multiline name =
  let finish, closed = quoted_end source start multiline in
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

(** A byte a CSS identifier may carry, which is what keeps "myurl(" from reading as the "url(" function. *)
let is_css_identifier_part byte =
  (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z')
  || (byte >= '0' && byte <= '9') || byte = '-' || byte = '_'

let css_whitespace = function
  | ' ' | '\t' | '\r' | '\n' | '\012' -> true
  | _ -> false

(** Sass strings differ from plain CSS strings at interpolation: the bytes inside [#{ ...
   }] are Sass code and comments there are real tokens. *)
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

(** One SCSS "#{ ...
   }" interpolation, beginning past its opening brace.
   The braces are counted rather than searched for, because the expression is code: a comment written there is a comment, and a string or URL written there is scanned by the Sass-family rules. *)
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

(** CSS white space, quoted values and escapes all remain inside a Sass [url(...)].
   Interpolation inside either value form re-enters code. *)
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
        (* INVARIANT: a Rust string or byte-string literal carries a bare newline as content, so only its closing quote or the end of the file ends one; a Rust character literal still ends at the line. *)
        | None -> loop (quoted_or_error source accumulator index true "string"))
      | Rust when character = '\'' && rust_char_start source index ->
        loop (quoted_or_error source accumulator index false "character literal")
      (* NOTE: An apostrophe the window read as no literal, and nothing on its line says whether it opens one: a Rust identifier is XID, so `'ä` is as good a lifetime as `'a` and an unterminated non-ASCII literal is spelled the same way.
         `rustc` separates them in the parser where E0762 is raised; a line-bounded lexer cannot, so it reports neither. *)
      | Rust when character = '\'' -> loop (index + 1)
      (* NOTE: A raw string prefix is only a prefix where no identifier runs into it and the delimiter is made of d-chars, so both questions are asked before the quote is read as one; otherwise it opens an ordinary literal, exactly as `c_quote_start` says. *)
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
      | Go when character = '`' ->
        (match find_from source (index + 1) "`" with
        | Some finish -> loop (finish + 1)
        | None -> add_error accumulator "unterminated-string" "unterminated raw string"
            index (Bytes.length source))
      | Go when character = '"' || character = '\'' ->
        loop (quoted_or_error source accumulator index false "string or rune literal")
      | Kotlin when starts source index "\"\"\"" ->
        loop (scan_kotlin_string source options accumulator index true 0)
      | Kotlin when character = '"' ->
        loop (scan_kotlin_string source options accumulator index false 0)
      | Kotlin when character = '\'' ->
        loop (quoted_or_error source accumulator index false "Kotlin character literal")
      (* NOTE: JSON5 4.4 writes a string with either quote, and this language is "JSON with comments, including JSON5" -- it owns ".json5" as well as ".jsonc".
         An apostrophe is already invalid in the stricter dialect, so reading one as a string only hides a "//" that dialect could not have meant as a comment. *)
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

let scan_slash source language options accumulator =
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

(** ECMA-262 12.5 makes a SingleLineHTMLCloseComment of a "-->" that nothing but white space precedes on its line.
   U+FEFF is <ZWNBSP>, which 12.2 lists among WhiteSpace wherever it sits and however many of it there are -- the start of a file is only the most common place to meet one -- and it takes three bytes, which is why the prefix is walked rather than handed to js_is_space byte by byte. *)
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

let tsx_space_width source index =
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

let tsx_head_token source start =
  let length = Bytes.length source in
  let rec trivia index =
    match tsx_space_width source index with
    | Some width -> trivia (index + width)
    | None ->
      if starts source index "//" then trivia (js_line_end source (index + 2))
      else if starts source index "/*" then
        let finish, closed = block_end source index false in
        if closed then trivia finish else finish
      else index in
  let index = trivia start in
  if index >= length then (HeadOther, index)
  else if js_identifier_start (Bytes.get source index) then
    let rec identifier finish =
      if finish < length && js_identifier_continue (Bytes.get source finish)
        && tsx_space_width source finish = None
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

let rec scan_js_code source language options accumulator index stop_brace depth =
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
    true [] false [] (stop_brace = None) false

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

(** ECMA-262 12.5: a hashbang comment opens a Script or a Module and nothing else, and OComment reads "a Script" as "a file": a preamble is a preamble at absolute offset 0.  The embedded scan of a <script> element is handed a slice that begins at its own 0, so `offset` is what tells that slice from a file.
   Without it a "#!"
   inside a page reads as the page's preamble,
   which no page has. *)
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

(** A character literal is an apostrophe, one character or one escape sequence, and a closing apostrophe (OCaml manual, Lexical conventions).
   The shape decides it; anything else leaves the apostrophe an ordinary byte.

   The rule `rust_char_start` states, for OCaml's two windows.
   `'\` before a line terminator is an illegal backslash escape (`ocamlc` 5.5.0 rejects it), so the escaped window gives up nothing valid by stopping there.
   The bare window costs the one shape OCaml does accept -- an apostrophe, a literal newline, an apostrophe -- which this scanner never read as a literal anyway: it ends a character literal at the line, so that shape used to be reported as an unterminated literal and is now simply not one. *)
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
      (* NOTE: A literal nothing closed ends at the line, not at the file: the rest of the source still holds comments, so the scan goes on from where the literal stopped rather than giving up on the file. *)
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

(** A basic string takes backslash escapes and a literal string takes none,
   so a backslash is a byte of a literal string (TOML v1.0.0, String).
   Three of either quote open the multi-line form, where a newline is content rather than the end of an unterminated string, and where the three-quote delimiter may absorb up to two content quotes in front of it. *)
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

(** An opening long bracket is '[', a run of '=', then '[', and the length of that run is its level (Lua 5.4 reference manual, 3.1).
   The second bracket is what tells "[[" from the two brackets of a[b[1]], so a bracket that never reaches it opens nothing at all. *)
let long_bracket_level source index =
  let length = Bytes.length source in
  if index >= length || Bytes.get source index <> '[' then None
  else
    let rec loop cursor =
      if cursor < length && Bytes.get source cursor = '=' then loop (cursor + 1)
      else if cursor < length && Bytes.get source cursor = '[' then Some (cursor - index - 1)
      else None
    in loop (index + 1)

(** Long brackets do not nest, so the first close at the right level ends one and a run of the wrong length is content: a level-two bracket carries "]]" and "]=]" and ends only at "]==]". *)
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

(** What the \z escape skips is C's isspace in the default locale, which takes the vertical tab as well. *)
let lua_is_space = function
  | ' ' | '\t' | '\n' | '\011' | '\012' | '\r' -> true
  | _ -> false

(** Lua counts "\r\n" and "\n\r" alike as one line (llex.c,
   inclinenumber), so a backslash in front of either escapes the whole pair. *)
let lua_newline_width source index =
  let length = Bytes.length source in
  if index >= length then None
  else match Bytes.get source index with
    | '\r' -> Some (if index + 1 < length && Bytes.get source (index + 1) = '\n' then 2 else 1)
    | '\n' -> Some (if index + 1 < length && Bytes.get source (index + 1) = '\r' then 2 else 1)
    | _ -> None

(** "---" opens the documentation comment LDoc and the Lua language server read; a fourth dash makes an ordinary divider. *)
let lua_line_kind source index =
  if starts source index "---" && not (starts source index "----") then DocLine else Line

(** The \z escape skips the whitespace that follows it, newlines included,
   and a backslash before a real line terminator carries that terminator into the string; any other unescaped terminator ends a string that was never closed.
   The remaining escapes carry neither a quote nor a newline, so skipping the byte after the backslash finds the same closing quote. *)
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

(** A long bracket immediately after the "--" opens a long comment, which runs to the closing bracket of its own level; anything else is a short comment to the end of the line, so "--[=" is one and "--[=[" is not. *)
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

(** a[b[1]] indexes twice and opens no string, so a bracket that is not a long one is one byte of the chunk. *)
let scan_lua_long_string source accumulator start =
  match long_bracket_level source start with
  | None -> start + 1
  | Some level ->
    let finish, closed = long_bracket_end source (start + level + 2) level in
    if not closed then
      add_error accumulator "unterminated-string" "unterminated Lua long string" start finish;
    finish

(** The loader skips a first line that opens with '#' before it lexes anything (lauxlib.c, skipcomment), which is what lets a chunk carry a "#!"
   line.
   It is that one byte at that one offset: '#' is the length operator everywhere else. *)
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
  (* NOTE: `skipcomment` (lauxlib.c) calls `skipBOM` before it tests the first byte for '#', so a chunk behind a byte order mark still has its first line skipped.
     It is that one byte at that one offset: '#' is the length operator everywhere else. *)
  let preamble = byte_order_mark_width source in
  if length > preamble && Bytes.get source preamble = '#' then begin
    let finish = line_end source (preamble + 1) in
    add_comment accumulator source language options Line preamble finish;
    loop finish
  end else loop 0

(** "///" documents the declaration under it and "//!"
   the container the file is (Zig Language Reference, Doc comments), which std.zig.Tokenizer tags doc_comment and container_doc_comment.
   A fourth slash takes the first back:
   .doc_comment_start falls to .line_comment when it meets one, so "////" is an ordinary comment and only exactly three slashes document anything.
   "//!!"
   stays a top-level doc comment, because the tokenizer decides that one at the "!"
   and reads no further. *)
let zig_line_kind source index =
  if starts source index "////" then Line
  else if starts source index "///" || starts source index "//!" then DocLine
  else Line

(** A Zig string and a Zig character literal are one rule: .string_literal and .char_literal of std.zig.Tokenizer differ only in the quote that closes them.
   A backslash carries the next byte into the literal, and a real line terminator ends neither -- the tokenizer marks the token invalid at it -- so a quote that never closes is reported at the line break rather than swallowing the lines below it.
   A backslash in front of that terminator does not carry it either, for the same reason. *)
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

(** Zig has no block comment at all -- "/*" is the division operator and then multiplication, which std.zig.Tokenizer reports as slash and asterisk -- so this is its own small lexer rather than scan_slash with one delimiter taken away.
   Everything it has to know ends at a line break: a comment runs to the end of its line, a quoted literal may not cross one, and a multiline string literal is one line of content at a time.

   "\\\\" is the whole opener of such a line, and the tokenizer takes it wherever a token may begin rather than only as the first thing on a line, so that the backslashes of "const b = \\text" open one just as an indented pair does.
   Everything to the end of the line is content, and the next line starts in code again, so consecutive lines are separate tokens the parser joins.
   A single backslash is an invalid token to Zig and an ordinary byte here:
   nothing it could open is a state a comment can hide in.
   "@\"quoted\"" needs no rule of its own either -- the "@" is an ordinary byte and what follows it is lexed as the string literal it is spelled as. *)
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

(** R's parser has one comment token and calls every "#" line a COMMENT (measured on R 4.3.3: utils::getParseData gives "#' doc" and "# line" the same token name).
   "#'" is roxygen2's marker for the prose it turns into a manual page, so it is documentation here for the reason Lua's "---" and Zig's "///" are: the tool that reads it is what makes it one.
   Nothing takes the marker back the way a fourth slash does in Zig, so the test is the two bytes and no more. *)
let r_line_kind source index = if starts source index "#'" then DocLine else Line

(** Whether a byte may continue an R name, and so cannot be followed by the "r" that opens a raw string.
   SymbolValue (gram.y) reads a name while the bytes are alphanumeric, "."
   or "_", and it is entered on a multi-byte character as well, so every byte with the high bit set counts here.
   Counting one that does not only refuses the raw reading, which falls back to an ordinary string and hides more rather than less. *)
let is_r_name_byte character =
  (character >= 'a' && character <= 'z') || (character >= 'A' && character <= 'Z') ||
  (character >= '0' && character <= '9') || character = '.' || character = '_' ||
  Char.code character >= 0x80

(** The end of the R raw string whose quote is at the given index, and whether it closed -- or None when no raw string opens there at all.
   The literal is "r" or "R", the quote, a run of dashes, and one of "(", "[" or "{"; it closes on the matching bracket, the same run of dashes, and the same quote (?Quotes; R 4.0.0 and later).
   R puts no limit on the dash run -- 100 dashes were measured accepted on R 4.3.3 -- so it is copied out of the source rather than counted twice.
   The "r" opens the literal only where it begins a token: "xr\"(a)\"" is the name "xr" and then an ordinary string, which is what R's lexer reads there too. *)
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

(** The end of the R literal that runs to the next unescaped delimiter, and whether that delimiter was there at all.
   One function for the two quoted strings and the backquoted name, because R lexes all three the same way: a backslash carries the next byte in -- a line break included, which is why a literal that never closes runs to the end of the file rather than to the end of its line -- and nothing but the delimiter ends them. *)
let r_delimited_end source start close =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then (length, false)
    else match Bytes.get source index with
      | '\\' -> loop (min (index + 2) length)
      | character when character = close -> (index + 1, true)
      | _ -> loop (index + 1)
  in loop start

(** One R script (R Language Definition, 10 Parser; ?Quotes).
   "#" opens a comment that runs to the end of the line and that is the whole comment grammar -- there is no block form and no nesting.
   What makes this more than a search for "#" is the four literals that carry one as content: a quoted string, a raw string, a backquoted name, and the "%...%" operator.

   Three of the four may cross a line break.
   The fourth may not: SpecialValue in gram.y pushes every byte up to the next "%" into the operator's name and returns ERROR at a line break instead, so the name may hold a "#", a quote or a backquote, takes no escapes, and an unterminated one is reported where it is rather than swallowing the rest of the file.

   Where the bytes look like a raw string and are not one -- "r\"<a>\"", whose delimiter is not a bracket -- R refuses the file outright with "malformed raw string literal".
   Falling back to the ordinary reading is what happens here instead: it is the same fallback the C++ raw string takes, and it hides the "#" behind a quote rather than exposing it in a file no interpreter would run.

   Measured against the interpreter over the 42 R files the R 4.3.3 distribution ships: every one of the 1,330 comments utils::getParseData reports as a COMMENT token comes back with the same byte span, and no file is called invalid. *)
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

(** "tokenizeSingleLineComment" (_fe_analyzer_shared,
   src/scanner/abstract_scanner.dart) reads the byte behind "//" and sets dartdoc when it is a third slash, then reads no further, so a fourth slash leaves "////" a DartDocToken just as "///" is one -- which is where Dart parts company with Lua's "----" and Zig's "////".
   "//!"
   is Rust's inner-doc marker and means nothing here. *)
let dart_line_kind source index = if starts source index "///" then DocLine else Line

(** "tokenizeMultiLineComment" sets dartdoc from the single byte behind "/*", so "/**" opens the documentation comment dart doc reads and "/**/" is an empty one.
   "/*!"
   is Doxygen's marker, which C and C++ honour and Dart does not. *)
let dart_block_kind source index = if starts source index "/**" then DocBlock else Block

let dart_unterminated_string raw triple =
  match raw, triple with
  | true, true -> "unterminated Dart raw multiline string"
  | true, false -> "unterminated Dart raw string"
  | false, true -> "unterminated Dart multiline string"
  | false, false -> "unterminated Dart string"

(** A Dart identifier is spelled with ASCII letters, digits, "_" and "$" and nothing wider (Dart Language Specification, 17.4). *)
let dart_identifier_continue = function
  | 'a'..'z' | 'A'..'Z' | '0'..'9' | '_' | '$' -> true
  | _ -> false

(** "tokenizeRawStringKeywordOrIdentifier" is reached from the scanner's main switch, so the "r" has to begin a token: an "r" that continues an identifier is a letter of that identifier, and the quote behind it opens an ordinary string.
   Only a lower-case "r" does it -- "R'x'" is the identifier "R" and then a string.

   What decides it is the run of identifier bytes ending just before the "r".
   An empty run means nothing precedes it.
   A run that begins with a letter,
   "_" or "$" is an identifier the "r" continues.
   A run that begins with a digit is a number, and a number token always ends before an "r" -- "r" is not a digit, a hex digit, "x", "e", "."
   or "_" -- so the "r" begins a token there too.
   Measured on Dart 3.13.2: "1r'x'" and "0x1r'x'" are a number and then a raw string, while "xr'x'", "_r'x'" and "$r'x'" are one identifier and then an ordinary one. *)
let dart_raw_string_prefix source quote =
  quote > 0 && Bytes.get source (quote - 1) = 'r' &&
  let rec loop cursor =
    if cursor > 0 && dart_identifier_continue (Bytes.get source (cursor - 1)) then loop (cursor - 1)
    else cursor in
  let start = loop (quote - 1) in
  start = quote - 1 || (match Bytes.get source start with '0'..'9' -> true | _ -> false)

(** One Dart string beginning at its opening quote (Dart Language Specification, 17.6 Strings).
   The six forms are one rule with two switches:
   "triple" is three of the same quote, which makes a line break content instead of the end of the literal, and "raw" is the "r" in front of it, which takes away both the backslash escape and "${" interpolation.

   A backslash in an ordinary string carries the next byte in -- that is what hides a "\'" -- but it does not carry a line terminator: tokenizeSingleLineString leaves .string_literal at the break either way, so "'x\<newline>y'" is an unterminated string rather than a continuation.
   The closing delimiter is the first unescaped run of it and not the last: "''''x''''" is "'''" then "'x" then "'''" with one quote left over, which is what the Dart scanner reports for those bytes. *)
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

(** One "${ ...
   }" interpolation, beginning past its "${".
   The braces of the expression are counted rather than searched for, because the expression is code: a nested string, a map literal, and a comment may all stand inside one.
   A comment written there is a comment -- the Dart scanner attaches it to the token that follows, exactly as it does outside a string -- and a "//" one runs to the end of its line while the string it sits inside carries on below. *)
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

(** One Dart compilation unit (Dart Language Specification, 17.1 Comments).
   Dart is a C-family syntax with three departures that decide the shape of this scanner rather than of scan_slash: its block comment nests, so "/* /* */ */" is one comment; "//!"
   and "/*!"
   document nothing while "////" still does; and "#!"
   at the very first byte is the script tag, which tokenizeTag reads only when scanOffset = 0 -- a comment on the line above one is enough to take that away.
   "#" everywhere else is the operator that opens a symbol literal,
   "#foo" or "#+", and needs no rule of its own.

   Ground truth for every rule here is scanString of package:_fe_analyzer_shared as the Dart SDK 3.13.2 ships it, read for token kinds and offsets, with dart analyze for acceptance.
   Measured against that scanner over the 3,143 .dart files of the SDK's own lib/ and of the packages fetched beside it: all 147,988 comments it reports come back with the same byte span, and no file is called invalid. *)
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

(** Swift's documentation marker is "///", and a fourth slash does not take it away: SwiftSyntax reports "////" as docLineComment exactly as it reports "///", which is where Swift keeps company with Dart and parts company with Lua's "----" and Zig's "////".
   "//!"
   is Rust's inner-doc marker and means nothing here. *)
let swift_line_kind source index = if starts source index "///" then DocLine else Line

(** "/**" opens the documentation comment DocC reads, with one exception that the third "*" is not there to open anything: "/**/" is the empty block comment, whose second "*" is the first byte of its own terminator.
   SwiftSyntax reports "/**/" as blockComment and "/***/" as docBlockComment. *)
let swift_block_kind source index =
  if starts source index "/**" && not (starts source index "/**/") then DocBlock else Block

(** The name of the Swift string form that was left open, so the diagnostic says which of the five a reader has to go and close.
   The fifth is the single-quoted literal the compiler lexes and then rejects, which carries neither a hash nor a multi-line spelling. *)
let swift_unterminated_string delimiter raw multiline =
  if delimiter = '\'' then "unterminated Swift single-quoted string"
  else match raw, multiline with
  | true, true -> "unterminated Swift raw multiline string"
  | true, false -> "unterminated Swift raw string"
  | false, true -> "unterminated Swift multiline string"
  | false, false -> "unterminated Swift string"

(** Whether "count" "#" bytes stand at "index".
   A longer run still closes a delimiter, because the extra hashes are content behind it rather than part of it, which is why the byte behind is not examined. *)
let swift_hashes_at source index count =
  let length = Bytes.length source in
  let rec loop offset =
    offset >= count ||
    (index + offset < length && Bytes.get source (index + offset) = '#' && loop (offset + 1))
  in loop 0

(** The end of a string with "hashes" hashes if its delimiter closes at "index".
   A raw delimiter takes one "#" more than it needs when one is there:
   Lexer.Cursor.advanceIfStringDelimiter counts pounds with the advance in the loop condition and the count test in its body, so it consumes a hashes+1-th before it stops -- and then swiftc calls the literal an error, "too many '#' characters in closing delimiter".
   Taking that byte too is what keeps this scan standing where the lexer stands on a file that is already broken.
   An ordinary string takes none: the same function returns on delimiterLength = 0 before it looks at a byte, so the "#" behind the closing quote of a plain string opens whatever follows rather than belonging to the string. *)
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

(** The length of the run of "#" beginning at "index".
   A "#" in Swift opens a compiler directive, a macro, a raw string, or an extended regular expression literal, and only the last two carry a run of them; what decides which is the byte behind the run. *)
let swift_hash_run source index =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor < length && Bytes.get source cursor = '#' then loop (cursor + 1) else cursor in
  (loop index) - index

(** Whether the quotes at "quote" open a multi-line string literal.
   Three quotes are the multi-line delimiter, with one exception that only a raw string can spell: a hash, three quotes and a hash is the single-line raw string whose one character of content is a quote, and not a multi-line literal left open.
   SwiftSyntax decides it in Lexer.Cursor.advanceIfMultilineStringDelimiter, and only for a raw string: from the third quote it reads the rest of the line for a quote carrying the opening run of "#" behind it, and a literal that closes on its own line that way is a single-line one. *)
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

(** Whether the "/" at "index" stands where a binary operator does, and can therefore open no regular expression literal.
   The Swift book (Lexical Structure, Operators) decides this from the white space around an operator:
   one with white space on both sides or on neither is binary, and one with white space on the left alone is prefix; "(", "[" and "{" before an operator count as white space, and so do ",", ";" and ":".
   The set here is SwiftSyntax's Lexer.Cursor.isLeftBound, which is that rule with two more bytes that are white space in fact: a NUL, and the second byte of a U+00A0 no-break space.
   The end of a block comment is white space as well, so "1 /* c *//a/" opens a literal. *)
let swift_is_left_bound source index =
  if index = 0 then false
  else match Bytes.get source (index - 1) with
    | ' ' | '\t' | '\r' | '\n' | '\000' -> false
    | '(' | '[' | '{' | ',' | ';' | ':' -> false
    | '/' -> not (index >= 2 && Bytes.get source (index - 2) = '*')
    | '\xa0' -> not (index >= 2 && Bytes.get source (index - 2) = '\xc2')
    | _ -> true

(** The end of the bare regular expression literal "/ ...
   /" opening at "index", or None when those bytes open none.
   The Swift book (Lexical Structure, Regular Expression Literals) states the rule this follows: a literal cannot begin with an unescaped tab or space, and it cannot contain an unescaped forward slash, a carriage return, or a line feed.
   So the first unescaped "/" is the closing delimiter, the search for it never leaves the line the literal opened on, and a backslash carries the byte behind it in: a literal may hold a slash escaped that way, and its own last two bytes then spell two slashes.

   Two more conditions come from the compiler rather than from the book, both measured with swift-frontend -dump-parse -swift-version 6: the closing delimiter may not be preceded by an unescaped space or tab, so "/b /" opens nothing while a literal whose space is escaped does; and when the closing delimiter would be the first byte of a comment the comment wins outright, so "/a//b/" is "/a" and then the line comment "//b/". *)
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

(** One Swift comment, string, or regular expression literal beginning at "index", or None when the byte there opens none of them.
   This is the whole of Swift's lexical surface that a comment can hide behind or be, which is why the top level and the inside of an interpolation ask one function for it: an interpolation is code, and a comment written there is a comment exactly as it is outside one. *)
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
        (* NOTE: the run opens neither, and the whole of it is taken rather than one byte of it: a shorter run inside this one ends at the same byte,
           so if that byte is neither a quote nor a slash then no suffix of the run opens a literal either. *)
        Some opener
    (* NOTE: "'" is no delimiter in the language and is one in the compiler,
       which lexes "'...'"
       as a singleQuote string to offer a fix-it (Lexer.Cursor.lexStringQuote).
       Following the lexer keeps a "//" inside one from being removed out of an already broken file. *)
    | '"' | '\'' -> Some (scan_swift_string source language options accumulator index 0 depth)
    | _ -> None

(** One extended regular expression literal "#/ ...
   /#", beginning at its first "#".
   This is the form that may carry an unescaped "/" -- "#/https://x/#" is a regular expression with a "//" in the middle of it -- and the only one that may span lines, and only when it opens one: RegexLiteralLexer enters multi-line mode when the opener is followed by blanks and then a line terminator, and in every other case a line terminator inside the pattern ends the literal unterminated.
   A multi-line literal that never closes gives its lines back rather than swallowing the file, resuming at the first newline.
   lexPatternCharacter reads an escaped byte through the same switch as an unescaped one and its line-terminator arm does not ask which it is, so a backslash before a line break closes nothing. *)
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

(** One Swift string literal, beginning at the first "#" of a raw one and at the quote of any other.
   The four forms are one rule with two switches:
   "multiline" is three quotes, which makes a line break content instead of the end of the literal, and "hashes" is the run of "#" in front of the quote,
   which is what makes a string raw.
   A raw string does not take the escape and the interpolation away -- it renames them: with n hashes the escape is a backslash and n hashes, so a backslash, one hash and an opening parenthesis opens an interpolation in a raw literal with one hash while a bare backslash and parenthesis is two characters of content, and the closing delimiter needs the same n hashes behind the quote.
   A backslash in an ordinary string carries the next byte in but not a line terminator, so a backslash at the end of a line is an unterminated string rather than a continuation. *)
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

(** One interpolation, beginning past the opening parenthesis of the backslash and parenthesis that opens it.
   The parentheses of the expression are counted rather than searched for,
   because the expression is code: a nested string, a tuple, a call, and a comment may all stand inside one.
   SwiftSyntax reports a comment written there as lineComment or blockComment trivia exactly as it does outside a string. *)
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

(** One Swift source file (The Swift Programming Language, Lexical Structure: Comments, String Literals, Regular Expression Literals).
   Swift is a C-family syntax with four departures that decide the shape of this scanner rather than of scan_slash: its block comment nests; "//!"
   and "/*!"
   document nothing while "////" still does and the empty "/**/" does not; "'" is not a delimiter of the language; and a "/" may open a regular expression literal,
   which is the one construct here that can carry a "//" without a quote in front of it.
   "#!"
   at the very first byte is the script preamble, which SwiftSyntax reports as a shebang token only at offset 0.

   Ground truth for every rule here is the SwiftSyntax parser the Swift 6.3.3 toolchain ships, read for the comment trivia and their UTF-8 offsets, with swift-frontend -dump-parse -swift-version 6 for what the compiler makes of the same bytes.
   Measured against that parser over the 3,962 Swift files of swift-syntax, swift-format, swift-nio, swift-algorithms, swift-collections,
   swift-experimental-string-processing, swift-protobuf,
   swift-composable-architecture and the toolchain's own module interfaces: all 207,959 comments it reports come back here with the same byte span and kind,
   and no file is called invalid. *)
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

type heredoc = { operator : int; delimiter : bytes; strip_tabs : bool }

let consume_newline source index =
  if starts source index "\r\n" then index + 2 else index + 1

(** ECMA-334 6.3.1 writes New_Line_Character as five characters rather than two: the carriage return and line feed every language here has, and U+0085,
   U+2028 and U+2029 besides.
   Roslyn's lexer ends a "//" comment, a string and a character literal at all five, which is exactly why C# gets a line_end of its own: a comment read on past a U+2028 would swallow the code behind it and a removal would take that code with it.
   A source encoded in UTF-8 spells the next-line character "\xc2\x85". *)
let csharp_unicode_line_terminator_width source index =
  let length = Bytes.length source in
  if index + 1 < length && Bytes.get source index = '\xc2'
     && Bytes.get source (index + 1) = '\x85' then Some 2
  else if index + 2 < length && Bytes.get source index = '\xe2'
          && Bytes.get source (index + 1) = '\x80'
          && (Bytes.get source (index + 2) = '\xa8'
              || Bytes.get source (index + 2) = '\xa9') then Some 3
  else None

let csharp_line_terminator_width source index =
  if index >= Bytes.length source then None
  else match csharp_unicode_line_terminator_width source index with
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

(** ECMA-334 6.5.1 writes PP_Whitespace as Whitespace_Character+, and a vertical tab and a form feed are two of those: Roslyn's IsWhitespace answers to both, and to the space and tab a file is actually indented with.
   The Zs category is deliberately not here: Roslyn does count a no-break space in front of a directive, so a line indented with one is a directive line there and an ordinary line here, which costs that line the one comment a directive may carry and nothing else. *)
let is_csharp_blank = function ' ' | '\t' | '\011' | '\012' -> true | _ -> false

(** "#error" and "#warning" carry the text their diagnostic quotes and "#region" and "#endregion" the label an editor folds under, and ECMA-334 6.5.1 writes all four as Input_Character* -- every byte to the end of the line, whatever it spells.
   Roslyn still lexes a "//" that opens the message as a comment, which is the one case this distinction has to keep. *)
let csharp_directive_takes_a_message name =
  name = "error" || name = "warning" || name = "region" || name = "endregion"

(** "///" is C#'s XML documentation comment and a fourth slash takes it back: Roslyn asks for "///" and then that the byte behind is no slash, so "////" is the ordinary comment a reader rules a section off with -- which is where C# parts company with Dart and Swift and keeps company with Java. *)
let csharp_line_kind source index =
  if starts source index "///"
     && not (index + 3 < Bytes.length source && Bytes.get source (index + 3) = '/')
  then DocLine else Line

(** "/**" opens the delimited documentation comment, with two spellings that are not there to open anything: "/**/" is the empty block comment, whose second star is the first byte of its own terminator, and "/***" is a rule of stars.
   Roslyn asks for "/**" and then that the byte behind is neither a star nor a slash. *)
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

(** One past the run of "$" and "@" at index, which is where a scan that found no literal behind them resumes: a shorter run inside this one ends at the same byte, so if that byte is no quote then no suffix of the run opens a string either.
   "@x" is the verbatim identifier of ECMA-334 6.4.3. *)
let csharp_prefix_end source index =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor < length
       && (Bytes.get source cursor = '$' || Bytes.get source cursor = '@')
    then loop (cursor + 1) else cursor
  in loop index

(** The literal a run of "$" and "@" and then a run of quotes opens, or None when no quote follows the prefix.
   The order of the three tests is the part that is not obvious: two "$" or more make a literal raw whatever else it carries -- Roslyn lexes "$$\"a\"" as a raw interpolated string with a one-quote delimiter and CS9004 -- while a single "@" makes it verbatim even in front of three quotes, where "@\"\"\"x\"\"\"" comes back as one string whose content is a quote, an x and a quote. *)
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

(** Whether the raw string whose content begins at "content" carries its line breaks, which it does when only blanks stand between its opening quote run and the end of that line. *)
let csharp_multiline_raw_string source content =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor >= length then false
    else match csharp_line_terminator_width source cursor with
      | Some _ -> true
      | None ->
        if is_csharp_blank (Bytes.get source cursor) then loop (cursor + 1) else false
  in loop content

(** Where a "}" leaves an interpolation hole that "braces" braces close: the end of the hole and true when the run is long enough, and one past the run it did hold with false when it is not. *)
let csharp_hole_close source index braces =
  let length = Bytes.length source in
  let rec loop run =
    if run - index < braces && run < length && Bytes.get source run = '}'
    then loop (run + 1) else run in
  let run = loop index in
  if run - index = braces then (index + braces, true) else (run, false)

(** The name of the C# string form that was left open, so the diagnostic says which of the six a reader has to go and close. *)
let csharp_unterminated_string form interpolated =
  match form, interpolated with
  | CsharpPlain, false -> "unterminated C# string"
  | CsharpPlain, true -> "unterminated C# interpolated string"
  | CsharpVerbatim, false -> "unterminated C# verbatim string"
  | CsharpVerbatim, true -> "unterminated C# interpolated verbatim string"
  | CsharpRaw, false -> "unterminated C# raw string"
  | CsharpRaw, true -> "unterminated C# interpolated raw string"

(** One C# comment, string, or character literal beginning at index, or None when the byte there opens none of them.
   This is the whole of C#'s lexical surface that a comment can hide behind or be, which is why the top level and the inside of an interpolation hole ask one function for it: a hole is code,
   and a comment written there is a comment exactly as it is outside one. *)
let rec scan_csharp_lexeme source language options accumulator index depth =
  if starts source index "//" then begin
    let finish = csharp_line_end source (index + 2) in
    add_comment accumulator source language options (csharp_line_kind source index) index finish;
    Some finish
  end
  else if starts source index "/*" then begin
    (* NOTE: ECMA-334 6.3.3: "/*" has no special meaning inside a delimited comment, so the first "*/" closes it however many openers stand in front. *)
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

(** One "'x'" character literal, beginning at its opening quote.
   A backslash carries the byte behind it in whatever it is -- Roslyn lexes a backslash, a line feed and a quote as one CharacterLiteralToken spanning the break -- while an unescaped line terminator ends the literal unterminated,
   which it reports as CS1010, Newline in constant. *)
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

(** One C# string literal, beginning at the first byte of its "$" and "@" prefix and at the quote of a plain one.
   The eight forms are three rules and one switch: a plain string takes the backslash escape and ends at its line, a verbatim one spells its quote twice and carries line breaks, and a raw one is opaque until a run of at least as many quotes as its opener carried comes back.
   The switch is the "$" run: with none the braces are content, with n of them a run of n braces opens a hole. *)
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

(** A backslash carries the byte behind it in whatever it is, a line terminator included: ScanEscapeSequence takes one character and raises CS1009 when it spells no escape, so a backslash and a line feed is a string that carries on below and not one left open.
   A CRLF pair still ends it -- only the carriage return is carried -- which is why this counts bytes and not characters. *)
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

(** Two quotes are how a verbatim literal spells one, so the closing delimiter is the first quote no second quote follows, and a backslash is content. *)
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

(** The closing delimiter of a raw literal is the first run of at least as many quotes as the opener carried, and the whole run is taken: Roslyn ends "\"\"\"abc\"\"\"\"" at its fourth closing quote and raises CS8998 rather than leaving one behind.
   A run shorter than the opener's is content, which is what lets a raw string carry three quotes.
   A run of braces longer than the "$" run spends its first braces as content and its last on the hole. *)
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

(** One interpolation hole, beginning past its opening braces.
   The brackets of the expression are counted rather than searched for, because the expression is code: a nested string, a collection expression, a lambda, and a comment may all stand inside one, and Roslyn reports a comment written there exactly as it does outside a string.
   A ":" where no bracket is open ends the expression and opens the format clause, which is text to the end of the hole -- that is Roslyn's rule down to the case that surprises a reader, where the first colon of "global::X" opens a format clause of its own. *)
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

(** The format clause of a hole, beginning at its colon.
   Everything to the closing braces is text -- Roslyn lexes it as one InterpolatedStringTextToken -- so no comment is reported here and no nested literal is lexed. *)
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

(** One pre-processing directive line, beginning at its "#".
   ECMA-334 6.5.1 ends every directive with PP_New_Line : PP_Whitespace?
   SINGLE_LINE_COMMENT?
   New_Line, so a "//" is the one comment a directive line can carry: "/*" opens nothing there and neither does an apostrophe.
   A quote still opens a string -- that is the file name of "#line" and the three arguments of "#pragma checksum" -- and Roslyn's ScanStringLiteral takes an inDirective flag that turns the backslash escape off, so such a string ends at its next quote or at the line.
   The "#" and its keyword may stand apart, since PP_Kind opens with PP_Whitespace?.
   A "#" that some other byte on its line came before is CS1040,
   and Roslyn makes the whole rest of that line one bad token with no comment in it, so nothing is reported for one here either. *)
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
      (* NOTE: the directive lexer has no documentation trivia, so a "///" on this line is the ordinary line comment Roslyn reports it as. *)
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

(** One C# source file (ECMA-334 6.3 Lexical analysis: comments, literals;
   6.5 Pre-processing directives).
   C# is a C-family syntax with three departures that decide the shape of this scanner rather than of scan_slash: a line whose first non-blank byte is "#" is a pre-processing directive and the rest of it is not ordinary code; a string is written eight ways, and only the plain one takes a backslash escape; and an interpolation hole is code, so a comment written in one is a comment while the format clause behind its colon is text again.
   "#!"
   at the very first byte is the script preamble a ".csx" file carries, which Roslyn reports as a ShebangDirectiveTrivia and dotnet-script reads.

   A conditional section is scanned as ordinary code rather than skipped: Roslyn reports the body of an "#if" whose symbol is undefined as one DisabledText blob and finds no comment in it, but which symbols a build defines is not in the file, and a comment inside "#if DEBUG" is a comment in every build that defines it.
   C and C++ read "#if 0" the same way here for the same reason.

   Ground truth for every rule here is the Roslyn lexer the .NET SDK 10.0.400 ships (CSharpSyntaxTree.ParseText with LanguageVersion.Preview, read for the comment, disabled-text and pre-processing-message trivia and their UTF-8 offsets, and for the token each literal was lexed as).
   Measured against that lexer over the 70,630 C# files of dotnet/runtime, dotnet/roslyn,
   dotnet/aspnetcore, dotnet/efcore, Newtonsoft.Json, Serilog and ImageSharp:
   all 1,946,012 comments it reports come back with the same byte span and the same kind, and 23,510 of those files stripped of every comment still parse with no error. *)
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
        else match csharp_unicode_line_terminator_width source index with
          | Some width -> loop (index + width) true
          | None ->
            loop (index + 1) (blank_line && is_csharp_blank (Bytes.get source index))
  (* NOTE: a byte order mark is consumed before the first line is read, so the "#" behind one is still the first non-blank byte of its line and still opens a directive: Roslyn reports the comment at the end of a "#pragma" line that a mark stands in front of. *)
  in loop (byte_order_mark_width source) true

(** A quote opens a scalar only where a scalar may begin: at the start of a line, behind white space, or behind one of the flow indicators "," "[" "{" (YAML 1.2.2, 7.4).
   Anywhere else it is content of the plain scalar it sits in, which is what keeps the apostrophe of "it's" from opening a literal that would swallow the rest of the file. *)
let yaml_flow_opener source index =
  index > 0 && (match Bytes.get source (index - 1) with
    | ',' | '[' | '{' -> true
    | _ -> false)

(** Which trailing line breaks a block scalar keeps (YAML 1.2.2, 8.1.1.2):
   "-" drops the final break and every empty line behind it, no indicator keeps the final break alone, and "+" makes both content -- which is what lets a blank line under such a body change its value. *)
type chomping = Chomp_strip | Chomp_clip | Chomp_keep

(** A block scalar header is its "|" or ">", then its indicators, then white space, then at most a comment, and then the end of the line (YAML 1.2.2, 8.1.1).
   Anything else leaves the indicator a byte of a plain scalar,
   which is the whole of what tells "key: >" from "key: a > b".
   The comment needs that white space in front of it like any other (6.6), so "key: |#c" is no header either.
   The answer carries the explicit indentation indicator -- None where the header spells none out and the body detects its own -- the chomping indicator, where a comment begins, and where the line ends.
   The two readings of a missing indicator are not one answer: the floor a body line has to clear is the owner's column either way, and an absent indicator behaves as 1 for that, but the depth the body's content sits at is written on the header only when the indicator is. *)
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

(** Where the node property beginning at `index` ends.
   An anchor "&name" and a tag "!tag" run to the white space, the line, or the flow indicator that ends them (YAML 1.2.2, 6.9 and 7.4); nothing else may close one, which is what keeps "!!str" a single token. *)
let yaml_property_end source index =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor >= length then cursor
    else match Bytes.get source cursor with
      | ' ' | '\t' | '\r' | '\n' | ',' | '[' | ']' | '{' | '}' -> cursor
      | _ -> loop (cursor + 1)
  in loop (index + 1)

(** Indentation is spaces alone: a tab may not indent a line (YAML 1.2.2,
   6.1), so the first one ends the indentation and is content of whatever follows it.
   A line of nothing but white space is empty even so, which is what keeps a blank line inside a block scalar body from ending it. *)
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

(** "---" and "..."
   are read in column zero alone, which is what the line start carries here: a line with any indentation at all begins with a space and matches neither (YAML 1.2.2, 9.1.2 and 9.1.3). *)
let yaml_document_marker source line_start =
  (starts source line_start "---" || starts source line_start "...") &&
  (line_start + 3 >= Bytes.length source ||
   match Bytes.get source (line_start + 3) with
   | ' ' | '\t' | '\r' | '\n' -> true
   | _ -> false)

(** A line belongs to the body of a block scalar while it is empty -- an empty line is content of the scalar whatever its indentation (YAML 1.2.2,
   8.1.2) -- or indented to at least the content indentation.
   The first line that is neither ends it, and so does a document marker in column zero, which is what ends the body of a scalar that is the whole document and therefore has no parent indentation to fall short of.

   The second half of the answer is the detected content indentation (8.1.1.1):
   the indentation of the first non-empty line, which is what a parser measures every later line against, and `body_min` when the body holds no non-empty line to measure.
   It is never less than `body_min`, because a line shallower than that would have ended the body instead of opening it. *)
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

(** The one comment that is all its line holds, as an index into the array.
   None when the line holds none, holds one with something else on it, or holds a comment that does not run to the end of the line -- in each of those the line survives a removal whatever else is decided about it. *)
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

(** Where a line under a block scalar ends once its terminator is taken with it. *)
let past_terminator source line_finish =
  if line_finish >= Bytes.length source then line_finish
  else consume_newline source line_finish

(** The keep reason the scanner writes for a comment a YAML block scalar leans on, and the one keep no option can overrule.
   Frozen: the differential protocol compares this string byte for byte. *)
let yaml_structural_trail = "structural in a YAML block scalar trail"

(** Which comments in the trails of `blocks` no removal may take, as indices into `comments`.

   A block scalar body ends at the first line under it that is shallower than its content (YAML 1.2.2, 8.1.1), and in a trail of whole-line comments that line is a comment.
   Removing it -- and a removal there takes the whole line, which is the least a removal can leave -- hands the lines under it back to the body,
   and a line that reaches the content depth is content again.
   When what comes back up is a comment the run keeps, no removal preserves the value: the comment above it is not commentary but the thing that closes the scalar, and it is kept.

   Only the first comment of a trail can do that work, and it always can.
   The line a body ended at is shallower than the floor and so shallower than the content, so keeping it closes the scalar there and leaves everything below outside -- which is why one keep per block is both necessary and enough, and why the deeper comments of the trail stay removable.
   Keeping a deeper one instead would be no fix at all: it reaches the content depth itself, so the body would swallow the survivor.

   A trail whose every comment is removable needs none of this: with nothing left standing under the body there is nothing for it to take back. *)
let yaml_structural_trail_keeps source blocks comments =
  let length = Bytes.length source in
  let keeps = ref [] in
  List.iter (fun block ->
    (* INVARIANT: `shield` is the trail's first removable comment shallower than the content -- the one keep that would close the body -- and is set before any deeper line can be reached, because the line a body ends at is shallower than the content by construction. *)
    let rec loop probe shield =
      if probe >= length then ()
      else
        let indent, blank, finish = yaml_line_shape source probe in
        if blank then
          (* NOTE: An empty line is content of the body above whatever its indentation (8.1.1.2), so it neither ends the trail nor shields anything under it. *)
          loop (past_terminator source finish) shield
        else
          match comment_alone_on_line source comments probe finish with
          (* NOTE: The first line with anything else on it is the next node, and it is not a line any removal here can move. *)
          | None -> ()
          | Some found ->
            if (comments.(found) : comment).disposition = Remove then
              let shield =
                if shield = None && indent < block.content_indent then Some found else shield in
              loop (past_terminator source finish) shield
            else if indent < block.content_indent then
              (* NOTE: A surviving line shallower than the content closes the body on its own, so nothing above it is load-bearing. *)
              ()
            else match shield with
              | Some index -> keeps := index :: !keeps
              | None -> ()
    in loop block.body_end None) blocks;
  !keeps

(** A double-quoted scalar takes backslash escapes (YAML 1.2.2, 7.3.1) and a single-quoted one takes none, where "''" is the one way to write a quote of its own (7.3.2), so a backslash inside the second is a byte of it.
   Both fold over a line break, which leaves the end of the file the only thing that can leave one unterminated. *)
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

(** One YAML stream (YAML 1.2.2).
   The scanner is line-local: everything it needs to decide what a byte is comes from the line that byte sits on.
   "#" opens a comment only where white space separates it from the token in front of it (6.6), the two quoted styles may run over a line break and carry every "#" inside them as content, and a block scalar (8.1) swallows every following line more indented than the node it hangs off.

   "separated" is whether a "#" here would be separated from what precedes it;
   "node_start" is whether a node may begin here, which is what tells the block scalar indicator of "key: >" from the ">" inside the plain scalar "key: a > b"; "token_column" is where the token being read began, so that a ": " behind it can name the column its value hangs off; and "owner_column" is that column once one is known.
   The first three are reset by the line break;
   "owner_column" survives it while the node it names is still owed one, because the "|" of a block scalar may sit on the line under the "key:" or the "-" that owns it, or behind node properties (6.9).
   The Rust scanner carries two more answers -- whether a block scalar body ended at the start of a line, and that a line under a live carry offers no restart point -- which is bookkeeping for the incremental checkpoints this reference has no engine for.

   "valid" is a lexical answer here and nothing more.
   YAML has shapes a lexer cannot rule out and a parser rejects, and removing a comment can walk a file from one to the other: a comment line inside a multi-line plain scalar is a parse error while it is there, and taking it away leaves a scalar that parses and folds the two halves into one value. *)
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
        (* NOTE: A line that ends while a node is still owed -- "key:", a bare "-", a property whose node has not come yet, and the blank and comment lines a separation may hold (6.9, 8.2.2) -- hands the owner's indentation to the line below, because the "|" of the block scalar it introduces may be down there.
           A line that put a node on itself hands over nothing. *)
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
          (* NOTE: The body is indented past the node the scalar hangs off (8.1.1.1) -- the mapping for "key: |", the sequence for "- |" -- and not past the header, which may sit anywhere after that owner.
             Reading the header as the floor would end the scalar early.
             With no owner the scalar is the document, one short of column zero. *)
          let base = match owner_column with Some column -> column + 1 | None -> 0 in
          let floor = base + (match indicator with Some value -> value | None -> 1) - 1 in
          let finish, detected = yaml_block_body_end source header_end floor in
          (* NOTE: The lines under a body are the only place in YAML where the hole a removal leaves carries meaning, so this is recorded rather than re-derived: only the scan knows the column of the node the header hangs off.
             Without an explicit indicator the depth comes from the first non-empty line, and the floor stands in for a body that has none. *)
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
      (* NOTE: An anchor "&name" and a tag "!tag" are node properties (6.9): they stand in front of the node they decorate rather than being one, so a node may still begin after them.
         That is what leaves the "|" of "key: !!str |" a block scalar header instead of a byte of a plain scalar.
         A property belongs to the node it decorates, so it is that node's first token and names the column a ": " behind it hangs off. *)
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
      (* NOTE: "-" is a sequence entry and "?"
         an explicit key only when white space or the line ends them (6.9 and 8.2): "-x" is a plain scalar, and so is "?x".
         Either leaves the position a node may begin at, one column further in. *)
      else if (byte = '-' || byte = '?') && node_start && boundary (index + 1) then
        loop (index + 1) line_start false true None (Some (index - line_start))
      (* NOTE: A ":" ends a key only where white space or the line follows it (7.2), which is what leaves the ":" of "http://x" inside the plain scalar it belongs to. *)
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
  (* NOTE: One rule needs the whole file rather than the byte in front of it, so it runs once the trails are all there to read: a comment that is the only thing holding a block scalar out of the kept comment under it is not commentary and is kept. *)
  if accumulator.yaml_blocks_rev <> [] then begin
    let comments = Array.of_list (List.rev accumulator.comments_rev) in
    let blocks = List.rev accumulator.yaml_blocks_rev in
    List.iter (fun index ->
      comments.(index) <- { (comments.(index)) with disposition = Keep yaml_structural_trail })
      (yaml_structural_trail_keeps source blocks comments);
    accumulator.comments_rev <- List.rev (Array.to_list comments)
  end

let parse_heredoc source index =
  let strip_tabs = index + 2 < Bytes.length source && Bytes.get source (index + 2) = '-' in
  let cursor = ref (index + if strip_tabs then 3 else 2) in
  while !cursor < Bytes.length source && ascii_whitespace (Bytes.get source !cursor) &&
    Bytes.get source !cursor <> '\r' && Bytes.get source !cursor <> '\n' do incr cursor done;
  let delimiter = Buffer.create 16 in
  let quote = ref None and saw_word = ref false and invalid = ref false in
  let escaped in_double =
    if !cursor + 1 >= Bytes.length source then invalid := true
    else begin
      let value = Bytes.get source (!cursor + 1) in
      if value = '\r' && !cursor + 2 < Bytes.length source &&
        Bytes.get source (!cursor + 2) = '\n'
      then cursor := !cursor + 3
      else begin
        if value <> '\r' && value <> '\n' then begin
          if in_double && not (String.contains "$`\"\\" value)
          then Buffer.add_char delimiter '\\';
          Buffer.add_char delimiter value
        end;
        cursor := !cursor + 2
      end
    end in
  while !cursor < Bytes.length source && not !invalid &&
    (match !quote with
    | Some _ -> true
    (* NOTE: The delimiter is a word (POSIX Shell Command Language, 2.7.4), and a word ends at a blank or at an unquoted operator character. *)
    | None -> let byte = Bytes.get source !cursor in
      not (ascii_whitespace byte) && not (String.contains ";|&()<>" byte))
  do
    let byte = Bytes.get source !cursor in
    match !quote with
    | Some active when byte = active -> quote := None; incr cursor
    | Some '"' when byte = '\\' -> escaped true
    | Some _ -> Buffer.add_char delimiter byte; incr cursor
    | None when byte = '\'' || byte = '"' ->
      saw_word := true; quote := Some byte; incr cursor
    | None when byte = '\\' -> saw_word := true; escaped false
    | None -> saw_word := true; Buffer.add_char delimiter byte; incr cursor
  done;
  if not !saw_word || !invalid || !quote <> None then None
  else Some ({ operator = index; delimiter = Buffer.contents delimiter |> Bytes.of_string;
    strip_tabs }, !cursor)

let heredoc_body_end source start heredoc =
  let rec loop index =
    if index > Bytes.length source then None else
    let finish = line_end source index in
    let line_start = if heredoc.strip_tabs then
      let cursor = ref index in
      while !cursor < finish && Bytes.get source !cursor = '\t' do incr cursor done;
      !cursor else index in
    let line = Bytes.sub source line_start (finish - line_start) in
    if line = heredoc.delimiter then
      Some (if finish < Bytes.length source then consume_newline source finish else finish)
    else if finish = Bytes.length source then None
    else loop (consume_newline source finish)
  in loop start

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

(** The kind of a Scala line comment.
   The comment reader of the Scala 3 compiler classifies a comment as documentation when its raw text starts with "/**" (Comment.isDocComment), and a line comment cannot, so "///" -- which scaladoc does not read -- and "//!"
   are ordinary line comments, unlike Dart's and Swift's third slash. *)
let scala_line_kind _source _index = Line

(** The kind of a Scala block comment: documentation exactly when its raw text starts with "/**", which is what Comment.isDocComment answers, so "/**/" and "/***/" are documentation comments -- their second "*" is content -- and "/*!"
   is Doxygen's marker, which Scala does not honour. *)
let scala_block_kind source index =
  if starts source index "/**" then DocBlock else Block

(** Whether the quote at "quote" opens an interpolated string.
   The compiler's lexer turns an identifier standing directly before a quote into INTERPOLATIONID (fetchToken checks `ch = '"' && token == IDENTIFIER` after reading an identifier), and a keyword is its own token, so "s\"...\"" and "raw\"...\"" and a custom interpolator interpolate and "return\"...\"" does not.
   A number is not an identifier either, so the run of identifier characters is read back from the quote and refused when it begins with a digit. *)
let scala_identifier_start byte =
  (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z')
  || byte = '_' || byte = '$'

let scala_identifier_part byte =
  scala_identifier_start byte || (byte >= '0' && byte <= '9')

(** Whether "word" is a hard Scala keyword, which is its own token and does not interpolate a string after it.
   Soft keywords -- as, derives, end,
   extension, infix, inline, opaque, using -- are identifiers in the lexer, so they are interpolators like any other. *)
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

(** The first byte of an XML name: XML 1.0 NameStartChar, of which the ASCII alphabet, "_" and ":" are the bytes a source file actually writes.
   A byte with the high bit is read as one too -- it may be a non-ASCII letter -- which costs a comparison nothing and gives a literal a chance to protect text. *)
let xml_name_start byte =
  (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z')
  || byte = '_' || byte = ':' || Char.code byte >= 0x80

let xml_name_char byte =
  xml_name_start byte || (byte >= '0' && byte <= '9')
  || byte = '-' || byte = '.'

(** Whether the "<" at "index" opens an XML literal, which is exactly where the compiler's lexer emits XMLSTART: the byte before it is space, tab,
   line feed, "{", "(" or ">" -- a token boundary, and not the "x" of "x<a>" -- and the byte after it is an XML name start, "!"
   or "?".
   The name start is the lexer's own xml.Utility.isNameStart, which answers to letters and "_" and *not* to ":" -- that is what keeps "_ <: Suite" a type bound and "x<a>" a literal -- and a byte with the high bit is read as a letter too, which costs a comparison nothing and gives a literal a chance to protect text.
   A byte order is read from the start of the file, so a "<" at its very beginning is preceded by the space the lexer defaults to.
   A bare "\r" is not a boundary: "<a>" after one is a comparison, exactly as the lexer reads it. *)
let scala_is_xml_start source index =
  let length = Bytes.length source in
  let before = if index > 0 then Bytes.get source (index - 1) else ' ' in
  (before = ' ' || before = '\t' || before = '\n' || before = '{'
   || before = '(' || before = '>')
  && (index + 1 < length
      && (let after = Bytes.get source (index + 1) in
          (after >= 'a' && after <= 'z') || (after >= 'A' && after <= 'Z')
          || after = '_' || after = '!' || after = '?' || Char.code after >= 0x80))

(** One backquoted identifier, beginning at its opening backtick.
   The compiler's getBackquotedIdent reads to the next backtick and ends at a line terminator, which it reports as "unclosed quoted identifier"; this scanner follows both.
   The identifier may hold any bytes but a backtick, "//" included -- `val `a//b` = 1` is one identifier -- so the region between the two backticks is opaque. *)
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

(** One `${ ... }` expression or the inside of an XML literal's braces,
   beginning past the opening brace.
   The braces are counted rather than searched for, because the expression is code: a nested string, a tuple, a call, and a comment may all stand inside one, and a string or an XML literal written there is scanned as such.
   The compiler reports a comment written inside an interpolation as a comment exactly as it does outside a string,
   and a "//" one runs to the end of its line while a multi-line string carries on below. *)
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

(** One Scala string literal, beginning at its opening quote.
   A string is interpolated exactly when an identifier stands directly before its quote -- the compiler's lexer turns that identifier into INTERPOLATIONID -- so "s\"...\"", "raw\"...\"", a custom interpolator such as "xml\"...\"", and each of them triple-quoted are the interpolated forms, and every other quote opens a plain string whose "$" is content.
   Inside an interpolated string "$$" and "$\"" write a literal "$" and "\"", "${ ...
   }" opens an expression that is code, and "$" followed by an identifier starts another expression;
   the compiler rejects any other "$", and this scanner reads it as content,
   which costs a comment nothing and keeps a broken file scannable.
   A "\" carries the byte behind it in a single-line string -- that is what hides a "\\\"" -- and means nothing in a triple-quoted one.

   A triple-quoted string closes on the first three quotes of a run, and any further quotes of the run are part of the string's value: the lexer's isTripleQuote consumes the first three and putChars the rest, so "\"\"\"a\"\"\"\"" is the string "a\"" and ends after the run of four.
   That is where Scala parts company with Kotlin's existing scanner, which closes on the first three of a run and leaves a stray quote behind. *)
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

(** One XML tag beginning at its "<", returning where it ends, whether it is self-closing, and the range of its name. *)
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

(** One XML literal, beginning at the "<" that opened it.
   The compiler's *lexer* emits an XMLSTART token for the "<" and then hands the literal to the parser, which re-reads it with an XML scanner: element text, CDATA and processing instructions are *not* code, and a "//" in them is a byte the lexer alone would call a comment.
   This scanner follows the parser, so text and the construct bodies are opaque, "{ ...
   }" in text or an attribute is code, "<!-- ...
   -->" is an XML comment, and the literal ends at the close tag matching its root or at a self-closing "/>".
   A literal whose root never closes is a file the parser rejects, and the rest of it is read as opaque content, which is the safe half of being wrong: a comment below a broken literal is over-kept rather than removed out of one that parses. *)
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
              (* NOTE: the closing tag matches only the top of the stack; a name that does not match is text of a file the parser rejects,
                 and reading past it keeps the scan moving instead of guessing. *)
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

(** One Scala comment, string, backquoted identifier, or XML literal beginning at "index", or None when the byte there opens none of them.
   This is the whole of Scala's lexical surface that a comment can hide behind or be, which is why the top level and the inside of a "${ ...
   }" interpolation or of an XML literal's braces ask one function for it: both are code, and a comment written there is a comment exactly as it is outside one. *)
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

(** A Scala character literal is exactly one character or one escape and its closing apostrophe.
   Scala 2's symbol literal, such as ['name], has no closing apostrophe and therefore must not turn the rest of the line into an opaque string. *)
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

(** Scala has no "#" comment of its own, so a "#!"
   line is the only shape a "#" is part of, and it is a preamble only at the very first byte -- a byte order mark permitting -- which is also the only place scala-cli reads one.
   The same bytes lower down are ordinary code. *)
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

(** An opening tag is "<?php" without regard to case, followed by white space or the end of the file (zend_language_scanner.l:
   "<?php"([ \t]|{NEWLINE})), so "<?phpinfo()" is inline text; "<?=" is the short echo tag and needs nothing behind it.
   A bare "<?"
   opens nothing at all, because short_open_tag is off by default, which is what leaves "<?xml" an XML declaration in the output rather than the start of a program. *)
let php_open_tag source index =
  let length = Bytes.length source in
  if starts source index "<?=" then Some (index + 3)
  else if ascii_case_starts source index "<?php" &&
    (index + 5 >= length ||
     match Bytes.get source (index + 5) with
     | ' ' | '\t' | '\r' | '\n' -> true
     | _ -> false)
  then Some (index + 5) else None

(** A PHP "//" or "#" comment ends at the line break or at a closing tag,
   whichever comes first (PHP manual, Comments -- "the closing tag breaks out of PHP mode").
   The "?>" is not part of the comment. *)
let php_line_comment_end source index =
  let length = Bytes.length source in
  let rec loop cursor =
    if cursor >= length then cursor
    else match Bytes.get source cursor with
      | '\r' | '\n' -> cursor
      | _ -> if starts source cursor "?>" then cursor else loop (cursor + 1)
  in loop index

(** The tokenizer makes a documentation comment of "/**" only when white space follows it -- its rule is "/*"|"/**"{WHITESPACE}, and the longer alternative is what sets T_DOC_COMMENT -- so "/**/" and "/**text*/" are ordinary block comments.
   "/*!"
   is Doxygen's marker and means nothing to PHP's own tooling, so it is an ordinary comment too. *)
let php_block_kind source index =
  if starts source index "/**" && index + 3 < Bytes.length source &&
    (match Bytes.get source (index + 3) with
     | ' ' | '\t' | '\r' | '\n' -> true
     | _ -> false)
  then DocBlock else Block

(** The complex syntax "{$...}"
   holds a PHP expression, which the engine lexes as ordinary code.
   This balances its braces instead, skipping over the two things inside one that can carry a brace of their own -- a nested string and a comment -- so "{$a['}']}" ends where PHP ends it.
   Nothing else in an expression can.
   What it does not do is report the comment it skipped:
   reading one out of a string would mean running the whole lexer inside one,
   and v1 leaves those bytes alone instead. *)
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

(** A PHP label opens with a letter, "_", or any byte from 0x80 up, and continues with those and the digits (PHP manual, Variables). *)
let php_label_start character =
  (character >= 'a' && character <= 'z') || (character >= 'A' && character <= 'Z') ||
  character = '_' || Char.code character >= 0x80

let php_label_continue character =
  php_label_start character || (character >= '0' && character <= '9')

(** The header is "<<<", blanks, the label -- bare, or quoted with "'" for a nowdoc or with a double quote for a heredoc -- and then the line break,
   with nothing else allowed in between (zend_language_scanner.l).
   The body begins on the next line.
   Anything the grammar refuses opened nothing, which is the conservative reading of "$a <<< 1". *)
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

(** Since PHP 7.3 the closing label may be indented by blanks and may be followed by anything that cannot continue a label -- ";", ",", ")", an operator, the line break, or the end of the file (PHP manual, Heredoc text).
   A byte that can continue one leaves the line ordinary body, which is what keeps "EOTX" from ending an "EOT". *)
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

(** A single-quoted string escapes only "\'" and "\\", and every other backslash is a byte of it -- but the byte after a backslash can never be the closing quote unless the pair is that escape, so skipping two finds the same closer either way.
   A double-quoted or backtick string takes the full escape set and interpolates.
   None of the three ends at a line break, so only the end of the file leaves one unterminated. *)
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

(** PHP mode, from the byte after the opening tag that entered it.
   The answer is where inline HTML resumes: past a "?>" and the one line break it carries away with it (zend_language_scanner.l: "?>"{NEWLINE}?), which is what keeps a template from emitting a blank line for every block of code it holds,
   or the end of the file.
   PHP 8.0 gave "#[" to attributes, so a "#" with a bracket behind it opens no comment. *)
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

(** One PHP file (PHP manual, Basic syntax, Comments, Strings, Heredoc text).
   A file opens in inline-HTML mode, where every byte is output verbatim and nothing is a comment; an opening tag enters PHP mode and "?>" returns.
   Inline HTML is opaque in v1, so an HTML comment in a PHP file is not reported: reading it would mean scanning the inline halves as HTML, which is a change of what the language is rather than a missing arm here.

   The CLI strips a "#!"
   line from the very first line of a script before the engine sees it (php_cli.c, which tests the first two bytes).
   Unlike CPython and Lua, PHP skips no byte order mark first, and neither does the kernel, so a mark in front of the "#!"
   leaves it ordinary inline HTML.
   The Rust scanner carries one more answer out of the closing tag -- whether it ended at the start of a line -- which is bookkeeping for the incremental checkpoints this reference has no engine for. *)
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

(** Where a Ruby token may begin, which decides whether "/", "%", "?"
   and "<<" open a literal or are the operator spelled with the same byte: Ruby's own lex_state folded onto IS_BEG(), IS_END() and the IS_ARG() between them.
   A scanner has no symbol table, so every bare word lands in RubyArgument.

   RubyFname is EXPR_FNAME|EXPR_FITEM, where "alias" and "undef" leave Ruby.
   It answers every question RubyEnd answers, and one differently:
   parse_percent opens a symbol literal on "%s" there, spacing or none. *)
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

(** Ruby's is_identchar: a letter, "_", or the lead byte of a character outside ASCII, which Ruby takes as a name byte wholesale. *)
let ruby_identifier_start character =
  (character >= 'a' && character <= 'z') || (character >= 'A' && character <= 'Z') ||
  character = '_' || Char.code character land 0x80 <> 0

let ruby_identifier_continue character =
  ruby_identifier_start character || (character >= '0' && character <= '9')

let ruby_digit character = character >= '0' && character <= '9'

let ruby_alphanumeric character =
  (character >= 'a' && character <= 'z') || (character >= 'A' && character <= 'Z') ||
  ruby_digit character

(** White space that separates Ruby tokens without ending a line.
   The vertical tab and the form feed are in it, as rb_isspace has them; the two line terminators are handled on their own, because they finish a statement. *)
let ruby_is_space = function ' ' | '\t' | '\011' | '\012' -> true | _ -> false

let ruby_identifier_end source index =
  let rec loop cursor =
    if cursor < Bytes.length source && ruby_identifier_continue (Bytes.get source cursor)
    then loop (cursor + 1) else cursor
  in loop index

(** Ruby's lexer takes a trailing "?"
   or "!"
   into a name unless a "=" follows it, which is what tells "x.empty?"
   from the ternary "x ?
   y : z" -- and, in the other direction, keeps "a != b" a comparison. *)
let ruby_word_end source index =
  let finish = ruby_identifier_end source (index + 1) in
  if finish < Bytes.length source &&
    (Bytes.get source finish = '?' || Bytes.get source finish = '!') &&
    not (finish + 1 < Bytes.length source && Bytes.get source (finish + 1) = '=')
  then finish + 1 else finish

(** The digits, the "_" separators, the radix letters and the "r" and "i" suffixes are one run of name bytes; a "." joins the run only when a digit follows it, which is what keeps "1.times" a method call. *)
let ruby_number_end source index =
  let rec loop cursor =
    let finish = ruby_identifier_end source cursor in
    if finish + 1 < Bytes.length source && Bytes.get source finish = '.' &&
      ruby_digit (Bytes.get source (finish + 1))
    then loop (finish + 1) else finish
  in loop index

(** Ruby's keyword table folded onto ruby_state.
   "def", "alias" and "undef" refuse a literal because the name that follows one may be spelled "/" or "%" -- "def /(other)" defines division; "class" and "module" are in the first list for the mirror-image reason, that "class <<self" is a singleton class and never a here document.
   "alias" and "undef" take RubyFname rather than RubyEnd because they leave Ruby in EXPR_FNAME|EXPR_FITEM, which is one answer wider.
   "super", "yield", "not" and "defined?"
   are in none of the three, which leaves them where Ruby has them: a command that may take an argument.

   RubyEnd is a coarser answer than either reason asked for, and it is worth naming what the coarseness costs.
   What is measured is this table against Ripper.lex, keyword by keyword: RubyEnd answers all four of the state machine's questions at once, so it also decides "/", "%" and "?", and two readings are where the answer it gives is not Ruby's.
   After "def" it is Ruby's own answer for "/" and for every percent literal, which EXPR_FNAME reads as the method names they are, and "def" has no exception: "def%s(foo)" is on_op "%" then on_ident "s" to Ruby 3.3.12.
   After "class" and "module" it is not Ruby's answer either: EXPR_CLASS expects a value, so Ruby opens a literal there -- "class /x # c/" is one regular expression to Ruby 3.3.12 (Ripper.lex gives on_regexp_beg) and a division with a comment behind it here.
   And "?"
   diverges after all five: "class ?# x" and "def ?# x" are on_CHAR "?#" to Ruby and a comment opener here.
   Both of those are spellings Ruby itself refuses -- "class" and "module" take a constant, a "::" or a "<<" in any program that parses, and "def ?# x" is a syntax error -- so both are reachable only where the scan is already reading a broken file, and buying them back with a state of their own, one that keeps the literal readings and refuses only the here document, would add a state to the machine for no program that runs.

   RubyFname is the state that does earn its keep, and "%s" after "alias" or "undef" is what buys it: "alias%s(baz # x) %s(bar)" is a file Ruby runs, and Ripper.lex under Ruby 3.3.12 gives on_symbeg "%s(" in state FNAME|FITEM for both names with "baz # x" an on_tstring_content.
   Reading that "#" as a comment would remove bytes Ruby has inside a symbol, which is the one direction this scanner may not take.
   The rule is about the delimiter and not only the state -- "alias" goes on refusing "/", "<<", "%w" and "%q" in the same breath it accepts "%s" ("alias%w[a]" is on_op "%" to Ripper) -- so ruby_percent_opens asks it rather than ruby_literal_opens alone.

   "<<" itself is not an entry on that list, and what keeps it off is not this function.
   A header RubyEnd refuses is a shift, which reads no fewer bytes into a literal than Ruby does; a header it allows queues a body, and scan_ruby queues it for the physical line the header stands on wherever that header was written -- before an interpolation, inside one, inside a nested one, or inside an interpolation on another here document's body line.
   A queue that stopped at an interpolation boundary would read a whole here document body as code, which would be one more reading that takes fewer bytes into a literal than Ruby does, and it is the one the corpus cases named "ruby-heredoc-*-interpolation" hold shut.

   NOTE: RubyEnd is as far as that first half reaches, and "def", "alias" and "undef" are where it stops.
   MRI's parser_yylex tries heredoc_identifier on "<<" unless the lexer state is EXPR_DOT|EXPR_CLASS, unless IS_END(), or unless it is an IS_ARG() with no white space in front -- and EXPR_FNAME is in none of those three, so the state "def" leaves Ruby in, and the EXPR_FNAME|EXPR_FITEM that "alias" and "undef" do, still reach a here document.
   This table answers RubyEnd for "def" and RubyFname for the other two, and both refuse the header: "def <<EOS" is a shift here and a here-document header to MRI, which is the direction -- fewer bytes into a literal than Ruby takes -- that the rest of this file refuses.
   What bounds it is what bounds the "class" and "module" readings above: no program that runs is written that way, because "def" is followed by a method name and "<<EOS" is not one.
   "class" and "module" are not part of this exception at all -- EXPR_CLASS is named in that guard, which is what makes "class <<self" a singleton class rather than a here document.
   Unlike every other reading in this comment, the "def <<EOS" one is argued from MRI's parse.y alone and has not been put to Ripper.lex: no Ruby 3.3 was available where it was written. *)
let ruby_state_after_word token =
  match token with
  | "end" | "self" | "nil" | "true" | "false" | "redo" | "retry" | "__FILE__"
  | "__LINE__" | "__ENCODING__" | "def" | "class" | "module" -> RubyEnd
  | "alias" | "undef" -> RubyFname
  | "if" | "unless" | "while" | "until" | "case" | "when" | "in" | "and" | "or"
  | "return" | "break" | "next" | "then" | "do" | "else" | "elsif" | "begin"
  | "ensure" | "rescue" | "for" -> RubyBegin
  | _ -> RubyArgument

(** Ruby's rule for both "/" and "%" (parse_slash, parse_percent) is one rule: where a value is expected the byte always opens a literal; after an operand it never does; and in between it opens one exactly when white space stands before it and none behind it, which tells the command argument of "puts /x/" from the division in "a / b".
   "/=" and "%=" are recognised before that last test, so an assignment operator is never read as a literal outside value position. *)
let ruby_literal_opens state space_seen source index =
  match state with
  | RubyBegin -> true
  | RubyEnd | RubyFname -> false
  | RubyArgument ->
    space_seen && index + 1 < Bytes.length source &&
    (let byte = Bytes.get source (index + 1) in
     byte <> '=' && not (ruby_is_space byte) && byte <> '\r' && byte <> '\n')

(** Never after an operand, and after a bare word only when white space stands in front of it -- which is why "a << b" is a shift and "a <<b" is the here document that spacing exists to avoid. *)
let ruby_heredoc_may_open state space_seen =
  match state with
  | RubyBegin -> true | RubyArgument -> space_seen | RubyEnd | RubyFname -> false

(** ruby_literal_opens answers the "%" question everywhere but one:
   parse_percent tests IS_lex_state(EXPR_FNAME | EXPR_FITEM) before it reaches the spacing rule and opens a symbol literal on "%s" there, so "alias%s(a)" and "alias %s(a)" open one alike.
   Only "s" does; "%w", "%q" and the rest fall through to the ordinary answer, which is false in that state. *)
let ruby_percent_opens state space_seen source index form =
  (state = RubyFname && form = 's') || ruby_literal_opens state space_seen source index

(** Where Ruby's two column-zero markers -- "=begin" and "__END__" -- are recognised.
   A byte order mark is consumed before the first line is read, so the byte behind one still opens the first line. *)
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

(** Ruby's word_match_p: the word ends at white space or at the end of the file, so "=beginner" is the "=" operator and a name. *)
let ruby_embedded_document source index =
  starts source index "=begin" && ruby_word_boundary source (index + 6)

(** The document runs to the end of the "=end" line, whose remaining bytes Ruby skips along with the rest of it, and both markers stand at column zero. *)
let ruby_embedded_document_end source start =
  let rec loop index =
    if index >= Bytes.length source then (Bytes.length source, false)
    else
      let next = consume_newline source index in
      if starts source next "=end" && ruby_word_boundary source (next + 4)
      then (line_end source (next + 4), true)
      else loop (line_end source next)
  in loop (line_end source start)

(** Ruby's whole_match_p: the marker is the whole line, so "__END__ x" is an ordinary name and the source runs on past it. *)
let ruby_data_marker source index =
  starts source index "__END__" &&
  (index + 7 >= Bytes.length source ||
   (let byte = Bytes.get source (index + 7) in byte = '\r' || byte = '\n'))

(** The characters an operator method is spelled with, which is how a symbol naming one -- ":<=>", ":[]=", ":+@" -- is written. *)
let ruby_symbol_operator = function
  | '+' | '-' | '*' | '/' | '%' | '<' | '>' | '=' | '!' | '~' | '^' | '&' | '|'
  | '[' | ']' | '@' -> true
  | _ -> false

let ruby_symbol_head character =
  ruby_identifier_start character || character = '@' || character = '$' ||
  ruby_symbol_operator character

(** Ruby's parse_gvar: a name, a digit run, "-" and one character, or one of the punctuation names.
   "$\"" and "$'" are two of those names, which keeps the quote in either from opening a string, and "$/" and "$\\" two more.
   "#" is not one of them -- the reference refuses that spelling outright -- so "$#" is a "$" on its own and the byte behind it opens the comment it opens everywhere else in the language. *)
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

(** A symbol is a name -- with the "@", "@@" or "$" of a variable in front of it where one is meant -- or one of the operator methods, which is read here as the run of characters those are spelled with rather than as a table of them: a run that names no method is a syntax error either way, and reading it as one symbol keeps the byte after it out of the literal path. *)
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

(** Ruby's parse_qmark: white space behind the "?" makes it the operator; a character outside ASCII is a literal whole; an ASCII letter, digit or "_" with another name byte behind it is the operator again, which keeps "a ?bc : d" a ternary; and everything else -- an escape, or one punctuation byte -- is a literal. *)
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

(** The option letters that may follow a regular expression are read as a run of ASCII letters rather than as the set "imxonesu": a letter that is not an option is a syntax error either way, and taking it here leaves the lexer where the letters ended rather than in the middle of them. *)
let ruby_regexp_flags_end source index =
  let rec loop cursor =
    if cursor < Bytes.length source &&
      (let byte = Bytes.get source cursor in
       (byte >= 'a' && byte <= 'z') || (byte >= 'A' && byte <= 'Z'))
    then loop (cursor + 1) else cursor
  in loop index

(** Ruby's parse_percent: the byte after the "%" is the delimiter unless it is alphanumeric, in which case it names the form and the byte after that is the delimiter.
   A delimiter is any ASCII byte that is not alphanumeric, the space of "% a " included.
   "(", "[", "{" and "<" pair with their closer and nest; every other delimiter closes with itself. *)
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

(** Ruby's heredoc_identifier: an optional "-" or "~", then a quoted terminator or a bare word.
   The bare word is a run of is_identchar bytes from its very first one, which is a wider set than a name may start with: a digit is an identchar, so "<<2" is a here document terminated by a line reading "2" and "<<9x" one terminated by "9x".
   Refusing digits would read the body as code, which is the one direction that invents a comment out of bytes Ruby has inside a string, so they are taken.
   Whether the "<<" stands where one may open at all is ruby_heredoc_may_open's question, and it is what still leaves "a[0] <<2" and "p 1 <<2" the shift they are.
   A quoted terminator that runs past the end of its line opens nothing. *)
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

(** Ruby's whole_match_p: the terminator is the whole line, with leading white space skipped only for the "<<-" and "<<~" forms. *)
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

(** The first "count" elements of "items", which is how the shared here document queue is cut back to what an enclosing scan had put in it. *)
let rec ruby_take count items =
  if count <= 0 then []
  else match items with [] -> [] | head :: tail -> head :: ruby_take (count - 1) tail

let scan_ruby source language options accumulator =
  let length = Bytes.length source in
  (* NOTE: The here documents opened on this physical line and not yet given a body, in the order Ruby will consume them.
     One queue for the whole line,
     because a header may stand inside an interpolation and Ruby takes the bodies in header order across the line; it is drained by whichever scan reaches the break first, so it outlives a nested scan. *)
  let pending = ref [] in
  let pending_push heredoc = pending := !pending @ [heredoc] in
  let pending_take () = let opened = !pending in pending := []; opened in
  let rec code index interpolation depth =
    if depth > 256 then begin
      add_error accumulator "nesting-limit" "Ruby lexical nesting limit exceeded" index index;
      length
    end else
    (* NOTE: Where this call's own openers begin in the shared queue.
       An enclosing scan's entries sit in front of them and are that scan's to report, which is what keeps one unterminated here document to one diagnostic. *)
    let base = List.length !pending in
    let rec loop index state space_seen braces =
      if index >= length then begin
        (* NOTE: A here document opened on a last line that has no break of its own never reaches "bodies", which is driven from the break.
           It is unterminated all the same, and is reported from its own "<<" with the span that call would have given it.
           Only this call's own openers are reported here -- the ones from "base" on -- because an enclosing scan reports its own, and the queue is cut back to "base" so that it reports them once. *)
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
      (* NOTE: Everything past the marker is the DATA section, which is not source and holds no comments. *)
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
           (* NOTE: "alias" and "undef" hold EXPR_FNAME|EXPR_FITEM across the whole statement rather than only up to the first name: Ripper.lex under Ruby 3.3.12 reports that state again after the ")" of the first symbol, which is what makes "alias%s(a)%s(b # c)" two symbols and not one symbol and a modulo. *)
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
      (* NOTE: The method-call dot, which is also the two range operators.
         All three want the byte after them read as a name rather than as a literal delimiter, which is what RubyEnd says. *)
      | '.' -> loop (index + 1) RubyEnd false braces
      (* NOTE: Outside a literal a backslash only continues the line, which is white space to the grammar. *)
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

  (* NOTE: A single-quoted string escapes only "\'" and "\\", and every other backslash is a byte of it -- but the byte after a backslash can never be the closing quote unless the pair is the "\'" escape, so skipping two finds the same closer either way.
     The other two take the full escape set and interpolate, and none of the three ends at a line break. *)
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

  (* NOTE: A "[" opens a character class, where the delimiter is one of the pattern's own bytes.
     That is deliberately more forgiving than Ruby's own tokadd_string, which ends the literal at the first unescaped "/" wherever it stands: reading "/[/]/" as one literal keeps the rest of the line inside it, which hides bytes from a removal rather than exposing them. *)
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

  (* NOTE: A paired delimiter nests, which is what lets "%w[a [b] c]" hold a bracket; every other delimiter closes with itself and cannot.
     The interpolating forms read "#{ ...
     }" as an expression before either delimiter is considered, so the braces of one never count towards a "%Q{...}"
     nesting depth. *)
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

  (* NOTE: Every here document opened on the line that has just ended, in the order they were opened.
     None once one of them runs out of file, which is reported from the "<<" that opened it rather than from the line it swallowed. *)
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

  (* NOTE: The body is opaque: only "#{ ...
     }" in an interpolating form is read as code, and the terminator is looked for at the start of each of the body's own lines, so one written inside an interpolation is content like the rest of it. *)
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
          (* NOTE: A body line is a physical line like any other, so a header reached through an interpolation on it queues for the line under it and is read there -- before this body resumes. *)
          (match pending_take () with
           | [] -> line next
           | opened ->
             (match bodies next opened (depth + 1) with
              | Some resume -> line resume
              | None -> None))
    in line index
  in ignore (code 0 false 0)

(* NOTE: The value of the attribute "name" in an attribute list, without its quotes, or None when the list does not carry the attribute with a value.
   Attributes are separated by white space and their values are quoted or a bare word; the name is matched as a word, so "langx" is not "lang". *)

(* NOTE: Whether an attribute list carries "name" as a bare attribute, which is how Vue's "v-pre" directive is written. *)

(** The language a Vue "<script>" body is written in, from its "lang" attribute; None for a "lang" this scanner has no rules for, which makes the block opaque. *)
let vue_script_language lang =
  match Option.map String.lowercase_ascii lang with
  | None | Some "js" | Some "javascript" -> Some (JavaScript, Standard)
  | Some "jsx" -> Some (JavaScript, Jsx)
  | Some "ts" | Some "typescript" -> Some (TypeScript, Standard)
  | Some "tsx" -> Some (TypeScript, Tsx)
  | Some _ -> None

(** The language a Vue or Svelte "<style>" body is written in, from its "lang" attribute; the default is CSS, "scss" and the indented "sass" select the SCSS dialect, and any other "lang" makes the block opaque. *)
let vue_style_language lang =
  match Option.map String.lowercase_ascii lang with
  | None | Some "css" -> Some (Css, Standard)
  | Some "scss" -> Some (Css, Scss)
  | Some "sass" -> Some (Css, Sass)
  | Some _ -> None

(** One Vue or Svelte single-file component.
   The top level holds the "<script>", "<style>" and -- for Vue -- "<template>" blocks, each scanned as the language its "lang" attribute names; an unknown "lang" makes the block opaque.
   For Svelte the text between the blocks is the template, whose every "{ ...
   }" opens an expression. *)

(** One Markdown document.
   An HTML comment is a comment, a fenced code block is scanned as the language its info string names, over its lines with the opener's indentation taken off each, and a code span or indented block is opaque.
   Every construct is recognised at its own start and read forward, so no decision depends on a byte behind a restart. *)

let ghc_line_end code start =
  match Bytes.index_from_opt code start '\n' with
  | Some i when i > start && Bytes.get code (i - 1) = '\r' -> i - 1
  | Some i -> i
  | None -> Bytes.length code

let haskell_code source dialect =
  if dialect <> LiterateHaskell then Ok (source, Bytes.empty)
  else
    let code = Bytes.copy source and mask = Bytes.make (Bytes.length source) '\000' in
    let hide start finish =
      Bytes.fill code start (finish - start) ' ';
      Bytes.fill mask start (finish - start) '\001' in
    let rec lines pos latex =
      if pos >= Bytes.length source then
        match latex with None -> Ok (code, mask) | Some start -> Error start
      else
        let finish = ghc_line_end source pos in
        let next = consume_newline source finish in
        if starts source pos "\\begin{code}" then
          if Option.is_some latex then Error pos
          else (hide pos finish; lines next (Some pos))
        else if starts source pos "\\end{code}" then
          if Option.is_none latex then Error pos
          else (hide pos finish; lines next None)
        else begin
          if Option.is_none latex then
            hide pos (if Bytes.get source pos = '>' then pos + 1 else finish);
          lines next latex
        end
    in lines (byte_order_mark_width source) None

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

let haskell_gaps mask start finish =
  let hidden i = Bytes.get mask i = '\001' in
  let rec gaps acc i =
    if i >= finish then List.rev acc
    else if not (hidden i) then gaps acc (i + 1)
    else
      let rec next j = if j < finish && hidden j then next (j + 1) else j in
      let j = next (i + 1) in
      gaps ({ start = i - start; finish = j - start } :: acc) j in
  if Bytes.length mask = 0 then [] else gaps [] start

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
  match haskell_code source options.dialect with
  | Error start ->
    error "lexical-ambiguity" "unmatched literate Haskell code delimiter" start
  | Ok (code, mask) ->
    let at = Bytes.get code and has = starts code in
    let add kind start finish =
      let literate_gaps = haskell_gaps mask start finish in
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
      if has start "{-#" || (block && haskell_line_marker code body finish) || (header &&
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
            | `Ghc -> ghc_line_end code after in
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
    match haskell_code source options.dialect with
    | Error _ -> ()
    | Ok (code, _) ->
      match haskell_splices code with
      | [] -> ()
      | gaps ->
        let logical = empty () in
        read_lines (haskell_join_lines code gaps) { options with dialect = Standard } `Ghc logical;
        accumulator.comments_rev <- shared_haskell_lines gaps logical.comments_rev accumulator.comments_rev

(** One Perl document.
   Quote words -- the quotes and backticks, "q", "qq",
   "qw", "qx", the "m", "s", "tr" and "y" operators, the here-documents -- all hide a "#", and POD is opaque.
   A "/" directly after a closing bracket is the one reading the bytes do not settle, so it is reported as lexically ambiguous and the file is left alone. *)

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
       | Some false -> loop (index + 1) (Some true)
       | None ->
         let finish = regex index in
         add_error accumulator "lexical-ambiguity"
           "ambiguous `/` after a closing delimiter: a regex or a division" index finish;
         loop finish (Some false))
    else if List.mem (Bytes.get source index) [')'; ']'; '}'] then loop (index + 1) None
    else if List.mem (Bytes.get source index) ['('; '['; '{'] then loop (index + 1) (Some true)
    else if List.mem (Bytes.get source index) ['$'; '@'; '%'] then
      loop (variable_end index) (Some false)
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
        | Html | Markdown | Vue | Svelte | Unknown -> ());
       let place span =
         let span = mapped_span mapping span in
         { start = span.start + info_finish; finish = span.finish + info_finish } in
       List.iter (fun (comment : comment) ->
         accumulator.comments_rev <- { comment with span = place comment.span; embedded_haskell = (embedded = Haskell) }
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

let parse_tag_attributes attrs =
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
          end else if cursor < length && Bytes.get attrs cursor = '{' then begin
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

let tag_attr_value attrs name =
  let expected = Bytes.to_string name in
  List.find_map (fun attribute ->
    if tag_name_equals attrs attribute expected then
      Option.map (fun (start, finish) -> Bytes.sub_string attrs start (finish - start))
        attribute.tag_value
    else None) (parse_tag_attributes attrs)

(** The MIME types an HTML "<script>" element may carry and still hold JavaScript.

   HTML decides this, not this scanner: a "type" outside this list makes the element a data block, which the browser does not execute and this tool does not read.
   The list is a citation rather than a guess, which is what lets the default for a "type" not on it be "look at nothing" instead of "assume the common case".
   The Rust engine holds the same list as [JAVASCRIPT_MIME_TYPES]. *)
let javascript_mime_types =
  [ "application/ecmascript"; "application/javascript"; "application/x-ecmascript";
    "application/x-javascript"; "text/ecmascript"; "text/javascript";
    "text/javascript1.0"; "text/javascript1.1"; "text/javascript1.2";
    "text/javascript1.3"; "text/javascript1.4"; "text/javascript1.5";
    "text/jscript"; "text/livescript"; "text/x-ecmascript"; "text/x-javascript" ]

(** The language an HTML "<script>" body is written in, from its "type" attribute; [None] for a type that is not JavaScript, which makes the block opaque.

   A "text/x-template" element holds markup, and reading it as JavaScript turns an unquoted [href=//host/path] into a line comment and a fix into a deletion of the markup.
   An absent or empty "type" is classic JavaScript, "module" is a keyword rather than a MIME type, and a parameter such as "; charset=utf-8" is no part of what HTML calls the essence. *)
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

(** The language an HTML "<style>" body is written in, from its "type" attribute; [None] for a type that is not CSS, which makes the block opaque.

   HTML allows the attribute and allows exactly one value for it: an element carrying any other does not apply its styles, which makes its contents something other than the stylesheet this would otherwise read them as. *)
let html_style_language kind =
  match Option.bind kind mime_essence with
  | None -> Some Css
  | Some essence -> if essence = "text/css" then Some Css else None

let tag_has_attribute attrs name =
  let expected = Bytes.to_string name in
  List.exists (fun attribute -> tag_name_equals attrs attribute expected)
    (parse_tag_attributes attrs)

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

let sfc_vue_tag_end source start =
  let length = Bytes.length source in
  let rec loop index quote braces =
    if index >= length then None else match quote with
      | Some active ->
        if Bytes.get source index = '\\' && braces > 0
        then loop (min length (index + 2)) quote braces
        else if Bytes.get source index = active then loop (index + 1) None braces
        else loop (index + 1) quote braces
      | None -> (match Bytes.get source index with
        | '\'' | '"' | '`' as byte when braces > 0 -> loop (index + 1) (Some byte) braces
        | '\'' | '"' as byte -> loop (index + 1) (Some byte) braces
        | '{' -> loop (index + 1) None (braces + 1)
        | '}' when braces > 0 -> loop (index + 1) None (braces - 1)
        | '>' when braces = 0 -> Some (index + 1)
        | _ -> loop (index + 1) None braces) in
  loop (start + 1) None 0

let sfc_tag_name_end source start =
  let length = Bytes.length source in
  let cursor = if start + 1 < length && Bytes.get source (start + 1) = '/'
    then start + 2 else start + 1 in
  let rec loop index =
    if index < length && not (ascii_whitespace (Bytes.get source index))
       && not (List.mem (Bytes.get source index) ['>'; '/'])
    then loop (index + 1) else index in
  loop cursor

let sfc_find_close source start name =
  let length = Bytes.length source in
  let token = "</" ^ name in
  let rec loop cursor = match ascii_case_find source cursor token with
    | None -> None
    | Some candidate ->
      let after = candidate + String.length token in
      if sfc_tag_boundary (if after < length then Some (Bytes.get source after) else None)
      then Some candidate else loop after in
  loop start

let sfc_balanced_close source content_start name =
  let length = Bytes.length source in
  let rec loop index depth =
    match find_from source index "<" with
    | None -> None
    | Some tag when starts source tag "<!--" ->
      let resume = match find_from source (tag + 4) "-->" with
        | Some close -> close + 3 | None -> length in
      loop resume depth
    | Some tag ->
      let closing = tag + 1 < length && Bytes.get source (tag + 1) = '/' in
      let name_start = tag + if closing then 2 else 1 in
      let same = name_start + String.length name <= length
        && String.lowercase_ascii
             (Bytes.sub_string source name_start (String.length name))
           = String.lowercase_ascii name
        && sfc_tag_boundary
             (if name_start + String.length name < length
              then Some (Bytes.get source (name_start + String.length name)) else None) in
      if not same then loop (tag + 1) depth else
      match sfc_html_tag_end source tag with
      | None -> None
      | Some finish when closing ->
        if depth = 1 then Some tag else loop finish (depth - 1)
      | Some finish ->
        let rec before index =
          if index > tag && ascii_whitespace (Bytes.get source (index - 1))
          then before (index - 1) else index in
        let before = before (finish - 1) in
        let self_closing = before > tag && Bytes.get source (before - 1) = '/' in
        loop finish (if self_closing then depth else depth + 1) in
  loop content_start 1

let merge_sfc_child accumulator offset child =
  List.iter (fun (comment : comment) ->
    accumulator.comments_rev <- { comment with span = {
      start = comment.span.start + offset; finish = comment.span.finish + offset } }
      :: accumulator.comments_rev) (List.rev child.comments_rev);
  List.iter (fun (diagnostic : diagnostic) ->
    accumulator.diagnostics_rev <- { diagnostic with span = {
      start = diagnostic.span.start + offset; finish = diagnostic.span.finish + offset } }
      :: accumulator.diagnostics_rev) (List.rev child.diagnostics_rev)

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
        let child_source = Bytes.sub source value_start (value_finish - value_start) in
        let child = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
        scan_javascript ~offset:value_start child_source JavaScript options child;
        merge_sfc_child accumulator value_start child)
    (parse_tag_attributes attrs)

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

let rec scan_vue source language options accumulator =
  scan_sfc true source language options accumulator
and scan_svelte source language options accumulator =
  scan_sfc false source language options accumulator
and scan_sfc vue source language options accumulator =
  let length = Bytes.length source in
  let html_comment index =
    let finish, closed = match find_from source (index + 4) "-->" with
      | Some close -> (close + 3, true) | None -> (length, false) in
    add_comment accumulator source language options HtmlComment index finish;
    if not closed then add_error accumulator "unterminated-comment"
      "unterminated HTML comment" index finish;
    finish in
  let block index =
    if ascii_case_starts source index "<script"
       && sfc_tag_boundary (if index + 7 < length then Some (Bytes.get source (index + 7)) else None)
    then Some "script"
    else if ascii_case_starts source index "<style"
            && sfc_tag_boundary (if index + 6 < length then Some (Bytes.get source (index + 6)) else None)
    then Some "style"
    else if vue && ascii_case_starts source index "<template"
            && sfc_tag_boundary (if index + 9 < length then Some (Bytes.get source (index + 9)) else None)
    then Some "template"
    else None in
  let run_block name content_start content_finish lang =
    let resolved = match name with
      | "script" -> vue_script_language lang
      | "style" -> vue_style_language lang
      | "template" ->
        (match Option.map String.lowercase_ascii lang with
         | None | Some "html" -> Some (Html, Standard) | Some _ -> None)
      | _ -> None in
    match resolved with
    | Some (Html, _) ->
      scan_sfc_template vue source language options accumulator content_start content_finish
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
    else if Bytes.get source index = '<' then begin
      match block index with
      | Some name ->
        let tag_finish = if vue then sfc_vue_tag_end source index
          else svelte_tag_end source language options accumulator index in
        (match tag_finish with
         | None -> add_error accumulator "unterminated-html-tag"
             "unterminated single-file component start tag" index length
         | Some tag_finish ->
           let attrs_start = index + 1 + String.length name in
           let attrs = Bytes.sub source attrs_start (max 0 (tag_finish - 1 - attrs_start)) in
           let lang = tag_attr_value attrs (Bytes.of_string "lang") in
           (match sfc_find_close source tag_finish name with
            | None -> add_error accumulator "unterminated-embedded-language"
                "unterminated single-file component element" index length
            | Some closing ->
              run_block name tag_finish closing lang;
              loop closing))
      | None ->
        if not (sfc_tag_candidate source index) then loop (index + 1)
        else
          let finish = if vue then sfc_vue_tag_end source index
            else svelte_tag_end source language options accumulator index in
          match finish with Some finish -> loop finish | None -> loop (index + 1)
    end else if Bytes.get source index = '\r' || Bytes.get source index = '\n'
    then loop (consume_newline source index)
    else loop (index + 1) in
  loop 0

and scan_sfc_template vue source language options accumulator start finish =
  let length = Bytes.length source in
  let html_comment index =
    let finish, closed = match find_from source (index + 4) "-->" with
      | Some close -> (close + 3, true) | None -> (length, false) in
    add_comment accumulator source language options HtmlComment index finish;
    if not closed then add_error accumulator "unterminated-comment"
      "unterminated HTML comment" index finish;
    finish in
  let rec loop index =
    if index >= finish then ()
    else if starts source index "<!--" then loop (html_comment index)
    else if vue && starts source index "{{" then
      loop (scan_js_code source language options accumulator (index + 2) (Some 2) 0)
    else if Bytes.get source index = '<' && sfc_tag_candidate source index then
      (match sfc_vue_tag_end source index with
       | None -> loop (index + 1)
       | Some tag_finish ->
         let name_finish = sfc_tag_name_end source index in
         let attrs_finish = max name_finish (tag_finish - 1) in
         let attrs = Bytes.sub source name_finish (attrs_finish - name_finish) in
         if vue && tag_has_attribute attrs (Bytes.of_string "v-pre") then begin
           let name = Bytes.sub_string source (index + 1) (name_finish - index - 1) in
           match sfc_balanced_close source tag_finish name with
           | Some closing ->
             loop (Option.value ~default:closing (sfc_html_tag_end source closing))
           | None ->
             scan_vue_attribute_code source language options accumulator name_finish attrs_finish;
             loop tag_finish
         end else begin
           if vue then
             scan_vue_attribute_code source language options accumulator name_finish attrs_finish;
           loop tag_finish
         end)
    else loop (index + 1) in
  loop start

(** A comment's text: its delimiters removed, and the common prefix of a block comment's continuation lines removed with them.
   This is what a rule about what a comment *says* has to be asked of -- a rule asked of the raw token protects a Python comment and silently fails to protect the identical rule written in Lua, where the token opens "--". *)
let strip_comment_markers raw =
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

(** Whether anything but whitespace precedes `start` on its line.
   That is what makes a comment trailing: it shares a line with code. *)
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
    (match Bytes.get source index with
     | ' ' | '\t' | '\r' | '\n' -> loop (index + 1)
     | _ -> true)
  in loop opening

(** How many lines the bytes from `start` to `finish` occupy, both ends counted. *)
let line_span source start finish =
  let limit = min finish (Bytes.length source) in
  let rec loop index total =
    if index >= limit then total
    else loop (index + 1) (if Bytes.get source index = '\n' then total + 1 else total)
  in loop (min start limit) 1

(** The tag a comment opens with, of the ones a configuration allows.
   Read from the text rather than the raw bytes, so the same rule holds in every language: a rule written against the raw token protects a Python comment and silently fails to protect the identical rule written in Lua. *)
let matching_tag source (span : byte_span) tags =
  let raw = Bytes.sub_string source span.start (span.finish - span.start) in
  let text = strip_comment_markers raw in
  let rec skip index =
    if index >= String.length text then index
    else match text.[index] with
      | ' ' | '\t' | '\r' | '\n' | '*' | '!' | '-' | '/' | '#' -> skip (index + 1)
      | _ -> index
  in
  let opening = skip 0 in
  let body = String.uppercase_ascii
      (String.sub text opening (String.length text - opening)) in
  (* NOTE: A word rather than a prefix: NOTE allows a note and not NOTEBOOK. *)
  let opens_with tag =
    let tag = String.uppercase_ascii tag in
    String.starts_with ~prefix:tag body
    && (String.length body = String.length tag
        || match body.[String.length tag] with
           | 'A' .. 'Z' | '0' .. '9' -> false
           | _ -> true)
  in
  List.find_opt opens_with tags

(** Runs of comments on consecutive lines.
   Four consecutive line comments are four comments to a scanner and one paragraph to a reader, and a length rule is about what the reader sees.
   Code between them ends a run, a comment beside code ends one, and so does a blank line: that is how a writer says the next remark is a separate remark, and a limit that counted across one would measure the gap as well as the prose. *)
let prose_runs source (comments : comment list) : comment list list =
  let rec build (acc : comment list list) (current : comment list) = function
    | [] -> List.rev (if current = [] then acc else List.rev current :: acc)
    | (comment : comment) :: rest ->
      (match current with
       | [] -> build acc [comment] rest
       | (previous : comment) :: _ ->
         let gap = comment.span.start - previous.span.finish in
         let between = if gap <= 0 then ""
           else Bytes.sub_string source previous.span.finish gap in
         let only_space = String.for_all
             (function ' ' | '\t' | '\r' | '\n' -> true | _ -> false) between in
         let newlines = String.fold_left
             (fun total character -> if character = '\n' then total + 1 else total)
             0 between in
         if only_space && newlines <= 1
            && not (has_code_before_it source comment.span.start)
         then build acc (comment :: current) rest
         else build (List.rev current :: acc) [comment] rest)
  in build [] [] comments

(** How far into a comment's bytes its opening marker reaches, and where its closing marker begins.
   `strip_comment_markers` is this and a slice; a caller that has to rebuild a comment needs the two numbers, because the marker is what it puts back. *)
let marker_bounds_with raw openers closers =
  let longest matches candidates =
    List.fold_left (fun best marker ->
      if matches marker then max best (String.length marker) else best) 0 candidates in
  let start = longest (fun marker -> String.starts_with ~prefix:marker raw) openers in
  let finish = String.length raw
    - longest (fun marker -> String.ends_with ~suffix:marker raw) closers in
  (min start finish, finish)

(** Whether `raw` decodes as UTF-8.
   A comment that does not is never rewritten: neither implementation decodes a whole source, and a boundary guessed at inside bytes nothing could read is how a tidy-up corrupts a file. *)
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

(** Put a space between the opening marker and the text written against it.
   Deliberately timid: it acts only when the first character of the text is neither whitespace nor ASCII punctuation, which leaves a ruler like "////////" or "#####" alone.
   A divider is not a comment missing its space, and inserting one there puts a hole in the divider. *)
let space_after_marker raw openers closers =
  let (start, finish) = marker_bounds_with raw openers closers in
  if start = 0 || start >= finish then None
  else
    let first = raw.[start] in
    if first = ' ' || first = '\t' || is_ascii_punctuation first then None
    else Some (String.sub raw 0 start ^ " " ^ String.sub raw start (String.length raw - start))

(** Strip whitespace from the end of every line the comment covers, the last one included: a line comment's span ends where its text ends, so the spaces
   a "// note   " trails are inside it.  What a *removal* leaves behind is the
   layout's business and is not touched here. *)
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

(** One code point of `text` at `index`, and how many bytes it took.
   Enough of a decoder for the question this part asks, which is whether a character ends a sentence and whether it is written without spaces around it. *)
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

(** A character that ends a sentence: the ASCII full stop, exclamation and question marks, and their CJK counterparts. *)
let is_sentence_ender = function
  | 0x2e | 0x21 | 0x3f
  | 0x3002 | 0xff0e | 0xff01 | 0xff1f | 0x2026 | 0x2025 -> true
  | _ -> false

(** A character that may hug the end of a sentence without ending it. *)
let is_closer = function
  | 0x22 | 0x27 | 0x29 | 0x5d | 0x7d
  | 0xbb | 0x201d | 0x2019 | 0x300d | 0x300f | 0xff09 | 0x3011 -> true
  | _ -> false

(** A character that ends a clause: the ASCII comma, semicolon and colon, their CJK counterparts, and the dashes.
   The rule allows a break after one, so a break that is already there is never removed. *)
let is_clause_ender = function
  | 0x2c | 0x3b | 0x3a
  | 0x3001 | 0xff0c | 0xff1b | 0xff1a
  | 0x2014 | 0x2013 -> true
  | _ -> false

(** Whether a character belongs to a script that writes no space between words. *)
let written_without_spaces value =
  (value >= 0x3000 && value <= 0x303f) || (value >= 0x3040 && value <= 0x30ff)
  || (value >= 0x3400 && value <= 0x4dbf) || (value >= 0x4e00 && value <= 0x9fff)
  || (value >= 0xac00 && value <= 0xd7af) || (value >= 0xf900 && value <= 0xfaff)
  || (value >= 0xff00 && value <= 0xffef)

let ascii_space value = value = 0x20 || value = 0x09 || value = 0x0c || value = 0x0b

(** Whether the ender at `offset` comes after something a sentence can end after: a word, a closing quote or bracket, another ender, or a character of a script that writes no spaces.
   A sentence does not end in the middle of a token built out of punctuation, and a marker somebody was naming is such a token. *)
let ends_a_word text offset =
  let rec back index =
    if index <= 0 then None
    else match code_point text (index - 1) with
      | Some (value, width) when index - 1 + width = offset -> Some value
      | _ -> back (index - 1) in
  match back offset with
  | None -> false
  | Some value ->
    (value >= 0x30 && value <= 0x39) || (value >= 0x41 && value <= 0x5a)
    || (value >= 0x61 && value <= 0x7a)
    || (value >= 0x80 && not (is_clause_ender value))
    || is_closer value || is_sentence_ender value || value = 0x60

(** The words that carry a full stop and do not end a sentence with it.
   A single letter is one of them, an initial in a name being the usual case. *)
let abbreviations = [
  "e.g"; "i.e"; "etc"; "cf"; "vs"; "al"; "mr"; "mrs"; "ms"; "dr"; "prof";
  "fig"; "no"; "vol"; "ch"; "pp"; "st"; "approx" ]

let abbreviation_before text offset =
  let head = String.sub text 0 offset in
  let word = match String.rindex_opt head ' ' with
    | Some at -> String.sub head (at + 1) (String.length head - at - 1)
    | None -> head in
  (* NOTE: The word without the punctuation somebody put in front of it.
     A quoted initial is still an initial, and the opening quote made the test see two characters and break a name in half. *)
  let start = ref 0 in
  while !start < String.length word
        && not ((word.[!start] >= 'a' && word.[!start] <= 'z')
                || (word.[!start] >= 'A' && word.[!start] <= 'Z')
                || (word.[!start] >= '0' && word.[!start] <= '9')) do
    incr start done;
  let word = String.sub word !start (String.length word - !start) in
  let folded = String.lowercase_ascii word in
  String.length word = 1 || List.mem folded abbreviations

(** Whether `offset` falls inside a backtick code span, where a full stop belongs to a path or a version rather than to a sentence. *)
let in_code_span text offset =
  let rec count index total =
    if index >= offset then total
    else count (index + 1) (if text.[index] = '`' then total + 1 else total) in
  count 0 0 mod 2 = 1

(** One line per sentence. *)
let sentences text =
  let points = Array.of_list (code_points text) in
  let out = ref [] and start = ref 0 and index = ref 0 in
  let emit cut =
    let piece = String.trim (String.sub text !start (cut - !start)) in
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
        (* NOTE: Latin convention puts a space after the ender, and that space is what tells `1.5` and `e.g.` and a host name from the end of a sentence.
           CJK convention puts none, so any visible remainder is a second sentence. *)
        | 0x2e | 0x21 | 0x3f ->
          (match after with
           | Some value -> ascii_space value && not (abbreviation_before text offset)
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
  let rest = String.trim (String.sub text !start (String.length text - !start)) in
  if rest <> "" then out := rest :: !out;
  match List.rev !out with [] -> [ "" ] | pieces -> pieces

(** Put the held lines back together as one.
   A space goes between them, except where both sides of the join are characters a script writes without one:
   Japanese puts none between the end of one line and the start of the next,
   and a reflow that inserted one would be adding a character to the prose. *)
let join held =
  let buffer = Buffer.create 128 in
  List.iter (fun piece ->
    let piece = String.trim piece in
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

(** The fence token a line opens or closes a code block with, if it does. *)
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

(** Whether a line is a link reference definition, whose destination a join would put inside a sentence.
   The destination is what tells one from prose that merely opens with a link: a definition is "[label]: destination" and a destination is one token, while a doc comment writing a sentence that starts with an intra-doc link joins like any other. *)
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

(** Whether a line ends in a run of rule characters long enough to be a drawn line.
   Four rather than three, because three is also how somebody writing plain ASCII spells an em dash. *)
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

(** Whether a line is something drawn rather than something written.
   A horizontal rule and a setext underline are the plain cases: one rule character, repeated, and nothing else.
   A labelled divider -- [--- presentation ------------] -- is the same thing with its name written into it, and it is how a configuration file separates its sections.
   Both are recognised by the run the line *ends* with, which is what tells a divider from a sentence. *)
let is_rule trimmed =
  let marker = trimmed.[0] in
  ((marker = '-' || marker = '=' || marker = '_' || marker = '*')
   && String.length trimmed >= 3
   && String.for_all (fun c -> c = marker || c = ' ' || c = '\t') trimmed)
  || ends_in_a_drawn_run trimmed

(** Whether a line opens a named section of a documentation convention, which is written at the start of its own line with what belongs to it indented under it. *)
let opens_a_named_section trimmed =
  match String.index_opt trimmed ':' with
  | None -> false
  | Some at ->
    at > 0 && at <= 12
    && String.for_all (fun c -> (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z'))
         (String.sub trimmed 0 at)
    && trimmed.[0] >= 'A' && trimmed.[0] <= 'Z'
    && String.trim (String.sub trimmed (at + 1) (String.length trimmed - at - 1)) = ""

(** Whether a line has three or more runs of two spaces in it, which is how a hand-aligned column looks and is not how prose looks. *)
let is_aligned trimmed =
  let rec loop index runs =
    if index + 1 >= String.length trimmed then runs
    else if trimmed.[index] = ' ' && trimmed.[index + 1] = ' ' then
      let rest = ref (index + 2) in
      while !rest < String.length trimmed && trimmed.[!rest] = ' ' do incr rest done;
      loop !rest (runs + 1)
    else loop (index + 1) runs
  in loop 0 0 >= 2

(** Whether a line reads as code rather than as prose.
   Deliberately timid: it answers yes only for text that ends the way a block ends.
   A semicolon is not among them, though the same question answered elsewhere counts one: here it would contradict the rule this implements,
   because a semicolon ends a clause and a line ending in a clause is prose by construction. *)
let reads_as_code trimmed =
  String.ends_with ~suffix:"{" trimmed || String.ends_with ~suffix:"}" trimmed

(** Whether a line is ordinary prose, as opposed to something whose line break carries meaning.
   Every `false` here is a line passed through byte for byte. *)
let reads_as_prose line =
  let trimmed = String.trim line in
  if trimmed = "" then false
  else
    let leading = ref 0 in
    while !leading < String.length line
          && (line.[!leading] = ' ' || line.[!leading] = '\t') do incr leading done;
    (* NOTE: Two spaces is the continuation of a list item and four is an indented code block.
       Both belong to the structure above them. *)
    if !leading >= 2 then false
    else
      let first = trimmed.[0] in
      if first = '#' || first = '>' || first = '|' then false
      else if is_rule trimmed || opens_a_list_item trimmed then false
      else if first = '@' || first = '\\' || first = ':' then false
      else if opens_a_named_section trimmed then false
      else if opens_a_link_reference trimmed then false
      else if is_aligned trimmed then false
      else not (reads_as_code trimmed)

(** Whether a line ends at a break somebody meant: a sentence ender or a clause ender, with any closing quotes and brackets that hug it. *)
let ends_at_a_break line =
  let trimmed = String.trim line in
  let points = List.rev (code_points trimmed) in
  let rec loop = function
    | [] -> false
    | (_, value, _) :: rest ->
      if is_closer value then loop rest
      else is_sentence_ender value || is_clause_ender value
  in loop points

(** What a paragraph is written back under: nothing for ordinary prose, and for a list item the marker its first line carries and the white space its continuations are written at, which is the marker's width.
   An item's continuation is part of the item, and a rewrite that wrote it back at the margin would have made it a paragraph of its own. *)
type marker = { first : string; rest : string }

let no_marker = { first = ""; rest = "" }
let is_item marker = marker.first <> ""

let leading_spaces line =
  let indent = ref 0 in
  while !indent < String.length line && (line.[!indent] = ' ' || line.[!indent] = '\t') do
    incr indent done;
  !indent

(** The marker a line opens a list item with, if it opens one. *)
let opens_an_item line =
  let indent = leading_spaces line in
  let trimmed = String.sub line indent (String.length line - indent) in
  if not (opens_a_list_item trimmed && String.contains trimmed ' ') then None
  else
    let width = ref 0 in
    while !width < String.length trimmed && trimmed.[!width] <> ' ' do incr width done;
    while !width < String.length trimmed && trimmed.[!width] = ' ' do incr width done;
    let indentation = String.sub line 0 indent in
    Some { first = indentation ^ String.sub trimmed 0 !width;
           rest = indentation ^ String.make !width ' ' }

(** Whether a line continues the item `under` opened: indented under the marker, and not far enough under it to be an example. *)
let continues_an_item line under =
  let indent = leading_spaces line in
  let trimmed = String.sub line indent (String.length line - indent) in
  trimmed <> "" && reads_as_prose trimmed
  && indent >= 1 && indent <= String.length under.rest + 1

(** Reflow a run's body lines, or `None` when they are already as the rule asks. *)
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
            (* NOTE: Not "and something is held".
               A paragraph flushed at a clause break leaves nothing held, and the item it belonged to has not ended. *)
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
            (* NOTE: A break inside an item does not end the item.
               What the next group loses is the marker itself, which has been written once already. *)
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

(** Rewrite one comment's bytes under `rules`, or `None` when the rules find nothing to change.
   The rules compose, and the rule reported is the first one that had anything to do: a reader is being told why the comment is in the report at all. *)
let restyle raw rules openers closers =
  if style_rules_empty rules || not (is_utf8 raw) then None
  else
    let apply (bytes, first) rule =
      if not (style_rule_asked_for rules rule) then (bytes, first)
      else
        let next = match rule with
          (* NOTE: Decided over a run rather than over a comment, because joining two comment lines moves the bytes between them and those belong to neither.
             `reflow_run` is where it is applied. *)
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

(** Whether the shape rules apply to a comment of this kind at all.
   They apply to commentary and to nothing else: a doc comment is the API documentation and a licence notice is a legal text, and both are as long as their content requires.
   The same list answers for position, and for a sharper reason -- a directive is addressed to a tool and a tool reads it where it sits, so `x = 1  # noqa` silences a warning about that line and silences nothing a line above it.
   Written as a total match so a new kind has to be classified rather than inheriting an answer. *)
let subject_to_shape = function
  | Line | Block | HtmlComment -> true
  | DocLine | DocBlock | License | Directive | Shebang | Encoding
  | OptimizerHint | VersionComment | LoadBearing -> false

(** Whether somebody named this comment outright.
   `keep_kind` names a kind and `keep_regex` names the bytes; both are a project saying "keep exactly this", and a rule about shape is a project saying "keep things like this".
   The specific wins. *)
let named_outright options kind raw =
  mem_kind kind options.keep_kinds || regex_matches options.keep_regex raw

let reachable source options (comment : comment) =
  let raw = Bytes.sub_string source comment.span.start
      (max 0 (comment.span.finish - comment.span.start)) in
  subject_to_shape comment.kind && comment.kept_by_regex = None
  && not (named_outright options comment.kind raw)

(** Keep each same-kind run when a configured pattern matches any member. *)
let apply_keep_blocks source code options (comments : comment list) =
  if options.keep_regex = [] then comments else
  let raw (comment : comment) =
    Bytes.sub_string source comment.span.start
      (comment.span.finish - comment.span.start) in
  let adjacent (previous : comment) (next : comment) =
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
    && gap previous.span.finish 0 in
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
       | previous :: _ when adjacent previous comment ->
         blocks (comment :: current) complete rest
       | [] -> blocks [comment] complete rest
       | _ -> blocks [comment] (keep (List.rev current) :: complete) rest) in
  blocks [] [] comments

(** Apply the rules that are about a comment's shape rather than its kind.

   [RemoveNothing] answers before these rules for the reason it answers before the policy table: the mode whose whole meaning is that it removes nothing cannot carry an axis that removes something anyway.
   [tags] alone would be harmless, since it keeps what the policy would have taken and this policy takes nothing, but the other three name removals. *)
let apply_allow_rules source options (comments : comment list) : comment list =
  let rules = options.allow in
  let code =
    if options.keep_regex = [] && rules.trailing <> Some false && rules.max_lines = None then source
    else match haskell_code source options.dialect with
      | Ok (visible, _) ->
        if options.dialect = LiterateHaskell then begin
          Bytes.fill visible 0 (byte_order_mark_width source) ' ';
          Bytes.iteri (fun i c ->
            if c = '\r' && not (starts source i "\r\n") then Bytes.set visible i '\n') visible
        end;
        visible
      | Error _ -> source in
  let comments = apply_keep_blocks source code options comments in
  let tags = rules.tags @ rules.expiring_tags in
  if options.policy = RemoveNothing then comments
  else if tags = [] && rules.max_lines = None && rules.trailing = None then comments
  else
    let tagged comment =
      if comment.disposition <> Remove then comment
      else match matching_tag source comment.span tags with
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
    match rules.max_lines with
    | None -> comments
    | Some limit ->
      prose_runs code comments
      |> List.concat_map (fun (run : comment list) ->
        match run with
        | [] -> []
        | (first : comment) :: _ ->
          let last : comment = List.nth run (List.length run - 1) in
          let lines = line_span code first.span.start last.span.finish in
          if lines <= limit then run
          else List.map (fun (comment : comment) ->
            if reachable source options comment
            then decide comment (TooLong (lines, limit))
            else comment) run)

(** The line ending this run is written with.
   Read from the source around it,
   so a file with CRLF endings keeps them. *)
let run_terminator source (first : comment) =
  let length = Bytes.length source in
  let rec loop index =
    if index >= length then "\n"
    else if Bytes.get source index = '\n' then
      if index > 0 && Bytes.get source (index - 1) = '\r' then "\r\n" else "\n"
    else loop (index + 1) in
  loop first.span.finish

(** Take a run apart into its indentation, its one opener and its bodies, or refuse it.
   A run whose lines open differently is not one paragraph, and a block comment carries its own interior line structure and is not reflowed here. *)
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
        (* NOTE: A line that repeats its opener's last character right after it is a ruler or another kind of comment: Rust reads [////] as a remark, not as the doc opener [///] it starts with.
           Rebuilding that line behind the opener would change what the comment is, so the run stays as written. *)
        | Some found when String.length raw > String.length found
                          && raw.[String.length found] = found.[String.length found - 1] -> None
        | Some found when opener <> None && opener <> Some found -> None
        | Some found ->
          let start = line_start comment.span.start in
          let here = Bytes.sub_string source start (comment.span.start - start) in
          if not (String.for_all (fun c -> c = ' ' || c = '\t') here) then None
          (* NOTE: One indentation for the run, as there is one opener for it.
             A run whose lines sit at different columns is not one paragraph: a commented-out block of shell holds its structure in its indentation, and a reflow that read it as prose would flatten the structure into a sentence. *)
          else if indent <> None && indent <> Some here then None
          else
            let rest_of = String.sub raw (String.length found)
                (String.length raw - String.length found) in
            (* NOTE: One space comes off, not all of them.
               The space after the marker separates it from the text; anything past it is the writer's own indentation, and it is what tells a list item's continuation from a new paragraph. *)
            let body =
              if String.length rest_of > 0 && (rest_of.[0] = ' ' || rest_of.[0] = '\t')
              then String.sub rest_of 1 (String.length rest_of - 1)
              else rest_of in
            let body =
              let stop = ref (String.length body) in
              while !stop > 0 && (body.[!stop - 1] = ' ' || body.[!stop - 1] = '\t') do
                decr stop done;
              String.sub body 0 !stop in
            loop (Some found) (match indent with None -> Some here | some -> some)
              (body :: bodies) rest
  in loop None None [] run

(** The label a line opens with, which is a word in capitals with a colon and a space after it.
   [NOTE:], [TODO:], [SAFETY:], [INVARIANT:] -- one convention, recognised by its shape rather than from a list, because the list a configuration keeps answers a different question: which tags keep a comment alive.
   The capitals are required and so is the space: [The cat sat] is prose that happens to open a line, and [HTTP://host] is an address. *)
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

(** The tag every line of this run opens with, which is part of its marker rather than part of its prose.

   A project whose configuration names tags has to write one on every comment,
   and a run of line comments is a run of comments: the convention puts the tag on each of them.
   Read as prose those tags are words in the middle of a paragraph, and a join would leave "NOTE: one NOTE: two" behind while a split would leave lines the tag rule no longer keeps.

   `None` refuses the run, which is what happens when some lines carry a tag and others do not.
   A common prefix would be the general form of this and is deliberately not what is looked for: "# The cat sat" above "# The dog ran" shares one, and treating "The " as a marker would join them into nonsense. *)
let shared_tag bodies tags =
  let opening body =
    List.fold_left (fun best tag ->
      let length = String.length tag in
      if String.length body >= length
         && String.lowercase_ascii (String.sub body 0 length) = String.lowercase_ascii tag
      then
        (* NOTE: The tag and the punctuation that introduces what follows it,
           and nothing past that.
           Skipping every non-alphanumeric byte was greedy enough to swallow the opening backtick of the first word,
           which made one line's prefix differ from the next one's. *)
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

(** Whether a token is a delimited comment rather than one running to the end of its line.
   A token that spans a line ending is one, and so is a token that ends at a closing delimiter: "(* NOTE: ...
   *)" fits on a line and is still a block. *)
let is_block raw closers =
  String.contains raw '\n'
  || List.exists (fun closer -> String.ends_with ~suffix:closer raw) closers

(** The prefix this block's continuation lines are written with: the longest one they all share, cut at the first character that is neither white space nor the opener's own last character.
   Learned rather than assumed, because a C-family block writes its continuation lines under a star and an OCaml one writes them aligned under the text.
   The cut is what keeps it out of the prose, which is the mistake a plain common prefix makes with "The cat" above "The dog". *)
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

(** Reflow one block comment, keeping its delimiters and the prefix its continuation lines are written with.
   A block that fits on one line is left alone: there are no interior lines to learn a prefix from, and a guess would be a guess. *)
let reflow_block source (comment : comment) rules openers closers =
  let raw = Bytes.sub_string source comment.span.start
      (max 0 (comment.span.finish - comment.span.start)) in
  if not (String.contains raw '\n') then None
  else
    let longest candidates matches = List.fold_left (fun best marker ->
      if matches marker then
        match best with
        | Some (current : string) when String.length current >= String.length marker -> best
        | _ -> Some marker
      else best) None candidates in
    match longest openers (fun m -> String.starts_with ~prefix:m raw),
          longest closers (fun m -> String.ends_with ~suffix:m raw) with
    | Some opener, Some closer ->
      let star = opener.[String.length opener - 1] in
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
                 (* NOTE: The indentation the prefix begins with, and not the prefix itself: a C-family prefix ends in the star the closer already begins with. *)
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

(** Reflow a run of comments on consecutive lines, or `None` when the rule leaves it as written.
   The answer replaces everything from the first token's first byte to the last one's last byte, the white space between them included: that white space is what a join has to be allowed to move. *)
let reflow_run source (run : comment list) rules openers closers tags =
  if not (wrap_rewrites rules.wrap) then None
  else match run with
  | [] -> None
  | [ only ] when is_block (Bytes.sub_string source only.span.start
      (max 0 (only.span.finish - only.span.start))) closers ->
    reflow_block source only rules openers closers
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
        (* NOTE: The indentation belongs to the lines after a break and not to the first one.
           The replacement covers the run from its first comment's opener, so the white space in front of that opener is source the rewrite does not cover; writing it again moves the paragraph right by its own indentation every time it is reflowed. *)
        List.iteri (fun index body ->
          if index > 0 then begin
            Buffer.add_string buffer terminator;
            Buffer.add_string buffer indent
          end;
          Buffer.add_string buffer opener;
          (* NOTE: One space, or none where there is nothing to separate.
             A reflow has to write the marker back, so it has to choose. *)
          if body <> "" || tag <> "" then Buffer.add_char buffer ' ';
          Buffer.add_string buffer tag;
          Buffer.add_string buffer body) rewritten;
        let last = List.nth run (List.length run - 1) in
        let before = Bytes.sub_string source first.span.start
            (max 0 (last.span.finish - first.span.start)) in
        let after = Buffer.contents buffer in
        if after = before then None else Some (Bytes.of_string after)

(** Whether this language reads a comment differently for being in the first lines of a file.
   Python and Ruby take a source-encoding declaration from the first two lines, so a rewrite above one that changes how many lines it occupies changes whether the comment below it is a declaration at all.
   Nothing else does.
   A shebang is the other position-dependent kind and cannot be reached this way: it has to be the first bytes of the file, and a reflow writes a space after every marker it re-emits.
   Written as a total match so a language added later has to answer. *)
let reads_a_preamble = function
  | Python | Ruby -> true
  | Rust | Ocaml | C | Cpp | Go | Java | JavaScript | TypeScript | Shell | Html
  | Css | Jsonc | Sql | Kotlin | Toml | Lua | Yaml | Php | Zig | R | Dart
  | Swift | CSharp | Scala | Vue | Svelte | Markdown | Perl | Haskell | Unknown -> false

let safe_to_reflow source language (run : comment list) =
  match run with
  | [] -> false
  | first :: _ ->
    not (List.exists (fun (comment : comment) ->
      comment.disposition = Keep yaml_structural_trail) run)
    && (not (reads_a_preamble language) || line_span source 0 first.span.start > 2)

(** Apply the rules about how a comment is written.

   Asked only about comments that are staying: a comment the policy or a shape rule took has no spelling to correct, and asking anyway would put a "rewrite this" line under a comment the same run is about to delete.
   Run after the allow rules for that reason -- which comments are staying is not settled until those have had their turn.

   The run comes first, because a rewrite of one subsumes every rule about the comments in it: the reflow writes their markers back itself, so asking each of them about its spacing afterwards would be a second opinion about bytes that no longer exist. *)
let apply_style_rules_with source language options openers closers (comments : comment list)
    : comment list * prose_run list =
  if style_rules_empty options.style then (comments, [])
  else begin
    (* NOTE: A run splits at a comment the style rules do not reach rather than being refused whole.
       One line of a doc comment that mentions a word a linter reads is classified as a directive, and refusing the run for it cost the paragraphs above and below that line their reflow. *)
    let eligible run =
      let reachable (comment : comment) =
        (match comment.disposition with Keep _ -> true | Remove | Rewrite _ -> false)
        && not comment.embedded_haskell && subject_to_style comment.kind in
      let alone (comment : comment) =
        is_block (Bytes.sub_string source comment.span.start
          (max 0 (comment.span.finish - comment.span.start))) closers in
      let stretches, open_ = List.fold_left (fun (stretches, open_) comment ->
        if not (reachable comment) then
          ((if open_ = [] then stretches else List.rev open_ :: stretches), [])
        else if alone comment then
          ([ comment ] :: (if open_ = [] then stretches else List.rev open_ :: stretches), [])
        else (stretches, comment :: open_)) ([], []) run in
      List.rev (if open_ = [] then stretches else List.rev open_ :: stretches) in
    let runs = List.concat_map eligible (prose_runs source comments)
      |> List.filter_map (fun run ->
      if language = Haskell || run = [] || not (safe_to_reflow source language run) then None
      (* NOTE: The tag is a marker only where the tag rule reads it.
         A doc comment is out of the shape rules' reach, so a line of one opening "INVARIANT:" is prose and the paragraph joins around it. *)
      else
        let tags = if subject_to_shape (List.hd run).kind
          then options.allow.tags @ options.allow.expiring_tags else [] in
        match reflow_run source run options.style openers closers tags with
        | None -> None
        | Some replacement ->
          let first = List.hd run and last = List.nth run (List.length run - 1) in
          Some { run_span = { start = first.span.start; finish = last.span.finish };
                 run_origin = Comments; run_rule = Wrap;
                 run_replacement = replacement }) in
    let covered (span : byte_span) =
      List.exists (fun run ->
        run.run_span.start <= span.start && span.finish <= run.run_span.finish) runs in
    let comments = List.map (fun (comment : comment) ->
      match comment.disposition with
      | Remove | Rewrite _ -> comment
      | Keep _ ->
        if comment.embedded_haskell || (language = Haskell && comment.kind <> Line) ||
           not (subject_to_style comment.kind) || covered comment.span then comment
        else
          let raw = Bytes.sub_string source comment.span.start
              (max 0 (comment.span.finish - comment.span.start)) in
          match restyle raw options.style openers closers with
          | None -> comment
          | Some (rule, replacement) ->
            { comment with disposition = Rewrite (rule, Bytes.of_string replacement) })
      comments in
    (* NOTE: And the paragraphs of a document, which are prose by the same rule and are not comments.
       Three things run across the blank lines that would otherwise end a paragraph and are tracked here rather than inside the reflow: a fenced code block, the front matter at the top of a file,
       and an HTML comment -- the last of which the comment path has already answered for, so reading it again would plan two edits over the same bytes. *)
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

(* NOTE: The built-in delimiter set.
   A file read under a declarative profile opens its comments with the profile's own tokens, and asking this list about one is a guess: it knows `--` and not Haddock's `-- |`, so a rule about the text written against the marker would have judged the space that belongs to the marker. *)
let apply_style_rules source language options comments =
  apply_style_rules_with source language options comment_openers comment_closers comments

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
  (* NOTE: The name alone does not settle what the element holds -- that is what its "type" is for -- so this returns the name and the caller reads it. *)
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
        (* NOTE: A raw-text element says what it holds, and one holding something else is skipped whole, the way an unknown "lang" on a single-file component is. *)
        let attrs = Bytes.sub source (index + 1 + String.length name)
          (max 0 (content_start - 1 - (index + 1 + String.length name))) in
        let kind = tag_attr_value attrs (Bytes.of_string "type") in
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
  | R -> scan_r source language options accumulator
  | Html -> scan_html source language options accumulator
  | Unknown -> add_error accumulator "unknown-language" "a language is required" 0 0);
  let length = Bytes.length source in
  let clamp span =
    let start = max 0 (min span.start length) in
    { start; finish = max start (min span.finish length) } in
  let comments = List.rev accumulator.comments_rev
    |> List.map (fun (comment : comment) -> { comment with span = clamp comment.span }) in
  (* NOTE: Applied here rather than in `disposition` because two of the three rules are about where a comment sits rather than what it says, and a decision made one comment at a time cannot see that. *)
  let comments = apply_allow_rules source options comments in
  let comments, runs = apply_style_rules source language options comments in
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
    (* NOTE: Between two comment delimiters a prefix is not ambiguous: one token being the start of another is how a language spells a documentation comment, and the scan takes the longest token that matches.
       Two delimiters spelled the same way are ambiguous, because nothing could choose between them. *)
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

(** One comment a declarative profile found.

   The classification the built-in scanners run is run here too, so that a
   licence header or a cross-language tool directive is the kind it is whichever
   reader found it.  Without it a "# SPDX-License-Identifier:" was a licence in
   a Python file and an ordinary comment in a ".gitignore" -- the same bytes,
   kept by one reader and removed by the other.  [Unknown] is the truth about a
   profile: it is not one of the built-in languages, so the language-specific
   directives do not apply and the profile declares its own. *)
let profile_comment source profile options start finish kind =
  let kind = classify source Unknown kind start finish in
  let raw = Bytes.sub_string source start (finish - start) in
  match List.find_opt (fun item -> contains raw item.pattern) profile.protected_patterns with
  | None -> { span = { start; finish }; kind; disposition = disposition options kind raw; shape = None; kept_by_regex = None; literate_gaps = []; embedded_haskell = false }
  | Some protected ->
    let kind = match protected.tier with
      | Tool -> Directive
      | ProfileLoadBearing -> LoadBearing in
    let selected = disposition options kind raw in
    let disposition = match selected with
      | Keep _ | Rewrite _ -> Keep protected.reason | Remove -> Remove in
    { span = { start; finish }; kind; disposition; shape = None; kept_by_regex = None; literate_gaps = []; embedded_haskell = false }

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
    (* NOTE: Any opener that closes with this delimiter's end token counts, not just the one that began the comment.
       Nesting is a property of the pairing: Haskell writes documentation `{-| ... -}` and a remark `{- ... -}`, and a remark nested inside the documentation still has to be got past before the `-}` ends anything.
       Counting only the opener that began the comment let the inner `-}` close the outer one and left the rest of it standing as code. *)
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
    (* NOTE: What follows the token, past any repetition of its final character, decides whether the token opens a comment at all.
       A delimiter naming no such characters answers yes without reading anything, which is every profile written before the field existed. *)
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
    (* NOTE: The longest token that matches, not the first one declared.
       One comment token being the start of another is how a language spells a documentation comment, and an order that has to be right is a way to be wrong.
       A tie is impossible: two matching tokens of the same length would have to be the same token, which validation refuses. *)
    let longest current length best =
      match best with
      | Some (_, other) when other >= length -> best
      | _ -> Some (current, length) in
    let line_opener index =
      List.fold_left (fun best delimiter ->
        if starts source index delimiter.line_start &&
          (not delimiter.requires_boundary || index = 0 ||
            ascii_whitespace (Bytes.get source (index - 1))) &&
          (not delimiter.requires_line_start || index = 0 ||
            Bytes.get source (index - 1) = '\n') &&
          opens_past_its_run delimiter index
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
            let finish = line_end source (index + String.length delimiter.line_start) in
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
    (* NOTE: The same rules the built-in scanners apply.
       A profile describes a file format rather than a policy, so a project's tag convention and length limit have to reach a ".gitignore" exactly as they reach a ".rs". *)
    (* NOTE: Before any policy or rule reads a kind, so every later question is asked about the kind the language actually gives the line.
       The comment is rebuilt rather than relabelled: its verdict was read off its kind, so a kind written over the top would leave a disposition answering for the kind it used to be. *)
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
    (* NOTE: The profile's own delimiters, because they are what the file opens its comments with. *)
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

(* INVARIANT: Use the same Unicode character properties as unicode-width.
   Uucp's tty_width_hint deliberately follows the much simpler historical wcwidth heuristic and, in particular, gives decomposed Hangul vowel/trailing jamo a width of one. *)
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

(** The layout arithmetic calls a byte blank when `ascii_whitespace` does,
   which leaves the vertical tab out, so a line carrying one is not blank and survives `compact`.
   Lua's own lexer disagrees -- see `lua_is_space` -- and that is a different question: one asks what the chunk means, this one asks what the file looks like. *)
let has_non_whitespace_neighbors source span =
  span.start > 0 && span.finish < Bytes.length source &&
  not (ascii_whitespace (Bytes.get source (span.start - 1))) &&
  not (ascii_whitespace (Bytes.get source span.finish))

(** What layout `lines` leaves in place of a removed comment: the line terminators the comment spanned, so every following line keeps its number,
   and a single space when the comment was all that kept two tokens apart.
   A comment that spanned a terminator needs no space of its own, because a newline is a lexical separator already. *)
let line_replacement source kind span =
  if kind = HtmlComment then Bytes.empty else
  let output = newline_bytes source span in
  if Bytes.length output > 0 then output
  else if has_non_whitespace_neighbors source span then Bytes.of_string " "
  else Bytes.empty

(** The first line terminator inside a comment, as the bytes that wrote it, so a CRLF file keeps its CRLF.
   A terminator that would reach past the end of the comment is not one: the same rule newline_bytes applies. *)
let first_line_terminator source span =
  let rec loop index =
    if index >= span.finish then None
    else match unicode_line_terminator_width source index with
    | Some width when index + width <= span.finish -> Some (Bytes.sub source index width)
    | _ -> loop (index + 1)
  in loop span.start

(** How the line a comment ended on runs out: where the blanks after the comment stop, and how wide the line terminator there is - 0 at the end of the source.
   None when something other than blanks follows on that line, which is what makes the comment an interior one rather than the last thing on its line. *)
let line_tail source from =
  let rec loop index =
    match unicode_line_terminator_width source index with
    | Some width -> Some (index, width)
    | None ->
      if index >= Bytes.length source then Some (index, 0)
      else if ascii_whitespace (Bytes.get source index) then loop (index + 1)
      else None
  in loop from

(** Where the run of blanks that ends at `at` begins.
   It never reaches before `floor` and never crosses a line terminator, so trimming what a removal left at the end of a line can never touch the line before it. *)
let blank_start source at floor =
  let rec loop index =
    if index > floor && ascii_whitespace (Bytes.get source (index - 1)) &&
      unicode_line_terminator_width source (index - 1) = None
    then loop (index - 1) else index
  in loop at

let rec has_code source index finish =
  index < finish &&
  (not (ascii_whitespace (Bytes.get source index)) || has_code source (index + 1) finish)

(** One layout `compact` edit.
   `line_start` is where the line holding the comment begins, `floor` is the end of the previous edit and `ceiling` the start of the next comment, so the span that comes back is sorted and non-overlapping with its neighbours however a scanner laid the comments out.

   An HTML comment closes up completely under every layout, the newlines it spanned included, so it never counts as ending a line by spanning one and never puts a terminator back. *)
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
    (* NOTE: The surviving whitespace or this replacement keeps the tokens apart. *)
    else if not ends_the_line then line_replacement source comment.kind span
    else match interior with
    (* NOTE: The code before the comment keeps its own line, and the terminator that ended that line was inside the comment. *)
    | Some terminator when head_code -> terminator
    (* NOTE: Nothing that survives on this line follows the comment, so the line terminator - the one kept after it or the one that ended the code line - is separator enough. *)
    | _ -> Bytes.empty in
  { span = { start; finish = min finish ceiling }; replacement }

(** The edits layout `compact` makes: layout `lines`, plus the promise that a line which held nothing but a removed comment goes away instead of staying behind as a blank one.

   Whether a comment was alone on its line is judged from the original bytes, so a line holding two comments keeps its terminator.
   The start of the current line is tracked forward through the whole source, comment bodies included.

   `swallowed` names the lines whose hole would carry meaning, and reaches further than a line: under a "|+" body it takes the empty lines the comment was sheltering too.
   Taking the line is what `compact` does anyway, so this only widens what it takes. *)

(** Where every line of the source begins, in order, starting at 0.  A source ending with a terminator gets a final entry at its length: the empty last line, which is a line start with nothing on it and which `line_is_blank` therefore refuses to call a blank line. *)
let line_starts source =
  let length = Bytes.length source in
  let rec loop index acc =
    if index >= length then List.rev acc
    else match unicode_line_terminator_width source index with
      | Some width -> loop (index + width) ((index + width) :: acc)
      | None -> loop (index + 1) acc in
  Array.of_list (loop 0 [0])

(** The index of the line `offset` falls on: the last start at or before it. *)
let line_of starts offset =
  let rec loop low high =
    if low >= high then low
    else
      let mid = (low + high + 1) / 2 in
      if starts.(mid) <= offset then loop mid high else loop low (mid - 1) in
  loop 0 (Array.length starts - 1)

(** Whether the line holds nothing but blanks and its terminator.
   The blanks are the ones Rust's `is_ascii_whitespace` names once the terminator is taken off: space, tab and form feed. *)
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

(** Take back the blank lines a removal *created*.
   Dropping the line a comment held is what `compact` is for, and it is not the whole of what the comment occupied: a comment set off by a blank line above and another below is three lines of file for one comment, and taking only the middle one leaves the two blanks touching -- a run one line longer than the file ever had.

   The rule is the narrow one: a removal never leaves more consecutive blank lines than the longest run it was already standing next to.
   With `before` blanks above and `after` below it takes `min before after` of the ones below, leaving `max before after`.
   Blanks above are never touched and the count taken can never exceed the count that followed the comment, so two lines of code that had a blank line between them still do.

   A swallowed line is excluded: that is the one place all three layouts are required to write the same bytes. *)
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
          (* NOTE: Comments written on consecutive lines are separate comments and separate edits, and the blank runs either side belong to the block they make together rather than to any one of them. *)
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
            (* INVARIANT: The blanks a removal takes must not reach the next edit.
               They cannot in fact -- the line that edit is on holds a comment and so is not blank -- but the clamp is what keeps the edits provably sorted and non-overlapping. *)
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

let compact_edits source comments swallowed =
  let rec loop index scan line_start floor edits = function
    | [] -> collapse_created_blank_runs source (List.rev edits)
    | (comment : comment) :: tail -> match comment.disposition with
      | Keep _ -> loop (index + 1) scan line_start floor edits tail
      (* NOTE: Not a layout question, which is why all three write it the same way: a layout decides what is left where a comment used to be, and a rewritten comment has not been anywhere. *)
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
        (* NOTE: The next comment of any disposition, kept ones included: the blanks an edit swallows must never reach into one. *)
        let ceiling = max comment.span.finish
          (match tail with next :: _ -> next.span.start | [] -> Bytes.length source) in
        let edit = compact_edit source comment line_start floor ceiling in
        loop (index + 1) scan line_start edit.span.finish ((edit, true) :: edits) tail
  in loop 0 0 0 0 [] comments

(**
   Column state is threaded between edits so every source byte is inspected at most once.
   This also reflects an explicitly removed HTML comment: because that edit emits no bytes, its original newlines do not affect later edits.
   *)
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

(** Every block scalar in a YAML source, in order.

   A scan of its own, so that the answer stays a function of the bytes alone and an incremental rescan or an external hand-off reaches the same one with no state to carry.
   It is the scanner's reading of a header, not a loose one:
   "key: a |+" ends a plain scalar with two characters that look like a header,
   and reading it as one would hang a phantom keep-chomped tail off a line that has no body at all. *)
let yaml_block_scalars source =
  let accumulator = { comments_rev = []; diagnostics_rev = []; yaml_blocks_rev = [] } in
  scan_yaml source Yaml default_scan_options accumulator;
  List.rev accumulator.yaml_blocks_rev

(** Whether nothing but indentation stands between "start" and the beginning of its line, which is the whole of what makes a comment a candidate for being swallowed whole. *)
let starts_its_line source start =
  let rec loop index =
    if index <= 0 then true
    else match Bytes.get source (index - 1) with
      | ' ' | '\t' -> loop (index - 1)
      | '\r' | '\n' -> true
      | _ -> false
  in loop start

(** Whether the source holds a byte that could head a block scalar at all. *)
let holds_a_block_indicator source =
  let length = Bytes.length source in
  let rec loop index =
    index < length &&
    (match Bytes.get source index with '|' | '>' -> true | _ -> loop (index + 1))
  in loop 0

(** For each comment, the line a removal has to take whole -- its terminator included -- instead of leaving the ordinary hole on it, or None where the ordinary hole is right.
   An empty answer stands for all-None, which is every language but YAML and nearly every YAML file.

   YAML is the one language where the hole itself carries meaning, and the reason is that a block scalar decides where its body ends from the lines below it (YAML 1.2.2, 8.1.1).
   A whole-line comment under a body is "l-trail-comments" and is not part of the value, but the hole left in its place is read as one of two things: a line of spaces as wide as the comment,
   which `columns` writes, is indented at least as deep as the body whenever the comment was wide enough -- and a line indented that deep is body content, so the scalar silently grows a line; and an empty line, which `lines` writes, is content under "|+" and ">+", where every empty line trailing a body is kept (8.1.1.2).

   So every whole-line comment whose own line sits in the run of empty and comment lines under a body is removed by taking the line, terminator and all,
   under every layout -- which is the line `compact` takes already.
   That costs those lines their numbering under `lines` and their columns under `columns`;
   the alternative costs the reader's value, and no indentation a padded line could be given is safe, because the depth that would put it outside one body is the depth that puts it inside the mapping the body belongs to.

   Under "|+" and ">+" the line is not enough on its own.
   The empty lines between a removed comment and the next line are "l-comment" while the comment shelters them and "l-keep-empty" once it is gone (8.1.1.2), so the swallow runs on through them.
   The empty lines above the first comment are already content and are left exactly where they are: a removal takes what the comment was sheltering and nothing else.

   The answer is a function of the source and the comments alone, so an incremental rescan and an external hand-off reach the same one with no state to carry. *)
let lines_a_removal_must_swallow source language comments =
  if language <> Yaml || comments = [] then [||]
  (* PERF: Two answers that cost almost nothing, in front of a scan of the whole source.
     A file with no "|" and no ">" in it has no block scalar at all; and a comment a body could swallow is one that is alone on its line, which is a walk back over that line's indentation and no further -- the "# note" of "key: value # note" stops on the byte behind it.
     A YAML file whose comments all trail something therefore never pays for the scan below. *)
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
              (* NOTE: An empty line neither ends the run nor is taken on its own: it is content of the body above until a comment below it is removed, and only that removal may take it. *)
              loop (past_terminator source finish)
            else
              match comment_alone_on_line source comments probe finish with
              (* NOTE: The first line with anything else on it is the next node,
                 and the comments under it are that node's. *)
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

(** Apply `yaml_structural_trail_keeps` to comments that did not come from a scan of this reference's own, which is the external hand-off of `transform_spans`.
   A scan reaches the same answer from the blocks it already walked over; this is that answer re-derived from the bytes, so the two paths cannot disagree about a value. *)
let keep_yaml_structural_trails source language comments =
  (* PERF: The same two answers `lines_a_removal_must_swallow` opens with: no "|" and no ">" is no block scalar, and a file whose comments all trail something has no whole-line comment to weigh. *)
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

(** Every error a scan can report whose damage is confined to the bytes it names,
   and so the whole of the classification: a code not listed here damages everything from where it starts.
   The Rust engine holds the same ledger under the name [ERROR_CODES] and reads its own scanners' source to prove nothing is missing from it; here the corpus is the proof, since a code classified differently on the two sides produces different edits for the same forced fixture.

   Most errors are a token that did not end: the scanner consumed as far as it was willing to, said so, and resumed after it.
   An unterminated block comment names bytes running to the end of the file and so covers all of them; an unterminated single-line string names bytes running to the newline and covers only those.
   The three that are not listed are the scans that cannot say where they stopped being right: [lexical-ambiguity] read a [/] as a regex when it could not tell it from a division, [nesting-limit] abandons the rest of the source and names no bytes at all, and [unknown-language] scans nothing.
   An unknown code joins them, which declines to edit rather than editing on a guess. *)
let span_damage_error_codes =
  [ "invalid-unicode-escape"; "unterminated-comment"; "unterminated-embedded-language";
    "unterminated-fstring-expression"; "unterminated-heredoc"; "unterminated-html-tag";
    "unterminated-identifier"; "unterminated-interpolation"; "unterminated-jsx-element";
    "unterminated-jsx-tag"; "unterminated-operator"; "unterminated-profile-comment";
    "unterminated-profile-string"; "unterminated-regex"; "unterminated-string";
    "unterminated-template-expression" ]

(** Whether a scan established what it reported about [span].

   [valid] says whether the lex failed.
   It cannot say where, and anyone acting on a verdict needs that: a comment delimited away from the failure is worth what any comment in a clean file is worth, while one inside it rests on a guess about where the token ends -- an unterminated block opener is reported as a comment running to the end of the file, and the code under it is not a comment. *)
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

let haskell_edits source options comments =
  let blank pad start finish =
    let result = Buffer.create (finish - start) in
    let rec write i =
      if i < finish then begin
        (match Bytes.get source i with
         | ('\r' | '\n' | '\012') as c -> Buffer.add_char result c
         | '\t' when pad -> Buffer.add_char result '\t'
         | _ when pad -> Buffer.add_char result ' '
         | _ -> ());
        let width = match utf8_character source i finish with
          | Some (_, width) -> width | None -> 1 in
        write (i + width)
      end in
    write start;
    Buffer.to_bytes result in
  let add edits (comment : comment) = match comment.disposition with
    | Keep _ -> edits
    | Rewrite (_, replacement) -> { span = comment.span; replacement } :: edits
    | Remove ->
      let pad = options.layout = Columns || starts source comment.span.start "{-" in
      let segment edits start finish =
        if start >= finish then edits
        else
          let replacement = blank pad start finish in
          { span = { start; finish }; replacement } :: edits in
      let base = comment.span.start in
      let edits, last = List.fold_left (fun (edits, first) (gap : byte_span) ->
          segment edits first (base + gap.start), base + gap.finish)
          (edits, base) comment.literate_gaps in
      segment edits last comment.span.finish in
  List.rev (List.fold_left add [] comments)

let transform_report source report options =
  (* NOTE: [force_invalid] asks for the edits a broken file still supports, not for every edit a broken report happens to name.
     The report keeps all of them: what the scanner saw is not changed by what the planner does. *)
  let planned =
    if established_everything report then report.comments
    else List.filter (fun (comment : comment) -> established report comment.span) report.comments
  in
  let edits =
    if not report.valid && not options.scan.force_invalid then []
    else if report.language = Haskell then haskell_edits source options planned
    else
    let embedded, planned =
      if report.language = Markdown then List.partition (fun c -> c.embedded_haskell) planned
      else [], planned in
    let swallow = lines_a_removal_must_swallow source report.language planned in
    let swallowed index = if index < Array.length swallow then swallow.(index) else None in
    let ordinary = match options.layout with
    | Columns ->
      let rec loop index cursor column edits = function
        | [] -> List.rev edits
        | (comment : comment) :: tail -> (match comment.disposition with
          | Keep _ -> loop (index + 1) cursor column edits tail
          (* NOTE: The one layout a rewrite costs something.
             Its promise is that every column after an edit keeps its number, and a replacement of a different width cannot keep it.
             The promise is kept for removals, which is what the layout exists for. *)
          | Rewrite (_, replacement) ->
            loop (index + 1) comment.span.finish column
              ({ span = comment.span; replacement } :: edits) tail
          | Remove -> match swallowed index with
            (* NOTE: A swallowed line takes its terminator with it, so what follows starts a line of its own in the output as it did in the source and the column count begins again there. *)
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
    haskell_edits source options embedded @ ordinary
  in
  (* NOTE: A run's edit cannot collide with a comment's.
     A run is only recorded over comments the policy kept and no other rule touched, so the layouts above have nothing to say about any of them, and the two sets are disjoint by construction rather than by a check here. *)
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
    if language <> Haskell || options.scan.dialect <> LiterateHaskell then Bytes.empty
    else match haskell_code source options.scan.dialect with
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
        let kind = if language = Haskell &&
          (haskell_guards_splice source span.start span.finish raw ||
           (String.starts_with ~prefix:"{-" raw &&
            haskell_line_marker source span.start span.finish))
          then LoadBearing else kind in
        let literate_gaps = haskell_gaps mask span.start span.finish in
        let comment = { span; kind; disposition = disposition options.scan kind raw; shape = None; kept_by_regex = None; literate_gaps; embedded_haskell = false } in
        validate span.finish (index + 1) (comment :: comments) tail
  in
  match validate 0 0 [] spans with
  | Result.Error _ as error -> error
  | Result.Ok comments ->
    (* NOTE: The one verdict a comment's own bytes cannot reach, so it is applied to the hand-off as a built-in scan applies it: a YAML block scalar leaning on the comment that ends it keeps that comment, whoever found it.
       Without this the report would promise a removal that `lines_a_removal_must_swallow` cannot make safe. *)
    let comments = keep_yaml_structural_trails source language comments in
    Result.Ok (transform_report source
      { language; comments; runs = []; diagnostics = []; valid = true } options)
