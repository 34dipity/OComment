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

let puppet_doc_tag line =
  String.length line > 0 && String.get line 0 = '#' &&
  List.mem (first_word (String.sub line 1 (String.length line -1))) ["@summary"; "@api"; "@author"; "@example"; "@param"; "@option"; "@raise"; "@return"; "@see"; "@since"; "@deprecated"; "@note"; "@private"; "@type"; "@yield"]

let doc_block lang source first last =
  let rec line_only i =
    if line_start source i then true
    else i > 0 && String.contains " \t" (Bytes.get source (i - 1)) && line_only (i - 1) in
  let rec group tagged finish =
    if finish >= Bytes.length source then finish, tagged else
    let start = consume_newline source finish in
    let stop = line_end source start in
    let text = String.trim (slice source start stop) in
    if String.starts_with ~prefix:"#" text then group (tagged || lang = Puppet && puppet_doc_tag text) stop
    else if lang = Puppet then finish, tagged
    else
      let word = first_word text in
      finish, (String.ends_with ~suffix:":" word ||
               (word <> "" && word <> "VERSION" && word.[0] >= 'A' && word.[0] <= 'Z')) in
  if line_only first then group (lang = Puppet && puppet_doc_tag (slice source first last)) last else last, false

let argument_start ?escape source i separators =
  let rec escaped pos ch =
    if pos > 0 && Bytes.get source (pos - 1) = ch then escaped (pos - 1) ch else
      (i - 1 - pos) mod 2 <> 0 in
  line_start source i ||
  (i > 0 &&
   let before = Bytes.get source (i - 1) in
   (ascii_whitespace before || String.contains separators before) &&
   not (Option.fold ~none:false ~some:(escaped (i - 1)) escape))

let nu_literal source i =
  match Bytes.get source i with
  | 'r' when starts source i "r#" ->
    let pos = advance source ((=) '#') (i + 1) in
    if starts source pos "'" then through source i (pos + 1) ("'" ^ String.make (pos - i - 1) '#')
    else i + 1
  | ('\'' | '`') as q -> through source i (i + 1) (String.make 1 q)
  | '"' -> escaped_quote source i
  | _ -> i + 1

let shell_string source lang first =
  let nu_quote i = starts source i "$\"" || starts source i "$'" in
  let rec quoted depth start =
    if depth > 48 then fail Uncertain start;
    let quote = Bytes.get source start in
    let rec body i =
      if i >= Bytes.length source then fail Literal start else
      match Bytes.get source i with
      | c when c = quote -> i + 1
      | '\\' when quote = '"' -> body (i + 2)
      | '$' when lang = Fish && starts source i "$(" -> body (command depth (i + 1))
      | '(' when lang = Nushell -> body (command depth i)
      | _ -> body (i + 1) in
    body (start + 1)
  and command depth start =
    let rec contents balance i =
      if i >= Bytes.length source then fail Uncertain start else
      match Bytes.get source i with
      | ')' when balance = 1 -> i + 1
      | ')' -> contents (balance - 1) (i + 1)
      | '(' -> contents (balance + 1) (i + 1)
      | '$' when lang = Nushell && nu_quote i -> contents balance (quoted (depth + 1) (i + 1))
      | '#' when lang = Nushell && argument_start source i ";|({[" -> contents balance (line_end source i)
      | _ when lang = Nushell -> contents balance (nu_literal source i)
      | '"' -> contents balance (quoted (depth + 1) i)
      | '\'' -> contents balance (escaped_quote source i)
      | '\\' -> contents balance (i + 2)
      | '#' when argument_start ~escape:'\\' source i ";|(&" -> contents balance (line_end source i)
      | _ -> contents balance (i + 1) in
    contents 1 (start + 1)
  in quoted 0 first

let dhall_name source = advance source (fun c -> alnum c || String.contains "_/-" c)
let nix_name source = advance source (fun c -> alnum c || String.contains "_'-" c)

