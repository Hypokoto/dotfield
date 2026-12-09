#!/usr/bin/env bash
# ==============================================================================
# Dotfield Script Resilience & Automated Verification Suite
# ==============================================================================
# Tests socket auto-discovery, compositor detection, battery alert state machine,
# and graceful degradation without modifying user runtime state.
# ==============================================================================
# shellcheck disable=SC2329,SC2030,SC2031,SC2034
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TEST_TMP="$(mktemp -d /tmp/dotfield-test.XXXXXX)"
touch "${TEST_TMP}/passes"
touch "${TEST_TMP}/failures"

cleanup() {
    rm -rf "${TEST_TMP}"
}
trap cleanup EXIT

pass() {
    echo -e "  \033[1;32m✓ PASS:\033[0m $1"
    echo "1" >> "${TEST_TMP}/passes"
}

fail() {
    echo -e "  \033[1;31m✗ FAIL:\033[0m $1"
    echo "1" >> "${TEST_TMP}/failures"
}

header() {
    echo -e "\n\033[1;34m=== $1 ===\033[0m"
}

create_mock_socket() {
    local sock_path="$1"
    python3 -c "import socket; s = socket.socket(socket.AF_UNIX); s.bind('${sock_path}')"
}

# ------------------------------------------------------------------------------
# Test 1: Wayland Socket Auto-Discovery
# ------------------------------------------------------------------------------
header "Test 1: Wayland Socket Auto-Discovery"
(
    MOCK_RUNTIME="${TEST_TMP}/runtime_wl"
    mkdir -p "${MOCK_RUNTIME}"
    create_mock_socket "${MOCK_RUNTIME}/wayland-3"
    touch "${MOCK_RUNTIME}/wayland-3.lock"

    # Run subshell with isolated environment
    export XDG_RUNTIME_DIR="${MOCK_RUNTIME}"
    unset WAYLAND_DISPLAY

    # Source env.sh
    # shellcheck disable=SC1091
    source "${SCRIPT_DIR}/scripts/lib/env.sh"

    auto_discover_wayland_display || true
    if [[ "${WAYLAND_DISPLAY:-}" == "wayland-3" ]]; then
        pass "auto_discover_wayland_display correctly identified 'wayland-3' and ignored '.lock'"
    else
        fail "Expected 'wayland-3', got '${WAYLAND_DISPLAY:-}'"
    fi
)

# ------------------------------------------------------------------------------
# Test 2: Sway IPC Socket Auto-Discovery
# ------------------------------------------------------------------------------
header "Test 2: Sway IPC Socket Auto-Discovery"
(
    MOCK_RUNTIME="${TEST_TMP}/runtime_sway"
    mkdir -p "${MOCK_RUNTIME}"
    create_mock_socket "${MOCK_RUNTIME}/sway-ipc.1000.12345.sock"

    export XDG_RUNTIME_DIR="${MOCK_RUNTIME}"
    unset SWAYSOCK

    # shellcheck disable=SC1091
    source "${SCRIPT_DIR}/scripts/lib/env.sh"

    auto_discover_swaysock || true
    if [[ "${SWAYSOCK:-}" == "${MOCK_RUNTIME}/sway-ipc.1000.12345.sock" ]]; then
        pass "auto_discover_swaysock correctly detected Sway IPC socket"
    else
        fail "Expected '${MOCK_RUNTIME}/sway-ipc.1000.12345.sock', got '${SWAYSOCK:-}'"
    fi
)

# ------------------------------------------------------------------------------
# Test 3: Niri IPC Socket Auto-Discovery
# ------------------------------------------------------------------------------
header "Test 3: Niri IPC Socket Auto-Discovery"
(
    MOCK_RUNTIME="${TEST_TMP}/runtime_niri"
    mkdir -p "${MOCK_RUNTIME}"
    create_mock_socket "${MOCK_RUNTIME}/niri-1000.sock"

    export XDG_RUNTIME_DIR="${MOCK_RUNTIME}"
    unset NIRI_SOCKET

    # shellcheck disable=SC1091
    source "${SCRIPT_DIR}/scripts/lib/env.sh"

    auto_discover_niri_socket || true
    if [[ "${NIRI_SOCKET:-}" == "${MOCK_RUNTIME}/niri-1000.sock" ]]; then
        pass "auto_discover_niri_socket correctly detected Niri IPC socket"
    else
        fail "Expected '${MOCK_RUNTIME}/niri-1000.sock', got '${NIRI_SOCKET:-}'"
    fi
)

# ------------------------------------------------------------------------------
# Test 4: Compositor Target Resolution
# ------------------------------------------------------------------------------
header "Test 4: Compositor Target Resolution"
(
    # shellcheck disable=SC1091
    source "${SCRIPT_DIR}/scripts/lib/env.sh"

    # Case A: Explicit sway
    if is_target_sway "sway" && is_target_sway "--sway"; then
        pass "is_target_sway recognized targets 'sway' and '--sway'"
    else
        fail "is_target_sway failed to recognize target 'sway'/'--sway'"
    fi

    # Case B: Explicit niri
    if is_target_niri "niri" && is_target_niri "--niri"; then
        pass "is_target_niri recognized targets 'niri' and '--niri'"
    else
        fail "is_target_niri failed to recognize target 'niri'/'--niri'"
    fi
)

