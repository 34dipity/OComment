_ocomment() {
    local i cur prev opts cmd
    COMPREPLY=()
    if [[ "${BASH_VERSINFO[0]}" -ge 4 ]]; then
        cur="$2"
    else
        cur="${COMP_WORDS[COMP_CWORD]}"
    fi
    prev="$3"
    cmd=""
    opts=""

    for i in "${COMP_WORDS[@]:0:COMP_CWORD}"
    do
        case "${cmd},${i}" in
            ",$1")
                cmd="ocomment"
                ;;
            ocomment,check)
                cmd="ocomment__subcmd__check"
                ;;
            ocomment,completions)
                cmd="ocomment__subcmd__completions"
                ;;
            ocomment,config)
                cmd="ocomment__subcmd__config"
                ;;
            ocomment,coverage)
                cmd="ocomment__subcmd__coverage"
                ;;
            ocomment,diff)
                cmd="ocomment__subcmd__diff"
                ;;
            ocomment,doctor)
                cmd="ocomment__subcmd__doctor"
                ;;
            ocomment,fix)
                cmd="ocomment__subcmd__fix"
                ;;
            ocomment,help)
                cmd="ocomment__subcmd__help"
                ;;
            ocomment,hook)
                cmd="ocomment__subcmd__hook"
                ;;
            ocomment,init)
                cmd="ocomment__subcmd__init"
                ;;
            ocomment,languages)
                cmd="ocomment__subcmd__languages"
                ;;
            ocomment,lsp)
                cmd="ocomment__subcmd__lsp"
                ;;
            ocomment,man)
                cmd="ocomment__subcmd__man"
                ;;
            ocomment,plugin)
                cmd="ocomment__subcmd__plugin"
                ;;
            ocomment,profiles)
                cmd="ocomment__subcmd__profiles"
                ;;
            ocomment,ratchet)
                cmd="ocomment__subcmd__ratchet"
                ;;
            ocomment,scan)
                cmd="ocomment__subcmd__scan"
                ;;
            ocomment,selftest)
                cmd="ocomment__subcmd__selftest"
                ;;
            ocomment,strip)
                cmd="ocomment__subcmd__strip"
                ;;
            ocomment,tags)
                cmd="ocomment__subcmd__tags"
                ;;
            ocomment__subcmd__help,check)
                cmd="ocomment__subcmd__help__subcmd__check"
                ;;
            ocomment__subcmd__help,completions)
                cmd="ocomment__subcmd__help__subcmd__completions"
                ;;
            ocomment__subcmd__help,config)
                cmd="ocomment__subcmd__help__subcmd__config"
                ;;
            ocomment__subcmd__help,coverage)
                cmd="ocomment__subcmd__help__subcmd__coverage"
                ;;
            ocomment__subcmd__help,diff)
                cmd="ocomment__subcmd__help__subcmd__diff"
                ;;
            ocomment__subcmd__help,doctor)
                cmd="ocomment__subcmd__help__subcmd__doctor"
                ;;
            ocomment__subcmd__help,fix)
                cmd="ocomment__subcmd__help__subcmd__fix"
                ;;
            ocomment__subcmd__help,help)
                cmd="ocomment__subcmd__help__subcmd__help"
                ;;
            ocomment__subcmd__help,hook)
                cmd="ocomment__subcmd__help__subcmd__hook"
                ;;
            ocomment__subcmd__help,init)
                cmd="ocomment__subcmd__help__subcmd__init"
                ;;
            ocomment__subcmd__help,languages)
                cmd="ocomment__subcmd__help__subcmd__languages"
                ;;
            ocomment__subcmd__help,lsp)
                cmd="ocomment__subcmd__help__subcmd__lsp"
                ;;
            ocomment__subcmd__help,man)
                cmd="ocomment__subcmd__help__subcmd__man"
                ;;
            ocomment__subcmd__help,plugin)
                cmd="ocomment__subcmd__help__subcmd__plugin"
                ;;
            ocomment__subcmd__help,profiles)
                cmd="ocomment__subcmd__help__subcmd__profiles"
                ;;
            ocomment__subcmd__help,ratchet)
                cmd="ocomment__subcmd__help__subcmd__ratchet"
                ;;
            ocomment__subcmd__help,scan)
                cmd="ocomment__subcmd__help__subcmd__scan"
                ;;
            ocomment__subcmd__help,selftest)
                cmd="ocomment__subcmd__help__subcmd__selftest"
                ;;
            ocomment__subcmd__help,strip)
                cmd="ocomment__subcmd__help__subcmd__strip"
                ;;
            ocomment__subcmd__help,tags)
                cmd="ocomment__subcmd__help__subcmd__tags"
                ;;
            ocomment__subcmd__help__subcmd__plugin,add)
                cmd="ocomment__subcmd__help__subcmd__plugin__subcmd__add"
                ;;
            ocomment__subcmd__help__subcmd__plugin,list)
                cmd="ocomment__subcmd__help__subcmd__plugin__subcmd__list"
                ;;
            ocomment__subcmd__help__subcmd__plugin,new)
                cmd="ocomment__subcmd__help__subcmd__plugin__subcmd__new"
                ;;
            ocomment__subcmd__help__subcmd__plugin,remove)
                cmd="ocomment__subcmd__help__subcmd__plugin__subcmd__remove"
                ;;
            ocomment__subcmd__help__subcmd__plugin,update)
                cmd="ocomment__subcmd__help__subcmd__plugin__subcmd__update"
                ;;
            ocomment__subcmd__help__subcmd__plugin,verify)
                cmd="ocomment__subcmd__help__subcmd__plugin__subcmd__verify"
                ;;
            ocomment__subcmd__plugin,add)
                cmd="ocomment__subcmd__plugin__subcmd__add"
                ;;
            ocomment__subcmd__plugin,help)
                cmd="ocomment__subcmd__plugin__subcmd__help"
                ;;
            ocomment__subcmd__plugin,list)
                cmd="ocomment__subcmd__plugin__subcmd__list"
                ;;
            ocomment__subcmd__plugin,new)
                cmd="ocomment__subcmd__plugin__subcmd__new"
                ;;
            ocomment__subcmd__plugin,remove)
                cmd="ocomment__subcmd__plugin__subcmd__remove"
                ;;
            ocomment__subcmd__plugin,update)
                cmd="ocomment__subcmd__plugin__subcmd__update"
                ;;
            ocomment__subcmd__plugin,verify)
                cmd="ocomment__subcmd__plugin__subcmd__verify"
                ;;
            ocomment__subcmd__plugin__subcmd__help,add)
                cmd="ocomment__subcmd__plugin__subcmd__help__subcmd__add"
                ;;
            ocomment__subcmd__plugin__subcmd__help,help)
                cmd="ocomment__subcmd__plugin__subcmd__help__subcmd__help"
                ;;
            ocomment__subcmd__plugin__subcmd__help,list)
                cmd="ocomment__subcmd__plugin__subcmd__help__subcmd__list"
                ;;
            ocomment__subcmd__plugin__subcmd__help,new)
                cmd="ocomment__subcmd__plugin__subcmd__help__subcmd__new"
                ;;
            ocomment__subcmd__plugin__subcmd__help,remove)
                cmd="ocomment__subcmd__plugin__subcmd__help__subcmd__remove"
                ;;
            ocomment__subcmd__plugin__subcmd__help,update)
                cmd="ocomment__subcmd__plugin__subcmd__help__subcmd__update"
                ;;
            ocomment__subcmd__plugin__subcmd__help,verify)
                cmd="ocomment__subcmd__plugin__subcmd__help__subcmd__verify"
                ;;
            *)
                ;;
        esac
    done

    case "${cmd}" in
        ocomment)
            opts="-j -q -v -h -V --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help --version check fix diff scan strip lsp init config languages profiles plugin completions coverage tags ratchet hook selftest doctor man help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 1 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__check)
            opts="-j -q -v -h --staged --index-only --base --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --base)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__completions)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help bash elvish fish powershell zsh"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__config)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help show locate explain schema"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__coverage)
            opts="-j -q -v -h --staged --index-only --base --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --base)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__diff)
            opts="-j -q -v -h --staged --index-only --base --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --base)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__doctor)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__fix)
            opts="-i -j -q -v -h --staged --index-only --base --dry-run --tidy --interactive --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --base)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help)
            opts="check fix diff scan strip lsp init config languages profiles plugin completions coverage tags ratchet hook selftest doctor man help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__check)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__completions)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__config)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__coverage)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__diff)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__doctor)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__fix)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__help)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__hook)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__init)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__languages)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__lsp)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__man)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__plugin)
            opts="add remove list update verify new"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__plugin__subcmd__add)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__plugin__subcmd__list)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__plugin__subcmd__new)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__plugin__subcmd__remove)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__plugin__subcmd__update)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__plugin__subcmd__verify)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__profiles)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__ratchet)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__scan)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__selftest)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__strip)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__help__subcmd__tags)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__hook)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help claude-code"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__init)
            opts="-j -q -v -h --tidy --fix --force --stdout --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help config lefthook"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__languages)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__lsp)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__man)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help add remove list update verify new help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__add)
            opts="-j -q -v -h --name --sha256 --identity --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --name)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --sha256)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --identity)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__help)
            opts="add remove list update verify new help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__help__subcmd__add)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__help__subcmd__help)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__help__subcmd__list)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__help__subcmd__new)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__help__subcmd__remove)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__help__subcmd__update)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__help__subcmd__verify)
            opts=""
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 4 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__list)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__new)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__remove)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__update)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__plugin__subcmd__verify)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 3 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__profiles)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__ratchet)
            opts="-j -q -v -h --update --staged --index-only --base --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --base)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__scan)
            opts="-j -q -v -h --staged --index-only --base --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --base)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__selftest)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__strip)
            opts="-j -q -v -h --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
        ocomment__subcmd__tags)
            opts="-j -q -v -h --staged --index-only --base --config --policy --layout --language --stdin-filename --dialect --keep-kind --remove-kind --include-generated --deny-skipped --force-invalid --force-protected --format --color --hyperlinks --no-preview --annotation-level --explain --source-map --trace --progress --jobs --summary --quiet --verbose --help"
            if [[ ${cur} == -* || ${COMP_CWORD} -eq 2 ]] ; then
                COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
                return 0
            fi
            case "${prev}" in
                --base)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --config)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --policy)
                    COMPREPLY=($(compgen -W "none conservative standard all" -- "${cur}"))
                    return 0
                    ;;
                --layout)
                    COMPREPLY=($(compgen -W "lines columns compact" -- "${cur}"))
                    return 0
                    ;;
                --language)
                    COMPREPLY=($(compgen -W "rust ocaml c cpp go java javascript typescript python shell html css jsonc sql kotlin toml lua yaml php ruby zig r dart swift csharp scala vue svelte markdown perl haskell lean rocq agda idris isabelle sml fstar whyml dafny boogie viper tla quint alloy smtlib pvs acl2 metamath mizar twelf tptp nusmv promela ada systemverilog cryptol saw dedukti lambdapi abella beluga easycrypt proverif tamarin prism bmethod vhdl dimacs cabal ninja properties ini batch dockerfile makefile cmake meson gn starlark just gitconfig opam dune dotenv earthly fish nushell protobuf rego hcl nix dhall jsonnet cue bicep groovy powershell puppet xml jinja gotemplate bazelrc xcconfig" -- "${cur}"))
                    return 0
                    ;;
                --stdin-filename)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --dialect)
                    COMPREPLY=($(compgen -W "standard jsx tsx objective-c objective-cpp gnu-c gnu-cpp cuda posix-sh bash53 zsh postgresql mysql sqlite t-sql oracle scss sass literate-haskell literate-idris literate-agda agda-markdown idris-markdown agda-typst idris-typst agda-org idris-org idris-tex idris-package agda-rst agda-forester cryptol-tex cryptol-rst cryptol-markdown" -- "${cur}"))
                    return 0
                    ;;
                --keep-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --remove-kind)
                    COMPREPLY=($(compgen -W "line block doc-line doc-block directive license html-comment shebang encoding optimizer-hint version-comment load-bearing" -- "${cur}"))
                    return 0
                    ;;
                --deny-skipped)
                    COMPREPLY=($(compgen -W "unknown-language unreadable too-large binary language-disabled" -- "${cur}"))
                    return 0
                    ;;
                --format)
                    COMPREPLY=($(compgen -W "human review json jsonl sarif github agent" -- "${cur}"))
                    return 0
                    ;;
                --color)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --hyperlinks)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --annotation-level)
                    COMPREPLY=($(compgen -W "error warning notice" -- "${cur}"))
                    return 0
                    ;;
                --trace)
                    COMPREPLY=($(compgen -W "off human json" -- "${cur}"))
                    return 0
                    ;;
                --progress)
                    COMPREPLY=($(compgen -W "auto always never" -- "${cur}"))
                    return 0
                    ;;
                --jobs)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                -j)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                --summary)
                    COMPREPLY=($(compgen -f "${cur}"))
                    return 0
                    ;;
                *)
                    COMPREPLY=()
                    ;;
            esac
            COMPREPLY=( $(compgen -W "${opts}" -- "${cur}") )
            return 0
            ;;
    esac
}

if [[ "${BASH_VERSINFO[0]}" -eq 4 && "${BASH_VERSINFO[1]}" -ge 4 || "${BASH_VERSINFO[0]}" -gt 4 ]]; then
    complete -F _ocomment -o nosort -o bashdefault -o default ocomment
else
    complete -F _ocomment -o bashdefault -o default ocomment
fi
