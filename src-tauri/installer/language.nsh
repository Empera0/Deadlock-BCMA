; What the setup does about the language.
;
; A setup that a person runs asks for the language before anything else. English is picked, whatever language Windows
; is in, unless the app is here already: then it's the language the app is in. A setup that the app runs to update
; itself, or a silent one, asks nothing.
;
; The app takes the picked language on its next start (src-tauri/src/language.rs) and removes it, so a language picked
; later in its settings stays. It also keeps "Installer Language" at the language it is in.

Var PickedLanguage

; Two words that Tauri's German texts leave out. They go before "-Version", so both say "Vorgaenger" (previous).
LangString older 1031 "Vorg${U+00E4}nger"
LangString unknown 1031 "Vorg${U+00E4}nger"

; Takes the place of the one in MUI 2, which starts from the language of Windows, leaves out the languages that Windows
; has no code page for, and asks only once. The uninstaller uses it as well, and never asks.
!macroundef MUI_LANGDLL_DISPLAY
!macro MUI_LANGDLL_DISPLAY
  !insertmacro MUI_LANGDLL_VARIABLES

  StrCpy $LANGUAGE ${LANG_ENGLISH}
  ReadRegStr $mui.LangDLL.RegistryLanguage "${MUI_LANGDLL_REGISTRY_ROOT}" "${MUI_LANGDLL_REGISTRY_KEY}" "${MUI_LANGDLL_REGISTRY_VALUENAME}"
  ${If} $mui.LangDLL.RegistryLanguage <> 0
    StrCpy $LANGUAGE $mui.LangDLL.RegistryLanguage
  ${EndIf}

  !ifndef __UNINSTALL__
    ${IfNot} ${Silent}
    ${AndIf} $PassiveMode <> 1
      LangDLL::LangDialog "${PRODUCTNAME}" "Choose your language. The app opens in it too, and you can change it later in Settings." A ${MUI_LANGDLL_LANGUAGES} ""
      Pop $LANGUAGE
      ${If} $LANGUAGE == "cancel"
        Abort
      ${EndIf}
      StrCpy $PickedLanguage $LANGUAGE
    ${EndIf}
  !endif
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $PickedLanguage != ""
    WriteRegStr HKCU "${MANUPRODUCTKEY}" "App Language" $PickedLanguage
  ${EndIf}
!macroend
