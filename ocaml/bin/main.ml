open Ocomment_ref

let base64_decode input =
  match Base64.decode ~pad:true input with
  | Ok decoded when Base64.encode_string decoded = input -> Bytes.of_string decoded
  | Ok _ | Error _ -> invalid_arg "invalid base64"

let base64_encode bytes = Base64.encode_string (Bytes.to_string bytes)

let span_json (span : byte_span) = `Assoc ["start", `Int span.start; "end", `Int span.finish]
let disposition_json = function
  | Remove -> `Assoc ["action", `String "remove"]
  | Keep reason -> `Assoc ["action", `String "keep"; "reason", `String reason]
  | Rewrite (rule, replacement) ->
    `Assoc ["action", `String "rewrite"; "rule", `String (style_rule_name rule);
            "replacement", `String (Bytes.to_string replacement)]

let shape_json = function
  | Tagged tag -> `Assoc ["rule", `String "tagged"; "tag", `String tag]
  | Trailing -> `Assoc ["rule", `String "trailing"]
  | TooLong (lines, limit) ->
    `Assoc ["rule", `String "too-long"; "lines", `Int lines; "limit", `Int limit]

let comment_json (comment : comment) =
  let inherited = match comment.kept_by_regex with
    | None -> []
    | Some (index, pattern) ->
      ["kept_by_regex", `Assoc ["index", `Int index; "pattern", `String pattern]] in
  `Assoc (["span", span_json comment.span; "kind", `String (string_of_comment_kind comment.kind);
    "disposition", disposition_json comment.disposition]
    @ (match comment.shape with None -> [] | Some rule -> ["shape", shape_json rule])
    @ (match comment.embedded_layout with
       | None -> []
       | Some Haskell -> ["embedded_layout", `String "haskell"; "embedded_haskell", `Bool true]
       | Some lang -> ["embedded_layout", `String (string_of_language lang)])
    @ (match comment.literate_gaps with [] -> [] | gaps ->
        ["literate_gaps", `List (List.map span_json gaps)])
    @ inherited)

let run_json (run : prose_run) =
  `Assoc ["span", span_json run.run_span;
          "origin", `String (prose_origin_name run.run_origin);
          "rule", `String (style_rule_name run.run_rule);
          "replacement", `String (Bytes.to_string run.run_replacement)]
let severity_string = function Error -> "error" | Warning -> "warning" | Info -> "info" | Hint -> "hint"
let diagnostic_json (diagnostic : diagnostic) = `Assoc ["code", `String diagnostic.code; "message", `String diagnostic.message;
  "severity", `String (severity_string diagnostic.severity); "span", span_json diagnostic.span]
let edit_json (edit : edit) = `Assoc ["span", span_json edit.span; "replacement_base64", `String (base64_encode edit.replacement)]
let source_map_json (segment : source_map_segment) = `Assoc ["original", span_json segment.original; "output", span_json segment.output; "exact", `Bool segment.exact]

let scan_json report = `Assoc (["language", `String (string_of_language report.language);
  "comments", `List (List.map comment_json report.comments)]
  @ (if report.runs = [] then [] else ["runs", `List (List.map run_json report.runs)])
  @ ["diagnostics", `List (List.map diagnostic_json report.diagnostics); "valid", `Bool report.valid])

let transform_json result = `Assoc [
  "output_base64", `String (base64_encode result.output);
  "edits", `List (List.map edit_json result.edits);
  "report", scan_json result.report;
  "source_map", `List (List.map source_map_json result.source_map)]

let member_string name json = Yojson.Safe.Util.member name json |> Yojson.Safe.Util.to_string

let comment_kind_of_string = function
  | "line" -> Line | "block" -> Block | "doc-line" -> DocLine
  | "doc-block" -> DocBlock | "directive" -> Directive | "license" -> License
  | "html-comment" -> HtmlComment | "shebang" -> Shebang | "encoding" -> Encoding
  | "optimizer-hint" -> OptimizerHint | "version-comment" -> VersionComment
  | value -> failwith ("unknown comment kind `" ^ value ^ "`")

let dialect_of_string = function
  | "standard" -> Standard | "jsx" -> Jsx | "tsx" -> Tsx
  | "objective-c" -> ObjectiveC | "objective-cpp" -> ObjectiveCpp
  | "gnu-c" -> GnuC | "gnu-cpp" -> GnuCpp | "cuda" -> Cuda
  | "posix-sh" -> PosixSh | "bash53" -> Bash53 | "zsh" -> Zsh
  | "postgresql" -> PostgreSql | "mysql" -> MySql | "sqlite" -> Sqlite
  | "t-sql" -> TSql | "oracle" -> Oracle | "scss" -> Scss | "sass" -> Sass
  | "literate-haskell" -> LiterateHaskell
  | "literate-idris" -> LiterateIdris
  | "literate-agda" -> LiterateAgda
  | "agda-markdown" -> AgdaMarkdown
  | "idris-markdown" -> IdrisMarkdown
  | "agda-typst" -> AgdaTypst
  | "idris-typst" -> IdrisTypst
  | "agda-org" -> AgdaOrg
  | "idris-org" -> IdrisOrg
  | "idris-tex" -> IdrisTex
  | "idris-package" -> IdrisPackage
  | "agda-rst" -> AgdaRst
  | "agda-forester" -> AgdaForester
  | "cryptol-tex" -> CryptolTex
  | "cryptol-rst" -> CryptolRst
  | "cryptol-markdown" -> CryptolMarkdown
  | value -> failwith ("unknown dialect `" ^ value ^ "`")

