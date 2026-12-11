#!/usr/bin/env bash
# Rastérise le logo VerdierCAM (le dépôt verdiercam-imgui) à la taille du carton de fin : net, sans
# le grossir après coup (11/12/2026, Christophe : le logo du carton, un PNG de 60 px grossi trois
# fois, est flou). À relancer si le SVG change.
set -euo pipefail

svg="$HOME/Projets/logiciels/verdiercam-imgui/ressources/logo-verdiercam.svg"
sortie="$(dirname "$0")/../ressources/logo-verdiercam-180.png"

rsvg-convert -w 180 -h 180 --background-color=none "$svg" -o "$sortie"
echo "Écrit : $sortie"