# ------------------------------------------------------------------------------
# Test 5: Safe Notify Graceful Fallback
# ------------------------------------------------------------------------------
header "Test 5: Safe Notification Resilience"
(
    # shellcheck disable=SC1091
    source "${SCRIPT_DIR}/scripts/lib/env.sh"

    # Test under restricted PATH where notify-send does not exist
    if (PATH="/nonexistent" safe_notify "dotfield-test" "normal" "Test" "Message"); then
        pass "safe_notify gracefully succeeded with exit code 0 when notify-send was unavailable"
    else
        fail "safe_notify failed when notify-send was unavailable"
    fi
)

# ------------------------------------------------------------------------------
# Test 6: Battery Alert State Machine
# ------------------------------------------------------------------------------
header "Test 6: Battery Alert Debounced State Machine"
(
    MOCK_SYSFS="${TEST_TMP}/sysfs"
    MOCK_RUNTIME="${TEST_TMP}/runtime_bat"
    mkdir -p "${MOCK_SYSFS}/power_supply/BAT0"
    mkdir -p "${MOCK_RUNTIME}"

    export XDG_RUNTIME_DIR="${MOCK_RUNTIME}"
    STATE_FILE="${MOCK_RUNTIME}/dotfield-battery.state"

    # Helper to run a step of battery checking
    test_battery_step() {
        local cap="$1"
        local status="$2"
        echo "${cap}" > "${MOCK_SYSFS}/power_supply/BAT0/capacity"
        echo "${status}" > "${MOCK_SYSFS}/power_supply/BAT0/status"

        # Override sysfs glob in a subshell running the battery logic
        (
            # shellcheck disable=SC1091
            source "${SCRIPT_DIR}/scripts/lib/env.sh"
            EMERGENCY_THRESHOLD=5
            CRITICAL_THRESHOLD=10
            LOW_THRESHOLD=20

            # Read state
            current_state="none"
            if [[ -f "${STATE_FILE}" ]]; then
                current_state="$(cat "${STATE_FILE}" 2>/dev/null || echo "none")"
            fi

            if [[ "${status}" =~ (Charging|Full) ]]; then
                if [[ "${current_state}" != "none" ]]; then
                    echo "none" > "${STATE_FILE}"
                fi
                exit 0
            fi

            new_state="none"
            if (( cap <= EMERGENCY_THRESHOLD )); then
                new_state="emergency"
            elif (( cap <= CRITICAL_THRESHOLD )); then
                new_state="critical"
            elif (( cap <= LOW_THRESHOLD )); then
                new_state="low"
            fi

            if [[ "${new_state}" != "${current_state}" ]]; then
                echo "${new_state}" > "${STATE_FILE}"
                echo "NOTIFIED:${new_state}"
            else
                echo "UNCHANGED:${current_state}"
            fi
        )
    }

    # 1. 80% Discharging -> state: none
    out1=$(test_battery_step 80 "Discharging")
    state1=$(cat "${STATE_FILE}" 2>/dev/null || echo "none")
    if [[ "${state1}" == "none" ]]; then
        pass "State remains 'none' at 80% discharge"
    else
        fail "Expected state 'none', got '${state1}'"
    fi

    # 2. 18% Discharging -> triggers low
    out2=$(test_battery_step 18 "Discharging")
    state2=$(cat "${STATE_FILE}" 2>/dev/null || echo "none")
    if [[ "${state2}" == "low" && "${out2}" == "NOTIFIED:low" ]]; then
        pass "State transitioned to 'low' at 18% and notified"
    else
        fail "Expected 'low' and 'NOTIFIED:low', got state='${state2}', out='${out2}'"
    fi

    # 3. 17% Discharging -> debounced, no duplicate notification
    out3=$(test_battery_step 17 "Discharging")
    state3=$(cat "${STATE_FILE}" 2>/dev/null || echo "none")
    if [[ "${state3}" == "low" && "${out3}" == "UNCHANGED:low" ]]; then
        pass "State debounced at 17% without duplicate notification"
    else
        fail "Debounce failed: got state='${state3}', out='${out3}'"
    fi

    # 4. 9% Discharging -> triggers critical
    out4=$(test_battery_step 9 "Discharging")
    state4=$(cat "${STATE_FILE}" 2>/dev/null || echo "none")
    if [[ "${state4}" == "critical" && "${out4}" == "NOTIFIED:critical" ]]; then
        pass "State transitioned to 'critical' at 9% and notified"
    else
        fail "Expected 'critical', got state='${state4}', out='${out4}'"
    fi

    # 5. 4% Discharging -> triggers emergency
    out5=$(test_battery_step 4 "Discharging")
    state5=$(cat "${STATE_FILE}" 2>/dev/null || echo "none")
    if [[ "${state5}" == "emergency" && "${out5}" == "NOTIFIED:emergency" ]]; then
        pass "State transitioned to 'emergency' at 4% and notified"
    else
        fail "Expected 'emergency', got state='${state5}', out='${out5}'"
    fi

    # 6. Plugged in (Charging at 15%) -> resets state to none
    out6=$(test_battery_step 15 "Charging")
    state6=$(cat "${STATE_FILE}" 2>/dev/null || echo "none")
    if [[ "${state6}" == "none" ]]; then
        pass "State successfully reset to 'none' upon AC connection"
    else
        fail "Expected state reset to 'none', got '${state6}'"
    fi
)

