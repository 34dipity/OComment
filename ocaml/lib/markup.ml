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

let jinja source emit =
  let has = starts source and at = Bytes.get source in
  let rec read pos =
    match seek source "{" pos with
    | None -> ()
    | Some i when has i "{#" ->
      let last = through ~error:Comment source i (i + 2) "#}" in
      let trim = control (at (i + 2)) || control (at (last - 3)) in
      emit (if trim then LoadBearing else Block) i last;
      read last
    | Some i when has i "{%" ->
      let last = expression source i "%}" in
      read (if instruction source (i + 2) (last - 2) = "raw" then raw_block source i last else last)
    | Some i when has i "{{" ->
      read (expression source i "}}")
    | Some i -> read (i+1)
  in read 0
