; What the installer copies. A new file needs two lines here: one to copy it and one to delete it
!macro PUT_FILES
  SetOutPath "$INSTDIR"
  !insertmacro PUT "dropper.exe" "..\src-tauri\target\x86_64-pc-windows-gnu\release\dropper.exe" 69
  !insertmacro PUT "WebView2Loader.dll" "..\src-tauri\target\x86_64-pc-windows-gnu\release\WebView2Loader.dll" 70
  !insertmacro PUT "licenses.txt" "..\src-tauri\windows\licenses.txt" 74
!macroend
!macro DROP_FILES
  !insertmacro DROP "$INSTDIR\dropper.exe"
  !insertmacro DROP "$INSTDIR\WebView2Loader.dll"
  !insertmacro DROP "$INSTDIR\licenses.txt"
!macroend