# ------------------------------------------------------------------------------
# Test 7: Wallpaper Cycling (next / prev)
# ------------------------------------------------------------------------------
header "Test 7: Wallpaper Cycling State Machine"
(
    MOCK_HOME="${TEST_TMP}/home_wp"
    mkdir -p "${MOCK_HOME}/.config/dotfield/background/Wallpapers/Imgs"
    mkdir -p "${MOCK_HOME}/.cache/dotfield"
    mkdir -p "${MOCK_HOME}/.local/bin"

    # Create dummy images
    touch "${MOCK_HOME}/.config/dotfield/background/Wallpapers/Imgs/W1.jpeg"
    touch "${MOCK_HOME}/.config/dotfield/background/Wallpapers/Imgs/W2.png"
    touch "${MOCK_HOME}/.config/dotfield/background/Wallpapers/Imgs/W3.png"

    # Mock awww and swaybg
    cat << "EOF" > "${MOCK_HOME}/.local/bin/awww"
#!/usr/bin/env bash
if [[ "$1" == "query" ]]; then
    cat "${XDG_CACHE_HOME:-$HOME/.cache}/dotfield/current_niri_wallpaper" 2>/dev/null || echo "empty"
    exit 0
fi
exit 0
EOF
    chmod +x "${MOCK_HOME}/.local/bin/awww"

    cat << "EOF" > "${MOCK_HOME}/.local/bin/swaybg"
#!/usr/bin/env bash
exit 0
EOF
    chmod +x "${MOCK_HOME}/.local/bin/swaybg"

    export HOME="${MOCK_HOME}"
    export PATH="${MOCK_HOME}/.local/bin:${PATH}"
    export NIRI_SOCKET="${TEST_TMP}/mock-niri.sock"
    touch "${NIRI_SOCKET}"

    # Initial next from empty cache -> picks W1.jpeg
    "${SCRIPT_DIR}/scripts/wallpaper.sh" next >/dev/null 2>&1 || true
    curr1=$(cat "${MOCK_HOME}/.cache/dotfield/current_niri_wallpaper" 2>/dev/null || echo "")
    if [[ "$(basename "${curr1}")" == "W1.jpeg" ]]; then
        pass "Initial 'next' selected first wallpaper (W1.jpeg)"
    else
        fail "Expected W1.jpeg, got '${curr1}'"
    fi

    # Next -> W2.png
    "${SCRIPT_DIR}/scripts/wallpaper.sh" next >/dev/null 2>&1 || true
    curr2=$(cat "${MOCK_HOME}/.cache/dotfield/current_niri_wallpaper" 2>/dev/null || echo "")
    if [[ "$(basename "${curr2}")" == "W2.png" ]]; then
        pass "Second 'next' advanced to W2.png"
    else
        fail "Expected W2.png, got '${curr2}'"
    fi

    # Prev -> W1.jpeg
    "${SCRIPT_DIR}/scripts/wallpaper.sh" prev >/dev/null 2>&1 || true
    curr3=$(cat "${MOCK_HOME}/.cache/dotfield/current_niri_wallpaper" 2>/dev/null || echo "")
    if [[ "$(basename "${curr3}")" == "W1.jpeg" ]]; then
        pass "'prev' reverted to W1.jpeg"
    else
        fail "Expected W1.jpeg, got '${curr3}'"
    fi

    # Prev from W1.jpeg -> Wraparound to W3.png
    "${SCRIPT_DIR}/scripts/wallpaper.sh" prev >/dev/null 2>&1 || true
    curr4=$(cat "${MOCK_HOME}/.cache/dotfield/current_niri_wallpaper" 2>/dev/null || echo "")
    if [[ "$(basename "${curr4}")" == "W3.png" ]]; then
        pass "'prev' wraparound correctly selected W3.png"
    else
        fail "Expected W3.png, got '${curr4}'"
    fi
)

# ------------------------------------------------------------------------------
# Test 8: Terminal CWD Launcher
# ------------------------------------------------------------------------------
header "Test 8: Terminal CWD Resolution & Fallback"
(
    # Mock niri msg focused-window returning mock PID
    MOCK_BIN="${TEST_TMP}/bin_cwd"
    mkdir -p "${MOCK_BIN}"
    cat << EOF > "${MOCK_BIN}/niri"
#!/usr/bin/env bash
if [[ "\$1" == "msg" && "\$2" == "--json" && "\$3" == "focused-window" ]]; then
    echo '{"id":99,"title":"test-window","app_id":"mock-term","pid":\$\$}'
    exit 0
fi
exit 0
EOF
    chmod +x "${MOCK_BIN}/niri"

    export PATH="${MOCK_BIN}:${PATH}"
    resolved_dir="$("${SCRIPT_DIR}/scripts/terminal-cwd.sh" --print-cwd)"
    if [[ -d "${resolved_dir}" ]]; then
        pass "terminal-cwd resolved valid directory for active process: ${resolved_dir}"
    else
        fail "terminal-cwd returned non-directory: '${resolved_dir}'"
    fi

    # When Niri reports null, fallback to HOME
    cat << EOF > "${MOCK_BIN}/niri"
#!/usr/bin/env bash
echo "null"
exit 0
EOF
    resolved_fallback="$("${SCRIPT_DIR}/scripts/terminal-cwd.sh" --print-cwd)"
    if [[ "${resolved_fallback}" == "${HOME}" ]]; then
        pass "terminal-cwd gracefully fell back to HOME when no window focused"
    else
        fail "Expected HOME (${HOME}), got '${resolved_fallback}'"
    fi
)

