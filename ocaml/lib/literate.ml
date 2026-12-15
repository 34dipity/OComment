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

let ghc_line_end code start =
  match Bytes.index_from_opt code start '\n' with
  | Some i when i > start && Bytes.get code (i - 1) = '\r' -> i - 1
  | Some i -> i
  | None -> Bytes.length code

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
    let markup pos finish =
      let text = String.trim (slice source pos finish) in
      let n = String.length text in
      let idris = dialect = IdrisMarkdown || dialect = IdrisTypst in
      let rec count i = if i < n && text.[i] = text.[0] then count (i + 1) else i in
      let width = count 0 in
      let ticks = width >= 3 && (text.[0] = '`' || (dialect = IdrisMarkdown && text.[0] = '~')) in
      match !fence with
      | Some (_, _, ends) when ends text ->
        fence := None; hide pos finish
      | Some (_, keep, _) -> if not keep then hide pos finish
      | None when (idris || dialect = IdrisTex || dialect = IdrisOrg) &&
                  not (starts source pos text) -> hide pos finish
      | None ->
        if dialect = IdrisTex then begin
          match text with
          | "\\begin{code}" -> fence := Some (pos, true, (=) "\\end{code}")
          | "\\begin{hidden}" -> fence := Some (pos, true, (=) "\\end{hidden}")
          | _ -> ()
        end else if dialect = AgdaOrg || dialect = IdrisOrg then begin
          let header = String.lowercase_ascii text in
          let command = first_word header in
          if command = "#+begin_src" || (dialect = IdrisOrg && command = "#+begin_comment")
          then begin
            let at = String.length command in
            let label = String.trim (String.sub header at (n - at)) in
            let keep = if dialect = AgdaOrg then first_word label = "agda2"
              else label = "idris" || label = "idris2" in
            let close = if command = "#+begin_src" then "#+end_src" else "#+end_comment" in
            let ends s =
              let line = String.lowercase_ascii s in
              if dialect = AgdaOrg then String.starts_with ~prefix:close line
              else line = close in
            fence := Some (pos, keep, ends)
          end
        end else if dialect = IdrisTypst && text = "/* idris" then fence := Some (pos, true, (=) "*/")
        else if dialect = IdrisMarkdown && text = "<!-- idris" then fence := Some (pos, true, (=) "-->")
        else if ticks then begin
          let label = String.sub text width (n - width) in
          let keep = if idris then List.mem (first_word label) ["idris"; "idris2"]
            else label = "" || label = "agda" in
          let ends line = String.length line >= 3 && String.for_all ((=) text.[0]) line in
          fence := Some (pos, keep, ends)
        end;
        hide pos finish in
    let include_rst = cryptol_rst () in
    let rst_prefix = ref None in
    let rst pos finish =
      let raw = slice source pos finish in
      let text = String.trim raw in
      let margin = advance source (function ' ' | '\t' -> true | _ -> false) pos - pos in
      match !rst_prefix with
      | _ when text = "" -> ()
      | Some prefix when margin > 0 && String.starts_with ~prefix raw ->
        if prefix = "" then rst_prefix := Some (String.sub raw 0 margin)
      | _ ->
        rst_prefix := (if first_word text <> ".." && String.ends_with ~suffix:"::" text
          then Some "" else None);
        hide pos finish in
    let rec lines pos latex =
      if pos >= Bytes.length source then
        match latex, !fence with
        | None, None -> Ok (code,mask)
        | Some start, _ | _, Some (start,_,_) -> Error start
      else
        let finish =
          if dialect = LiterateHaskell then ghc_line_end source pos
          else line_end source pos in
        let next = consume_newline source finish in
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
          hide pos (if starts source pos ">" || starts source pos "<" then pos + 1 else finish);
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
