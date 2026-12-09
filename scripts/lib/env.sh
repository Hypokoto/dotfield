#!/usr/bin/env bash
# Dotfield Environment Detection & Helper Utilities
# Shared helper library for dotfield scripts
# Controlled Chaos Theme: Void Black · Crimson · Industrial Amber · Steel

export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"

has_cmd() {
    command -v "$1" >/dev/null 2>&1
}

# 1. Resolve WAYLAND_DISPLAY if unset or stale
auto_discover_wayland_display() {
    if [[ -n "${WAYLAND_DISPLAY:-}" && -S "${XDG_RUNTIME_DIR}/${WAYLAND_DISPLAY}" ]]; then
        return 0
    fi
    for sock in "${XDG_RUNTIME_DIR}"/wayland-[0-9]*; do
        if [[ -S "${sock}" && "${sock}" != *.lock ]]; then
            WAYLAND_DISPLAY="$(basename "${sock}")"
            export WAYLAND_DISPLAY
            return 0
        fi
    done
    return 1
}
auto_discover_wayland_display || true

# 2. Sway Compositor Detection & Socket Auto-Discovery
auto_discover_swaysock() {
    if [[ -n "${SWAYSOCK:-}" && -S "${SWAYSOCK}" ]]; then
        return 0
    fi
    for sock in "${XDG_RUNTIME_DIR}"/sway-ipc.*.sock; do
        if [[ -S "${sock}" ]]; then
            export SWAYSOCK="${sock}"
            return 0
        fi
    done
    return 1
}

is_sway() {
    if [[ -n "${SWAYSOCK:-}" && -S "${SWAYSOCK}" ]]; then
        return 0
    fi
    if [[ "${XDG_CURRENT_DESKTOP:-}" =~ [Ss]way ]] || pgrep -x sway >/dev/null 2>&1; then
        auto_discover_swaysock || true
        return 0
    fi
    return 1
}

is_target_sway() {
    local target="${1:-}"
    if [[ "${target}" == "sway" || "${target}" == "--sway" ]]; then
        return 0
    elif [[ -n "${target}" && "${target}" != "auto" && "${target}" != "--auto" ]]; then
        return 1
    fi
    is_sway
}

# 3. Niri Compositor Detection & Socket Auto-Discovery
auto_discover_niri_socket() {
    if [[ -n "${NIRI_SOCKET:-}" && -S "${NIRI_SOCKET}" ]]; then
        return 0
    fi
    for sock in "${XDG_RUNTIME_DIR}"/niri-*.sock "${XDG_RUNTIME_DIR}"/niri.sock; do
        if [[ -S "${sock}" ]]; then
            export NIRI_SOCKET="${sock}"
            return 0
        fi
    done
    return 1
}

is_niri() {
    if [[ -n "${NIRI_SOCKET:-}" && -S "${NIRI_SOCKET}" ]]; then
        return 0
    fi
    if [[ "${XDG_CURRENT_DESKTOP:-}" =~ [Nn]iri ]] || pgrep -x niri >/dev/null 2>&1; then
        auto_discover_niri_socket || true
        return 0
    fi
    return 1
}

is_target_niri() {
    local target="${1:-}"
    if [[ "${target}" == "niri" || "${target}" == "--niri" ]]; then
        return 0
    elif [[ -n "${target}" && "${target}" != "auto" && "${target}" != "--auto" ]]; then
        return 1
    fi
    is_niri
}

# 4. Amane Desktop Shell Detection
get_amane_msg_bin() {
    command -v amane-msg 2>/dev/null || {
        [[ -x "${HOME}/.local/bin/amane-msg" ]] && echo "${HOME}/.local/bin/amane-msg"
    } || true
}

get_amane_bin() {
    command -v amane 2>/dev/null || {
        [[ -x "${HOME}/.local/bin/amane" ]] && echo "${HOME}/.local/bin/amane"
    } || command -v dotfield-shell 2>/dev/null || {
        [[ -x "${HOME}/.local/bin/dotfield-shell" ]] && echo "${HOME}/.local/bin/dotfield-shell"
    } || true
}

is_amane_running() {
    pgrep -x amane >/dev/null 2>&1 || pgrep -x dotfield-shell >/dev/null 2>&1
}

# 5. Safe Notification Dispatcher (no hard crash if notification daemon is absent)
safe_notify() {
    local app_name="${1:-dotfield}"
    local urgency="${2:-normal}"
    local title="${3:-Notification}"
    local body="${4:-}"
    local icon="${5:-}"
    local category="${6:-}"

    if has_cmd notify-send; then
        local args=("-a" "${app_name}" "-u" "${urgency}")
        [[ -n "${icon}" ]] && args+=("-i" "${icon}")
        [[ -n "${category}" ]] && args+=("-c" "${category}")
        notify-send "${args[@]}" "${title}" "${body}" 2>/dev/null || true
    fi
}

# 6. Wake runtime-suspended DRM GPUs (e.g. D3cold dGPUs) so HPD/connectors are re-probed
wake_suspended_drm() {
    local sysfs_root="${DOTFIELD_SYSFS_ROOT:-/sys}"
    local dev_root="${DOTFIELD_DEV_ROOT:-/dev}"
    local wait_secs="${DOTFIELD_DRM_WAKE_WAIT:-0.3}"
    local woke=0
    local -a held_fds=()
    local -a woke_cards=()
    local -a status_files=()
    local card_dir card status_file status node render_dir render_node fd conn_status

    for card_dir in "${sysfs_root}/class/drm"/card[0-9]*; do
        [[ -d "${card_dir}" ]] || continue
        card="$(basename "${card_dir}")"
        [[ "${card}" =~ ^card[0-9]+$ ]] || continue

        status_file="${card_dir}/device/power/runtime_status"
        [[ -r "${status_file}" ]] || continue
        status="$(<"${status_file}")"
        [[ "${status}" == "suspended" ]] || continue

        node="${dev_root}/dri/${card}"
        if [[ -r "${node}" ]] && exec {fd}< "${node}" 2>/dev/null; then
            held_fds+=("${fd}")
            woke_cards+=("${card}")
            status_files+=("${status_file}")
            woke=1
            continue
        fi

        for render_dir in "${card_dir}/device/drm"/renderD*; do
            [[ -d "${render_dir}" ]] || continue
            render_node="${dev_root}/dri/$(basename "${render_dir}")"
            if [[ -r "${render_node}" ]] && exec {fd}< "${render_node}" 2>/dev/null; then
                held_fds+=("${fd}")
                woke_cards+=("${card}")
                status_files+=("${status_file}")
                woke=1
                break
            fi
        done
    done

    if [[ "${woke}" -eq 1 && "${wait_secs}" != "0" ]]; then
        local attempt=0 still_suspended=0
        while [[ "${attempt}" -lt 16 ]]; do
            still_suspended=0
            for status_file in "${status_files[@]}"; do
                if [[ -r "${status_file}" ]] && [[ "$(<"${status_file}")" == "suspended" ]]; then
                    still_suspended=1
                    break
                fi
            done
            [[ "${still_suspended}" -eq 0 ]] && break
            sleep 0.05
            attempt=$((attempt + 1))
        done
        for card in "${woke_cards[@]}"; do
            for conn_status in "${sysfs_root}/class/drm/${card}"-*/status; do
                [[ -r "${conn_status}" ]] && : < "${conn_status}" 2>/dev/null || true
            done
        done
        sleep "${wait_secs}"
    fi

    for fd in "${held_fds[@]}"; do
        exec {fd}<&- 2>/dev/null || true
    done
    return 0
}