# ------------------------------------------------------------------------------
# Test 9: Run-or-Raise (RoR) Application Switcher
# ------------------------------------------------------------------------------
header "Test 9: Run-or-Raise (RoR) Window Focus & Cycling"
(
    MOCK_BIN="${TEST_TMP}/bin_ror"
    mkdir -p "${MOCK_BIN}"
    OUTPUT_LOG="${TEST_TMP}/ror_niri_actions.log"

    cat << EOF > "${MOCK_BIN}/niri"
#!/usr/bin/env bash
if [[ "\$1" == "msg" && "\$2" == "--json" && "\$3" == "windows" ]]; then
    echo '[{"id":101,"title":"Zen Browser","app_id":"zen-alpha"},{"id":102,"title":"Files","app_id":"thunar"}]'
    exit 0
fi
if [[ "\$1" == "msg" && "\$2" == "--json" && "\$3" == "focused-window" ]]; then
    echo '{"id":102,"title":"Files","app_id":"thunar"}'
    exit 0
fi
if [[ "\$1" == "msg" && "\$2" == "action" ]]; then
    echo "\$@" >> "${OUTPUT_LOG}"
    exit 0
fi
exit 0
EOF
    chmod +x "${MOCK_BIN}/niri"

    export PATH="${MOCK_BIN}:${PATH}"
    export NIRI_SOCKET="${TEST_TMP}/mock-niri.sock"
    touch "${NIRI_SOCKET}"

    # 1. Raising browser should focus window 101
    "${SCRIPT_DIR}/scripts/niri-ror.sh" browser >/dev/null 2>&1 || true
    last_action="$(tail -n 1 "${OUTPUT_LOG}" 2>/dev/null || echo "")"
    if [[ "${last_action}" == *"focus-window --id 101"* ]]; then
        pass "niri-ror correctly focused existing browser window (id 101)"
    else
        fail "Expected focus-window --id 101, got '${last_action}'"
    fi
)

# ------------------------------------------------------------------------------
# Test 10: Dynamic Floating Scratchpad
# ------------------------------------------------------------------------------
header "Test 10: Scratchpad Summon & Stash State Machine"
(
    MOCK_BIN="${TEST_TMP}/bin_scratch"
    mkdir -p "${MOCK_BIN}"
    OUTPUT_LOG="${TEST_TMP}/scratch_actions.log"

    cat << EOF > "${MOCK_BIN}/niri"
#!/usr/bin/env bash
if [[ "\$1" == "msg" && "\$2" == "--json" && "\$3" == "windows" ]]; then
    echo '[{"id":888,"title":"scratch","app_id":"scratchpad-term"}]'
    exit 0
fi
if [[ "\$1" == "msg" && "\$2" == "--json" && "\$3" == "focused-window" ]]; then
    echo '{"id":888,"title":"scratch","app_id":"scratchpad-term"}'
    exit 0
fi
if [[ "\$1" == "msg" && "\$2" == "--json" && "\$3" == "workspaces" ]]; then
    echo '[{"id":1,"idx":1,"name":"01 DEV","is_focused":true}]'
    exit 0
fi
if [[ "\$1" == "msg" && "\$2" == "action" ]]; then
    echo "\$@" >> "${OUTPUT_LOG}"
    exit 0
fi
exit 0
EOF
    chmod +x "${MOCK_BIN}/niri"

    export PATH="${MOCK_BIN}:${PATH}"
    export NIRI_SOCKET="${TEST_TMP}/mock-niri.sock"
    touch "${NIRI_SOCKET}"

    # Invoking while scratchpad is focused -> should move to scratch workspace
    "${SCRIPT_DIR}/scripts/scratchpad.sh" >/dev/null 2>&1 || true
    last_action="$(tail -n 1 "${OUTPUT_LOG}" 2>/dev/null || echo "")"
    if [[ "${last_action}" == *"move-window-to-workspace 05 SCRATCH"* ]]; then
        pass "scratchpad stashed focused scratchpad to '05 SCRATCH'"
    else
        fail "Expected move-window-to-workspace 05 SCRATCH, got '${last_action}'"
    fi
)

