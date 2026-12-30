# A separate, read-only exec channel. Reject ambiguous sessions and foreign ssh.
PATH=/usr/bin:/bin
LC_ALL=C
export PATH LC_ALL
test -d "/proc/$p" || exit 0
tty=$(readlink "/proc/$p/fd/0") || exit 0
case "$tty" in /dev/pts/[0-9]*) ;; *) exit 0;; esac
foreground() {
    ps -t "${1#/dev/}" -o pid=,tpgid=,comm= | awk '$1==$2 {print $1, $3}'
}
set -- $(foreground "$tty")
[ "$#" = 2 ] && [ "$1" != "$p" ] || exit 0
case "$2" in
    tmux*)
        pane=$(tmux list-clients -F '#{client_tty} #{pane_tty}' | awk -v t="$tty" '$1==t {print $2}')
        case "$pane" in /dev/pts/[0-9]*) set -- $(foreground "$pane");; *) exit 0;; esac ;;
    screen*|SCREEN*)
        # Match the attached display, never guess from the username or most recent session.
        server=
        for id in $(screen -ls | awk '/Attached/ {split($1,a,"."); print a[1]}'); do
            case "$id" in ''|*[!0-9]*) continue;; esac
            for fd in /proc/"$id"/fd/*; do
                if [ "$(readlink "$fd")" = "$tty" ]; then server=$id; break; fi
            done
        done
        [ -n "$server" ] || exit 0
        # Querying screen can display a status message for msgwait seconds.
        # Only trust a single window. With multiple windows the process
        # tree does not identify the active one, so defer to OSC 7.
        set -- $(ps --ppid "$server" -o pid=)
        [ "$#" = 1 ] || exit 0
        pane=$(readlink "/proc/$1/fd/0") || exit 0
        case "$pane" in /dev/pts/[0-9]*) ;; *) exit 0;; esac
        set -- $(foreground "$pane") ;;
esac
[ "$#" = 2 ] || exit 0
case "$2" in
    bash|zsh|sh|dash|fish|ksh|ash)
        printf 'YC:'
        readlink "/proc/$1/cwd" ;;
esac
