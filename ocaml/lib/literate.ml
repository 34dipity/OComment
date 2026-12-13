open Syntax
open Lexeme

let applies language dialect =
  match language, dialect with
  | Haskell, LiterateHaskell
  | Cryptol, CryptolTex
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
            fence := Some (pos, keep, fun s -> String.lowercase_ascii s = close)
          end
        end else if dialect = IdrisTypst && text = "/* idris" then fence := Some (pos, true, (=) "*/")
        else if dialect = IdrisMarkdown && text = "<!-- idris" then fence := Some (pos, true, (=) "-->")
        else if ticks then begin
          let label = first_word (String.sub text width (n - width)) in
          let keep = if idris then label = "idris" || label = "idris2"
            else label = "" || label = "agda" in
          let ends line = String.length line >= 3 && String.for_all ((=) text.[0]) line in
          fence := Some (pos, keep, ends)
        end;
        hide pos finish in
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
        if dialect = AgdaRst then (rst pos finish; lines next None)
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