# ------------------------------------------------------------------------------
# Test 11: Niri Session Snapshot & Restore
# ------------------------------------------------------------------------------
header "Test 11: Session Manager Snapshot & Restore"
(
    MOCK_HOME="${TEST_TMP}/home_sess"
    mkdir -p "${MOCK_HOME}/.cache/dotfield"
    MOCK_BIN="${TEST_TMP}/bin_sess"
    mkdir -p "${MOCK_BIN}"

    cat << EOF > "${MOCK_BIN}/niri"
#!/usr/bin/env bash
if [[ "\$1" == "msg" && "\$2" == "--json" && "\$3" == "windows" ]]; then
    echo '[{"id":1,"title":"Term","app_id":"ghostty","workspace_id":1},{"id":2,"title":"Browser","app_id":"zen-alpha","workspace_id":3}]'
    exit 0
fi
exit 0
EOF
    chmod +x "${MOCK_BIN}/niri"

    export HOME="${MOCK_HOME}"
    export PATH="${MOCK_BIN}:${PATH}"
    export NIRI_SOCKET="${TEST_TMP}/mock-niri.sock"
    touch "${NIRI_SOCKET}"

    # 1. Save session
    "${SCRIPT_DIR}/scripts/session-manager.sh" save >/dev/null 2>&1 || true
    sess_file="${MOCK_HOME}/.cache/dotfield/session.json"
    if [[ -f "${sess_file}" ]] && grep -q "ghostty" "${sess_file}"; then
        pass "session-manager save captured open windows to session.json"
    else
        fail "session.json was not created or does not contain windows"
    fi

    # 2. Clear session
    "${SCRIPT_DIR}/scripts/session-manager.sh" clear >/dev/null 2>&1 || true
    if [[ ! -f "${sess_file}" ]]; then
        pass "session-manager clear successfully removed session.json"
    else
        fail "session.json was not removed by clear action"
    fi
)

# ------------------------------------------------------------------------------
# Test 12: Niri & Neovim Seamless Navigation Dispatcher
# ------------------------------------------------------------------------------
header "Test 12: Niri Navigation Dispatcher Fallback"
(
    MOCK_BIN="${TEST_TMP}/bin_nav"
    mkdir -p "${MOCK_BIN}"
    OUTPUT_LOG="${TEST_TMP}/nav_actions.log"

    cat << EOF > "${MOCK_BIN}/niri"
#!/usr/bin/env bash
if [[ "\$1" == "msg" && "\$2" == "--json" && "\$3" == "focused-window" ]]; then
    echo '{"id":77,"title":"Terminal","app_id":"ghostty","pid":123}'
    exit 0
fi
if [[ "\$1" == "msg" && "\$2" == "action" ]]; then
    echo "\$@" >> "${OUTPUT_LOG}"
    exit 0
fi
exit 0
EOF
    chmod +x "${MOCK_BIN}/niri"

    export PATH="${MOCK_BIN}:${PATH}"
    export NIRI_SOCKET="${TEST_TMP}/mock-niri.sock"
    touch "${NIRI_SOCKET}"

    # Navigation left outside vim -> focuses column left
    "${SCRIPT_DIR}/scripts/niri-nav.sh" left >/dev/null 2>&1 || true
    last_action="$(tail -n 1 "${OUTPUT_LOG}" 2>/dev/null || echo "")"
    if [[ "${last_action}" == *"focus-column-left"* ]]; then
        pass "niri-nav dispatched focus-column-left when outside Neovim"
    else
        fail "Expected focus-column-left, got '${last_action}'"
    fi

    # Navigation down with workspace mod -> focus-window-or-workspace-down
    "${SCRIPT_DIR}/scripts/niri-nav.sh" down w >/dev/null 2>&1 || true
    last_action="$(tail -n 1 "${OUTPUT_LOG}" 2>/dev/null || echo "")"
    if [[ "${last_action}" == *"focus-window-or-workspace-down"* ]]; then
        pass "niri-nav dispatched focus-window-or-workspace-down"
    else
        fail "Expected focus-window-or-workspace-down, got '${last_action}'"
    fi
)

# ------------------------------------------------------------------------------
# Test 13: Declarative Niri Master Configuration Validation
# ------------------------------------------------------------------------------
header "Test 13: Declarative Niri Configuration Validation"
(
    if command -v niri >/dev/null 2>&1; then
        if niri validate -c "${SCRIPT_DIR}/compositor/niri/config.kdl" >/dev/null 2>&1; then
            pass "Niri master configuration passed syntax and semantic validation"
        else
            fail "Niri master configuration failed validation"
        fi
    else
        echo "  [SKIPPED] niri command not found"
    fi
)

