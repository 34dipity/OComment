open Syntax
open Lexeme

let continued source escape first last =
  let rec count i =
    if i > first && Bytes.get source (i - 1) = escape then count (i - 1)
    else (last - i) mod 2 = 1 in
  count last

let rec logical_end source escape first last =
  if last < Bytes.length source && continued source escape first last then
    let next = consume_newline source last in
    logical_end source escape next (line_end source next)
  else last

let records source lang emit =
  let space = function
    | ' ' -> true
    | '\t' -> lang <> Ninja
    | '\012' -> lang = Properties
    | _ -> false in
  let rec visit i =
    if i < Bytes.length source then begin
      let finish = line_end source i and start = advance source space i in
      let comment = match lang with
        | Batch ->
          let text = slice source start finish in
          List.mem (String.lowercase_ascii (first_word text)) ["@rem"; "rem"] &&
          not (String.exists (String.contains "^()<>|&") text)
        | Cabal -> starts source start "--"
        | Ini -> starts source start ";" || starts source start "#"
        | Properties -> starts source start "!" || starts source start "#"
        | _ -> starts source start "#" in
      if comment then emit Line start finish;
      let last = if comment || lang = Ini || lang = Cabal then finish
        else
          let escape = match lang with Ninja -> '$' | Batch -> '^' | _ -> '\\' in
          logical_end source escape i finish in
      visit (consume_newline source last)
    end
  in visit (byte_order_mark_width source)

let skip_space source i = advance source (function ' ' | '\t' | '\012' -> true | _ -> false) i

let container source emit =
  let directive start finish =
    let text = slice source (start + 1) finish in
    match String.index_opt text '=' with
    | None -> Line
    | Some eq ->
      let key = String.sub text 0 eq |> String.trim |> String.lowercase_ascii in
      let value = String.sub text (eq + 1) (String.length text - eq - 1) |> String.trim in
      if value <> "" && List.mem key ["syntax"; "escape"; "check"] then LoadBearing else Line in
  let rec read header pos =
    if pos < Bytes.length source then
      let finish = line_end source pos and start = skip_space source pos in
      let next = consume_newline source finish in
      if starts source start "#" then begin
        let kind = if header then directive start finish else Line in
        emit kind start finish;
        read (kind = LoadBearing || (start = 0 && starts source 0 "#!")) next
      end else read false next
  in read true (byte_order_mark_width source)
