open Syntax
open Lexeme

let synthesis text =
  List.mem (String.lowercase_ascii (first_word text))
    ["pragma"; "synopsys"; "synthesis"; "translate_off"; "translate_on"; "verilator"]

let abella_first = function
  | 'A'..'Z' | 'a'..'z' | '=' | '`' | '\'' | '?' | '$' -> true
  | _ -> false

let abella_rest ch = abella_first ch || String.contains "0123456789_-/*@+#!~" ch

let abella_clause text =
  String.length text >= 3 && match String.index_from_opt text 1 ':' with
  | Some i when i > 1 && text.[0] = ':' && abella_first text.[1] ->
    String.for_all abella_rest (String.sub text 1 (i - 1))
  | Some _ | None -> false

let vunit raw =
  let text = Bytes.of_string (String.lowercase_ascii raw) in
  let name i = i < Bytes.length text &&
    (alnum (Bytes.get text i) || String.contains "_-" (Bytes.get text i)) in
  let rec check i =
    if i >= Bytes.length text then false else
      let marker =
        if starts text i "vunit:" then
          let pos = advance text ascii_whitespace (i + 6) in
          name (if starts text pos "." then pos + 1 else pos)
        else if starts text i "vunit_pragma" then
          let pos = advance text ascii_whitespace (i + 12) in
          pos > i + 12 && name pos
        else false in
      marker || check (i + 1) in
  check 0

let line_kind lang raw =
  let begins prefix = String.starts_with ~prefix raw in
  let width = if List.mem lang [Smtlib; Pvs; Acl2; Twelf; Tptp; Abella; Beluga] then 1 else 2 in
  let text = String.sub raw width (String.length raw - width) in
  if (lang = Idris && begins "|||") || (List.mem lang [Fstar; Dafny; Quint] && begins "///") then DocLine
  else if lang = Tptp && begins "%$" then LoadBearing
  else if lang = Ada && (begins "--#" || begins "--%") then LoadBearing
  else if (lang = Systemverilog || lang = Vhdl) && vunit text then LoadBearing
  else if (lang = Systemverilog || lang = Vhdl) && synthesis text then LoadBearing
  else if lang = Abella && abella_clause text then LoadBearing
  else if lang = Pvs && begins "%|-" then LoadBearing
  else if lang = Smtlib && List.exists (fun prefix -> String.starts_with ~prefix (String.trim text))
      ["COMMAND-LINE:"; "DISABLE-TESTER:"; "ERROR-SCRUBBER:"; "EXIT:";
       "EXPECT-ERROR:"; "EXPECT:"; "REQUIRES:"; "SCRUBBER:"] then LoadBearing
  else if lang = Tla && List.exists (fun prefix -> String.starts_with ~prefix (String.trim text))
      ["BEGIN TRANSLATION"; "END TRANSLATION"; "@"] then LoadBearing
  else if List.mem (first_word text) ["RUN:"; "CHECK:"; "CHECK-NEXT:"; "CHECK-NOT:"]
  then LoadBearing
  else Line

let lean_guard_follows source last =
  let rec command from =
    let i = advance source ascii_whitespace from in
    let has marker = starts source i marker in
    if has "--" then command (lf_line_end source (i + 2))
    else if has "/-" && not (has "/--" || has "/-!") then
      command (block source i "/-" "-/")
    else
      let marker = "#guard_msgs" in
      let after = i + String.length marker in
      has marker && (after = Bytes.length source || ascii_whitespace (Bytes.get source after)
        || Bytes.get source after = '(' || starts source after "--" || starts source after "/-")
  in
  try command last with Unclosed _ -> false

let rocq_words body =
  String.split_on_char ' ' (String.map (function '\t' -> ' ' | c -> c) body)
  |> List.filter (fun word -> word <> "")

let rocq_printing raw =
  String.length raw > 5 && String.starts_with ~prefix:"(**" raw &&
  (raw.[3] = ' ' || raw.[3] = '\t') &&
  match rocq_words (String.sub raw 3 (String.length raw - 5)) with
  | "printing" :: _ :: _ :: _ | ["remove"; "printing"; _] -> true
  | _ -> false

