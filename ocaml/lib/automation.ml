open Syntax
open Lexeme

let bracket source at =
  if not (starts source at "[") then None
  else
    let last = advance source ((=) '=') (at + 1) in
    if starts source last "[" then
      Some (through source at (last + 1) ("]" ^ String.make (last - at - 1) '=' ^ "]"))
    else None

let line_start source i =
  i = byte_order_mark_width source || (i > 0 && String.contains "\r\n" (Bytes.get source (i - 1)))

let literal source lang i =
  match lang, Bytes.get source i with
  | Meson, '\'' when starts source i "'''" -> through source i (i + 3) "'''"
  | Meson, '\'' -> escaped_quote source i
  | Starlark, (('\'' | '"') as q) | Just, ('"' as q) ->
      let triple = String.make 3 q in
      if starts source i triple then escaped_region source i triple else escaped_quote source i
  | Just, (('\'' | '`') as q) ->
      let triple = String.make 3 q in
      let close = if starts source i triple then triple else String.make 1 q in
      through source i (i + String.length close) close
  | Cmake, '\\' -> i + 2
  | Cmake, '[' -> Option.value (bracket source i) ~default:(i + 1)
  | (Cmake | Gn), '"' -> escaped_quote source i
  | _ -> i + 1

let script source lang emit =
  let at = Bytes.get source and has = starts source in
  let line i =
    let last = line_end source i in
    emit Line i last;
    last in
  let step i = match lang, at i with
    | (Meson | Gn | Starlark | Just), '#' -> line i
    | Just, (' ' | '\t') when line_start source i -> line_end source i
    | Cmake, '#' ->
      (match (try bracket source (i + 1) with Unclosed _ -> fail Comment i) with
       | Some finish -> emit Block i finish; finish
       | None -> line i)
    | _ -> literal source lang i in
  let rec visit i =
    if i < Bytes.length source then visit (step i) in
  let start = byte_order_mark_width source in
  if has start "#!" then begin
    let last = line_end source start in
    emit Shebang start last;
    visit last
  end else visit start

let header text =
  let skip = if String.starts_with ~prefix:"//" text then 2
    else if String.starts_with ~prefix:"#" text then 1 else 0 in
  String.sub text skip (String.length text - skip) |> String.trim

let instruction lang raw =
  match lang with
  | Gn when List.mem (first_word (header raw)) ["NOSORT"; "KEEPDUPS"] -> Some Directive
  | Starlark when header raw = "keep" || first_word (header raw) = "keep:" -> Some LoadBearing
  | Starlark when first_word (header raw) = "buildifier:" -> Some Directive
  | Starlark when String.starts_with ~prefix:"gazelle:" (header raw) -> Some LoadBearing
  | Cmake ->
    let body = header raw in
    let word = if String.starts_with ~prefix:"#[[" raw then
        first_word (String.sub body 2 (String.length body - 2)) else first_word body in
    if word = "cmake-format:" || word = "cmf:" then Some Directive else None
  | _ -> None
