open Syntax
open Lexeme

let applies language dialect =
  match language, dialect with
  | Haskell, LiterateHaskell
  | Cryptol, (CryptolTex | CryptolRst | CryptolMarkdown)
  | Agda, (LiterateAgda | AgdaMarkdown | AgdaTypst | AgdaOrg | AgdaRst | AgdaForester)
  | Idris, (LiterateIdris | IdrisMarkdown | IdrisTypst | IdrisOrg | IdrisTex) -> true
  | _ -> false

let agda_opens marker line =
  let rec seek i =
    if i >= Bytes.length line then false
    else match Bytes.get line i with
      | '%' -> false
      | '\\' -> starts line i marker || seek (i + 2)
      | _ -> seek (i + 1) in
  seek 0

let agda_markup text =
  if String.contains text '\011' then
    String.trim (String.map (function '\011' -> ' ' | c -> c) text)
  else text

let normalize_space line =
  let out = Buffer.create (String.length line) in
  let rec fold i =
    if i = String.length line then Buffer.contents out else
      let decoded = String.get_utf_8_uchar line i in
      let width = Uchar.utf_decode_length decoded in
      if Uucp.White.is_white_space (Uchar.utf_decode_uchar decoded) then
        Buffer.add_char out ' '
      else Buffer.add_substring out line i width;
      fold (i + width) in
  fold 0

