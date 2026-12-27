#!/bin/sh
# Seletor Exclusivo de Boot: Kindle Rust OS vs Interface Amazon
# Garante que NUNCA as duas interfaces (nem Xorg/blanket) rodem ao mesmo tempo!
echo 0 > /sys/class/graphics/fbcon/cursor_blink 2>/dev/null || true
lipc-set-prop -i com.lab126.powerd preventScreenSaver 0 >/dev/null 2>&1 || true

# Modo direto (--direto) pula o seletor de boot e entra no Rust OS
if [ "$1" != "--direto" ]; then
    lipc-set-prop com.lab126.pillow disableEnablePillow disable >/dev/null 2>&1 || true
    killall -STOP awesome cvm KPPMainApp 2>/dev/null || true

    set +e
    /var/local/kindle-controle/bin/kindle-reader-fb --seletor-boot >/dev/null 2>&1
    ESCOLHA=$?
    set -e

    if [ "$ESCOLHA" -eq 20 ]; then
        killall -CONT awesome cvm KPPMainApp 2>/dev/null || true
        lipc-set-prop com.lab126.pillow disableEnablePillow enable >/dev/null 2>&1 || true
        lipc-set-prop com.lab126.appmgrd start app://com.lab126.booklet.home >/dev/null 2>&1 || true
        exit 0
    fi
fi

# Usuario escolheu Interface Otimizada (Rust OS):
# ENCERRA COMPLETAMENTE lab126_gui + Xorg + awesome + blanket (stop x)!
restaurar_amazon() {
    start x >/dev/null 2>&1 || true
    sleep 2
    start lab126_gui >/dev/null 2>&1 || true
}
trap restaurar_amazon INT TERM EXIT

killall -CONT awesome cvm KPPMainApp 2>/dev/null || true
stop lab126_gui >/dev/null 2>&1 || true
stop x >/dev/null 2>&1 || true
sleep 1
killall -9 Xorg awesome blanket 2>/dev/null || true
echo unlock > /proc/touch 2>/dev/null || true
lipc-set-prop -i com.lab126.powerd preventScreenSaver 0 >/dev/null 2>&1 || true

/var/local/kindle-controle/bin/kindle-reader-fb --shell /mnt/us/documents >/dev/null 2>&1