let slashy source i =
  let at = Bytes.get source in
  let rec word j =
    if j>0 && (alnum (at (j-1)) || String.contains "_$." (at (j-1))) then word (j-1) else j in
  let rec before j =
    if j=0 then true else
    let c = at (j-1) in
    if c = '\r' || c = '\n' then true
    else if ascii_whitespace c then before (j-1)
    else if starts source (j-2) "++" || starts source (j-2) "--" then false
    else String.contains "=(:,~!&|[{?;+-*/%^<>" c ||
      List.mem (slice source (word j) j) ["return";"case";"in";"throw";"assert";"yield"]
  in before i

let groovy_trivia source i =
  starts source i "/*" || String.contains " \t\012" (Bytes.get source i)

let groovy_slash_start source i prefix =
  starts source i "$/" ||
  (Bytes.get source i = '/' && not (starts source i "/*" || starts source i "//")
   && Option.fold ~none:false ~some:(slashy source) prefix)

let template source lang first width =
  let at = Bytes.get source and has = starts source and size = Bytes.length source in
  let rec quoted depth start width =
    if depth > 48 then fail Uncertain start;
    let close = slice source start (start + width) in
    let rec read i =
      if i >= size then fail Literal start
      else if lang = Dhall && close = "''" && has i "'''" then read (i + 3)
      else if lang = Dhall && close = "''" && has i "''${" then read (i + 4)
      else if lang = Nix && close = "''" && (has i "'''" || has i "''$") then read (i + 3)
      else if lang = Nix && close = "''" && has i "''\\" then read (i + 4)
      else if lang = Nix && has i "$$" then read (i + 2)
      else if has i close then i + width
      else match at i, lang with
        | '\\', _ when close <> "''" && (close <> "`" || has i "\\{") -> read (i + 2)
        | _, Hcl when has i "$${" || has i "%%{" -> read (i + 3)
        | _, Hcl when has i "${" || has i "%{" -> read (term depth (i + 1))
        | '$', (Nix | Dhall | Bicep | Groovy | Puppet) when has i "${" -> read (term depth (i+1))
        | '{', Rego -> read (term depth i)
        | _ -> read (i + 1)
    in read (start + width)
  and term depth begin_at =
    let prefix = ref (Some (begin_at + 1)) in
    let rec loop level i =
      if i >= size then fail Uncertain begin_at;
      let before = !prefix in
      if lang = Groovy && not (groovy_trivia source i) then
        prefix := Some (i + 1);
      match at i, lang with
      | ('a'..'z' | 'A'..'Z' | '_' | '/'), Dhall -> loop level (dhall_name source i)
      | '{', Dhall when has i "{-" -> loop level (block source i "{-" "-}")
      | '-', Dhall when has i "--" -> loop level (line_end source i)
      | '`', Dhall -> loop level (through source i (i+1) "`")
      | '{', _ -> loop (level + 1) (i + 1)
      | '}', _ -> if level = 1 then i + 1 else loop (level - 1) (i + 1)
      | '$', Rego when has i "$\"" || has i "$`" -> loop level (quoted (depth + 1) (i + 1) 1)
      | '"', Rego -> loop level (escaped_quote source i)
      | '`', Rego -> loop level (through source i (i + 1) "`")
      | '<', Hcl when has i "<<" -> loop level (heredoc (depth + 1) i)
      | ('a'..'z' | 'A'..'Z' | '_'), Nix -> loop level (nix_name source i)
      | ('\'' | '"'), Groovy -> loop level (groovy (depth + 1) i)
      | ('\'' | '$'), Bicep -> loop level (bicep (depth + 1) i)
      | '\'', (Nix | Dhall) when has i "''" -> loop level (quoted (depth + 1) i 2)
      | '\'', Puppet -> loop level (escaped_quote source i)
      | '"', (Hcl | Nix | Dhall | Puppet) -> loop level (quoted (depth + 1) i 1)
      | '/', (Hcl | Nix | Bicep | Groovy | Puppet) when has i "/*" -> loop level (block ~nested:false source i "/*" "*/")
      | '/', (Hcl | Bicep | Groovy) when has i "//" -> loop level (line_end source i)
      | ('/' | '$'), Groovy when groovy_slash_start source i before ->
          prefix := None;
          loop level (slash (depth + 1) i)
      | '/', Puppet when slashy source i -> loop level (escaped_quote source i)
      | '#', (Hcl | Nix | Rego | Puppet) -> loop level (line_end source i)
      | _ -> loop level (i + 1)
    in loop 1 (begin_at + 1)
  and slash depth start =
    if depth > 48 then fail Uncertain start;
    let dollar = at start = '$' in
    let rec next i =
      if i >= size then fail Literal start
      else if has i "${" then next (term depth (i+1))
      else if dollar && has i "/$" then i+2
      else if not dollar && at i = '/' then i+1
      else if dollar && has i "$/$" then next (i+3)
      else if (dollar && (has i "$$" || has i "$/")) || (not dollar && has i "\\/") then next (i+2)
      else next (i+1)
    in next (start + if dollar then 2 else 1)
  and groovy depth first =
    if at first = '/' || at first = '$' then slash depth first else
    let c = at first in
    let width = if has first (String.make 3 c) then 3 else 1 in
    if c = '"' then quoted depth first width
    else escaped_region source first (String.make width c)
  and bicep depth start =
    let mark = advance source ((=) '$') start in
    if not (has mark "'''") then
      if mark = start then quoted depth start 1 else mark
    else begin
      if depth > 48 then fail Uncertain start;
      let rec read i =
        if i >= size then fail Literal start;
        match at i with
        | '\'' ->
          let last = advance source ((=) '\'') i in
          if last - i >= 3 then last else read last
        | '$' ->
          let last = advance source ((=) '$') i in
          if mark > start && last - i >= mark - start && has last "{"
          then read (term depth last) else read last
        | _ -> read (i+1)
      in read (mark + 3)
    end
  and heredoc depth start =
    if depth > 48 then fail Uncertain start;
    let offset = start + (if has start "<<-" then 3 else 2) in
    let eol = line_end source offset in
    let tag = slice source offset eol in
    if tag = "" || String.exists ascii_whitespace tag then fail Here start;
    let rec next i =
      if i >= size then fail Here start;
      if line_start source i && String.trim (slice source i (line_end source i)) = tag
      then line_end source i
      else if has i "$${" || has i "%%{" then next (i + 3)
      else if has i "${" || has i "%{" then next (term depth (i + 1))
      else next (i + 1)
    in next (consume_newline source eol)
  in if lang = Groovy then groovy 0 first else if lang = Bicep then bicep 0 first else if lang = Hcl && has first "<<" then heredoc 0 first else quoted 0 first width

