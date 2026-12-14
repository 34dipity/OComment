open Syntax
open Lexeme

let xml source emit =
  let n = Bytes.length source and has = starts source in
  let rec tag first brackets i =
    if i >= n then fail Uncertain first;
    match Bytes.get source i with
    | '"' | '\'' -> tag first brackets (through source i (i+1) (String.make 1 (Bytes.get source i)))
    | '>' when brackets = 0 -> i + 1
    | '[' -> tag first (brackets + 1) (i + 1)
    | ']' -> tag first (max 0 (brackets - 1)) (i + 1)
    | '<' when has i "<!--" -> tag first brackets (through ~error:Comment source i (i + 4) "-->")
    | _ -> tag first brackets (i + 1) in
  let rec read pos before =
    match seek source "<" pos with
    | None -> ()
    | Some i when has i "<![CDATA[" -> read (through source i (i + 9) "]]>") 0
    | Some i when has i "<?" -> read (through source i (i + 2) "?>") 0
    | Some i when has i "<!--" ->
      let finish = through ~error:Comment source i (i + 4) "-->" in
      (match seek source "--" (i+4) with Some pos when pos <> finish - 3 -> fail Uncertain i | _ -> ());
      let value = slice source (i + 4) (finish - 3) |> String.trim in
      let conditional = List.exists (fun prefix -> String.starts_with ~prefix value)
          ["#"; "[if"; "<![endif"] in
      let count = if i = pos then before else if i = pos+1 && has pos "]" then before+1
        else if has (i-2) "]]" then 2 else if has (i-1) "]" then 1 else 0 in
      let needed = conditional || (count >= 2 && has finish ">") || (count >= 1 && has finish "]>") in
      emit (if needed then LoadBearing else Block) i finish;
      read finish (if needed then 0 else count)
    | Some i -> read (tag i 0 (i + 1)) 0
  in read 0 0

let expression source first close =
  let rec loop depth i =
    if i >= Bytes.length source then fail Uncertain first
    else if depth = 0 && starts source i close then i + 2
    else match Bytes.get source i with
      | '\'' | '"' -> loop depth (escaped_quote source i)
      | '`' -> loop depth (through source i (i+1) "`")
      | '{' -> loop (depth + 1) (i + 1)
      | '}' -> loop (max 0 (depth - 1)) (i + 1)
      | _ -> loop depth (i + 1)
  in loop 0 (first + 2)

let control c = c = '-' || c = '+'

let instruction source first last =
  let trim c = control c || ascii_whitespace c in
  let rec left i = if i < last && trim (Bytes.get source i) then left (i + 1) else i in
  let rec right i = if i > first && trim (Bytes.get source (i - 1)) then right (i - 1) else i in
  let i = left first in
  slice source i (max i (right last))

let raw_block source first pos =
  let rec read opening i =
    if i + 2 > Bytes.length source then fail Uncertain first
    else if starts source i "{%" then read (Some (i + 2)) (i + 2)
    else if starts source i "%}" then
      match opening with
      | Some start when instruction source start i = "endraw" -> i + 2
      | _ -> read None (i + 2)
    else read opening (i + 1)
  in read None pos

let rec skip_jinja_space source i =
  if i >= Bytes.length source then i else
  let u = Bytes.get_utf_8_uchar source i in
  let ch = Uchar.utf_decode_uchar u in
  let n = Uchar.to_int ch in
  if Uucp.White.is_white_space ch || (n >= 28 && n <= 31) then
    skip_jinja_space source (i + Uchar.utf_decode_length u)
  else i

type boundary = Text | BlockStart | EndOfFile

let jinja_boundary source last following =
  let next = skip_jinja_space source last in
  let rec newline i =
    i < next && (Bytes.get source i = '\n' || Bytes.get source i = '\r' || newline (i+1)) in
  if newline last then Text
  else if last = Bytes.length source then EndOfFile
  else match following with
    | Some (first, state) when first = next ->
      if state = EndOfFile && next > last then Text else state
    | _ when starts source next "{%" || starts source next "{#" -> BlockStart
    | _ -> Text

let needs_comment source first boundary =
  (first = 0 || starts source (first - 1) "\r" || starts source (first - 1) "\n") &&
  match boundary with
  | Text -> false
  | BlockStart -> true
  | EndOfFile -> first > 0

let jinja source emit =
  let has = starts source and at = Bytes.get source in
  let skip = skip_jinja_space source in
  let trim first last =
    control (at (first + 2)) || control (at (last - 3)) ||
    has last "\n" || has last "\r" in
  let strips_left i = List.exists (has i) ["{{-"; "{%-"; "{#-"] in
  let line_controls boundary start last =
    let rec line i =
      if i = boundary then (if i = 0 then Some 0 else None)
      else match at (i - 1) with
        | '\r' | '\n' -> Some i
        | _ -> line (i - 1) in
    trim start last || strips_left (skip last) ||
    (List.exists (has (boundary - 3)) ["-}}"; "-%}"; "-#}"] && skip boundary = start) ||
    match line start with
    | Some i when i < start -> skip i = start
    | Some _ | None -> false in
  let rec read boundary pos =
    let resume last = read last last in
    match seek source "{" pos with
    | None -> ()
    | Some i when has i "{#" ->
      let last = through ~error:Comment source i (i + 2) "#}" in
      let trim = line_controls boundary i last in
      emit (if trim then LoadBearing else Block) i last;
      resume last
    | Some i when has i "{%" ->
      let last = expression source i "%}" in
      resume (if instruction source (i + 2) (last - 2) = "raw" then raw_block source i last else last)
    | Some i when has i "{{" ->
      resume (expression source i "}}")
    | Some i -> read boundary (i+1)
  in read 0 0

let gotemplate source emit =
  let has = starts source in
  let space i = i < Bytes.length source &&
    match Bytes.get source i with '\n' | '\r' | '\t' | ' ' -> true | _ -> false in
  let separates first last =
    let rec left i = if i > 0 && space (i-1) then left (i-1) else i in
    let rec right i = if space i then right (i+1) else i in
    let l = left first and r = right last in
    (l >= 4 && has (l-3) "-}}" && space (l-4)) || (has r "{{-" && space (r+3)) in
  let rec read pos =
    match seek source "{{" pos with
    | None -> ()
    | Some i ->
      let left = if has (i + 2) "-" && space (i + 3) then i + 4 else i + 2 in
      if has left "/*" then begin
        let right = through ~error:Comment source left (left + 2) "*/" in
        let close = if space right && has (right + 1) "-" then right + 2 else right in
        if not (has close "}}") then fail Uncertain i;
        let kind = if left <> i + 2 || close <> right || separates i (close + 2)
          then LoadBearing else Block in
        emit kind i (close + 2);
        read (close + 2)
      end else read (expression source i "}}")
  in read 0
