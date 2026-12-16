open Syntax
open Lexeme

let rec leading source i =
  if i = byte_order_mark_width source || i = 0 then true else
  match Bytes.get source (i-1) with
  | '\n' | '\r' -> true
  | c -> ascii_whitespace c && leading source (i-1)

let quotation source i =
  if i >= Bytes.length source then None else
  match Bytes.get source i with
  | ('\'' | '"') as q -> Some (q, i+1)
  | '\xe2' when i+2 < Bytes.length source && Bytes.get source (i+1) = '\x80' ->
      (match Bytes.get source (i+2) with
       | '\x98'..'\x9b' -> Some ('\'', i+3)
       | '\x9c'..'\x9e' -> Some ('"', i+3)
       | _ -> None)
  | _ -> None

let boundary source i =
  let rec unescaped at =
    at = 0 || Bytes.get source (at-1) <> '`' ||
    at > 1 && Bytes.get source (at-2) = '`' && unescaped (at-2)
  in
  i = 0 || i = byte_order_mark_width source ||
  let previous = Bytes.get source (i-1) in
  match if i >= 3 then quotation source (i-3) else None with
  | Some (_, last) when last = i -> unescaped (i-3)
  | _ -> String.contains "\r\n" previous ||
         (ascii_whitespace previous || String.contains ";|(){}[],'\"" previous) && unescaped (i-1)

let stop_token source i =
  starts source i "--%" && boundary source i &&
  (i+3 = Bytes.length source ||
   let c = Bytes.get source (i+3) in ascii_whitespace c || String.contains ";|&" c)

let verbatim_argument source start =
  let rec scan quoted i =
    if i >= Bytes.length source || String.contains "\r\n" (Bytes.get source i)
       || not quoted && (starts source i "|" || starts source i "&&") then i
    else match quotation source i with
      | Some ('"', after) -> scan (not quoted) after
      | _ -> scan quoted (i+1)
  in scan false start

let attached_suffix source i =
  if starts source i "#" then i+1
  else if starts source i "<#" then i+2
  else i

let braced_variable source first =
  let rec close i =
    if i >= Bytes.length source then fail Uncertain first;
    match Bytes.get source i with
    | '}' -> i+1
    | '`' -> close (i+2)
    | _ -> close (i+1)
  in close (first+2)

let rec heredoc source depth first quote next =
  if depth > 48 then fail Uncertain first;
  let eol = advance source (function ' ' | '\t' | '\012' -> true | _ -> false) next in
  if eol < Bytes.length source && not (String.contains "\r\n" (Bytes.get source eol)) then
    if boundary source first then fail Here first else first+1
  else
    let rec search i =
      if i >= Bytes.length source then fail Here first
      else match quotation source i with
      | Some (q,after) when q = quote && starts source after "@" &&
                            String.contains "\r\n" (Bytes.get source (i-1)) -> after+1
      | _ when quote = '\'' -> search (consume_newline source (line_end source i))
      | _ when starts source i "${" -> search (braced_variable source i)
      | _ when starts source i "$(" -> search (expression source depth (i+1))
      | _ when Bytes.get source i = '`' -> search (i+2)
      | _ -> search (i+1)
    in search (consume_newline source eol)

and quoted source depth first mark next =
  if depth > 48 then fail Uncertain first;
  let rec loop i =
    if i >= Bytes.length source then fail Literal first;
    match quotation source i with
    | Some (q,last) when q = mark ->
        (match quotation source last with
         | Some (other,after) when other = q -> loop after
         | _ -> last)
    | _ when mark = '"' && Bytes.get source i = '`' -> loop (i+2)
    | _ when mark = '"' && starts source i "${" -> loop (braced_variable source i)
    | _ when mark = '"' && starts source i "$(" -> loop (expression source depth (i+1))
    | _ -> loop (i+1)
  in loop next