let jsonnet_block source first =
  let end_line = line_end source first in
  let from = if starts source first "|||-" then first + 4 else first + 3 in
  if String.trim (slice source from end_line) <> "" then fail Literal first;
  let rec read prefix i =
    if i >= Bytes.length source then fail Literal first;
    let last = line_end source i in
    let next = consume_newline source last in
    if last = i then read prefix next else
    let rec space j =
      if j < last && ascii_whitespace (Bytes.get source j) then space (j + 1) else j in
    let content = space i in
    match prefix with
    | None -> if content = i then fail Literal first else read (Some (slice source i content)) next
    | Some margin when starts source i margin -> read prefix next
    | Some _ when starts source content "|||" -> content + 3
    | Some _ -> fail Literal first
  in read None (consume_newline source end_line)

let cue source start =
  let at = Bytes.get source and has = starts source and length = Bytes.length source in
  let rec quoted depth first =
    let q = advance source ((=) '#') first in
    if q = length || not (String.contains "\"'" (at q)) then q else begin
      if depth > 48 then fail Uncertain first;
      let width = if has q (String.make 3 (at q)) then 3 else 1 in
      let marks = slice source first q in
      let escape = "\\" ^ marks and close = String.make width (at q) ^ marks in
      let rec read margin i =
        if i >= length then fail Literal first
        else if (width = 1 || margin) && has i close then i + String.length close
        else if has i escape then begin
          let j = i + String.length escape in
          if j = length then fail Literal first
          else if at j = '(' then read false (term depth j)
          else if ascii_whitespace (at j) then read false j
          else read false (j+1)
        end else match at i with
        | '\n' | '\r' -> if width = 1 then fail Literal first else read true (i+1)
        | ' ' | '\t' -> read margin (i+1)
        | _ -> read false (i+1)
      in read false (q + width)
    end
  and term depth first =
    let rec skip level i =
      if i >= length then fail Uncertain first;
      match at i with
      | '(' -> skip (level+1) (i+1)
      | ')' -> if level = 1 then i+1 else skip (level-1) (i+1)
      | '"' | '\'' | '#' -> skip level (quoted (depth + 1) i)
      | '/' when has i "//" -> skip level (line_end source i)
      | _ -> skip level (i+1)
    in skip 1 (first+1)
  in quoted 0 start

