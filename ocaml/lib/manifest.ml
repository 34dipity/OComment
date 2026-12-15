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

let batch_marker text =
  match String.lowercase_ascii (first_word text) with
  | ("rem" | "@rem") as word -> Some (String.length word)
  | _ -> None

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
          Option.is_some (batch_marker text) &&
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

let container_line source start =
  let newline = match Bytes.index_from_opt source start '\n' with
    | Some index -> index
    | None -> Bytes.length source in
  let rec finish index =
    if index > start && Bytes.get source (index - 1) = '\r'
    then finish (index - 1) else index in
  finish newline, min (Bytes.length source) (newline + 1)

let container source emit =
  let rec skip start finish =
    if start >= finish then finish else
    let width = argument_space source start in
    if width = 0 then start else skip (start + width) finish in
  let separator c = ascii_whitespace c || c = '\011' in
  let instruction = first_word ~space:separator in
  let header = ref true and escape = ref '\\' in
  let directive start finish =
    let text = slice source (skip (start + 1) finish) finish in
    match String.index_opt text '=' with
    | None -> Line
    | Some eq ->
      let key = String.sub text 0 eq |> String.trim |> String.lowercase_ascii in
      let value = String.sub text (eq + 1) (String.length text - eq - 1) |> String.trim in
      if key = "escape" && (value = "\\" || value = "`") then escape := value.[0];
      if value <> "" && List.mem key ["syntax"; "escape"; "check"] then LoadBearing else Line in
  let command = Buffer.create 80 in
  let bodies offsets next =
    let text = Buffer.contents command in
    Buffer.clear command;
    let word = instruction text |> String.lowercase_ascii in
    let op = if word = "onbuild" then
        String.sub text 7 (String.length text - 7) |> instruction |> String.lowercase_ascii
      else word in
    if not (List.mem op ["run"; "copy"; "add"]) then next else
    let line = Bytes.of_string text in
    let rec operands i quote prefix pos =
      if i >= Bytes.length line then pos
      else match quote, Bytes.get line i with
        | Some q, c when q = c -> operands (i + 1) None false pos
        | _, '\\' when quote <> Some '\'' -> operands (i + 2) quote false pos
        | Some _, _ -> operands (i + 1) quote false pos
        | None, (('\'' | '"') as c) -> operands (i + 1) (Some c) false pos
        | None, '<' when prefix && starts line i "<<" && not (starts line i "<<<") ->
          let word = i + if starts line i "<<-" then 3 else 2 in
          let doc = if word >= Bytes.length line || argument_space line word > 0
            then None else parse_heredoc ~syntax:`Dockerfile line i in
          (match doc with
          | None -> operands (i + 1) None false pos
          | Some (here, stop) when Bytes.contains here.delimiter '<' -> operands stop None false pos
          | Some (here, stop) ->
            match heredoc_body_end ~bounds:container_line source pos here with
            | Some next -> operands stop None false next
            | None ->
              let joined, original = List.find (fun (j, _) -> j <= i) offsets in
              fail Here (original + (i - joined)))
        | None, c ->
          let width = argument_space line i in
          if width > 0 then operands (i + width) None true pos
          else operands (i + 1) None (prefix && c >= '0' && c <= '9') pos in
    operands 0 None true next in
  let rec read offsets pos =
    if pos < Bytes.length source then
      let finish, next = container_line source pos in
      let start = skip pos finish in
      if starts source start "#" then begin
        let kind = if !header then directive start finish else Line in
        emit kind start finish;
        header := kind = LoadBearing || (start = byte_order_mark_width source && starts source start "#!");
        read offsets next
      end else begin
        header := false;
        if start = finish then read offsets next else
        let first = if offsets = [] then start else pos in
        let offsets = (Buffer.length command, first) :: offsets in
        let rec trim i =
          if i > first && String.contains " \t" (Bytes.get source (i - 1)) then trim (i - 1) else i in
        let last = trim finish in
        let more = last > first && Bytes.get source (last - 1) = !escape &&
          (last = first + 1 || Bytes.get source (last - 2) <> !escape) in
        Buffer.add_subbytes command source first (last - first - if more then 1 else 0);
        if more then read offsets next else read [] (bodies offsets next)
      end
  in read [] (byte_order_mark_width source)

let make_hash source first last =
  let at = Bytes.get source in
  let rec locate closers rule i =
    if i >= last then None
    else match at i, closers with
      | '\\', _ -> locate closers rule (i + 2)
      | '$', _ when i + 1 < last ->
        let stack = match at (i + 1) with
          | '(' -> ')' :: closers
          | '{' -> '}' :: closers
          | _ -> closers in
        locate stack rule (i + 2)
      | c, ender :: rest when c = ender -> locate rest rule (i + 1)
      | '(', (')' :: _) -> locate (')' :: closers) rule (i + 1)
      | '{', ('}' :: _) -> locate ('}' :: closers) rule (i + 1)
      | ':', [] -> locate [] (not (starts source (i + 1) "=")) (i + 1)
      | ';', [] when rule -> None
      | '#', [] -> Some i
      | _ -> locate closers rule (i + 1)
  in locate [] false first

let rec make_statement text =
  let word = first_word text in
  if List.mem word ["export"; "override"; "private"; "unexport"] then
    make_statement (String.trim (String.sub text (String.length word) (String.length text - String.length word)))
  else text

let make_prefix text pos current =
  let name = ".RECIPEPREFIX" in
  let after prefix s =
    String.sub s (String.length prefix) (String.length s - String.length prefix) |> String.trim in
  if first_word text = "undefine" && first_word (after "undefine" text) = name then '\t'
  else if not (String.starts_with ~prefix:name text) then current else
  let rest = after name text in
  let has prefix = String.starts_with ~prefix rest in
  if List.exists has ["+="; "?="; "!="] then fail Uncertain pos else
  match List.find_opt has ["="; ":="; "::="; ":::="] with
  | None -> current
  | Some op ->
    let value = after op rest in
    if value = "" || value.[0] = '#' then '\t'
    else if String.starts_with ~prefix:"\\#" value then '#'
    else if value.[0] = '$' || value.[0] = '\\' then fail Uncertain pos
    else value.[0]

let make source emit =
  let prefix = ref '\t' in
  let rec read definitions i =
    if i >= Bytes.length source then
      match List.rev definitions with [] -> () | first :: _ -> fail Uncertain first
    else
      let last = line_end source i in
      let finish = logical_end source '\\' i last in
      let next = consume_newline source finish in
      if Bytes.get source i = !prefix then read definitions next else
      let text = make_statement (slice source i last |> String.trim) in
      let word = first_word text in
      let assignment () =
        let rhs = String.sub text 6 (String.length text - 6) |> String.trim in
        List.exists (fun prefix -> String.starts_with ~prefix rhs)
          ["="; ":="; "::="; ":::="; "?="; "+="; "!="] in
      if word = "define" && not (assignment ()) then read (i :: definitions) next
      else match definitions with
      | _ :: tail when word = "endef" -> read tail next
      | _ :: _ -> read definitions next
      | [] ->
        prefix := make_prefix text i !prefix;
        Option.iter (fun hash ->
          let kind =
            if hash > i && Bytes.get source (hash - 1) = '\\' then LoadBearing
            else if starts source hash "##" then DocLine
            else Line in
          emit kind hash finish)
          (make_hash source i last);
        read [] next
  in read [] (byte_order_mark_width source)

let dotenv source emit =
  let at = Bytes.get source in
  let rec scan i =
    if i < Bytes.length source then begin
      let start = skip_space source i and last = line_end source i in
      let emit_if_hash from finish =
        if starts source from "#" then emit Line from finish;
        finish in
      let rec unquoted pos =
        if pos + 1 < last then
          if starts source pos " #" then emit Line (pos + 1) last
          else unquoted (pos + 1) in
      let finish =
        if starts source start "#" then emit_if_hash start last else
        let sep = advance source (function ':' | '=' | '\r' | '\n' -> false | _ -> true) start in
        if sep >= last then last else
        let first = skip_space source (sep + 1) in
        if first < last && (at first = '\'' || at first = '"') then
          let after = escaped_quote source first in
          emit_if_hash (skip_space source after) (line_end source after)
        else (unquoted first; last) in
      scan (consume_newline source finish)
    end
  in scan (byte_order_mark_width source)

let bazelrc source emit =
  let n = Bytes.length source and at = Bytes.get source and has = starts source in
  let splice i = has i "\\\n" || has i "\\\r\n" in
  let rec comment i =
    if i >= n || has i "\n" || has i "\r\n" then i
    else if splice i then comment (consume_newline source (i+1))
    else comment (i+1) in
  let rec read quote escaped i =
    if i = n || at i = '\n' then begin
      match quote with
      | Some start -> fail Literal start
      | None -> if i < n then read None false (i+1)
    end else if splice i then read quote escaped (consume_newline source (i+1))
    else if escaped then read quote false (i+1)
    else match at i, quote with
      | '\\', _ -> read quote true (i+1)
      | c, Some start when c = at start -> read None false (i+1)
      | ('\'' | '"'), None -> read (Some i) false (i+1)
      | '#', None ->
        let stop = comment (i+1) in
        emit Line i stop;
        read None false stop
      | _ -> read quote false (i+1)
  in read None false (byte_order_mark_width source)

let xcconfig source ~line_end ~terminator_width emit =
  let space = function ' ' | '\t' | '\011' | '\012' -> true | _ -> false in
  let rec read i continued =
    if i < Bytes.length source then begin
      let last = line_end source i in
      let rec trim at =
        if at > i && space (Bytes.get source (at-1)) then trim (at-1)
        else at in
      let rec seek rhs at =
        if at < last && not (starts source at "//") then seek rhs (at+1)
        else begin
          if at < last then emit Line at last;
          let stop = trim at in
          let stop = if stop > i && Bytes.get source (stop-1) = ';'
            then trim (stop-1) else stop in
          rhs && stop > i && Bytes.get source (stop-1) = '\\'
        end
      in
      let rec header at =
        if at = last then false else
          match Bytes.get source at with
          | '=' -> seek true (at+1)
          | '[' ->
            let rec condition j =
              if j = last then fail Uncertain at
              else if Bytes.get source j = ']' then header (j+1)
              else condition (j+1)
            in condition (at+1)
          | '/' when starts source at "//" -> seek false at
          | _ -> header (at+1)
      in
      let rec after_path opening at =
        if at = last then (Option.iter (fail Literal) opening; false)
        else if Bytes.get source at <> '"' then after_path opening (at+1)
        else match opening with
          | Some _ -> seek false (at+1)
          | None -> after_path (Some at) (at+1) in
      let first = advance source space i in
      let more = if starts source first "#" then after_path None (first+1)
        else if continued then seek true first
        else header first in
      read (last + Option.value ~default:1 (terminator_width source last)) more
    end
  in read (byte_order_mark_width source) false
