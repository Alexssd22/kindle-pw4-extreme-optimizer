#!/bin/sh
# Afericao cientifica de Deep Sleep (Zero-Observer-Effect) + Saude Quimica Li-Po
ESTADO="/var/local/kindle-controle/deepsleep_t0.env"
REL="/mnt/us/Relatorio_DeepSleep_8h.txt"
BAT="/sys/class/power_supply/bd71827_bat"
[ -d "$BAT" ] || BAT="$(ls -d /sys/class/power_supply/*bat* 2>/dev/null | head -n 1)"

coletar() {
    local_ts="$(date '+%d/%m/%Y %H:%M:%S')"
    epoch="$(date +%s)"
    uptime_s="$(awk '{printf "%.0f", $1}' /proc/uptime 2>/dev/null || echo 0)"
    cap="$(cat "$BAT/capacity" 2>/dev/null || echo 0)"
    volt="$(cat "$BAT/voltage_now" 2>/dev/null || echo 0)"
    cnow="$(cat "$BAT/charge_now" 2>/dev/null || echo 0)"
    cfull="$(cat "$BAT/charge_full" 2>/dev/null || echo 0)"
    cdes="$(cat "$BAT/charge_full_design" 2>/dev/null || echo 1500000)"
    boot_ns="$((epoch * 1000000000))"
    mono_ns="$((uptime_s * 1000000000))"
}

case "${1:-iniciar}" in
    iniciar)
        coletar
        mkdir -p /var/local/kindle-controle
        printf 'T0_TS="%s"\nT0_BOOT_NS=%s\nT0_MONO_NS=%s\nT0_CAP=%s\nT0_CNOW=%s\nT0_CFULL=%s\nT0_CDES=%s\n' \
            "$local_ts" "$boot_ns" "$mono_ns" "$cap" "$cnow" "$cfull" "$cdes" > "$ESTADO"
        echo "T0 registrado em $local_ts | Bateria=${cap}% | charge_now=${cnow} uAh | charge_full=${cfull} uAh"
        ;;
    finalizar)
        [ -f "$ESTADO" ] || { echo "Execute primeiro: $0 iniciar"; exit 1; }
        . "$ESTADO"
        coletar
        awk -v t0="$T0_TS" -v t1="$local_ts" -v b0="$T0_BOOT_NS" -v b1="$boot_ns" \
            -v m0="$T0_MONO_NS" -v m1="$mono_ns" -v c0="$T0_CAP" -v c1="$cap" \
            -v cn0="$T0_CNOW" -v cn1="$cnow" -v cf="$cfull" -v cd="$cdes" '
        BEGIN {
            dt_b = (b1 - b0)/1e9; dt_m = (m1 - m0)/1e9;
            if (dt_b <= 0) dt_b = 1;
            sl = dt_b - dt_m; if (sl < 0) sl = 0;
            h = dt_b/3600.0; dc = (cn0 - cn1)/1000.0;
            printf "Deep Sleep: %.2f%% | Duracao: %.2f h | Bateria: %d%% -> %d%% | Media: %.2f mA | Saude Li-Po: %.1f%%\n",
                (sl/dt_b)*100.0, h, c0, c1, (h>0?dc/h:0), (cd>0?(cf/cd)*100.0:0);
        }' | tee "$REL"
        ;;
    *) echo "Uso: $0 [iniciar|finalizar]"; exit 1 ;;
esac
