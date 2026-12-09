#!/usr/bin/env bash
# Dotfield Emergency High-RAM Process Kill Switch
# Standalone, compositor-agnostic helper (Niri & Sway) with UID isolation,
# protected-daemon blocklist, ancestor-chain exclusion, RSS floor,
# /proc starttime TOCTOU verification, SIGTERM -> SIGKILL escalation,
# flock cooldown, desktop notification, and systemd journal audit logging.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ -f "${SCRIPT_DIR}/lib/env.sh" ]]; then
    # shellcheck source=/dev/null
    source "${SCRIPT_DIR}/lib/env.sh"
elif [[ -f "${HOME}/.config/dotfield/scripts/lib/env.sh" ]]; then
    # shellcheck source=/dev/null
    source "${HOME}/.config/dotfield/scripts/lib/env.sh"
fi

if ! declare -F has_cmd >/dev/null 2>&1; then
    has_cmd() {
        command -v "$1" >/dev/null 2>&1
    }
fi

DRY_RUN=false
if [[ "${1:-}" == "--dry-run" ]]; then
    DRY_RUN=true
elif [[ -n "${1:-}" ]]; then
    printf 'Usage: %s [--dry-run]\n' "$(basename "$0")" >&2
    exit 2
fi

PROC_ROOT="${DOTFIELD_PROC_ROOT:-/proc}"
RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
MIN_RSS_KB="${DOTFIELD_MIN_RSS_KB:-262144}"       # 256 MiB floor
GRACE_TENTHS="${DOTFIELD_GRACE_TENTHS:-15}"       # 1.5s SIGTERM grace
COOLDOWN_MS="${DOTFIELD_COOLDOWN_MS:-2000}"       # 2s anti-repeat cooldown
SELF_PID="${DOTFIELD_SELF_PID:-$$}"
TARGET_UID="$(id -u)"
LOCK_FILE="${RUNTIME_DIR}/dotfield-kill-ram.lock"
TS_FILE="${RUNTIME_DIR}/dotfield-kill-ram.ts"
USER_PROTECTED_FILE="${XDG_CONFIG_HOME:-${HOME}/.config}/dotfield/kill-protected.list"

notify_user() {
    local urgency="$1"
    local title="$2"
    local body="$3"
    if has_cmd notify-send; then
        notify-send -a "Dotfield Kill Switch" -u "${urgency}" "${title}" "${body}" >/dev/null 2>&1 || true
    fi
}

audit_log() {
    local level="$1"
    local message="$2"
    if has_cmd logger; then
        logger -t dotfield-kill-ram -p "user.${level}" -- "${message}" >/dev/null 2>&1 || true
    fi
}

now_ms() {
    local ms
    ms="$(date +%s%3N 2>/dev/null || true)"
    if [[ "${ms}" =~ ^[0-9]+$ ]]; then
        printf '%s\n' "${ms}"
    else
        printf '%s000\n' "$(date +%s)"
    fi
}

collect_ancestors() {
    local cur="${SELF_PID}"
    local visited=","
    local hop=0
    local ppid=""
    while [[ "${cur}" =~ ^[0-9]+$ ]] && [[ "${cur}" -gt 1 ]] && [[ "${hop}" -lt 64 ]]; do
        if [[ "${visited}" == *",${cur},"* ]]; then
            break
        fi
        visited+="${cur},"
        if [[ -r "${PROC_ROOT}/${cur}/status" ]]; then
            ppid="$(awk '/^PPid:/ { print $2; exit }' "${PROC_ROOT}/${cur}/status" 2>/dev/null || true)"
            if [[ "${ppid}" =~ ^[0-9]+$ ]] && [[ "${ppid}" != "${cur}" ]]; then
                cur="${ppid}"
            else
                break
            fi
        else
            break
        fi
        hop=$((hop + 1))
    done
    printf '%s\n' "${visited}"
}

