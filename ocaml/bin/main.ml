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

let comment_kind_of_string = function
  | "line" -> Line | "block" -> Block | "doc-line" -> DocLine
  | "doc-block" -> DocBlock | "directive" -> Directive | "license" -> License
  | "html-comment" -> HtmlComment | "shebang" -> Shebang | "encoding" -> Encoding
  | "optimizer-hint" -> OptimizerHint | "version-comment" -> VersionComment
  | "load-bearing" -> LoadBearing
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

let byte_span get =
  let open Yojson.Safe.Util in
  { start = get "start" `Null |> to_int; finish = get "end" `Null |> to_int }

let external_spans json =
  let open Yojson.Safe.Util in
  to_list json |> List.map (fun item ->
    read_fields "span" item (fun get ->
      let kind = get "kind" `Null |> to_string |> comment_kind_of_string in
      byte_span get, kind))

let edits_of_json source_length json =
  let open Yojson.Safe.Util in
  let edits = to_list json |> List.map (fun item ->
    read_fields "edit" item (fun get ->
      let span = read_fields "edit span" (get "span" `Null) byte_span in
      let replacement = get "replacement_base64" `Null |> to_string |> base64_decode in
      ({ span; replacement } : edit))) in
  let rec validate cursor index = function
    | [] -> edits
    | edit :: tail ->
      if edit.span.start < cursor || edit.span.finish < edit.span.start ||
        edit.span.finish > source_length
      then failwith (Printf.sprintf "invalid edit contract at edit %d" index)
      else validate edit.span.finish (index + 1) tail in
  validate 0 0 edits

let expiring_tag (tag, age) =
  let invalid () = failwith ("invalid expiry for " ^ tag) in
  let days, scale = match age with
    | `Int days -> days, 1
    | `String value ->
      let value = unicode_trim value in
      let digits, scale = match String.length value with
        | 0 -> invalid ()
        | length ->
          let prefix () = unicode_trim (String.sub value 0 (length - 1)) in
          match value.[length - 1] with
          | 'w' | 'W' -> prefix (), 7
          | 'd' | 'D' -> prefix (), 1
          | _ -> value, 1 in
      let digits = if String.starts_with ~prefix:"+" digits then
          String.sub digits 1 (String.length digits - 1)
        else digits in
      if not (String.for_all (function '0' .. '9' -> true | _ -> false) digits)
      then invalid ();
      (match int_of_string_opt digits with Some days -> days, scale | None -> invalid ())
    | _ -> invalid () in
  if days < 0 || days > 4_294_967_295 / scale then invalid ();
  tag

let allow_rules json = read_fields "allow" json (fun get ->
  let open Yojson.Safe.Util in
  let line_limit name minimum = match get name `Null with
    | `Null -> None
    | `Int value when value >= minimum -> Some value
    | `Intlit digits when Option.is_some (Nativeint.of_string_opt ("0u" ^ digits)) -> Some max_int
    | _ -> failwith ("invalid " ^ name) in
  { tags = get "tags" (`List []) |> to_list |> List.map to_string;
    max_lines = line_limit "max_lines" 0;
    max_doc_lines = line_limit "max_doc_lines" 1;
    trailing = get "trailing" `Null |> to_bool_option;
    expiring_tags = get "expiry" (`Assoc []) |> to_assoc |> List.map expiring_tag })

