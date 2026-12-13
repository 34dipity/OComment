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
