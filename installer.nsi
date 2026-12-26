Unicode true
Target amd64-unicode
Name "Frame Recorder"
OutFile "Frame-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\Frame Recorder"
RequestExecutionLevel user
SetCompressor zlib
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
Section
SetOutPath "$INSTDIR"
File "dist\Frame.exe"
File "dist\ffmpeg.exe"
File "dist\FFmpeg-LICENSE.txt"
File "dist\FFmpeg-README.txt"
File "dist\README.md"
File "dist\REPORT.md"
File "dist\Measure-Frame.ps1"
WriteUninstaller "$INSTDIR\Uninstall.exe"
CreateShortcut "$SMPROGRAMS\Frame Recorder.lnk" "$INSTDIR\Frame.exe"
WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\FrameRecorder" "DisplayName" "Frame Recorder"
WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\FrameRecorder" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section "Uninstall"
Delete "$SMPROGRAMS\Frame Recorder.lnk"
Delete "$INSTDIR\Frame.exe"
Delete "$INSTDIR\ffmpeg.exe"
Delete "$INSTDIR\FFmpeg-LICENSE.txt"
Delete "$INSTDIR\FFmpeg-README.txt"
Delete "$INSTDIR\README.md"
Delete "$INSTDIR\REPORT.md"
Delete "$INSTDIR\Measure-Frame.ps1"
Delete "$INSTDIR\Uninstall.exe"
RMDir "$INSTDIR"
DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\FrameRecorder"
SectionEnd
