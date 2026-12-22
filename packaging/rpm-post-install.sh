if [ "${1:-0}" -ge 1 ] 2>/dev/null; then
    if [ -x /usr/lib/statusbar/start-session ]; then
        /usr/lib/statusbar/start-session || :
    fi
fi
exit 0