let strings name json =
  match Yojson.Safe.Util.member name json with
  | `Null -> []
  | value -> Yojson.Safe.Util.to_list value |> List.map Yojson.Safe.Util.to_string

let external_spans json =
  match Yojson.Safe.Util.member "spans" json with
  | `Null -> []
  | value -> Yojson.Safe.Util.to_list value |> List.map (fun item ->
      let start = Yojson.Safe.Util.member "start" item |> Yojson.Safe.Util.to_int in
      let finish = Yojson.Safe.Util.member "end" item |> Yojson.Safe.Util.to_int in
      let kind = Yojson.Safe.Util.member "kind" item |> Yojson.Safe.Util.to_string |>
        comment_kind_of_string in
      ({ start; finish }, kind))

let edits_of_json source_length json =
  let edits = match Yojson.Safe.Util.member "edits" json with
    | `Null -> failwith "missing edits"
    | value -> Yojson.Safe.Util.to_list value |> List.map (fun item ->
      let span = Yojson.Safe.Util.member "span" item in
      let start = Yojson.Safe.Util.member "start" span |> Yojson.Safe.Util.to_int in
      let finish = Yojson.Safe.Util.member "end" span |> Yojson.Safe.Util.to_int in
      let replacement = member_string "replacement_base64" item |> base64_decode in
      ({ span = { start; finish }; replacement } : edit)) in
  let rec validate cursor index = function
    | [] -> edits
    | edit :: tail ->
      if edit.span.start < cursor || edit.span.finish < edit.span.start ||
        edit.span.finish > source_length
      then failwith (Printf.sprintf "invalid edit contract at edit %d" index)
      else validate edit.span.finish (index + 1) tail in
  validate 0 0 edits

let bool_or default name json =
  match Yojson.Safe.Util.member name json with `Bool value -> value | _ -> default

let string_or default name json =
  match Yojson.Safe.Util.member name json with `String value -> value | _ -> default

let list_or_empty name json =
  match Yojson.Safe.Util.member name json with
  | `Null -> [] | value -> Yojson.Safe.Util.to_list value

let profile_of_json json =
  let line_comments = list_or_empty "line_comments" json |> List.map (fun item ->
    ({ line_start = member_string "start" item;
       requires_boundary = bool_or false "requires_boundary" item;
       requires_line_start = bool_or false "requires_line_start" item;
       requires_first_nonblank = bool_or false "requires_first_nonblank" item;
       ends_at_lf = bool_or false "ends_at_lf" item;
       forbidden_after = string_or "" "forbidden_after" item;
       line_kind = comment_kind_of_string (string_or "line" "kind" item) } : line_delimiter)) in
  let block_comments = list_or_empty "block_comments" json |> List.map (fun item ->
    ({ block_start = member_string "start" item;
       block_end_token = member_string "end" item;
       nested = bool_or false "nested" item;
       block_kind = comment_kind_of_string (string_or "line" "kind" item) } : block_delimiter)) in
  let string_delimiters = list_or_empty "strings" json |> List.map (fun item ->
    ({ string_start = member_string "start" item;
       string_end = member_string "end" item;
       escape = (match Yojson.Safe.Util.member "escape" item with
         | `String value -> Some value | _ -> None);
       multiline = bool_or false "multiline" item } : string_delimiter)) in
  let protected_patterns = list_or_empty "protected_patterns" json |> List.map (fun item ->
    ({ pattern = member_string "contains" item; reason = member_string "reason" item;
       tier = (match Yojson.Safe.Util.member "tier" item with
         | `String "load-bearing" -> ProfileLoadBearing
         | _ -> Tool) }
      : protected_pattern)) in
  ({ doc_continuation = bool_or false "doc_continuation" json;
     name = member_string "name" json; extensions = strings "extensions" json;
     line_comments; block_comments; strings = string_delimiters; protected_patterns }
    : declarative_profile)

let read_fields label json read =
  let remaining = ref (Yojson.Safe.Util.to_assoc json) in
  let get name fallback =
    match List.assoc_opt name !remaining with
    | None -> fallback
    | Some value ->
      remaining := List.remove_assoc name !remaining;
      value in
  let result = read get in
  match !remaining with
  | [] -> result
  | (name, _) :: _ -> failwith ("unknown " ^ label ^ " field " ^ name)

