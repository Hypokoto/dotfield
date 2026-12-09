# Dotfield Offline AI-Feel Zsh Layer (zero LLM, zero API, <5ms load)
# Provides: `ai`, `explain`, `fix`, and Ctrl+G inline prompt transform.
# ponytail: keyword-scored TSV (upgrade path: local embeddings if ever desired).

typeset -g _DOTFIELD_AI_INTENTS="${DOTFIELD_AI_INTENTS:-${0:A:h}/ai-intents.tsv}"
typeset -g _DOTFIELD_RUNNING_CMD=""
typeset -g _DOTFIELD_LAST_CMD=""
typeset -g _DOTFIELD_LAST_EXIT=0

_dotfield_ai_preexec() {
    _DOTFIELD_RUNNING_CMD="$1"
}

_dotfield_ai_precmd() {
    local rc=$?
    if [[ -n "$_DOTFIELD_RUNNING_CMD" && "$_DOTFIELD_RUNNING_CMD" != "fix" && "$_DOTFIELD_RUNNING_CMD" != fix\ * ]]; then
        _DOTFIELD_LAST_CMD="$_DOTFIELD_RUNNING_CMD"
        _DOTFIELD_LAST_EXIT=$rc
    fi
    _DOTFIELD_RUNNING_CMD=""
}

autoload -Uz add-zsh-hook
add-zsh-hook preexec _dotfield_ai_preexec
add-zsh-hook precmd _dotfield_ai_precmd

_dotfield_ai_print_cmd() {
    local prefix="$1" cmd="$2" suffix="${3:-}"
    print -Pn -- "$prefix"
    print -rn -- "$cmd"
    print -P -- "$suffix"
}

# Rank intents from ai-intents.tsv by query tokens (passes query via ENVIRON to avoid awk -v escaping).
# Output: score \t category \t intent \t command \t risk
_dotfield_ai_search() {
    local query="$*"
    [[ -r "$_DOTFIELD_AI_INTENTS" ]] || return 0

    DOTFIELD_AI_QUERY="$query" awk '
    BEGIN {
        FS = "\t"; OFS = "\t"
        lq = tolower(ENVIRON["DOTFIELD_AI_QUERY"])
        n = split(lq, toks, /[[:space:]]+/)
    }
    NF >= 4 && $1 !~ /^#/ {
        hay = tolower($1 " " $2 " " $3)
        score = 0
        for (i = 1; i <= n; i++) {
            if (toks[i] != "" && index(hay, toks[i]) > 0) score += 10
        }
        if (lq != "" && index(tolower($2), lq) > 0) score += 25
        if (lq == "" || score > 0) print score, $1, $2, $3, $4
    }' "$_DOTFIELD_AI_INTENTS" | sort -t$'\t' -k1,1nr -k3,3
}

# Insert command into editable ZLE prompt, or prompt [e/y/n] for safe non-templated commands.
_dotfield_ai_dispatch() {
    local cmd="$1" risk="${2:-safe}"
    [[ -z "$cmd" ]] && return 1

    if [[ "$risk" == "destructive" ]]; then
        _dotfield_ai_print_cmd "%F{#BE3F50}⚠ destructive%f %F{#04C5F0}" "$cmd" "%f (edit-only)"
        print -z -- "$cmd"
        return 0
    fi

    # Commands containing <placeholder> tokens must be edited first (prevents shell < redirection).
    if [[ "$cmd" == *\<*\>* ]]; then
        _dotfield_ai_print_cmd "%F{#7CD699}❯%f %F{#04C5F0}" "$cmd" "%f (fill <placeholders> in prompt)"
        print -z -- "$cmd"
        return 0
    fi

    _dotfield_ai_print_cmd "%F{#7CD699}❯%f %F{#04C5F0}" "$cmd" "%f"
    printf "  [Enter/e] edit in prompt  [y] run  [n] cancel: "
    local reply=""
    read -rk1 reply
    echo ""
    case "$reply" in
        y|Y) eval "$cmd" ;;
        n|N) return 0 ;;
        *)   print -z -- "$cmd" ;;
    esac
}

ai() {
    local query="$*"
    local picked=""
    if command -v fzf >/dev/null 2>&1; then
        picked="$(_dotfield_ai_search "$query" | fzf \
            --delimiter=$'\t' \
            --with-nth=2,3,4 \
            --preview='printf "Command:\n  %s\n\nRisk: %s\n" {4} {5}' \
            --preview-window=down:4:wrap \
            --select-1 --exit-0 \
            --header='ai> Enter: select | Esc: cancel')"
    else
        picked="$(_dotfield_ai_search "$query" | head -n 1)"
    fi

    if [[ -z "$picked" ]]; then
        _dotfield_ai_print_cmd "%F{#BE3F50}ai:%f no offline intent matched '" "$query" "'" >&2
        return 1
    fi

    local cmd risk
    cmd="$(printf '%s' "$picked" | cut -f4)"
    risk="$(printf '%s' "$picked" | cut -f5)"
    _dotfield_ai_dispatch "$cmd" "$risk"
}