load_user_protected() {
    local list=""
    if [[ -r "${USER_PROTECTED_FILE}" ]]; then
        local line
        while IFS= read -r line || [[ -n "${line}" ]]; do
            line="${line%%#*}"
            line="${line#"${line%%[![:space:]]*}"}"
            line="${line%"${line##*[![:space:]]}"}"
            if [[ -n "${line}" ]]; then
                list+="${line}"$'\n'
            fi
        done < "${USER_PROTECTED_FILE}"
    fi
    printf '%s' "${list}"
}

verify_candidate_identity() {
    local pid="$1"
    local expected_uid="$2"
    local expected_start="$3"
    local expected_comm="$4"

    [[ -r "${PROC_ROOT}/${pid}/status" ]] || return 1
    [[ -r "${PROC_ROOT}/${pid}/stat" ]] || return 1
    [[ -r "${PROC_ROOT}/${pid}/comm" ]] || return 1

    DOTFIELD_EXP_COMM="${expected_comm}" LC_ALL=C awk \
        -v exp_uid="${expected_uid}" \
        -v exp_start="${expected_start}" \
        -v status_path="${PROC_ROOT}/${pid}/status" \
        -v stat_path="${PROC_ROOT}/${pid}/stat" \
        -v comm_path="${PROC_ROOT}/${pid}/comm" '
        BEGIN {
            exp_comm = ENVIRON["DOTFIELD_EXP_COMM"]
            uid_ok = 0
            while ((getline line < status_path) > 0) {
                if (line ~ /^Uid:/) {
                    split(line, u, /[ \t]+/)
                    if (u[2] == exp_uid && u[3] == exp_uid) {
                        uid_ok = 1
                    }
                    break
                }
            }
            close(status_path)
            if (!uid_ok) exit 1

            comm = ""
            if ((getline comm < comm_path) <= 0) {
                close(comm_path)
                exit 1
            }
            close(comm_path)
            gsub(/[^\040-\176]/, "", comm)
            if (comm != exp_comm) exit 1

            stat_line = ""
            if ((getline stat_line < stat_path) <= 0) {
                close(stat_path)
                exit 1
            }
            close(stat_path)
            if (!match(stat_line, /.*\)/)) exit 1
            rest = substr(stat_line, RLENGTH + 1)
            sub(/^[ \t]+/, "", rest)
            n = split(rest, f, /[ \t]+/)
            if (n < 20 || f[20] != exp_start) exit 1
            exit 0
        }
    ' >/dev/null 2>&1
}

find_top_candidate() {
    local ancestors="$1"
    local pagesize_bytes
    pagesize_bytes="$(getconf PAGESIZE 2>/dev/null || printf '4096')"
    local pagesize_kb=$(( pagesize_bytes / 1024 ))
    if [[ "${pagesize_kb}" -le 0 ]]; then
        pagesize_kb=4
    fi
    local user_protected
    user_protected="$(load_user_protected)"

    shopt -s nullglob
    local pid_dirs=("${PROC_ROOT}"/[0-9]*)
    shopt -u nullglob
    if [[ "${#pid_dirs[@]}" -eq 0 ]]; then
        return 0
    fi

    printf '%s\n' "${pid_dirs[@]}" | LC_ALL=C awk \
        -v target_uid="${TARGET_UID}" \
        -v pagesize_kb="${pagesize_kb}" \
        -v min_rss_kb="${MIN_RSS_KB}" \
        -v ancestors="${ancestors}" \
        -v user_protected="${user_protected}" '
        BEGIN {
            prot["niri"] = 1
            prot["sway"] = 1
            prot["amane"] = 1
            prot["Xwayland"] = 1
            prot["systemd"] = 1
            prot["dbus-daemon"] = 1
            prot["dbus-broker"] = 1
            prot["dbus-broker-lau"] = 1
            prot["pipewire"] = 1
            prot["pipewire-pulse"] = 1
            prot["wireplumber"] = 1
            prot["kanshi"] = 1
            prot["mako"] = 1
            prot["swaybg"] = 1
            prot["swayidle"] = 1
            prot["swaylock"] = 1
            prot["hyprlock"] = 1
            prot["gtklock"] = 1
            prot["polkitd"] = 1
            prot["lxpolkit"] = 1
            prot["mate-polkit"] = 1
            prot["gnome-keyring-d"] = 1
            prot["ssh-agent"] = 1
            prot["gpg-agent"] = 1
            prot["keyboxd"] = 1
            prot["scdaemon"] = 1
            prot["greetd"] = 1
            prot["seatd"] = 1
            prot["agetty"] = 1
            prot["login"] = 1
            prot["sddm"] = 1
            prot["gdm"] = 1
            prot["at-spi-bus-laun"] = 1
            prot["at-spi2-registr"] = 1

            n_up = split(user_protected, up_arr, /\n/)
            for (i = 1; i <= n_up; i++) {
                if (up_arr[i] != "") {
                    prot[up_arr[i]] = 1
                }
            }

            best_rss = 0
            best_pid = ""
            best_start = ""
            best_comm = ""
        }
        function is_protected(name) {
            if (name in prot) return 1
            if (name ~ /^systemd-/) return 1
            if (name ~ /^polkit/) return 1
            if (name ~ /^xdg-desktop-por/) return 1
            if (name ~ /^xdg-document-po/) return 1
            if (name ~ /^xdg-permission-/) return 1
            return 0
        }
        {
            dir = $0
            n = split(dir, parts, "/")
            pid = parts[n]
            if (pid !~ /^[0-9]+$/ || pid + 0 <= 1) next
            if (index(ancestors, "," pid ",") > 0) next

            status_path = dir "/status"
            uid_ok = 0
            while ((getline line < status_path) > 0) {
                if (line ~ /^Uid:/) {
                    split(line, u, /[ \t]+/)
                    if (u[2] == target_uid && u[3] == target_uid) {
                        uid_ok = 1
                    }
                    break
                }
            }
            close(status_path)
            if (!uid_ok) next

            statm_path = dir "/statm"
            statm_line = ""
            if ((getline statm_line < statm_path) <= 0) {
                close(statm_path)
                next
            }
            close(statm_path)
            split(statm_line, m, /[ \t]+/)
            rss_pages = m[2] + 0
            if (rss_pages <= 0) next
            rss_kb = rss_pages * pagesize_kb
            if (rss_kb < min_rss_kb) next

            comm_path = dir "/comm"
            comm = ""
            if ((getline comm < comm_path) <= 0) {
                close(comm_path)
                next
            }
            close(comm_path)
            gsub(/[^\040-\176]/, "", comm)
            if (comm == "" || is_protected(comm)) next

            stat_path = dir "/stat"
            stat_line = ""
            if ((getline stat_line < stat_path) <= 0) {
                close(stat_path)
                next
            }
            close(stat_path)
            if (!match(stat_line, /.*\)/)) next
            rest = substr(stat_line, RLENGTH + 1)
            sub(/^[ \t]+/, "", rest)
            nf = split(rest, f, /[ \t]+/)
            if (nf < 20) next
            starttime = f[20]
            if (starttime !~ /^[0-9]+$/) next

            if (rss_kb > best_rss) {
                best_rss = rss_kb
                best_pid = pid
                best_start = starttime
                best_comm = comm
            }
        }
        END {
            if (best_pid != "") {
                printf "%s\t%s\t%s\t%s\n", best_pid, best_rss, best_start, best_comm
            }
        }
    '
}

