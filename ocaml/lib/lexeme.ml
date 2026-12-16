let starts source index token =
  let source_length = Bytes.length source and token_length = String.length token in
  index >= 0 && index + token_length <= source_length &&
  let rec loop offset = offset = token_length ||
    (Bytes.get source (index + offset) = String.get token offset && loop (offset + 1)) in
  loop 0

let lf_line_end code start =
  match Bytes.index_from_opt code start '\n' with
  | Some i when i > start && Bytes.get code (i - 1) = '\r' -> i - 1
  | Some i -> i
  | None -> Bytes.length code

let line_end source index =
  let rec loop cursor =
    if cursor >= Bytes.length source then cursor else
    match Bytes.get source cursor with '\r' | '\n' -> cursor | _ -> loop (cursor + 1)
  in loop index

let ascii_whitespace = function
  | ' ' | '\t' | '\n' | '\r' | '\012' -> true
  | _ -> false

let byte_order_mark_width source = if starts source 0 "\xef\xbb\xbf" then 3 else 0

let non_ascii_line_break_width source index =
  let length = Bytes.length source in
  if index + 1 < length && Bytes.get source index = '\xc2'
     && Bytes.get source (index + 1) = '\x85' then Some 2
  else if index + 2 < length && Bytes.get source index = '\xe2'
          && Bytes.get source (index + 1) = '\x80'
          && (Bytes.get source (index + 2) = '\xa8'
              || Bytes.get source (index + 2) = '\xa9') then Some 3
  else None

let agda_line_end source index =
  let rec loop i =
    if i >= Bytes.length source then i
    else match Bytes.get source i with
      | '\r' | '\n' | '\012' -> i
      | _ when Option.is_some (non_ascii_line_break_width source i) -> i
      | _ -> loop (i + 1)
  in loop index

let consume_newline source index =
  if starts source index "\r\n" then index + 2 else index + 1

type failure = Literal | Comment | Here | Uncertain
exception Unclosed of failure * int

let reason = function
  | Here -> "unterminated-heredoc", "unterminated here-document"
  | Uncertain -> "lexical-ambiguity", "uncertain source boundary"
  | Comment -> "unterminated-comment", "unterminated block comment"
  | Literal -> "unterminated-string", "unterminated quoted literal"

let fail kind start = raise (Unclosed (kind, start))

let slice source first last = Bytes.sub_string source first (last - first)
let rec advance source test i =
  if i < Bytes.length source && test (Bytes.get source i) then advance source test (i + 1)
  else i

let first_word ?(space = ascii_whitespace) text =
  let rec after i =
    if i = String.length text || not (space text.[i]) then i else after (i + 1) in
  let rec finish i =
    if i = String.length text || space text.[i] then i else finish (i + 1) in
  let i = after 0 in
  String.sub text i (finish i - i)

let rec seek source token pos =
  if pos + String.length token > Bytes.length source then None
  else if starts source pos token then Some pos
  else seek source token (pos + 1)

let through ?(error=Literal) source first pos token =
  match seek source token pos with
  | None -> fail error first
  | Some final -> final + String.length token

let alnum = function
  | '0'..'9' | 'A'..'Z' | 'a'..'z' -> true
  | _ -> false

let character source first =
  let n = Bytes.length source in
  let start = first + 1 in
  if start >= n then None
  else
    let stop = match Bytes.get source start with
      | '\\' when start + 1 < n ->
        let c = Bytes.get source (start + 1) in
        if alnum c then advance source alnum (start + 1)
        else start + (if c = '^' then 3 else 2)
      | _ ->
        let u = Bytes.get_utf_8_uchar source start in
        start + (if Uchar.utf_decode_is_valid u then Uchar.utf_decode_length u else 1) in
    if starts source stop "'" then Some (stop + 1) else None

let lean_raw source first =
  let q = advance source ((=) '#') (first + 1) in
  if not (starts source q "\"") then None
  else Some (through source first (q + 1) ("\"" ^ String.make (q - first - 1) '#'))

let lean_letter n =
  let within lo hi = n >= lo && n <= hi in
  n = Char.code '_' || within (Char.code 'a') (Char.code 'z') ||
  within (Char.code 'A') (Char.code 'Z') ||
  (within 0x00c0 0x017f && n <> 0x00d7 && n <> 0x00f7) ||
  (within 0x391 0x3a9 && n <> 0x3a0 && n <> 0x3a3) ||
  (within 0x3b1 0x3fb && n <> 0x3bb) ||
  within 0x1f00 0x1ffe || within 0x2100 0x214f || within 0x1d49c 0x1d59f

let lean_name_char n =
  let in_range a b = n >= a && n <= b in
  lean_letter n || in_range (Char.code '0') (Char.code '9') ||
  n = Char.code '\'' || n = Char.code '!' || n = Char.code '?' ||
  in_range 0x2080 0x2089 || in_range 0x2090 0x209c ||
  in_range 0x1d62 0x1d6a || n = 0x2c7c

let lean_word source first =
  let length = Bytes.length source in
  let rec component i =
    if i >= length then i
    else if starts source i "«" then
      suffix (through source i (i + String.length "«") "»")
    else scan i true
  and scan i initial =
    if i = length then i else
    let code = Bytes.get_utf_8_uchar source i in
    let scalar = Uchar.to_int (Uchar.utf_decode_uchar code) in
    let belongs = if initial then lean_letter else lean_name_char in
    if belongs scalar then
      scan (i + Uchar.utf_decode_length code) false
    else if initial then i else suffix i
  and suffix i =
    if i < length && Bytes.get source i = '.' then component (i + 1) else i in
  match if Bytes.get source first = 'r' then lean_raw source first else None with
  | Some stop -> stop
  | None -> max (first + 1) (component first)

