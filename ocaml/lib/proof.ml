open Syntax
open Lexeme

let line_kind raw =
  let text = String.sub raw 2 (String.length raw - 2) in
  if List.mem (first_word text) ["RUN:"; "CHECK:"; "CHECK-NEXT:"; "CHECK-NOT:"]
  then LoadBearing
  else Line

let lean_guard_follows source last =
  let rec command from =
    let i = advance source ascii_whitespace from in
    let has marker = starts source i marker in
    if has "--" then command (line_end source (i + 2))
    else if has "/-" && not (has "/--" || has "/-!") then
      command (block source i "/-" "-/")
    else
      let marker = "#guard_msgs" in
      let after = i + String.length marker in
      has marker && (after = Bytes.length source || ascii_whitespace (Bytes.get source after)
        || Bytes.get source after = '(' || starts source after "--" || starts source after "/-")
  in
  try command last with Unclosed _ -> false

let block_kind source first last =
  if starts source first "/--" && lean_guard_follows source last then LoadBearing
  else if starts source first "/--" || starts source first "/-!" then DocBlock
  else Block

let scan source emit =
  let size = Bytes.length source and at = Bytes.get source and has = starts source in
  let first = byte_order_mark_width source in
  let first = if has first "#!" then begin
    let last = line_end source first in
    emit Shebang first last;
    last
  end else first in
  let token i =
    match at i with
    | 'r' -> Option.value (lean_raw source i) ~default:(i + 1)
    | _ when has i "«" -> lean_identifier source i
    | '"' -> lean_string source i
    | '\'' -> Option.value (character source i) ~default:(i + 1)
    | _ when has i "--" ->
      let last = line_end source i in
      emit (line_kind (slice source i last)) i last;
      last
    | _ when has i "/-" ->
      let last = block source i "/-" "-/" in
      emit (block_kind source i last) i last;
      last
    | _ -> i + 1 in
  let rec walk i = if i < size then walk (token i) in
  walk first