main() {
    umask 077
    mkdir -p "${RUNTIME_DIR}"
    chmod 0700 "${RUNTIME_DIR}" 2>/dev/null || true

    exec 9>"${LOCK_FILE}"
    if ! flock -n 9; then
        printf 'Kill switch already running (cooldown active)\n' >&2
        exit 0
    fi

    local now
    now="$(now_ms)"
    if [[ -r "${TS_FILE}" ]]; then
        local last_ts
        last_ts="$(<"${TS_FILE}")"
        if [[ "${last_ts}" =~ ^[0-9]+$ ]] && (( now - last_ts < COOLDOWN_MS )); then
            printf 'Kill switch cooldown active (%sms remaining)\n' "$(( COOLDOWN_MS - (now - last_ts) ))"
            exit 0
        fi
    fi

    local ancestors
    ancestors="$(collect_ancestors)"
    local candidate
    candidate="$(find_top_candidate "${ancestors}")"

    if [[ -z "${candidate}" ]]; then
        local min_mib=$(( MIN_RSS_KB / 1024 ))
        notify_user "normal" "Kill Switch: No Target" "No eligible user process above ${min_mib} MiB RSS."
        audit_log "info" "no eligible process above ${min_mib} MiB RSS"
        exit 0
    fi

    local pid rss_kb starttime comm rss_mib
    IFS=$'\t' read -r pid rss_kb starttime comm <<< "${candidate}"
    rss_mib=$(( rss_kb / 1024 ))

    if [[ "${DRY_RUN}" == true ]]; then
        printf 'DRY-RUN target: pid=%s comm=%s rss_mib=%s starttime=%s\n' "${pid}" "${comm}" "${rss_mib}" "${starttime}"
        exit 0
    fi

    # Record cooldown timestamp before signaling to suppress rapid repeat triggers
    printf '%s\n' "${now}" > "${TS_FILE}"
    chmod 0600 "${TS_FILE}" 2>/dev/null || true

    if ! verify_candidate_identity "${pid}" "${TARGET_UID}" "${starttime}" "${comm}"; then
        audit_log "warning" "aborted SIGTERM: PID ${pid} (${comm}) changed identity before signal"
        notify_user "normal" "Kill Switch Aborted" "Target PID ${pid} (${comm}) exited or changed before signal."
        exit 0
    fi

    kill -TERM "${pid}" 2>/dev/null || true

    local i=0
    while (( i < GRACE_TENTHS )); do
        if ! kill -0 "${pid}" 2>/dev/null; then
            audit_log "notice" "terminated pid=${pid} comm=${comm} rss_mib=${rss_mib} signal=SIGTERM"
            notify_user "critical" "Killed ${comm} (PID ${pid})" "Reclaimed ~${rss_mib} MiB via SIGTERM."
            exit 0
        fi
        sleep 0.1
        i=$((i + 1))
    done

    if kill -0 "${pid}" 2>/dev/null; then
        if ! verify_candidate_identity "${pid}" "${TARGET_UID}" "${starttime}" "${comm}"; then
            audit_log "warning" "aborted SIGKILL: PID ${pid} (${comm}) changed identity during grace period"
            notify_user "normal" "Kill Switch Aborted" "PID ${pid} (${comm}) changed identity before SIGKILL."
            exit 0
        fi

        kill -KILL "${pid}" 2>/dev/null || true
        audit_log "warning" "force-killed pid=${pid} comm=${comm} rss_mib=${rss_mib} signal=SIGKILL"
        notify_user "critical" "Force-Killed ${comm} (PID ${pid})" "Reclaimed ~${rss_mib} MiB via SIGKILL after SIGTERM timeout."
    fi
}

main "$@"
