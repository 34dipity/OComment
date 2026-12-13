let starts source index token =
  let source_length = Bytes.length source and token_length = String.length token in
  index >= 0 && index + token_length <= source_length &&
  let rec loop offset = offset = token_length ||
    (Bytes.get source (index + offset) = String.get token offset && loop (offset + 1)) in
  loop 0

let line_end source index =
  let rec loop cursor =
    if cursor >= Bytes.length source then cursor else
    match Bytes.get source cursor with '\r' | '\n' -> cursor | _ -> loop (cursor + 1)
  in loop index

let ascii_whitespace = function
  | ' ' | '\t' | '\n' | '\r' | '\012' -> true
  | _ -> false

let byte_order_mark_width source = if starts source 0 "\xef\xbb\xbf" then 3 else 0