let style_rules json = read_fields "style" json (fun get ->
  let open Yojson.Safe.Util in
  let wrap = match get "wrap" (`String "preserve") with
    | `String "sentence" -> Sentence
    | `String "unwrap" -> Unwrap
    | `String "preserve" -> Preserve
    | _ -> failwith "invalid wrap" in
  { wrap;
    space_after_marker = get "space_after_marker" `Null |> to_bool_option;
    trailing_whitespace = get "trailing_whitespace" `Null |> to_bool_option })

let protected_pattern json = read_fields "protected pattern" json (fun get ->
  let open Yojson.Safe.Util in
  let tier = match get "tier" (`String "tool") with
    | `String "tool" -> Tool
    | `String "load-bearing" -> ProfileLoadBearing
    | _ -> failwith "invalid protection tier" in
  { pattern = get "contains" `Null |> to_string;
    reason = get "reason" `Null |> to_string;
    tier })

let string_list get name =
  get name (`List []) |> Yojson.Safe.Util.to_list |> List.map Yojson.Safe.Util.to_string

let profile_of_json json = read_fields "profile" json (fun get ->
  let open Yojson.Safe.Util in
  let items name read = get name (`List []) |> to_list |> List.map read in
  let token get name = get name `Null |> to_string in
  let flag get name = get name (`Bool false) |> to_bool in
  let kind get = get "kind" (`String "line") |> to_string |> comment_kind_of_string in
  let line item = read_fields "line delimiter" item (fun get ->
    { line_start = token get "start";
      requires_boundary = flag get "requires_boundary";
      requires_line_start = flag get "requires_line_start";
      requires_first_nonblank = flag get "requires_first_nonblank";
      ends_at_lf = flag get "ends_at_lf";
      forbidden_after = get "forbidden_after" (`String "") |> to_string;
      line_kind = kind get }) in
  let block item = read_fields "block delimiter" item (fun get ->
    { block_start = token get "start";
      block_end_token = token get "end";
      nested = flag get "nested";
      block_kind = kind get }) in
  let string item = read_fields "string delimiter" item (fun get ->
    { string_start = token get "start";
      string_end = token get "end";
      escape = get "escape" `Null |> to_string_option;
      multiline = flag get "multiline" }) in
  ignore (string_list get "filenames");
  { name = token get "name";
    doc_continuation = flag get "doc_continuation";
    extensions = string_list get "extensions";
    line_comments = items "line_comments" line;
    block_comments = items "block_comments" block;
    strings = items "strings" string;
    protected_patterns = items "protected_patterns" protected_pattern })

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
  let strings = string_list get in
  let keep_kinds = strings "keep_kinds" |> List.map comment_kind_of_string in
  let remove_kinds = strings "remove_kinds" |> List.map comment_kind_of_string in
  let keep_regex = strings "keep_regex" in
  let remove_regex = strings "remove_regex" in
  let allow = allow_rules (get "allow" (`Assoc [])) in
  let style = style_rules (get "style" (`Assoc [])) in
  let protected = get "protected" (`List []) |> to_list |> List.map protected_pattern in
  ({ scan = { policy; dialect; force_invalid; force_protected; keep_kinds;
      remove_kinds; keep_regex; remove_regex; allow; style; protected };
     layout } : transform_options))

let handle id fields =
  try
    let ok = read_fields "request" fields (fun get ->
      let text name = get name `Null |> Yojson.Safe.Util.to_string in
      let operation = text "operation" in
      let language = match language_of_string (text "language") with
        | Ok value -> value
        | Error message -> failwith message in
      let source = base64_decode (text "source_base64") in
      let options = options (get "options" (`Assoc [])) in
      match operation with
      | "apply_edits" ->
        let edits = edits_of_json (Bytes.length source) (get "edits" `Null) in
        `Assoc ["output_base64", `String (base64_encode (apply_edits source edits))]
      | "scan" -> scan_json (scan source language options.scan)
      | "transform" -> transform_json (transform source language options)
      | "transform-spans" -> (match transform_spans source language (external_spans (get "spans" `Null)) options with
          | Ok result -> transform_json result | Error message -> failwith message)
      | "scan-profile" -> (match scan_profile source
          (profile_of_json (get "profile" `Null)) options.scan with
          | Ok report -> scan_json report | Error message -> failwith message)
      | "transform-profile" -> (match transform_profile source
          (profile_of_json (get "profile" `Null)) options with
          | Ok result -> transform_json result | Error message -> failwith message)
      | _ -> failwith ("unsupported operation `" ^ operation ^ "`"))
    in `Assoc ["id", id; "ok", ok]
  with exn -> `Assoc ["id", id; "error", `String (Printexc.to_string exn)]

let valid_json line =
  let module Names = Set.Make (String) in
  let decoder = Jsonm.decoder ~encoding:`UTF_8 (`String line) in
  let rec loop remaining objects =
    match Jsonm.decode decoder with
    | `Lexeme (`Os | `As) when remaining = 0 -> false
    | `Lexeme `As -> loop (remaining - 1) objects
    | `Lexeme `Ae -> loop (remaining + 1) objects
    | `Lexeme `Os -> loop (remaining - 1) (Names.empty :: objects)
    | `Lexeme `Oe ->
      (match objects with _ :: rest -> loop (remaining + 1) rest | [] -> false)
    | `Lexeme (`Name name) ->
      (match objects with
       | fields :: rest when not (Names.mem name fields) ->
         loop remaining (Names.add name fields :: rest)
       | _ -> false)
    | `Lexeme (`Float number) when not (Float.is_finite number) -> false
    | `Lexeme _ -> loop remaining objects
    | `End -> true
    | `Error _ | `Await -> false
  in loop 127 []

let response line =
  let error message = `Assoc ["id", `Null; "error", `String message] in
  if not (String.is_valid_utf_8 line) then error "invalid UTF-8" else
  if not (valid_json line) then error "invalid JSON" else
  match Yojson.Safe.from_string line with
  | `Assoc fields ->
    (match List.assoc_opt "id" fields with
     | Some id -> handle id (`Assoc (List.remove_assoc "id" fields))
     | None -> error "missing id")
  | _ -> error "expected a request object"
  | exception Yojson.Json_error message -> error message

let () =
  try while true do
    let line = input_line stdin in
    let blank = function ' ' | '\t' | '\r' -> true | _ -> false in
    if not (String.for_all blank line) then (
      Yojson.Safe.to_channel stdout (response line);
      output_char stdout '\n';
      flush stdout)
  done with End_of_file -> ()