let bicep_pragma source i =
  let test word =
    let after = i + String.length word in
    starts source i word && (after = Bytes.length source || ascii_whitespace (Bytes.get source after)) in
  List.find_opt test ["#disable-next-line"; "#disable-diagnostics"; "#restore-diagnostics"]

let rec bicep_codes source last =
  let first = advance source (function ' ' | '\t' -> true | _ -> false) last in
  let after = advance source (fun c -> alnum c || c = '_' || c = '-') first in
  if after = first then last else bicep_codes source after

let puppet_tag source first =
  let stop = advance source (fun c -> not (String.contains ")\r\n" c)) (first + 2) in
  if not (starts source stop ")") then fail Here first;
  let name = advance source (fun c -> not (String.contains "):/" c)) (first + 2) in
  let text = String.trim (slice source (first + 2) name) in
  let len = String.length text in
  let label =
    if len = 0 then fail Here first
    else if text.[0] <> '"' then text
    else if len <= 2 || text.[len - 1] <> '"' then fail Here first
    else String.sub text 1 (len - 2) in
  (first, label), stop + 1

let puppet_body source i (first, label) =
  let skip c line =
    if String.length line > 0 && line.[0] = c then
      String.trim (String.sub line 1 (String.length line - 1))
    else line in
  let rec body pos =
    if pos >= Bytes.length source then fail Here first;
    let last = line_end source pos in
    let line = String.trim (slice source pos last) in
    let margin = skip '|' line in
    let after = consume_newline source last in
    if line = label || margin = label || skip '-' margin = label then after else body after
  in body i

let literal source lang i =
  match lang, Bytes.get source i with
  | Meson, '\'' when starts source i "'''" -> through source i (i + 3) "'''"
  | Meson, '\'' -> escaped_quote source i
  | Starlark, (('\'' | '"') as q) | (Just | Opam), ('"' as q) ->
      let triple = String.make 3 q in
      if starts source i triple then escaped_region source i triple else escaped_quote source i
  | Just, (('\'' | '`') as q) ->
      let triple = String.make 3 q in
      let close = if starts source i triple then triple else String.make 1 q in
      through source i (i + String.length close) close
  | (Gitconfig | Earthly | Fish), '\\' -> i + 2
  | Fish, '"' -> shell_string source lang i
  | (Earthly | Jsonnet | Protobuf), ('\'' | '"') | Fish, '\'' -> escaped_quote source i
  | Nushell, '$' when starts source i "$\"" || starts source i "$'" -> shell_string source lang (i + 1)
  | Nushell, _ -> nu_literal source i
  | Rego, '`' -> through source i (i + 1) "`"
  | Rego, '$' when starts source i "$\"" || starts source i "$`" -> template source lang (i + 1) 1
  | Hcl, '"' -> template source lang i 1
  | Hcl, '<' when starts source i "<<" -> template source lang i 1
  | (Nix | Dhall), '"' -> template source lang i 1
  | (Nix | Dhall), '\'' when starts source i "''" -> template source lang i 2
  | Nix, ('a'..'z' | 'A'..'Z' | '_') -> nix_name source i
  | Dhall, '`' -> through source i (i+1) "`"
  | Dhall, ('a'..'z' | 'A'..'Z' | '_' | '/') -> dhall_name source i
  | Jsonnet, '@' when starts source i "@'" || starts source i "@\"" -> repeated_quote source (i+1)
  | Jsonnet, '|' when starts source i "|||" -> jsonnet_block source i
  | Cue, ('#'|'\''|'"') -> cue source i
  | Bicep, ('\'' | '$') -> template source lang i 1
  | Groovy, ('\'' | '"') -> template source lang i 1
  | Puppet, '"' -> template source lang i 1
  | Puppet, '\'' -> escaped_quote source i
  | Puppet, '/' when slashy source i -> escaped_quote source i
  | Cmake, '\\' -> i + 2
  | Cmake, '[' -> Option.value (bracket source i) ~default:(i + 1)
  | Dune, '"' when starts source i "\"\\|" || starts source i "\"\\>" ->
      Option.value (Bytes.index_from_opt source (i + 3) '\n') ~default:(Bytes.length source)
  | (Cmake | Dune | Gn | Gitconfig | Rego), '"' -> escaped_quote source i
  | _ -> i + 1

