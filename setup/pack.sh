#!/bin/sh
# Packs DROPPER-Setup.exe out of what has been built, and DROPPER-Setup.zip with it inside. NSIS 3.09 or later is needed.
set -e
cd "$(dirname "$0")"
makensis -V2 -INPUTCHARSET UTF8 -DAPP=dropper -DVERSION=2.2.0 -DICON=../src-tauri/icons/icon.ico -DLIST=files.nsh -DOUT=../DROPPER-Setup.exe -DWEBVIEW_SETUP=MicrosoftEdgeWebview2Setup.exe setup.nsi
cd ..
python3 -c "import zipfile; zipfile.ZipFile('DROPPER-Setup.zip', 'w', zipfile.ZIP_DEFLATED).write('DROPPER-Setup.exe')"
ls -l DROPPER-Setup.exe DROPPER-Setup.zip
