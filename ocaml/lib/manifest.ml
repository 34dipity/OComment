open Syntax
open Lexeme

let records source _lang emit =
  let rec visit i =
    if i < Bytes.length source then begin
      let finish = line_end source i in
      let start = advance source (function ' ' | '\t' -> true | _ -> false) i in
      if starts source start "--" then emit Line start finish;
      visit (consume_newline source finish)
    end
  in visit (byte_order_mark_width source)