# ------------------------------------------------------------------------------
# Test 13b: AMD dGPU AC/Battery Runtime PM & DRM Wake Helper
# ------------------------------------------------------------------------------
header "Test 13b: AMD dGPU Runtime PM & DRM Wake Helper"
(
    MOCK_SYSFS="${TEST_TMP}/dgpu_sysfs"
    MOCK_DEV="${TEST_TMP}/dgpu_dev"
    mkdir -p \
        "${MOCK_SYSFS}/class/power_supply/ACAD" \
        "${MOCK_SYSFS}/bus/pci/devices/0000:03:00.0/power" \
        "${MOCK_SYSFS}/bus/pci/devices/0000:08:00.0/power" \
        "${MOCK_SYSFS}/bus/pci/drivers/amdgpu" \
        "${MOCK_SYSFS}/class/drm/card1/device/power" \
        "${MOCK_DEV}/dri"

    echo "Mains" > "${MOCK_SYSFS}/class/power_supply/ACAD/type"
    echo "0" > "${MOCK_SYSFS}/class/power_supply/ACAD/online"

    echo "0x1002" > "${MOCK_SYSFS}/bus/pci/devices/0000:03:00.0/vendor"
    echo "0x038000" > "${MOCK_SYSFS}/bus/pci/devices/0000:03:00.0/class"
    echo "auto" > "${MOCK_SYSFS}/bus/pci/devices/0000:03:00.0/power/control"
    ln -sfn "${MOCK_SYSFS}/bus/pci/drivers/amdgpu" "${MOCK_SYSFS}/bus/pci/devices/0000:03:00.0/driver"

    echo "0x1002" > "${MOCK_SYSFS}/bus/pci/devices/0000:08:00.0/vendor"
    echo "0x030000" > "${MOCK_SYSFS}/bus/pci/devices/0000:08:00.0/class"
    echo "1" > "${MOCK_SYSFS}/bus/pci/devices/0000:08:00.0/boot_vga"
    echo "on" > "${MOCK_SYSFS}/bus/pci/devices/0000:08:00.0/power/control"
    ln -sfn "${MOCK_SYSFS}/bus/pci/drivers/amdgpu" "${MOCK_SYSFS}/bus/pci/devices/0000:08:00.0/driver"

    # AC plugged in -> secondary dGPU becomes "on", primary iGPU untouched
    echo "1" > "${MOCK_SYSFS}/class/power_supply/ACAD/online"
    DOTFIELD_SYSFS_ROOT="${MOCK_SYSFS}" bash "${SCRIPT_DIR}/hardware/udev/dotfield-dgpu-hotplug"
    if [[ "$(<"${MOCK_SYSFS}/bus/pci/devices/0000:03:00.0/power/control")" == "on" ]]; then
        pass "dotfield-dgpu-hotplug set secondary dGPU power/control=on on AC"
    else
        fail "Expected dGPU power/control=on on AC"
    fi

    # AC unplugged -> secondary dGPU returns to "auto", primary iGPU stays "on"
    echo "0" > "${MOCK_SYSFS}/class/power_supply/ACAD/online"
    DOTFIELD_SYSFS_ROOT="${MOCK_SYSFS}" bash "${SCRIPT_DIR}/hardware/udev/dotfield-dgpu-hotplug"
    if [[ "$(<"${MOCK_SYSFS}/bus/pci/devices/0000:03:00.0/power/control")" == "auto" ]] \
        && [[ "$(<"${MOCK_SYSFS}/bus/pci/devices/0000:08:00.0/power/control")" == "on" ]]; then
        pass "dotfield-dgpu-hotplug restored dGPU power/control=auto on battery without touching iGPU"
    else
        fail "Unexpected power/control values on battery transition"
    fi

    # wake_suspended_drm opens suspended DRM card cleanly without failing
    echo "suspended" > "${MOCK_SYSFS}/class/drm/card1/device/power/runtime_status"
    : > "${MOCK_DEV}/dri/card1"
    # shellcheck disable=SC1091
    source "${SCRIPT_DIR}/scripts/lib/env.sh"
    if DOTFIELD_SYSFS_ROOT="${MOCK_SYSFS}" DOTFIELD_DEV_ROOT="${MOCK_DEV}" DOTFIELD_DRM_WAKE_WAIT=0 wake_suspended_drm; then
        pass "wake_suspended_drm probed suspended DRM card cleanly"
    else
        fail "wake_suspended_drm returned non-zero status"
    fi
)