let rocq_visibility raw =
  let body = String.sub raw 2 (String.length raw - 4) in
  match String.index_opt body ':' with
  | Some i -> rocq_words (String.sub body 0 i) = ["begin"; "details"]
  | None ->
    match rocq_words body with
    | ["begin" | "end"; "hide" | "show" | "details"] -> true
    | _ -> false

let block_kind source lang first last =
  let raw = slice source first last in
  let starts_raw prefix = String.starts_with ~prefix raw in
  match lang with
  | Lean when starts_raw "/--" && lean_guard_follows source last -> LoadBearing
  | Lean when starts_raw "/--" || starts_raw "/-!" -> DocBlock
  | Agda when starts_raw "{-#" -> LoadBearing
  | Agda when starts_raw "{- |" -> DocBlock
  | Tla when List.exists (fun marker -> Option.is_some (seek (Bytes.of_string raw) marker 0))
      ["--algorithm"; "--fair"] -> LoadBearing
  | Tla when String.starts_with ~prefix:"@" (String.trim (String.sub raw 2 (String.length raw - 2))) ->
    LoadBearing
  | Metamath when List.mem (first_word (String.sub raw 2 (String.length raw - 2))) ["$t"; "$j"] ->
    LoadBearing
  | Bmethod when starts_raw "/*@" -> LoadBearing
  | Tptp when starts_raw "/*$" -> LoadBearing
  | Systemverilog | Vhdl when synthesis (String.sub raw 2 (String.length raw - 4)) -> LoadBearing
  | Systemverilog | Vhdl when vunit raw -> LoadBearing
  | Sml when first_word (String.sub raw 2 (String.length raw - 2)) = "#line" -> LoadBearing
  | Isabelle when raw = "(*<*)" || raw = "(*>*)" -> LoadBearing
  | Rocq when rocq_visibility raw || rocq_printing raw -> LoadBearing
  | Rocq | Fstar | Whyml when starts_raw "(**" && not (starts_raw "(***") -> DocBlock
  | Cryptol when starts_raw "/**" && not (starts_raw "/***") -> DocBlock
  | Easycrypt when starts_raw "(*&" || starts_raw "(*^" -> DocBlock
  | Dafny when starts_raw "/**" -> DocBlock
  | _ -> Block

let agda_name_end source first =
  let rec consume i =
    if i = Bytes.length source || String.contains ".;{}()@\"" (Bytes.get source i) then i
    else
      let decoded = Bytes.get_utf_8_uchar source i in
      let last = i + Uchar.utf_decode_length decoded in
      if Uucp.White.is_white_space (Uchar.utf_decode_uchar decoded) then
        if i = first then last else i
      else consume last in
  max (first + 1) (consume first)

let idris_package source emit =
  let length = Bytes.length source and at = Bytes.get source and has = starts source in
  let extended i =
    if i >= length then 0 else
    let u = Bytes.get_utf_8_uchar source i in
    if Uchar.utf_decode_is_valid u && Uchar.to_int (Uchar.utf_decode_uchar u) > 160
    then Uchar.utf_decode_length u else 0 in
  let rec word qualified i =
    if i >= length then i else
    let capital = match at i with
      | 'A'..'Z' -> true
      | _ -> extended i > 0 in
    let rec rest j =
      if j >= length then j else
      match at j with
      | '-' when not (capital || qualified) -> rest (j + 1)
      | '_' | '\'' -> rest (j + 1)
      | c when alnum c -> rest (j + 1)
      | '.' when capital -> word true (j + 1)
      | _ -> let width = extended j in if width = 0 then j else rest (j + width) in
    match at i with
    | 'a'..'z' | 'A'..'Z' | '_' -> rest (i + 1)
    | _ when capital -> rest (i + extended i)
    | _ -> if qualified then i else i + 1 in
  let rec walk i =
    if i < length then
      if has i "--" then
        let last = lf_line_end source i in emit Line i last; walk last
      else if has i "{-" then
        let last = block ~lang:Idris source i "{-" "-}" in emit Block i last; walk last
      else if at i = '"' then walk (escaped_quote source i)
      else walk (word false i)
  in walk (byte_order_mark_width source)

