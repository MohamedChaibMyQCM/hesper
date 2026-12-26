@echo off
rem Build the Windows app and put everything it needs in <source>\out\app.
rem client\windows\build.bat <source folder> <Qt folder> [jom.exe]
setlocal
if "%~2"=="" (echo Usage: build.bat ^<source folder^> ^<Qt folder^> [jom.exe] & exit /b 1)
set "SRC=%~f1"
set "QT=%~f2"
set "MAKE=nmake"
if not "%~3"=="" set "MAKE=%~f3"
set "WHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
for /f "usebackq delims=" %%i in (`"%WHERE%" -latest -products * -property installationPath`) do set "VS=%%i"
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set "PATH=%QT%\bin;%PATH%"

rem Our changes to the translations. qmake packs the finished files.
lrelease -silent "%SRC%\app\app.pro" || exit /b 1
if not exist "%SRC%\out\build" mkdir "%SRC%\out\build"
if exist "%SRC%\out\build\app\release\*.exe" del "%SRC%\out\build\app\release\*.exe"
pushd "%SRC%\out\build"
qmake "%SRC%\moonlight-qt.pro" CONFIG+=release || exit /b 1
"%MAKE%" release || exit /b 1
popd

set "APP=%SRC%\out\app"
if exist "%APP%" rmdir /s /q "%APP%"
mkdir "%APP%"
for %%i in ("%SRC%\out\build\app\release\*.exe") do set "EXE=%%~nxi"
copy "%SRC%\out\build\app\release\%EXE%" "%APP%" >nul || exit /b 1
copy "%SRC%\out\build\AntiHooking\release\AntiHooking.dll" "%APP%" >nul || exit /b 1
copy "%SRC%\libs\windows\lib\x64\*.dll" "%APP%" >nul || exit /b 1
if exist "%APP%\discord-rpc.dll" del "%APP%\discord-rpc.dll"
copy "%SRC%\app\SDL_GameControllerDB\gamecontrollerdb.txt" "%APP%" >nul || exit /b 1
windeployqt --dir "%APP%" --release --qmldir "%SRC%\app\gui" --no-opengl-sw --no-compiler-runtime --no-sql ^
  --no-system-d3d-compiler --no-system-dxc-compiler --skip-plugin-types qmltooling,generic --no-ffmpeg ^
  --no-quickcontrols2fusion --no-quickcontrols2imagine --no-quickcontrols2universal ^
  --no-quickcontrols2fusionstyleimpl --no-quickcontrols2imaginestyleimpl --no-quickcontrols2universalstyleimpl ^
  --no-quickcontrols2windowsstyleimpl --no-quickcontrols2fluentwinui3styleimpl "%APP%\%EXE%" >nul || exit /b 1
rem Microsoft's runtime, so nothing else has to be installed.
for /d %%d in ("%VCToolsRedistDir%x64\Microsoft.VC*.CRT") do copy "%%d\*.dll" "%APP%" >nul
echo Ready: %APP%\%EXE%
