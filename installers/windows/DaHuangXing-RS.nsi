; DaHuangXing-RS Windows 安装包（NSIS 3.x，Unicode）
; 用户可在安装向导的「选择安装位置」页指定安装目录。
Unicode true
!include "MUI2.nsh"

!ifndef PAYLOAD_DIR
  !define PAYLOAD_DIR "..\..\dist\stage\windows"
!endif
!ifndef OUTFILE
  !define OUTFILE "..\..\dist\release\DaHuangXing-RS-v0.10.0-windows-x86_64-setup.exe"
!endif

!define APP_NAME "凡人问仙录·大荒行"
!define APP_ID "DaHuangXing-RS"
!define APP_VERSION "0.10.0"
!define APP_PUBLISHER "DaHuangXing-RS"
!define APP_EXE "DaHuangXing-RS.exe"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_ID}"
InstallDirRegKey HKCU "Software\${APP_ID}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "${APP_NAME} ${APP_VERSION}"
!define MUI_WELCOMEPAGE_TEXT "将安装 ${APP_NAME}（DaHuangXing-RS v0.10.0：宗门往来）。\r\n\r\n本安装包包含 Windows x86_64 可执行文件、GDExtension 桥接库、内容定义与许可声明。\r\n\r\n点击「下一步」继续，可在「选择安装位置」页修改安装目录。"
!define MUI_DIRECTORYPAGE_TEXT_TOP "请选择 ${APP_NAME} 的安装目录。安装不会写入系统目录或修改 PATH；卸载时仅删除本目录下的文件与快捷方式。"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "立即运行 ${APP_NAME}"
!define MUI_FINISHPAGE_LINK "项目主页与问题反馈（GitHub）"
!define MUI_FINISHPAGE_LINK_LOCATION "https://github.com/jinbilianshao99/DaHuangXing-RS"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

Section "Install" SecInstall
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "${PAYLOAD_DIR}\DaHuangXing-RS.exe"
  File "${PAYLOAD_DIR}\dhx_godot.dll"
  File "${PAYLOAD_DIR}\README.txt"
  File "${PAYLOAD_DIR}\THIRD_PARTY_NOTICES.txt"
  SetOutPath "$INSTDIR\data"
  File "${PAYLOAD_DIR}\data\*.toml"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP_ID}"
  CreateShortcut "$SMPROGRAMS\${APP_ID}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\${APP_ID}\卸载 ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0

  WriteRegStr HKCU "Software\${APP_ID}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\${APP_ID}" "Version" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\DaHuangXing-RS.exe"
  Delete "$INSTDIR\dhx_godot.dll"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\THIRD_PARTY_NOTICES.txt"
  Delete "$INSTDIR\data\*.toml"
  RMDir "$INSTDIR\data"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${APP_ID}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_ID}\卸载 ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_ID}"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  DeleteRegKey HKCU "Software\${APP_ID}"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}"
SectionEnd