let idris_backend_end source first =
  let rec spaces i =
    if starts source i "\194\160" then spaces (i + 2)
    else if i < Bytes.length source &&
      (match Bytes.get source i with ' ' | '\t'..'\r' -> true | _ -> false)
    then spaces (i + 1)
    else i in
  let name = spaces (first + 3) in
  let finish = advance source alnum name in
  let opening = spaces finish in
  if name > first + 3 && finish > name && starts source opening "{" then
    through ~error:Uncertain source first (opening + 1) "}"
  else lf_line_end source first

let idris_symbol_end source first =
  if List.exists (starts source first) ["[<"; "[>"; "[|"; "@{"; "`{"] then first + 2
  else
    let symbol = String.contains ":!#$%&*+./<=>?@\\^|-~" in
    max (first + 1) (advance source symbol first)

let rec idris_string source depth first =
  if depth > 48 then fail Uncertain first;
  let at = advance source ((=) '#') first in
  if not (starts source at "\"") then idris_symbol_end source first
  else
    let multiple = starts source at "\"\"\"" &&
      String.trim (slice source (at + 3) (line_end source (at + 3))) = "" in
    let hashes = slice source first at in
    let escape = "\\" ^ hashes in
    let close = (if multiple then "\"\"\"" else "\"") ^ hashes in
    let rec read i =
      if i >= Bytes.length source then fail Literal first
      else if starts source i close then i + String.length close
      else if starts source i escape then
        let next = i + String.length escape in
        read (if starts source next "{" then idris_expression source depth next else next + 1)
      else if not multiple && String.contains "\r\n" (Bytes.get source i) then fail Literal first
      else read (i + 1)
    in read (at + (if multiple then 3 else 1))

and idris_expression source depth first =
  let rec step i level =
    if i >= Bytes.length source then fail Uncertain first
    else match Bytes.get source i with
      | '{' when starts source i "{-" ->
        step (block ~lang:Idris source i "{-" "-}") level
      | ('@' | '`') when starts source (i + 1) "{" -> step (i + 2) (level + 1)
      | '{' -> step (i + 1) (level + 1)
      | '}' -> if level = 1 then i + 1 else step (i + 1) (level - 1)
      | '"' | '#' -> step (idris_string source (depth + 1) i) level
      | '\'' -> step (Option.value (character source i) ~default:(i + 1)) level
      | '-' when starts source i "--" -> step (lf_line_end source i) level
      | _ -> step (idris_symbol_end source i) level
  in step (first + 1) 1

let cartouche source first =
  let rec read depth i =
    if i >= Bytes.length source then fail Literal first
    else if starts source i "‹" then read (depth + 1) (i + String.length "‹")
    else if starts source i "\\<open>" then read (depth + 1) (i + 7)
    else if starts source i "›" then close depth (i + String.length "›")
    else if starts source i "\\<close>" then close depth (i + 8)
    else read depth (i + 1)
  and close depth i = if depth = 1 then i else read (depth - 1) i in
  read 0 first

let metamath source emit first =
  let rec tokens inside i =
    let pos = advance source ascii_whitespace i in
    if pos >= Bytes.length source then Option.iter (fail Comment) inside
    else
      let last = advance source (fun ch -> not (ascii_whitespace ch)) pos in
      match inside, slice source pos last with
      | None, "$(" -> tokens (Some pos) last
      | Some first, "$)" ->
        emit (block_kind source Metamath first last) first last;
        tokens None last
      | _ -> tokens inside last
  in tokens None first