let rec recipe_after source last =
  if last >= Bytes.length source then false else
  let start = consume_newline source last in
  let finish = line_end source start in
  let line = slice source start finish in
  if String.length line = 0 || String.contains " \t#" line.[0] then false
  else if line.[0] = '[' then
    let attr = String.sub line 1 (String.length line - 1) |> String.trim in
    if String.starts_with ~prefix:"doc(" attr || String.starts_with ~prefix:"doc]" attr then false
    else recipe_after source finish
  else match String.index_opt line ':' with
    | None -> false
    | Some at -> not (starts source (start + at) ":=")

let script source lang emit =
  let at = Bytes.get source and has = starts source in
  let annotation = ref None in
  let doc_group = ref (0, false) in
  let line i =
    let last = line_end source i in
    if (lang = Earthly || lang = Puppet) && i >= fst !doc_group then doc_group := doc_block lang source i last;
    let kind = if lang = Rego && line_start source i &&
         (!annotation = Some i || String.trim (slice source (i + 1) last) = "METADATA") then begin
        annotation := Some (consume_newline source last);
        LoadBearing
      end else if snd !doc_group || (lang = Just && line_start source i && recipe_after source last)
      then DocLine else Line in
    emit kind i last;
    last in
  let documents = ref [] in
  let step i = match lang, at i with
    | (Nix | Puppet | Jsonnet | Meson | Gn | Starlark | Just), '#' -> line i
    | Just, (' ' | '\t') when line_start source i -> line_end source i
    | Dune, ';' | Gitconfig, (';' | '#') -> line i
    | Opam, '(' when has i "(*" ->
        let finish = block source i "(*" "*)" in
        emit Block i finish;
        finish
    | Opam, '#' -> line i
    | Earthly, '#' when line_start source i || (i > 0 && ascii_whitespace (at (i - 1))) -> line i
    | Fish, '\\' when has i "\\\n" && not (argument_start ~escape:'\\' source i ";|(&") ->
        let rec resume pos =
          if has pos "\\\n" then resume (pos + 2)
          else if has pos "#" then line_end source pos
          else pos in
        resume (i + 2)
    | Fish, '\\' when has i "\\\n" ->
        let rec comments pos =
          let first = advance source (function ' ' | '\t' -> true | _ -> false) pos in
          if not (has first "#") then first else
          let last = line_end source first in
          emit LoadBearing first last;
          comments (consume_newline source last) in
        comments (i + 2)
    | Fish, '#' when argument_start ~escape:'\\' source i ";|(&" -> line i
    | Nushell, '#' when argument_start source i ";|({[" -> line i
    | (Protobuf | Hcl | Nix | Jsonnet | Bicep | Groovy | Puppet), '/' when has i "/*" ->
        let last = block ~nested:false source i "/*" "*/" in
        let doc = (lang = Nix || lang = Groovy) && has i "/**" && not (String.contains "*/" (at (i + 3))) in
        emit (if doc then DocBlock else Block) i last;
        last
    | (Protobuf | Hcl | Jsonnet | Cue | Bicep | Groovy), '/' when has i "//" -> line i
    | (Hcl | Rego), '#' -> line i
    | Dhall, '-' when has i "--" -> line i
    | Dhall, '{' when has i "{-" ->
        let last = block source i "{-" "-}" in
        emit Block i last;
        last
    | Bicep, '#' ->
        (match bicep_pragma source i with
        | None -> i + 1
        | Some word ->
          let last = bicep_codes source (i + String.length word) in
          emit LoadBearing i last;
          last)
    | Puppet, '@' when has i "@(" ->
        let tag, after = puppet_tag source i in
        documents := tag :: !documents;
        after
    | Puppet, ('\n' | '\r') when !documents <> [] ->
        let pending = List.rev !documents in
        documents := [];
        List.fold_left (puppet_body source) (consume_newline source i) pending
    | Cmake, '#' ->
      (match (try bracket source (i + 1) with Unclosed _ -> fail Comment i) with
       | Some finish -> emit Block i finish; finish
       | None -> line i)
    | _ -> literal source lang i in
  let rec visit before i =
    if i >= Bytes.length source then
      match List.rev !documents with [] -> () | (first,_)::_ -> fail Here first
    else if lang = Groovy && groovy_slash_start source i before then
      visit None (template source lang i 1)
    else
      let next = step i in
      let prefix = if lang = Groovy && not (groovy_trivia source i) then Some next else before in
      visit prefix next in
  let start = byte_order_mark_width source in
  if has start "#!" then begin
    let last = line_end source start in
    emit Shebang start last;
    visit (Some last) last
  end else visit (Some start) start