and expression source depth start =
  if depth > 48 then fail Uncertain start;
  let rec loop balance i =
    if i >= Bytes.length source then fail Uncertain start;
    match Bytes.get source i with
    | '(' -> loop (balance+1) (i+1)
    | ')' -> if balance=1 then i+1 else loop (balance-1) (i+1)
    | '#' when boundary source i -> loop balance (line_end source i)
    | '<' when boundary source i && starts source i "<#" ->
        loop balance (block ~nested:false source i "<#" "#>")
    | _ -> loop balance (literal source (depth+1) i)
  in loop 1 (start+1)

and literal source depth i =
  match Bytes.get source i with
  | '`' -> i+2
  | '-' when stop_token source i -> verbatim_argument source (i+3)
  | '$' when starts source i "$(" && not (boundary source i) ->
      attached_suffix source (expression source depth (i+1))
  | '$' when starts source i "${" -> attached_suffix source (braced_variable source i)
  | '[' | ']' -> attached_suffix source (i+1)
  | '@' when boundary source i || i > 0 && Bytes.get source (i-1) = '=' ->
      (match quotation source (i+1) with
       | Some (mark, next) -> heredoc source depth i mark next
       | None -> i+1)
  | _ ->
      match quotation source i with
      | None -> i+1
      | Some (mark, next) ->
          let stop = quoted source depth i mark next in
          if boundary source i then stop else attached_suffix source stop

let help_keyword line =
  List.mem (String.uppercase_ascii (first_word line))
    [".SYNOPSIS"; ".DESCRIPTION"; ".PARAMETER"; ".EXAMPLE"; ".NOTES"; ".LINK"; ".INPUTS"; ".OUTPUTS"; ".COMPONENT"; ".ROLE"; ".FUNCTIONALITY"; ".FORWARDHELPTARGETNAME"; ".FORWARDHELPCATEGORY"; ".REMOTEHELPRUNSPACE"; ".EXTERNALHELP"]

let signature_end source begin_at =
  let rec next stop =
    if stop >= Bytes.length source then fail Uncertain begin_at;
    let first = consume_newline source stop in
    let last = line_end source first in
    let line = String.trim (slice source first last) in
    if line = "# SIG # End signature block" then last
    else if String.starts_with ~prefix:"#" line then next last
    else fail Uncertain begin_at
  in next

let signed_script source start =
  let rec previous i =
    if i = start then start
    else match Bytes.get source (i-1) with
      | '\n' | '\r' -> i
      | _ -> previous (i-1) in
  let rec read finish ending =
    if finish <= start then false else
    let pos = previous finish in
    let line = String.trim (slice source pos finish) in
    if line = "" then read (pos-1) ending
    else if ending then line = "# SIG # End signature block" && read (pos-1) false
    else line = "# SIG # Begin signature block" ||
      String.starts_with ~prefix:"#" line && read (pos-1) false
  in read (Bytes.length source) true

let scan source emit =
  let start = byte_order_mark_width source in
  let signed = signed_script source start in
  let emit kind first last = emit (if signed && kind <> Shebang then LoadBearing else kind) first last in
  let continuation = ref None in
  let rec walk i =
    if i < Bytes.length source then begin
      if starts source i "#" && boundary source i then begin
        let last = line_end source i in
        let last, kind = if String.trim (slice source i last) = "# SIG # Begin signature block" then
          signature_end source i last, LoadBearing
        else if String.lowercase_ascii (first_word (slice source i last)) = "#requires" then last, LoadBearing
        else if !continuation = Some i || help_keyword (slice source (i+1) last) then begin
          continuation := Some (advance source (function ' ' | '\t' -> true | _ -> false) (consume_newline source last));
          last, DocLine
        end else last, Line in
        emit kind i last;
        walk last
      end else if starts source i "<#" && boundary source i then begin
        let last = block ~nested:false source i "<#" "#>" in
        let body = slice source (i+2) (last-2) |> String.map (function '\r' -> '\n' | c -> c) in
        let doc = List.exists help_keyword (String.split_on_char '\n' body) in
        emit (if doc then DocBlock else Block) i last;
        walk last
      end else walk (literal source 0 i)
    end in
  if starts source start "#!" then begin
    let last = line_end source start in
    emit Shebang start last;
    walk last
  end else walk start