let dedukti_pragma source first =
  let builtin = List.exists (starts source (first + 1))
      ["NAME"; "CHECK"; "ASSERT"; "REQUIRE"; "GDT"; "EVAL"; "INFER"; "PRINT"] in
  let rec finish i =
    if i = Bytes.length source then fail Uncertain first
    else if Bytes.get source i = '.' &&
            (i + 1 = Bytes.length source || String.contains " \t\r\n" (Bytes.get source (i + 1)))
    then i + 1
    else finish (i + 1) in
  if builtin then first + 1 else finish (first + 1)

let psl_scanner source =
  let next = ref None and level = ref 0 in
  fun first last ->
    let resume = !next = Some first in
    let body = slice source (first + 2) last in
    if not resume && String.lowercase_ascii (first_word body) <> "psl" then false
    else begin
      if not resume then level := 0;
      let quoted = ref false and ended = ref false in
      String.iter (function
        | '"' -> quoted := not !quoted
        | _ when !quoted -> ()
        | '{' -> incr level
        | '}' -> level := max 0 (!level - 1)
        | ';' when !level = 0 -> ended := true
        | c -> if not (ascii_whitespace c) then ended := false) body;
      next := (if !ended || last = Bytes.length source then None
        else Some (advance source (function '\t' | ' ' -> true | _ -> false)
          (consume_newline source last)));
      true
    end

let dimacs source emit =
  let rec record pos =
    let i = advance source ascii_whitespace pos in
    if i < Bytes.length source then begin
      let last = line_end source i in
      if starts source i "c" then begin
        let body = slice source (i + 1) last in
        let fields = String.map (fun ch -> if ascii_whitespace ch then ' ' else ch) body
          |> String.split_on_char ' ' |> List.filter ((<>) "") in
        let protected = match fields with
          | "ind" :: _
          | "p" :: ("weight" | "show" | "optshow") :: _
          | "t" :: ("pmc" | "wmc" | "mc" | "wpmc" | "pwmc") :: _
          | "MUST" :: "MULTIPLY" :: "BY" :: _ -> true
          | _ -> false in
        emit (if protected then LoadBearing else Line) i last
      end;
      record last
    end in
  record

