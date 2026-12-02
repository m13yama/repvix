# bash completion for repvix
_repvix() {
    local cur prev command candidates
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    command="${COMP_WORDS[1]}"

    if (( COMP_CWORD == 1 )); then
        candidates="init add import remove clone list status sync manifest completions help"
        COMPREPLY=( $(compgen -W "$candidates" -- "$cur") )
        return
    fi

    case "$prev" in
        --base-path|--path)
            COMPREPLY=( $(compgen -d -- "$cur") )
            return
            ;;
        --url|--name|--regex|--branch|-b|--group)
            return
            ;;
    esac

    case "$command" in
        init)
            candidates="--name --base-path --help"
            ;;
        add)
            candidates="--group --path --branch -b --help"
            ;;
        import)
            if [[ "$cur" != -* && " ${COMP_WORDS[*]} " != *" --regex "* ]]; then
                COMPREPLY=( $(compgen -d -- "$cur") )
                return
            fi
            candidates="--group --url --regex --branch -b --help"
            ;;
        remove)
            candidates="--regex --help $(repvix list 2>/dev/null | awk 'NR > 1 {print $1}')"
            ;;
        clone)
            candidates="--group --recover --help"
            ;;
        list|status)
            candidates="--help"
            ;;
        sync)
            candidates="--group --help"
            ;;
        manifest)
            if (( COMP_CWORD == 2 )); then
                candidates="list checkout export help"
            elif [[ "${COMP_WORDS[2]}" == checkout ]] && (( COMP_CWORD == 3 )); then
                candidates="$(repvix manifest list 2>/dev/null | awk '{print $NF}')"
            elif [[ "${COMP_WORDS[2]}" == export ]]; then
                candidates="--pin --copy --help"
            else
                candidates="--help"
            fi
            ;;
        completions)
            candidates="bash --help"
            ;;
        help)
            candidates="init add import remove clone list status sync manifest completions"
            ;;
        *)
            candidates="--help --version"
            ;;
    esac

    COMPREPLY=( $(compgen -W "$candidates" -- "$cur") )
}

complete -F _repvix repvix