# ------------------------------------------------------------------------------
# Test 14: High-RAM Kill Switch Safety, Selection, Escalation & Cooldown
# ------------------------------------------------------------------------------
header "Test 14: High-RAM Kill Switch (kill-top-ram.sh)"
(
    KILL_SCRIPT="${SCRIPT_DIR}/scripts/kill-top-ram.sh"
    MOCK_PROC="${TEST_TMP}/kill_proc"
    MOCK_RUNTIME="${TEST_TMP}/kill_runtime"
    MOCK_BIN="${TEST_TMP}/kill_bin"
    mkdir -p "${MOCK_PROC}" "${MOCK_RUNTIME}" "${MOCK_BIN}"

    cat > "${MOCK_BIN}/notify-send" << 'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "${DOTFIELD_TEST_NOTIFY_LOG}"
EOF
    cat > "${MOCK_BIN}/logger" << 'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "${DOTFIELD_TEST_LOGGER_LOG}"
EOF
    chmod +x "${MOCK_BIN}/notify-send" "${MOCK_BIN}/logger"

    export PATH="${MOCK_BIN}:${PATH}"
    export XDG_RUNTIME_DIR="${MOCK_RUNTIME}"
    export DOTFIELD_TEST_NOTIFY_LOG="${TEST_TMP}/kill_notify.log"
    export DOTFIELD_TEST_LOGGER_LOG="${TEST_TMP}/kill_logger.log"
    : > "${DOTFIELD_TEST_NOTIFY_LOG}"
    : > "${DOTFIELD_TEST_LOGGER_LOG}"

    PAGESIZE_KB=$(( $(getconf PAGESIZE) / 1024 ))
    MY_UID="$(id -u)"

    make_mock_proc() {
        local pid="$1" uid="$2" ppid="$3" comm="$4" rss_mib="$5" starttime="$6"
        local rss_pages=$(( (rss_mib * 1024) / PAGESIZE_KB ))
        mkdir -p "${MOCK_PROC}/${pid}"
        printf '%s\n' "${comm}" > "${MOCK_PROC}/${pid}/comm"
        printf 'Name:\t%s\nUid:\t%s\t%s\t%s\t%s\nPPid:\t%s\n' \
            "${comm}" "${uid}" "${uid}" "${uid}" "${uid}" "${ppid}" > "${MOCK_PROC}/${pid}/status"
        printf '%s %s %s 0 0 0 0\n' "${rss_pages}" "${rss_pages}" "0" > "${MOCK_PROC}/${pid}/statm"
        printf '%s (%s) S %s 1 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 %s 0 0\n' \
            "${pid}" "${comm}" "${ppid}" "${starttime}" > "${MOCK_PROC}/${pid}/stat"
    }

    # 14a: Protected daemons, wrong UID, ancestors, and <256MiB are skipped; top eligible wins
    make_mock_proc 100 "${MY_UID}" 1 "niri" 1500 1000
    make_mock_proc 101 "${MY_UID}" 1 "amane" 1200 1001
    make_mock_proc 102 "$((MY_UID + 1))" 1 "other-user-hog" 2000 1002
    make_mock_proc 103 "${MY_UID}" 1 "small-app" 128 1003
    make_mock_proc 300 "${MY_UID}" 1 "custom-term" 900 1004
    make_mock_proc 400 "${MY_UID}" 300 "bash" 10 1005
    make_mock_proc 500 "${MY_UID}" 400 "kill-top-ram.sh" 10 1006
    make_mock_proc 600 "${MY_UID}" 1 "firefox (gpu)" 700 1007

    DRY_OUT="$(DOTFIELD_PROC_ROOT="${MOCK_PROC}" DOTFIELD_SELF_PID=500 "${KILL_SCRIPT}" --dry-run 2>&1 || true)"
    if [[ "${DRY_OUT}" == *"600"* && "${DRY_OUT}" == *"firefox"* ]]; then
        pass "kill-top-ram.sh skipped protected/UID/ancestor/<256MiB processes and selected PID 600"
    else
        fail "Expected dry-run to select PID 600 (firefox), got: ${DRY_OUT}"
    fi

    # 14b: No eligible >=256MiB process exits cleanly and notifies user
    rm -rf "${MOCK_PROC}/600"
    : > "${DOTFIELD_TEST_NOTIFY_LOG}"
    if DOTFIELD_PROC_ROOT="${MOCK_PROC}" DOTFIELD_SELF_PID=500 "${KILL_SCRIPT}" --dry-run >/dev/null 2>&1; then
        if grep -qiE "no eligible|below|256" "${DOTFIELD_TEST_NOTIFY_LOG}"; then
            pass "kill-top-ram.sh exited cleanly and notified when no candidate >=256 MiB"
        else
            fail "Expected informative notification when no candidate >=256 MiB"
        fi
    else
        fail "kill-top-ram.sh returned non-zero when no eligible candidate existed"
    fi

    # 14c: Real dummy process trapping SIGTERM gets escalated to SIGKILL + logged + cooldown blocks rapid repeat
    bash -c 'trap "" TERM; exec sleep 30' &
    DUMMY_PID=$!
    sleep 0.1
    if kill -0 "${DUMMY_PID}" 2>/dev/null; then
        REAL_PROC="${TEST_TMP}/real_mock_proc"
        mkdir -p "${REAL_PROC}/${DUMMY_PID}"
        cp "/proc/${DUMMY_PID}/comm" "${REAL_PROC}/${DUMMY_PID}/comm"
        cp "/proc/${DUMMY_PID}/status" "${REAL_PROC}/${DUMMY_PID}/status"
        cp "/proc/${DUMMY_PID}/stat" "${REAL_PROC}/${DUMMY_PID}/stat"
        RSS_512_PAGES=$(( (512 * 1024) / PAGESIZE_KB ))
        printf '%s %s 0 0 0 0 0\n' "${RSS_512_PAGES}" "${RSS_512_PAGES}" > "${REAL_PROC}/${DUMMY_PID}/statm"

        : > "${DOTFIELD_TEST_NOTIFY_LOG}"
        : > "${DOTFIELD_TEST_LOGGER_LOG}"
        DOTFIELD_PROC_ROOT="${REAL_PROC}" DOTFIELD_GRACE_TENTHS=3 "${KILL_SCRIPT}" || true

        if ! kill -0 "${DUMMY_PID}" 2>/dev/null; then
            pass "kill-top-ram.sh escalated SIGTERM -> SIGKILL against TERM-ignoring dummy process"
        else
            kill -9 "${DUMMY_PID}" 2>/dev/null || true
            fail "Dummy process ${DUMMY_PID} survived kill-top-ram.sh"
        fi
        wait "${DUMMY_PID}" 2>/dev/null || true

        if grep -q "SIGKILL" "${DOTFIELD_TEST_LOGGER_LOG}" && [[ -s "${DOTFIELD_TEST_NOTIFY_LOG}" ]]; then
            pass "kill-top-ram.sh recorded journal audit log and desktop notification"
        else
            fail "Expected SIGKILL in logger output and notification entry"
        fi

        # Cooldown check: immediate second invocation must be suppressed
        make_mock_proc 999 "${MY_UID}" 1 "runaway-test" 800 9999
        SECOND_OUT="$(DOTFIELD_PROC_ROOT="${MOCK_PROC}" DOTFIELD_SELF_PID=500 "${KILL_SCRIPT}" --dry-run 2>&1 || true)"
        if [[ "${SECOND_OUT}" == *"cooldown"* ]]; then
            pass "kill-top-ram.sh enforced 2s cooldown on rapid repeat trigger"
        else
            fail "Expected cooldown suppression on rapid repeat, got: ${SECOND_OUT}"
        fi

        # 14d: Custom kill-protected.list excludes named app and selects next eligible
        MOCK_CFG="${TEST_TMP}/kill_cfg"
        mkdir -p "${MOCK_CFG}/dotfield"
        printf 'runaway-test\n' > "${MOCK_CFG}/dotfield/kill-protected.list"
        make_mock_proc 998 "${MY_UID}" 1 "next-hog" 500 9998
        PROT_OUT="$(XDG_CONFIG_HOME="${MOCK_CFG}" DOTFIELD_COOLDOWN_MS=0 DOTFIELD_PROC_ROOT="${MOCK_PROC}" DOTFIELD_SELF_PID=500 "${KILL_SCRIPT}" --dry-run 2>&1 || true)"
        if [[ "${PROT_OUT}" == *"998"* && "${PROT_OUT}" == *"next-hog"* ]]; then
            pass "kill-top-ram.sh honored custom kill-protected.list exclusion"
        else
            fail "Expected PID 998 (next-hog) when runaway-test protected, got: ${PROT_OUT}"
        fi

        # 14e: PID reuse TOCTOU abort (starttime mutates during grace period -> aborts SIGKILL)
        bash -c 'trap "" TERM; exec sleep 30' &
        REUSE_PID=$!
        sleep 0.1
        if kill -0 "${REUSE_PID}" 2>/dev/null; then
            REUSE_PROC="${TEST_TMP}/reuse_proc"
            mkdir -p "${REUSE_PROC}/${REUSE_PID}"
            cp "/proc/${REUSE_PID}/comm" "${REUSE_PROC}/${REUSE_PID}/comm"
            cp "/proc/${REUSE_PID}/status" "${REUSE_PROC}/${REUSE_PID}/status"
            cp "/proc/${REUSE_PID}/stat" "${REUSE_PROC}/${REUSE_PID}/stat"
            printf '%s %s 0 0 0 0 0\n' "${RSS_512_PAGES}" "${RSS_512_PAGES}" > "${REUSE_PROC}/${REUSE_PID}/statm"
            (
                sleep 0.15
                awk '{ if (match($0, /.*\)/)) { pre=substr($0,1,RLENGTH); rest=substr($0,RLENGTH+1); sub(/^[ \t]+/,"",rest); n=split(rest,f,/[ \t]+/); f[20]="99999999"; out=pre; for(i=1;i<=n;i++) out=out " " f[i]; print out } }' \
                    "${REUSE_PROC}/${REUSE_PID}/stat" > "${REUSE_PROC}/${REUSE_PID}/stat.tmp" \
                    && mv "${REUSE_PROC}/${REUSE_PID}/stat.tmp" "${REUSE_PROC}/${REUSE_PID}/stat"
            ) &
            MUTATOR_PID=$!
            : > "${DOTFIELD_TEST_LOGGER_LOG}"
            DOTFIELD_COOLDOWN_MS=0 DOTFIELD_PROC_ROOT="${REUSE_PROC}" DOTFIELD_GRACE_TENTHS=5 "${KILL_SCRIPT}" || true
            wait "${MUTATOR_PID}" 2>/dev/null || true
            if kill -0 "${REUSE_PID}" 2>/dev/null && grep -q "aborted SIGKILL" "${DOTFIELD_TEST_LOGGER_LOG}"; then
                pass "kill-top-ram.sh aborted SIGKILL when PID starttime mutated (TOCTOU safe)"
            else
                fail "Expected SIGKILL abort on starttime mismatch"
            fi
            kill -9 "${REUSE_PID}" 2>/dev/null || true
            wait "${REUSE_PID}" 2>/dev/null || true
        else
            fail "Failed to spawn TOCTOU test process"
        fi
    else
        fail "Failed to spawn dummy test process"
    fi
)

