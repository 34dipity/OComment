open Syntax
open Lexeme

let applies language dialect =
  match language, dialect with
  | Haskell, LiterateHaskell
  | Agda, (LiterateAgda | AgdaMarkdown)
  | Idris, LiterateIdris -> true
  | _ -> false

let agda_tex_opens line =
  let rec seek i =
    if i >= Bytes.length line then false
    else match Bytes.get line i with
      | '%' -> false
      | '\\' -> starts line i "\\begin{code}" || seek (i + 2)
      | _ -> seek (i + 1) in
  seek 0

let ghc_line_end code start =
  match Bytes.index_from_opt code start '\n' with
  | Some i when i > start && Bytes.get code (i - 1) = '\r' -> i - 1
  | Some i -> i
  | None -> Bytes.length code

let project source dialect =
  if not (List.mem dialect [LiterateHaskell; LiterateAgda; LiterateIdris; AgdaMarkdown]) then Ok (source, Bytes.empty)
  else
    let code = Bytes.copy source and mask = Bytes.make (Bytes.length source) '\000' in
    let hide start finish =
      Bytes.fill code start (finish - start) ' ';
      Bytes.fill mask start (finish - start) '\001' in
    let fence = ref None in
    let markup pos finish =
      let line = String.trim (slice source pos finish) in
      let rec ticks i =
        if i < String.length line && line.[i] = '`' then ticks (i + 1) else i in
      let width = ticks 0 in
      match !fence with
      | Some _ when width >= 3 && width = String.length line ->
        fence := None; hide pos finish
      | Some (_, keep) -> if not keep then hide pos finish
      | None ->
        if width >= 3 then begin
          let label = first_word (String.sub line width (String.length line - width)) in
          fence := Some (pos, label = "" || label = "agda")
        end;
        hide pos finish in
    let rec lines pos latex =
      if pos >= Bytes.length source then
        match latex, !fence with
        | None, None -> Ok (code,mask)
        | Some start, _ | _, Some (start,_) -> Error start
      else
        let finish =
          if dialect = LiterateHaskell then ghc_line_end source pos
          else line_end source pos in
        let next = consume_newline source finish in
        if dialect = AgdaMarkdown then (markup pos finish; lines next None)
        else if dialect = LiterateAgda then begin
          let first = advance source (function ' ' | '\t' -> true | _ -> false) pos in
          match latex with
          | None ->
            hide pos finish;
            let opens = agda_tex_opens (Bytes.sub source pos (finish - pos)) in
            lines next (if opens then Some pos else None)
          | Some _ when starts source first "\\end{code}" -> hide pos finish; lines next None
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
            hide pos (if Bytes.get source pos = '>' then pos + 1 else finish);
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