let header text =
  let skip = if String.starts_with ~prefix:"//" text then 2
    else if String.starts_with ~prefix:"#" text then 1 else 0 in
  String.sub text skip (String.length text - skip) |> String.trim

let nix_shell_option raw =
  let space c = c = '\011' || ascii_whitespace c in
  let source = Bytes.unsafe_of_string raw in
  starts source 0 "#!" &&
  let first = advance source space 2 in
  let name = "nix-shell" in
  let after = first + String.length name in
  starts source first name &&
  (after = String.length raw || space raw.[after])

let instruction lang raw =
  match lang with
  | Gn when List.mem (first_word (header raw)) ["NOSORT"; "KEEPDUPS"] -> Some Directive
  | Starlark when header raw = "keep" || first_word (header raw) = "keep:" -> Some LoadBearing
  | Starlark when first_word (header raw) = "buildifier:" -> Some Directive
  | Starlark when String.starts_with ~prefix:"gazelle:" (header raw) -> Some LoadBearing
  | Protobuf when first_word (header raw) = "buf:lint:ignore" -> Some Directive
  | Rego when String.starts_with ~prefix:"regal ignore:" (header raw) -> Some Directive
  | Hcl when List.mem (first_word (header raw)) ["tflint-ignore:"; "tflint-ignore-file:"] -> Some Directive
  | Hcl when List.exists (fun prefix -> String.starts_with ~prefix (header raw))
      ["tfsec:ignore:"; "terrascan:skip="; "checkov:skip="; "trivy:ignore:"] -> Some Directive
  | Nix | Shell | Python | Ruby | Perl | R | Fish | Nushell | Powershell
    when nix_shell_option raw -> Some LoadBearing
  | Bicep -> Option.map (fun _ -> LoadBearing) (bicep_pragma (Bytes.of_string raw) 0)
  | Groovy ->
      let n = String.length raw in
      let body = if n >= 4 && String.starts_with ~prefix:"/*" raw && String.ends_with ~suffix:"*/" raw then String.trim (String.sub raw 2 (n-4)) else header raw in
      if List.mem (first_word body) ["groovylint-disable";"groovylint-enable";"groovylint-disable-line";"groovylint-disable-next-line"] then Some Directive else None
  | Powershell when String.lowercase_ascii (first_word raw) = "#requires" -> Some LoadBearing
  | Powershell when String.starts_with ~prefix:"# SIG # Begin signature block" raw && String.ends_with ~suffix:"# SIG # End signature block" raw -> Some LoadBearing
  | Powershell when List.mem (String.lowercase_ascii (first_word raw)) ["#region"; "#endregion"] -> Some Directive
  | Puppet when String.starts_with ~prefix:"#" raw && (String.starts_with ~prefix:"lint:ignore:" (header raw) || first_word (header raw) = "lint:endignore") -> Some Directive
  | Cmake ->
    let body = header raw in
    let word = if String.starts_with ~prefix:"#[[" raw then
        first_word (String.sub body 2 (String.length body - 2)) else first_word body in
    if word = "cmake-format:" || word = "cmf:" then Some Directive else None
  | _ -> None
