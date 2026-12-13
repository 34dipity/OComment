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
  let rec visit i =
    if i < Bytes.length source then begin
      let finish = line_end source i in
      let start =
        advance source (fun c -> c = ' ' || (lang <> Ninja && c = '\t')) i in
      let comment = starts source start (if lang = Ninja then "#" else "--") in
      if comment then emit Line start finish;
      let last =
        if lang = Ninja && not comment then logical_end source '$' i finish
        else finish in
      visit (consume_newline source last)
    end
  in visit (byte_order_mark_width source)