let options json = read_fields "options" json (fun get ->
  let open Yojson.Safe.Util in
  let policy = match get "policy" (`String "conservative") with
    | `String "all" -> All
    | `String ("standard" | "safe") -> (Standard : policy)
    | `String "none" -> RemoveNothing
    | `String ("conservative" | "legal") -> Conservative
    | _ -> failwith "invalid policy" in
  let layout = match get "layout" (`String "lines") with
    | `String "columns" -> Columns
    | `String "compact" -> Compact
    | `String "lines" -> Lines
    | _ -> failwith "invalid layout" in
  let dialect = get "dialect" (`String "standard") |> to_string |> dialect_of_string in
  let force_invalid = get "force_invalid" (`Bool false) |> to_bool in
  let force_protected = get "force_protected" (`Bool false) |> to_bool in
  let strings name = get name (`List []) |> to_list |> List.map to_string in
  let keep_kinds = strings "keep_kinds" |> List.map comment_kind_of_string in
  let remove_kinds = strings "remove_kinds" |> List.map comment_kind_of_string in
  let keep_regex = strings "keep_regex" in
  let remove_regex = strings "remove_regex" in
  ({ scan = { policy; dialect; force_invalid; force_protected; keep_kinds;
      remove_kinds; keep_regex; remove_regex;
      allow = (match get "allow" (`Assoc []) with
        | `Assoc _ as allow ->
          { tags = (match Yojson.Safe.Util.member "tags" allow with
              | `List items -> List.filter_map (function `String s -> Some s | _ -> None) items
              | _ -> []);
            max_lines = (match Yojson.Safe.Util.member "max_lines" allow with
              | `Int value -> Some value | _ -> None);
            max_doc_lines = (match Yojson.Safe.Util.member "max_doc_lines" allow with
              | `Null -> None
              | `Int value when value > 0 -> Some value
              | `Intlit digits when Option.is_some (Nativeint.of_string_opt ("0u" ^ digits)) ->
                Some max_int
              | _ -> failwith "max_doc_lines must be a positive integer");
            trailing = (match Yojson.Safe.Util.member "trailing" allow with
              | `Bool value -> Some value | _ -> None);
            expiring_tags = (match Yojson.Safe.Util.member "expiry" allow with
              | `Assoc entries -> List.map fst entries
              | _ -> []) }
        | _ -> failwith "invalid allow");
      style = (match get "style" (`Assoc []) with
        | `Assoc _ as style ->
          { wrap = (match Yojson.Safe.Util.member "wrap" style with
              | `String "sentence" -> Sentence
              | `String "unwrap" -> Unwrap
              | _ -> Preserve);
            space_after_marker = (match Yojson.Safe.Util.member "space_after_marker" style with
              | `Bool value -> Some value | _ -> None);
            trailing_whitespace = (match Yojson.Safe.Util.member "trailing_whitespace" style with
              | `Bool value -> Some value | _ -> None) }
        | _ -> failwith "invalid style");
      protected = get "protected" (`List []) |> to_list |> List.map (fun item ->
        ({ pattern = member_string "contains" item; reason = member_string "reason" item;
           tier = (match Yojson.Safe.Util.member "tier" item with
             | `String "load-bearing" -> ProfileLoadBearing
             | _ -> Tool) } : protected_pattern)) }; layout } : transform_options))

let handle json =
  let id = Yojson.Safe.Util.member "id" json in
  try
    let operation = member_string "operation" json in
    let language = match language_of_string (member_string "language" json) with Ok value -> value | Error message -> failwith message in
    let source = base64_decode (member_string "source_base64" json) in
    let options = List.assoc_opt "options" (Yojson.Safe.Util.to_assoc json)
      |> Option.value ~default:(`Assoc []) |> options in
    let ok = match operation with
      | "apply_edits" ->
        let edits = edits_of_json (Bytes.length source) json in
        `Assoc ["output_base64", `String (base64_encode (apply_edits source edits))]
      | "scan" -> scan_json (scan source language options.scan)
      | "transform" -> transform_json (transform source language options)
      | "transform-spans" -> (match transform_spans source language (external_spans json) options with
          | Ok result -> transform_json result | Error message -> failwith message)
      | "scan-profile" -> (match scan_profile source
          (profile_of_json (Yojson.Safe.Util.member "profile" json)) options.scan with
          | Ok report -> scan_json report | Error message -> failwith message)
      | "transform-profile" -> (match transform_profile source
          (profile_of_json (Yojson.Safe.Util.member "profile" json)) options with
          | Ok result -> transform_json result | Error message -> failwith message)
      | _ -> failwith ("unsupported operation `" ^ operation ^ "`")
    in `Assoc ["id", id; "ok", ok]
  with exn -> `Assoc ["id", id; "error", `String (Printexc.to_string exn)]

let () =
  try while true do
    let line = input_line stdin in
    if String.trim line <> "" then (Yojson.Safe.from_string line |> handle |> Yojson.Safe.to_channel stdout; output_char stdout '\n'; flush stdout)
  done with End_of_file -> ()