let cryptol_rst () =
  let state = ref `Prose in
  fun line ->
    if not (String.is_valid_utf_8 line) then (state := `Prose; false) else
    let text = normalize_space line in
    match !state with
    | `Options ->
      if String.trim text = "" then state := `Code;
      false
    | `Code when text = "" || text.[0] = ' ' -> true
    | _ ->
      let parts = String.split_on_char ' ' text |> List.filter ((<>) "") in
      state := (match parts with
        | [".."; ("sourcecode::" | "code-block::"); "cryptol"] -> `Options
        | _ -> `Prose);
      false

let project source dialect =
  if not (applies Haskell dialect || applies Agda dialect || applies Idris dialect
          || applies Cryptol dialect)
  then Ok (source, Bytes.empty)
  else
    let code = Bytes.copy source and mask = Bytes.make (Bytes.length source) '\000' in
    let hide start finish =
      Bytes.fill code start (finish - start) ' ';
      Bytes.fill mask start (finish - start) '\001' in
    let fence = ref None in
    let markdown = ref `Blank in
    let cryptol_markdown pos finish =
      let line = slice source pos finish in
      let after c start = advance source ((=) c) start in
      let first = after ' ' pos in
      let ticks = after '`' first in
      let width = ticks - first in
      let indented = first - pos >= 4 || starts source pos "\t" in
      match !fence with
      | Some (_, keep, closes) ->
        if closes line then (fence := None; markdown := `Text; hide pos finish)
        else if not keep then hide pos finish
      | None when !markdown = `Code && indented -> ()
      | None when width >= 3 && not (String.contains_from line (ticks - pos) '`') ->
        let info = String.trim (normalize_space (slice source ticks finish)) in
        let closes raw =
          let text = String.trim raw in
          String.for_all (function ' ' | '`' -> true | _ -> false) raw &&
          String.length text >= width && String.for_all ((=) '`') text in
        fence := Some (pos, info = "" || info = "cryptol", closes);
        hide pos finish
      | None when !markdown = `Blank && indented -> markdown := `Code
      | None ->
        markdown := (if String.trim (normalize_space line) = "" then `Blank else `Text);
        hide pos finish in
    let idris_line pos finish prefix =
      let after = pos + String.length prefix in
      if after >= finish || not (starts source pos prefix) then hide pos finish
      else if starts source after "\xc2\xa0" then hide pos (after + 2)
      else match Bytes.get source after with
        | ' ' | '\t' | '\011' | '\012' -> hide pos (after + 1)
        | _ -> hide pos finish in
    let idris_markers = match dialect with
      | IdrisTex -> ["\\begin{code}", "\\end{code}"; "\\begin{hidden}", "\\end{hidden}"]
      | IdrisOrg -> [
          "#+BEGIN_SRC idris", "#+END_SRC"; "#+begin_src idris", "#+end_src";
          "#+BEGIN_COMMENT idris", "#+END_COMMENT"; "#+begin_comment idris", "#+end_comment"]
      | IdrisMarkdown -> ["```idris", "```"; "~~~idris", "~~~"; "<!-- idris", "-->"]
      | IdrisTypst -> ["```idris", "```"; "/* idris", "*/"]
      | _ -> [] in
    let exhausted = ref [] in
    let has_closer finish close =
      if List.mem close !exhausted then false
      else if Option.is_some (seek source close finish) then true
      else (exhausted := close :: !exhausted; false) in
    let markup pos finish =
      let text = String.trim (slice source pos finish) in
      match !fence with
      | Some (_, _, ends) when ends text ->
        fence := None; hide pos finish
      | Some (_, keep, _) -> if not keep then hide pos finish
      | None when dialect = IdrisOrg && starts source pos "#+IDRIS:" ->
        idris_line pos finish "#+IDRIS:"
      | None ->
        if idris_markers <> [] then begin
          let matches (prefix, close) =
            starts source pos prefix && has_closer finish close in
          Option.iter (fun (_, close) ->
            let ends line = Option.is_some (seek (Bytes.unsafe_of_string line) close 0) in
            fence := Some (pos, true, ends)
          ) (List.find_opt matches idris_markers)
        end else if dialect = AgdaOrg then begin
          let header = Bytes.of_string (String.lowercase_ascii (agda_markup text)) in
          let marker = "#+begin_src agda2" in
          let rec opens start = match seek header marker start with
            | None -> false
            | Some at ->
              let after = at + String.length marker in
              after = Bytes.length header || ascii_whitespace (Bytes.get header after) || opens after in
          if opens 0 then begin
            let ends line = String.starts_with ~prefix:"#+end_src" (String.lowercase_ascii (agda_markup line)) in
            fence := Some (pos, true, ends)
          end
        end else begin
          let text = agda_markup text in
          let code = String.ends_with ~suffix:"```agda" text || String.ends_with ~suffix:"```" text in
          let foreign =
            String.starts_with ~prefix:"```" text &&
            String.for_all (fun c -> alnum c || c = '-')
              (String.sub text 3 (String.length text - 3)) in
          if code || foreign then
            fence := Some (pos, code, fun line -> agda_markup line = "```")
        end;
        hide pos finish in
    let include_rst = cryptol_rst () in
    let rst_prefix = ref None in
    let rst pos finish =
      let raw = slice source pos finish in
      let text = agda_markup (String.trim raw) in
      let margin = advance source (function ' ' | '\t' -> true | _ -> false) pos - pos in
      match !rst_prefix with
      | _ when String.trim (normalize_space text) = "" -> ()
      | Some prefix when margin > 0 && String.starts_with ~prefix raw ->
        if prefix = "" then rst_prefix := Some (String.sub raw 0 margin)
      | _ ->
        rst_prefix := (if first_word text <> ".." && String.ends_with ~suffix:"::" text
          then Some "" else None);
        hide pos finish in
    let agda = applies Agda dialect in
    let rec lines pos latex =
      if pos >= Bytes.length source then
        match latex, !fence with
        | None, None -> Ok (code,mask)
        | Some start, _ | _, Some (start,_,_) -> Error start
      else
        let finish =
          if agda then agda_line_end source pos
          else if dialect = LiterateHaskell then lf_line_end source pos
          else line_end source pos in
        if applies Idris dialect && starts source finish "\r" && not (starts source finish "\r\n")
        then Bytes.set code finish '\n';
        let next = match non_ascii_line_break_width source finish with
          | Some width when agda -> finish + width
          | _ -> consume_newline source finish in
        if dialect = CryptolMarkdown then (cryptol_markdown pos finish; lines next None)
        else if dialect = CryptolRst then begin
          let line = slice source pos finish in
          if not (include_rst line) then hide pos finish;
          lines next None
        end else if dialect = AgdaRst then (rst pos finish; lines next None)
        else if List.mem dialect [AgdaMarkdown; IdrisMarkdown; AgdaTypst; IdrisTypst; AgdaOrg; IdrisOrg; IdrisTex] then (markup pos finish; lines next None)
        else if dialect = LiterateAgda || dialect = AgdaForester then begin
          let left, right = if dialect = AgdaForester then "\\agda{", "}"
            else "\\begin{code}", "\\end{code}" in
          let first = advance source (function ' ' | '\t' -> true | _ -> false) pos in
          match latex with
          | None ->
            hide pos finish;
            let opens = agda_opens left (Bytes.sub source pos (finish - pos)) in
            lines next (if opens then Some pos else None)
          | Some _ when starts source first right -> hide pos finish; lines next None
          | Some _ -> lines next latex
        end else if dialect = LiterateIdris then begin
          idris_line pos finish (if starts source pos ">" then ">" else "<");
          lines next None
        end else if starts source pos "\\begin{code}" then
          if Option.is_some latex then Error pos
          else (hide pos finish; lines next (Some pos))
        else if starts source pos "\\end{code}" then
          if Option.is_none latex then Error pos
          else (hide pos finish; lines next None)
        else begin
          if Option.is_none latex then
            hide pos (if dialect = LiterateHaskell && Bytes.get source pos = '>' then pos + 1 else finish);
          lines next latex
        end
    in lines (byte_order_mark_width source) None

let gaps mask start finish =
  let hidden i = Bytes.get mask i = '\001' in
  let rec gaps acc i =
    if i >= finish then List.rev acc
    else if not (hidden i) then gaps acc (i + 1)
    else
      let rec next j = if j < finish && hidden j then next (j + 1) else j in
      let j = next (i + 1) in
      gaps ({ start = i - start; finish = j - start } :: acc) j in
  if Bytes.length mask = 0 then [] else gaps [] start