let escaped_region source first close =
  let width = String.length close in
  let rec step pos =
    if pos >= Bytes.length source then fail Literal first
    else if starts source pos close then pos + width
    else if Bytes.get source pos = '\\' then step (pos + 2)
    else step (pos + 1)
  in step (first + width)

let escaped_quote source first =
  escaped_region source first (String.make 1 (Bytes.get source first))

let repeated_quote source first =
  let rec step i =
    if i >= Bytes.length source then fail Literal first
    else if Bytes.get source i <> Bytes.get source first then step (i + 1)
    else if i + 1 < Bytes.length source && Bytes.get source (i + 1) = Bytes.get source first
    then step (i + 2)
    else i + 1
  in step (first + 1)

let block ?(nested=true) ?lang source first left right =
  let idris = lang = Some Syntax.Idris in
  let rec skip level i =
    if i >= Bytes.length source then fail Comment first
    else if starts source i right then
      let after = i + String.length right in
      if level = 1 then after else skip (level - 1) after
    else if lang = Some Syntax.Whyml && starts source i "(*)" then skip level (i + 3)
    else if nested && starts source i left then skip (level + 1) (i + String.length left)
    else if idris && starts source i "--" then
      let after = advance source ((=) '-') i in
      skip level (if starts source after "}" then after - 1 else lf_line_end source after)
    else if idris && Bytes.get source i = '\'' then
      skip level (Option.value (character source i) ~default:(i + 1))
    else if (lang = Some Syntax.Rocq || idris) && Bytes.get source i = '"' then
      let read = if idris then escaped_quote else repeated_quote in
      let after = try read source i with Unclosed _ -> fail Comment first in
      skip level after
    else skip level (i + 1)
  in skip 1 (first + String.length left)

let lean_string source first =
  let size = Bytes.length source and at = Bytes.get source and has = starts source in
  let rec quoted depth from =
    if depth > 48 then fail Uncertain from;
    let rec before i =
      if i > 0 && ascii_whitespace (at (i - 1)) then before (i - 1) else i in
    let boundary = before from in
    let argument = boundary > 0 &&
      match at (boundary - 1) with
      | '/' -> has (boundary - 2) "-/"
      | '_' | '?' | '\'' | ']' | ')' | '}' -> true
      | ch -> alnum ch || Char.code ch >= 128 in
    let rec literal i =
      if i >= size then fail Literal from
      else match at i with
        | '"' -> i + 1
        | '\\' -> literal (i + 2)
        | '{' -> literal (term depth i)
        | _ -> literal (i + 1)
    in
    if boundary > 0 && at (boundary - 1) = '!' then begin
      let required =
        boundary >= 2 && String.contains "sfm" (at (boundary - 2)) &&
        (boundary = 2 ||
         let prior = Char.code (at (boundary - 3)) in prior < 128 && not (lean_name_char prior)) in
      try literal (from + 1) with
      | Unclosed _ as error when not required ->
        (try escaped_quote source from with Unclosed _ -> raise error)
    end
    else if depth > 0 || not argument then escaped_quote source from
    else try literal (from + 1) with Unclosed _ -> escaped_quote source from
  and term depth from =
    let rec next balance i =
      if i >= size then fail Uncertain from
      else if at i = '{' then next (balance + 1) (i + 1)
      else if at i = '}' then
        if balance = 1 then i + 1 else next (balance - 1) (i + 1)
      else
        let after = match at i with
          | '/' when has i "/-" -> block source i "/-" "-/"
          | '\'' -> Option.value (character source i) ~default:(i + 1)
          | '"' -> quoted (depth + 1) i
          | '-' when has i "--" -> lf_line_end source i
          | _ -> lean_word source i in
        next balance after
    in next 1 (from + 1)
  in quoted 0 first

type heredoc = { operator : int; delimiter : bytes; strip_tabs : bool }

let argument_space source i =
  let ch = Bytes.get_utf_8_uchar source i in
  if Uucp.White.is_white_space (Uchar.utf_decode_uchar ch)
  then Uchar.utf_decode_length ch else 0

let parse_heredoc ?(syntax = `Shell) source index =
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
          if in_double && not (String.contains "$\"\\" value ||
            (syntax = `Shell && value = '`'))
          then Buffer.add_char delimiter '\\';
          Buffer.add_char delimiter value
        end;
        cursor := !cursor + 2
      end
    end in
  while !cursor < Bytes.length source && not !invalid &&
    (match !quote with
    | Some _ -> true
    | None -> let byte = Bytes.get source !cursor in
      (match syntax with
      | `Dockerfile -> argument_space source !cursor = 0
      | `Shell -> not (ascii_whitespace byte || String.contains ";|&()<>" byte)))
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

let shell_line source index =
  let finish = line_end source index in
  finish, min (Bytes.length source) (consume_newline source finish)

let heredoc_body_end ?(bounds = shell_line) source start heredoc =
  let rec loop index =
    if index > Bytes.length source then None else
    let finish, next = bounds source index in
    let line_start = if heredoc.strip_tabs then
      let cursor = ref index in
      while !cursor < finish && Bytes.get source !cursor = '\t' do incr cursor done;
      !cursor else index in
    let line = Bytes.sub source line_start (finish - line_start) in
    if line = heredoc.delimiter then Some next
    else if finish = Bytes.length source then None
    else loop next
  in loop start