# Inline ZLE widget (Ctrl+G): transform typed natural language into a command in-place.
_dotfield_ai_inline() {
    local query="$BUFFER"
    [[ -z "$query" ]] && return 0
    local picked
    if command -v fzf >/dev/null 2>&1; then
        zle -I
        picked="$(_dotfield_ai_search "$query" | fzf \
            --delimiter=$'\t' --with-nth=2,3,4 \
            --select-1 --exit-0 --height=40%)"
    else
        picked="$(_dotfield_ai_search "$query" | head -n 1)"
    fi
    if [[ -n "$picked" ]]; then
        BUFFER="$(printf '%s' "$picked" | cut -f4)"
        local idx=${BUFFER[(i)<]}
        if (( idx <= ${#BUFFER} )); then
            CURSOR=$(( idx - 1 ))
        else
            CURSOR=${#BUFFER}
        fi
    fi
    zle reset-prompt
}
zle -N _dotfield_ai_inline
bindkey -M viins '^G' _dotfield_ai_inline
bindkey -M vicmd '^G' _dotfield_ai_inline

# Offline command + flag explainer using local tealdeer cache + bounded --help flag lookup.
explain() {
    if [[ $# -eq 0 ]]; then
        echo "Usage: explain \"<command with flags>\""
        return 1
    fi
    local input="$*"
    local -a words=(${=input})
    local bin="${words[1]}"

    if command -v tldr >/dev/null 2>&1; then
        print -P "%F{#04C5F0}=== tldr ($bin) ===%f"
        timeout 2s tldr "$bin" </dev/null 2>/dev/null || print -P "%F{#71827E}(no offline tldr page for $bin)%f"
    fi

    local -a flags=()
    local w i ch
    for w in "${words[@]:1}"; do
        if [[ "$w" == --* && ${#w} -gt 2 ]]; then
            flags+=("$w")
        elif [[ "$w" == -* && ${#w} -gt 1 ]]; then
            for (( i=2; i<=${#w}; i++ )); do
                ch="${w[$i]}"
                flags+=("-$ch")
            done
        fi
    done

    if (( ${#flags[@]} > 0 )) && command -v "$bin" >/dev/null 2>&1; then
        local help_txt
        help_txt="$(timeout 2s command "$bin" --help </dev/null 2>&1 || true)"
        if [[ -n "$help_txt" ]]; then
            print -P "\n%F{#7CD699}=== Flags ===%f"
            local f match
            for f in "${flags[@]}"; do
                match="$(DOTFIELD_EXPLAIN_FLAG="$f" awk '
                    BEGIN { fl = ENVIRON["DOTFIELD_EXPLAIN_FLAG"]; len = length(fl) }
                    {
                        line = $0
                        sub(/^[[:space:]]+/, "", line)
                        if (substr(line, 1, len) == fl) {
                            nxt = substr(line, len + 1, 1)
                            if (nxt == "" || nxt == "," || nxt == " " || nxt == "\t" || nxt == "=") {
                                print line
                                exit
                            }
                        }
                    }' <<< "$help_txt")"
                if [[ -n "$match" ]]; then
                    _dotfield_ai_print_cmd "  %F{#04C5F0}" "$f" "  $match%f"
                else
                    _dotfield_ai_print_cmd "  %F{#04C5F0}" "$f" "%f  (see \`man $bin\`)"
                fi
            done
        fi
    fi
}

# Safe last-command error fixer (Tier 1: exit-code rules; Tier 2: sanitized allowlisted stderr).
fix() {
    local cmd="${_DOTFIELD_LAST_CMD}"
    local code="${_DOTFIELD_LAST_EXIT}"
    if [[ -z "$cmd" || "$code" -eq 0 ]]; then
        print -P "%F{#7CD699}fix:%f last command succeeded (or nothing recorded)."
        return 0
    fi

    local -a parts=(${=cmd})
    local bin="${parts[1]}"
    local suggestion=""

    # Tier 1: zero-rerun deterministic rules
    if (( code == 127 )); then
        local cand=""
        if (( ${#bin} >= 3 )); then
            cand="$(whence -pm "${bin}*" 2>/dev/null | head -n 1)"
        fi
        if [[ -n "$cand" ]]; then
            suggestion="${cand:t}"
            (( ${#parts[@]} > 1 )) && suggestion="$suggestion ${parts[@]:1}"
        elif [[ -x /usr/bin/pacman ]]; then
            _dotfield_ai_print_cmd "%F{#11AEB3}fix:%f '$bin' not found. Try: %F{#04C5F0}pacman -F " "$bin" "%f"
            return 0
        fi
    elif (( code == 126 )); then
        suggestion="chmod +x $bin && $cmd"
    fi

    # Tier 2: sanitized, allowlisted non-destructive stderr capture
    if [[ -z "$suggestion" ]] && \
       [[ "$cmd" != *[\;\|\&\`\<\>$'\n']* && "$cmd" != *'$('* ]] && \
       [[ "$cmd" != *"--force"* && "$cmd" != *" -f"* && "$cmd" != *"--delete"* && "$cmd" != *"--hard"* ]]; then
        case "$cmd" in
            git\ push*|git\ pull*|git\ checkout*|git\ switch*|cargo\ check*|cargo\ clippy*|cargo\ test*|systemctl\ status*)
                local err
                err="$(GIT_TERMINAL_PROMPT=0 timeout 3s zsh -fc "$cmd" </dev/null 2>&1 || true)"
                if [[ "$err" == *"has no upstream branch"* ]]; then
                    suggestion="git push --set-upstream origin $(git branch --show-current 2>/dev/null || echo HEAD)"
                elif [[ "$err" == *"Permission denied"* ]]; then
                    suggestion="sudo $cmd"
                fi
                ;;
        esac
    fi

    if [[ -n "$suggestion" ]]; then
        _dotfield_ai_print_cmd "%F{#7CD699}fix:%f %F{#04C5F0}" "$suggestion" "%f"
        print -z -- "$suggestion"
    else
        _dotfield_ai_print_cmd "%F{#BE3F50}fix:%f no safe auto-fix for '" "$cmd" "' (exit $code). Try \`ai\`."
        return 1
    fi
}