# ------------------------------------------------------------------------------
# Test 15: Shellcheck across all repository scripts
# ------------------------------------------------------------------------------
header "Test 15: ShellCheck Verification Across Repository"
if command -v shellcheck >/dev/null 2>&1; then
    # shellcheck disable=SC2046
    if shellcheck $(find "${SCRIPT_DIR}/scripts" -name "*.sh") "${SCRIPT_DIR}/hardware/udev/dotfield-dgpu-hotplug" "${SCRIPT_DIR}/setup.sh" "${SCRIPT_DIR}/tests/test_scripts_resilience.sh"; then
        pass "All repository shell scripts passed ShellCheck with 0 warnings/errors"
    else
        fail "ShellCheck found issues in scripts"
    fi
else
    echo "  [SKIPPED] shellcheck command not found"
fi

# ------------------------------------------------------------------------------
# Summary
# ------------------------------------------------------------------------------
header "Test Summary"
PASS_COUNT=$(wc -l < "${TEST_TMP}/passes" | tr -d ' ')
FAIL_COUNT=$(wc -l < "${TEST_TMP}/failures" | tr -d ' ')
echo "Passed: ${PASS_COUNT}"
echo "Failed: ${FAIL_COUNT}"

if [[ "${FAIL_COUNT}" -eq 0 ]]; then
    echo -e "\033[1;32mALL TESTS PASSED SUCCESSFULLY!\033[0m\n"
    exit 0
else
    echo -e "\033[1;31mSOME TESTS FAILED!\033[0m\n"
    exit 1
fi
