#!/usr/bin/env bash
set -euo pipefail

APP_ID="io.github.skadi_project.nh_rs"
APPIMAGE="${HOME}/.local/bin/nh-rs.AppImage"
PORTABLE_DIR="${HOME}/.local/opt/nh-rs"
shortcuts=()

decode_exec_escapes() {
  local value=$1 pattern=$2
  decoded=
  while [[ "$value" =~ $pattern ]]; do
    decoded+=${BASH_REMATCH[1]}
    case "${BASH_REMATCH[2]}" in
      s) decoded+=' ' ;;
      n) decoded+=$'\n' ;;
      r) decoded+=$'\r' ;;
      t) decoded+=$'\t' ;;
      *) decoded+=${BASH_REMATCH[2]} ;;
    esac
    value=${value:${#BASH_REMATCH[0]}}
  done
  decoded+=$value
}

find_shortcuts() {
  local mode=$1
  shift
  local data_home=${XDG_DATA_HOME:-} desktop shortcut exec_line executable resolved arguments target decoded
  local desktop_escape='^([^\]*)\\([\snrt])'
  local exec_escape='^([^\]*)\\(["\`$])'
  local exec_pattern='^[[:blank:]]*("(([^"\]|\\["\`$])+)"|[^[:blank:]"]+)([[:blank:]]+|$)'
  local flatpak_pattern='^run[[:blank:]]+(-[^[:blank:]]+[[:blank:]]+)*"?([[:alnum:]_.-]+)"?([[:blank:]]|$)'
  local -a targets=()

  [[ "$data_home" == /* ]] || data_home="$HOME/.local/share"
  desktop=$(xdg-user-dir DESKTOP 2>/dev/null) || desktop="$HOME/Desktop"
  [[ "$desktop" == /* ]] || desktop="$HOME/Desktop"
  for target in "$@"; do
    # If the installation is a symlink, deletion only removes that symlink.
    target=$(realpath -m -- "${target%/*}")/${target##*/} || continue
    targets+=("$target")
  done

  shortcuts=()
  shopt -s globstar nullglob
  local -a entries=("$data_home"/applications/**/*.desktop)
  if [[ "$desktop" != "$HOME" && "$desktop" != "$data_home/applications" ]]; then
    entries+=("$desktop"/*.desktop)
  fi
  for shortcut in "${entries[@]}"; do
    [[ -f "$shortcut" && -r "$shortcut" ]] || continue
    # Read only the launch command in the main section, without executing it.
    exec_line=$(awk '
      { sub(/\r$/, "") }
      /^\[/ { main = ($0 == "[Desktop Entry]") }
      main && /^Exec=/ { print substr($0, 6); exit }
    ' "$shortcut") || continue
    decode_exec_escapes "$exec_line" "$desktop_escape"
    [[ "$decoded" =~ $exec_pattern ]] || continue
    arguments=${decoded:${#BASH_REMATCH[0]}}
    executable=${BASH_REMATCH[2]:-${BASH_REMATCH[1]}}
    decode_exec_escapes "$executable" "$exec_escape"
    executable=${decoded//%%/%}

    if [[ "$mode" == flatpak ]]; then
      if [[ "${executable##*/}" == flatpak && "$arguments" =~ $flatpak_pattern && "${BASH_REMATCH[2]}" == "$APP_ID" ]]; then
        shortcuts+=("$shortcut")
      fi
      continue
    fi

    if [[ "$executable" == /usr/bin/env && "$arguments" =~ $exec_pattern ]]; then
      executable=${BASH_REMATCH[2]:-${BASH_REMATCH[1]}}
      decode_exec_escapes "$executable" "$exec_escape"
      executable=${decoded//%%/%}
    fi
    if [[ "$executable" != /* ]]; then
      [[ "$executable" != */* ]] || continue
      executable=$(type -P -- "$executable") || continue
    fi
    executable=$(realpath -m -- "${executable%/*}")/${executable##*/} || continue
    resolved=$(realpath -m -- "$executable") || continue
    for target in "${targets[@]}"; do
      if [[ "$executable" == "$target" || ( ! -L "$target" && "$resolved" == "$target" ) ]]; then
        shortcuts+=("$shortcut")
        break
      fi
    done
  done
  shopt -u globstar nullglob

  if (( ${#shortcuts[@]} )); then
    printf 'Найдены ярлыки:\n  %s\n' "${shortcuts[@]}"
  fi
}

remove_shortcuts() {
  if (( ${#shortcuts[@]} )); then
    rm -f -- "${shortcuts[@]}"
    printf 'Удалены ярлыки:\n  %s\n' "${shortcuts[@]}"
  fi
}

deb_installed() {
  command -v dpkg-query >/dev/null &&
    [[ $(dpkg-query -W -f='${db:Status-Status}' "$1" 2>/dev/null) == installed ]]
}

remove_flatpak() {
  local ref stable='' local_web='' choice
  if command -v flatpak >/dev/null; then
    stable=$(flatpak info --user --show-ref "$APP_ID" stable 2>/dev/null) || stable=''
    local_web=$(flatpak info --user --show-ref "$APP_ID" local-web 2>/dev/null) || local_web=''
  fi
  if [[ -n $stable && -n $local_web ]]; then
    printf '%s\n' 'Оба варианта Flatpak установлены:' \
      '  1) Без local-web' \
      '  2) С local-web'
    while true; do
      IFS= read -r -p 'Какой вариант удалить? [1/2, Enter — отмена]: ' choice || return 0
      case "$choice" in
        1) ref=$stable; break ;;
        2) ref=$local_web; break ;;
        '') return 0 ;;
        *) echo 'Выберите 1 или 2.' ;;
      esac
    done
  else
    ref=${stable:-$local_web}
  fi
  if [[ -z $ref ]]; then
    echo 'Пользовательская установка Flatpak не найдена.'
    return
  fi
  find_shortcuts flatpak
  flatpak uninstall --user "$ref"
  if ! flatpak info --user "$APP_ID" >/dev/null 2>&1 && ! flatpak info --system "$APP_ID" >/dev/null 2>&1; then
    remove_shortcuts
  fi
}

printf '%s\n' 'Удаление nh-rs (пользовательские установки):' \
  '  1) AppImage из ~/.local/bin' \
  '  2) Portable ZIP из ~/.local/opt/nh-rs' \
  '  3) Flatpak (если установлен для пользователя)' \
  '  4) DEB через apt (потребуются права администратора)' \
  '  5) Выход'
read -r -p 'Выберите вариант [1-5]: ' choice
case "$choice" in
  1)
    if [[ -f "$APPIMAGE" ]]; then
      find_shortcuts executable "$APPIMAGE"
      read -r -p "Удалить $APPIMAGE и найденные ярлыки? [y/N] " confirm
      if [[ "$confirm" == y || "$confirm" == Y ]]; then
        rm -- "$APPIMAGE"
        remove_shortcuts
        echo "Удалено: $APPIMAGE"
      fi
    else echo 'AppImage не найден.'; fi
    ;;
  2)
    if [[ -d "$PORTABLE_DIR" && ! -L "$PORTABLE_DIR" && ! -L "${HOME}/.local" && ! -L "${HOME}/.local/opt" ]]; then
      installations=()
      for dir in "$PORTABLE_DIR" "$PORTABLE_DIR"/nh-rs-*-linux-x86_64; do
        if [[ ! -L "$dir" && -f "$dir/nh-rs" && ! -L "$dir/nh-rs" ]]; then
          installations+=("$dir")
        fi
      done
      if (( ${#installations[@]} == 0 )); then
        echo 'Portable-установка nh-rs не найдена.' >&2
        exit 1
      fi
      printf 'Найдены установки:\n  %s\n' "${installations[@]}"
      find_shortcuts executable "${installations[@]/%//nh-rs}"
      read -r -p 'Удалить файлы этих установок и найденные ярлыки? [y/N] ' confirm
      if [[ "$confirm" == y || "$confirm" == Y ]]; then
        for dir in "${installations[@]}"; do
          rm -f -- "$dir/nh-rs" "$dir/LICENSE" "$dir/README.md" "$dir/README_EN.md" "$dir/nh-rs-portable.txt"
          rmdir -- "$dir" 2>/dev/null || true
        done
        rmdir -- "$PORTABLE_DIR" 2>/dev/null || true
        remove_shortcuts
        echo 'Файлы portable-установок удалены.'
      fi
    else echo 'Portable-каталог не найден.'; fi
    ;;
  3)
    remove_flatpak
    ;;
  4)
    package=nh-rs
    if deb_installed nh-rs-local-web; then package=nh-rs-local-web; fi
    if ! deb_installed "$package"; then
      echo 'Пакет nh-rs не найден.'; exit 1
    fi
    find_shortcuts executable /usr/bin/nh-rs
    sudo apt remove "$package"
    if ! deb_installed "$package"; then
      remove_shortcuts
    fi
    ;;
  5) exit 0 ;;
  *) echo 'Неверный выбор.' >&2; exit 2 ;;
esac