let scan source lang emit =
  let psl = psl_scanner source in
  let size = Bytes.length source and at = Bytes.get source and has = starts source in
  let first = byte_order_mark_width source in
  let first = if has first "#!" then begin
    let last = line_end source first in
    emit Shebang first last;
    last
  end else first in
  let begins_line i = match lang, at i with
    | (Lean | Agda | Idris | Alloy | Nusmv | Ada | Vhdl), '-' -> has i "--"
    | (Pvs | Tptp | Abella), '%' | (Smtlib | Acl2), ';' -> true
    | Mizar, ':' -> has i "::"
    | Beluga, '%' -> not (has i "%{")
    | Twelf, '%' -> i + 1 = size || ascii_whitespace (at (i + 1))
        || at (i + 1) = '%' || at (i + 1) = '\011'
    | Idris, '|' -> has i "|||"
    | (Fstar | Dafny | Boogie | Viper | Quint | Alloy | Promela | Systemverilog
      | Cryptol | Saw | Lambdapi | Tamarin | Prism | Bmethod), '/' -> has i "//"
    | Tla, '\\' -> has i "\\*"
    | _ -> false in
  let region = match lang with
    | Lean -> Some ("/-", "-/", true)
    | Agda | Idris -> Some ("{-", "-}", true)
    | Rocq | Isabelle | Sml | Fstar | Whyml | Tla | Easycrypt
      | Proverif -> Some ("(*", "*)", true)
    | Dafny | Boogie | Cryptol | Saw | Lambdapi | Abella
      | Tamarin -> Some ("/*", "*/", true)
    | Viper | Quint | Alloy | Tptp | Promela | Systemverilog
      | Bmethod | Vhdl -> Some ("/*", "*/", false)
    | Acl2 -> Some ("#|", "|#", true)
    | Dedukti -> Some ("(;", ";)", true)
    | Twelf | Beluga -> Some ("%{", "}%", true)
    | _ -> None in
  let token i =
    match lang, at i with
    | (Tptp | Tamarin), ('\'' | '"') -> escaped_quote source i
    | Systemverilog, '\\' -> advance source (fun ch -> not (ascii_whitespace ch)) i
    | Dedukti, '#' -> dedukti_pragma source i
    | (Dedukti | Lambdapi), _ when has i "{|" -> through source i (i + 2) "|}"
    | Abella, c when abella_first c -> advance source abella_rest i
    | Twelf, _ when has i "%." -> size
    | (Viper | Quint | Lambdapi | Abella | Prism), '"' -> through source i (i + 1) "\""
    | Bmethod, _ when has i "'''" || has i "```" ->
      escaped_region source i (Bytes.sub_string source i 3)
    | Bmethod, '`' -> escaped_quote source i
    | Dafny, _ when has i "@\"" -> repeated_quote source (i + 1)
    | Whyml, _ when has i "(*)" -> i + 3
    | Fstar, _ when has i "#lang-" -> size
    | Fstar, _ when has i "```" -> through source i (i + 3) "```"
    | Lean, '"' -> lean_string source i
    | Idris, '%' when has i "%cg" -> idris_backend_end source i
    | Idris, ('"' | '#') -> idris_string source 0 i
    | Sml, _ when has i "“" -> through source i (i + String.length "“") "”"
    | Sml, _ when has i "‘" -> through source i (i + String.length "‘") "’"
    | Sml, _ when has i "``" -> through source i (i + String.length "``") "``"
    | Sml, _ when has i "`" -> through source i (i + String.length "`") "`"
    | Tamarin, _ when has i "{*" -> escaped_region source i "*}"
    | Isabelle, _ when has i "{*" -> through source i (i + 2) "*}"
    | Isabelle, _ when has i "‹" || has i "\\<open>" -> cartouche source i
    | Isabelle, ('"' | '`')
    | (Agda | Sml | Fstar | Whyml | Dafny | Boogie | Tla | Alloy
      | Pvs | Nusmv | Promela | Systemverilog | Cryptol | Saw | Dedukti
      | Beluga | Easycrypt | Proverif | Bmethod), '"' ->
      escaped_quote source i
    | Agda, '\'' ->
      (match character source i with Some stop -> stop | None -> fail Literal i)
    | Vhdl, '\'' when has i "'\"'" || has i "'\\'" -> i + 3
    | (Lean | Idris | Fstar | Dafny | Promela | Ada | Cryptol | Saw), '\'' ->
      Option.value (character source i) ~default:(i + 1)
    | Acl2, '#' when has i "#\\" -> min size (i + 3)
    | Acl2, '\\' -> min size (i + 2)
    | Acl2, ('|' | '"') -> escaped_quote source i
    | Smtlib, '|' -> through source i (i + 1) "|"
    | (Rocq | Smtlib | Ada | Vhdl), '"' | Vhdl, '\\' -> repeated_quote source i
    | Beluga, _ when has i "%{{" ->
      let stop = block source i "%{{" "}}%" in
      emit DocBlock i stop;
      stop
    | _ when begins_line i ->
      let last = match lang with
        | Lean | Idris -> lf_line_end source i
        | Agda -> agda_line_end source i
        | _ -> line_end source i in
      let kind = if lang = Vhdl && psl i last then LoadBearing
        else line_kind lang (slice source i last) in
      emit kind i last;
      last
    | _ ->
      match region with
      | Some (left, right, nested) when has i left ->
        let last = block ~lang ~nested source i left right in
        emit (block_kind source lang i last) i last;
        last
      | _ when lang = Lean -> lean_word source i
      | _ when lang = Agda -> agda_name_end source i
      | _ when lang = Idris -> idris_symbol_end source i
      | _ -> i + 1 in
  let rec walk i = if i < size then walk (token i) in
  match lang with
  | Dimacs -> dimacs source emit first
  | Metamath -> metamath source emit first
  | _ -> walk first
